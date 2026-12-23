#include "core_bridge.h"

#include <QClipboard>
#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QGuiApplication>
#include <QImage>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QMetaObject>
#include <QPainter>
#include <QPointer>
#include <QStyleHints>
#include <QSvgRenderer>
#include <QThread>
#include <QUrl>

#include <cstring>
#include <optional>

#include "desktop-ffi/src/lib.rs.h"
#include "rust/cxx.h"

struct CoreHolder {
    std::optional<rust::Box<DesktopCore>> core;
};

namespace {

QString rustString(const rust::String &value)
{
    return QString::fromUtf8(value.data(), int(value.size()));
}

rust::Str rustStr(const QByteArray &bytes)
{
    return rust::Str(bytes.constData(), size_t(bytes.size()));
}

QVariantMap parseMap(const QString &raw)
{
    const QJsonDocument doc = QJsonDocument::fromJson(raw.toUtf8());
    return doc.isObject() ? doc.object().toVariantMap() : QVariantMap();
}

QVariantMap parseMapBytes(const QByteArray &raw)
{
    const QJsonDocument doc = QJsonDocument::fromJson(raw);
    return doc.isObject() ? doc.object().toVariantMap() : QVariantMap();
}

QVariantList parseListBytes(const QByteArray &raw)
{
    const QJsonDocument doc = QJsonDocument::fromJson(raw);
    return doc.isArray() ? doc.array().toVariantList() : QVariantList();
}

QVariantList parseListRust(const rust::String &raw)
{
    const QByteArray view = QByteArray::fromRawData(raw.data(), static_cast<qsizetype>(raw.size()));
    const QJsonDocument doc = QJsonDocument::fromJson(view);
    return doc.isArray() ? doc.array().toVariantList() : QVariantList();
}

bool isEmptyJsonArray(const rust::String &raw)
{
    return raw.size() == 0 || (raw.size() == 2 && raw.data()[0] == '[' && raw.data()[1] == ']');
}

bool matchesRaw(const rust::String &raw, const QByteArray &cached)
{
    return static_cast<size_t>(cached.size()) == raw.size()
        && (raw.size() == 0 || std::memcmp(cached.constData(), raw.data(), raw.size()) == 0);
}

bool queueSnapshotOutOfSync(const QVariantList &queue, const QVariantMap &snapshot)
{
    const int queueLen = snapshot.value(QStringLiteral("queueLen")).toInt();
    if (queue.size() != queueLen) {
        return true;
    }
    if (queueLen == 0) {
        return false;
    }
    const int index = snapshot.value(QStringLiteral("queueIndex")).toInt();
    if (index < 0 || index >= queue.size()) {
        return false;
    }
    const QVariant trackIdVar = snapshot.value(QStringLiteral("trackId"));
    if (!trackIdVar.isValid() || trackIdVar.isNull()) {
        return false;
    }
    const QVariantMap row = queue.at(index).toMap();
    return row.value(QStringLiteral("trackId")).toLongLong() != trackIdVar.toLongLong()
        || row.value(QStringLiteral("title")).toString() != snapshot.value(QStringLiteral("title")).toString()
        || row.value(QStringLiteral("artist")).toString() != snapshot.value(QStringLiteral("artist")).toString()
        || row.value(QStringLiteral("album")).toString() != snapshot.value(QStringLiteral("album")).toString();
}

QByteArray copyRaw(const rust::String &raw)
{
    return QByteArray(raw.data(), static_cast<qsizetype>(raw.size()));
}

QJsonArray idsArray(const QVariantList &ids)
{
    QJsonArray array;
    for (const QVariant &id : ids) {
        array.append(QJsonValue(id.toLongLong()));
    }
    return array;
}

QString idsJson(const QVariantList &ids)
{
    return QString::fromUtf8(QJsonDocument(idsArray(ids)).toJson(QJsonDocument::Compact));
}

} // namespace

CoreBridge::CoreBridge(const QString &appData,
                       const QString &playlists,
                       bool enableAudio,
                       bool enableAgentApi,
                       bool enableSync,
                       bool smokeMode,
                       QObject *parent)
    : QObject(parent)
    , m_core(std::make_unique<CoreHolder>())
    , m_appData(appData)
    , m_playlists(playlists)
    , m_enableAudio(enableAudio)
    , m_enableAgentApi(enableAgentApi)
    , m_enableSync(enableSync)
    , m_smokeMode(smokeMode)
{
    m_appVersion = QCoreApplication::applicationVersion();
    m_coreVersion = rustString(::core_version());

    QStyleHints *styleHints = QGuiApplication::styleHints();
    m_systemDark = styleHints->colorScheme() == Qt::ColorScheme::Dark;
    connect(styleHints, &QStyleHints::colorSchemeChanged, this, [this](Qt::ColorScheme scheme) {
        const bool dark = scheme == Qt::ColorScheme::Dark;
        if (dark != m_systemDark) {
            m_systemDark = dark;
            emit systemDarkChanged();
        }
    });

    boot();

    m_pollTimer.setInterval(100);
    m_pollTimer.setTimerType(Qt::CoarseTimer);
    connect(&m_pollTimer, &QTimer::timeout, this, &CoreBridge::pollFast);
    if (m_ready) {
        m_pollTimer.start();
    }
}

CoreBridge::~CoreBridge()
{
    shutdown();
    // DesktopCore::drop is idempotent after shutdown().
    m_core.reset();
}

void CoreBridge::shutdown()
{
    m_pollTimer.stop();
    if (!m_ready || !m_core || !m_core->core.has_value()) {
        return;
    }
    m_ready = false;
    // Drop OsMediaControls while the QQuickWindow HWND is still alive.
    shutdown_core(**m_core->core);
}

QString CoreBridge::qtVersion() const
{
    return QString::fromLatin1(qVersion());
}

void CoreBridge::boot()
{
    const QByteArray appData = m_appData.toUtf8();
    const QByteArray playlists = m_playlists.toUtf8();
    try {
        m_core->core.emplace(boot_core(
            rustStr(appData),
            rustStr(playlists),
            m_enableAudio,
            m_enableAgentApi,
            m_enableSync));
        m_ready = true;
    } catch (const std::exception &error) {
        m_bootProblem = StartupProblem::fromCoreError(QString::fromUtf8(error.what()));
    }
    if (m_ready) {
        refreshAll();
        emit readyChanged();
        if (m_enableAgentApi && !m_smokeMode && !agent_api_running(**m_core->core)) {
            // The Store connects to this signal only after the bridge is ready.
            QTimer::singleShot(0, this, [this]() {
                emit errorOccurred(tr("API local no disponible. La biblioteca y el reproductor siguen activos."));
            });
        }
        // The LAN server survives restarts while its setting is enabled.
        // Defer so QML Store is connected to errorOccurred if startup fails.
        if (m_enableSync && m_settings.value(QStringLiteral("syncEnabled")).toBool()) {
            QTimer::singleShot(0, this, [this]() {
                if (m_ready && m_enableSync
                    && m_settings.value(QStringLiteral("syncEnabled")).toBool()) {
                    startSync();
                }
            });
        }
    }
}

bool CoreBridge::applyEnvelope(const QString &raw, QJsonValue *data, QString *error, bool reportError)
{
    QJsonParseError parseError {};
    const QJsonDocument doc = QJsonDocument::fromJson(raw.toUtf8(), &parseError);
    if (!doc.isObject()) {
        const QString message = QStringLiteral("Respuesta inválida del core: %1").arg(parseError.errorString());
        if (error) {
            *error = message;
        }
        if (reportError) {
            emit errorOccurred(message);
        }
        return false;
    }
    const QJsonObject object = doc.object();
    if (!object.value(QStringLiteral("ok")).toBool()) {
        const QString message = object.value(QStringLiteral("error")).toString(
            QStringLiteral("El core rechazó la operación"));
        if (error) {
            *error = message;
        }
        if (reportError) {
            emit errorOccurred(message);
        }
        return false;
    }
    if (data) {
        *data = object.value(QStringLiteral("data"));
    }
    return true;
}

void CoreBridge::refreshAll()
{
    if (!m_ready) {
        return;
    }
    refreshPlayer();
    refreshProgress();
    refreshSettings();
    refreshLibrary();
    refreshQueue();
    refreshJobs();
    refreshSyncStatus();
    refreshPlugins();
}

bool CoreBridge::refreshPlayer(QueueRefresh queueRefresh)
{
    const rust::String raw = player_snapshot_json(**m_core->core);
    if (matchesRaw(raw, m_lastPlayerJson)) {
        return false;
    }
    const QByteArray bytes = copyRaw(raw);
    const QVariantMap snapshot = parseMapBytes(bytes);
    if (snapshot.isEmpty()) {
        return false;
    }
    m_lastPlayerJson = bytes;
    return applyPlayerSnapshot(snapshot, queueRefresh, false);
}

bool CoreBridge::applyPlayerSnapshot(const QVariantMap &snapshot,
                                     QueueRefresh queueRefresh,
                                     bool invalidateCache)
{
    if (invalidateCache) {
        m_lastPlayerJson.clear();
    }
    if (snapshot == m_player) {
        return false;
    }
    const int previousQueueLen = m_player.value(QStringLiteral("queueLen")).toInt();
    const bool previousShuffle = m_player.value(QStringLiteral("shuffle")).toBool();
    m_player = snapshot;
    emit playerChanged();
    // Without a dedicated queue_changed event/revision from Rust, infer queue
    // divergence from length, shuffle, or the active occurrence's metadata.
    const bool queueChangedHint = previousQueueLen != snapshot.value(QStringLiteral("queueLen")).toInt()
        || previousShuffle != snapshot.value(QStringLiteral("shuffle")).toBool()
        || queueSnapshotOutOfSync(m_queue, m_player);
    if (queueChangedHint && queueRefresh == QueueRefresh::Immediate) {
        refreshQueue();
    }
    return queueChangedHint;
}

// Read the audio callback's latest envelope without building and parsing a
// JSON snapshot once per animation frame.
bool CoreBridge::jamLabAvailable() const
{
    return m_ready && m_jamLabRequested && jam_available(**m_core->core);
}

QVariantMap CoreBridge::jamHost(const QString &action, const QVariantMap &payload)
{
    if (!jamLabAvailable())
        return {{QStringLiteral("ok"), false}, {QStringLiteral("error"), tr("Sala local desactivada")}};
    const auto actionBytes = action.toUtf8();
    const auto body = QJsonDocument::fromVariant(payload).toJson(QJsonDocument::Compact);
    return parseMap(rustString(jam_host_json(**m_core->core, rustStr(actionBytes), rustStr(body))));
}

QVariantMap CoreBridge::sampleVisualMeters(qint64 expectedTrackId) const
{
    if (!m_ready || expectedTrackId < 0) {
        return {};
    }

    const VisualMeters meters = visual_meters(**m_core->core);
    if (!meters.playing || meters.track_id != expectedTrackId) {
        return {};
    }

    return {{QStringLiteral("low"), double(meters.low)},
            {QStringLiteral("mid"), double(meters.mid)},
            {QStringLiteral("high"), double(meters.high)},
            {QStringLiteral("kick"), double(meters.kick)},
            {QStringLiteral("pan"), double(meters.pan)},
            {QStringLiteral("midLevel"), double(meters.mid_level)},
            {QStringLiteral("sideLevel"), double(meters.side_level)},
            {QStringLiteral("transient"), double(meters.transient)},
            {QStringLiteral("centroid"), double(meters.centroid)}};
}

void CoreBridge::refreshProgress()
{
    const rust::String raw = playback_progress_json(**m_core->core);
    if (matchesRaw(raw, m_lastProgressJson)) {
        return;
    }
    const QByteArray bytes = copyRaw(raw);
    const QVariantMap next = parseMapBytes(bytes);
    if (next.isEmpty()) {
        return;
    }
    m_lastProgressJson = bytes;
    if (next == m_progress) {
        return;
    }
    m_progress = next;
    emit progressChanged();
}

void CoreBridge::refreshQueue()
{
    const rust::String raw = player_queue_json(**m_core->core);
    if (matchesRaw(raw, m_lastQueueJson)) {
        return;
    }
    const QByteArray bytes = copyRaw(raw);
    const QVariantList next = parseListBytes(bytes);
    m_lastQueueJson = bytes;
    if (next == m_queue) {
        return;
    }
    m_queue = next;
    emit queueChanged();
}

void CoreBridge::refreshSettings()
{
    const rust::String raw = settings_json(**m_core->core);
    if (matchesRaw(raw, m_lastSettingsJson)) {
        return;
    }
    const QByteArray bytes = copyRaw(raw);
    const QVariantMap next = parseMapBytes(bytes);
    if (next.isEmpty()) {
        return;
    }
    m_lastSettingsJson = bytes;
    if (next == m_settings) {
        return;
    }
    m_settings = next;
    emit settingsChanged();
}

QVariantMap CoreBridge::libraryCatalog() const
{
    auto catalog = m_library;
    catalog.remove(QStringLiteral("folders"));
    catalog.remove(QStringLiteral("customPlaylists"));
    catalog.remove(QStringLiteral("remoteTracks"));
    return catalog;
}

bool CoreBridge::refreshLibrary()
{
    const rust::String raw = library_snapshot_json(**m_core->core);
    if (matchesRaw(raw, m_lastLibraryJson)) {
        return true;
    }
    const QByteArray bytes = copyRaw(raw);
    if (qEnvironmentVariableIntValue("CIACCO_QA_STARTUP_TIMING") == 1) {
        QFile log(QDir(m_appData).filePath(QStringLiteral(".qa-library.log")));
        if (log.open(QIODevice::WriteOnly | QIODevice::Append))
            log.write(QByteArray::number(bytes.size()) + " bytes\n");
    }
    const QVariantMap next = parseMapBytes(bytes);
    if (next.isEmpty()) {
        return false;
    }
    m_lastLibraryJson = bytes;
    if (next == m_library) {
        return true;
    }
    m_library = next;
    emit libraryCatalogChanged();
    emit libraryFoldersChanged();
    emit libraryCustomPlaylistsChanged();
    emit libraryRemoteTracksChanged();
    emit libraryChanged();
    return true;
}

void CoreBridge::refreshJobs()
{
    const rust::String raw = jobs_json(**m_core->core);
    if (matchesRaw(raw, m_lastJobsJson)) {
        return;
    }
    const QByteArray bytes = copyRaw(raw);
    const QVariantList next = parseListBytes(bytes);
    m_lastJobsJson = bytes;
    if (next == m_jobs) {
        return;
    }
    m_jobs = next;
    emit jobsChanged();
}

void CoreBridge::pollFast()
{
    if (!m_ready) {
        return;
    }
    bool playbackChanged = false;
    const rust::String eventsRaw = poll_events_json(**m_core->core);
    if (!isEmptyJsonArray(eventsRaw)) {
        const QVariantList events = parseListRust(eventsRaw);
        for (const QVariant &value : events) {
            const QVariantMap event = value.toMap();
            if (event.value(QStringLiteral("event")).toString() == QStringLiteral("playback_changed")) {
                playbackChanged = true;
            } else {
                handleEvent(event);
            }
        }
    }

    // Draw the latest authoritative snapshot after notifications. Between
    // notifications a stopped player does not need ten full player-snapshot
    // round trips per second; refreshPlayer() runs on playbackChanged or 1 s
    // reconciliation, while refreshProgress() stays at 10 Hz for seek/lyrics.
    // Only pull the full queue when the snapshot reports a queue change (length,
    // shuffle, or active row mismatch) or a plugin play response asks for it.
    bool queueNeedsRefresh = false;
    const bool advancing = m_player.value(QStringLiteral("playing")).toBool()
                           && !m_player.value(QStringLiteral("paused")).toBool();
    if (playbackChanged || m_tick % 10 == 0) {
        queueNeedsRefresh |= refreshPlayer(QueueRefresh::Deferred);
    }
    if (playbackChanged || advancing || m_tick % 10 == 0) {
        refreshProgress();
    }
    if (playbackChanged) {
        updateDiscord(m_player.value(QStringLiteral("playing")).toBool()
                          && !m_player.value(QStringLiteral("paused")).toBool(),
                      m_player.value(QStringLiteral("positionMs")).toLongLong());
    }

    const rust::String responsesRaw = poll_responses_json(**m_core->core);
    if (!isEmptyJsonArray(responsesRaw)) {
        const QVariantList responses = parseListRust(responsesRaw);
        for (const QVariant &value : responses) {
            const QVariantMap response = value.toMap();
            handleResponse(response.value(QStringLiteral("id")).toLongLong(),
                           response.value(QStringLiteral("kind")).toString(),
                           QJsonValue::fromVariant(response.value(QStringLiteral("data"))),
                           response.value(QStringLiteral("error")).toString(), queueNeedsRefresh);
        }
    }
    // Length changes, same-length edits and a successful plugin play may be
    // reported in one poll. Read the latest queue only once after both streams.
    if (queueNeedsRefresh) {
        refreshQueue();
    }

    ++m_tick;
    if (m_libraryWatchPrepared && m_tick % 20 == 0) {
        refreshLibraryWatchStatus();
    }
    if (!m_jobs.isEmpty() ? (m_tick % 10 == 0) : (m_tick % 30 == 0)) {
        refreshJobs();
    }
    if (m_tick % 50 == 0) {
        refreshSyncStatus();
    }
    if (m_tick % 50 == 0 && !m_plugins.isEmpty()) {
        refreshPlugins();
    }
    if (m_tick % 150 == 0
        && m_player.value(QStringLiteral("playing")).toBool()
        && !m_player.value(QStringLiteral("paused")).toBool()) {
        updateDiscord(true, m_player.value(QStringLiteral("positionMs")).toLongLong());
    }
}

void CoreBridge::handleEvent(const QVariantMap &event)
{
    const QString name = event.value(QStringLiteral("event")).toString();
    if (name == QStringLiteral("settings_changed")) {
        refreshSettings();
        updateDiscord(m_player.value(QStringLiteral("playing")).toBool()
                          && !m_player.value(QStringLiteral("paused")).toBool(),
                      m_player.value(QStringLiteral("positionMs")).toLongLong());
    } else if (name == QStringLiteral("library_updated")) {
        refreshLibrary();
    } else if (name == QStringLiteral("track_statistics_changed")) {
        updateTrackInLibrary(event.value(QStringLiteral("track")).toMap());
    } else if (name == QStringLiteral("job_progress")) {
        refreshJobs();
    } else if (name == QStringLiteral("sync_progress")) {
        refreshSyncStatus();
    } else if (name == QStringLiteral("media_control_action")) {
        emit mediaControlAction(event.value(QStringLiteral("action")).toString());
    } else if (name == QStringLiteral("playback_warning")) {
        emit pluginQueuePlaybackWarning(
            event.value(QStringLiteral("entry_id")).toString(),
            event.value(QStringLiteral("plugin_id")).toString(),
            event.value(QStringLiteral("title")).toString(),
            event.value(QStringLiteral("skipped")).toBool());
    }
}

void CoreBridge::handleResponse(qint64 requestId,
                                const QString &kind,
                                const QJsonValue &data,
                                const QString &error,
                                bool &queueNeedsRefresh)
{
    const PendingRequest pending = m_pending.take(requestId);
    if (kind == QStringLiteral("lyrics") || kind == QStringLiteral("align")) {
        if (pending.kind == kind) {
            emit lyricsResponse(requestId, pending.trackId, kind, data.toObject().toVariantMap(), error);
        }
    } else if (kind == QStringLiteral("artistInfo")) {
        if (!error.isEmpty()) {
            emit artistInfoFailed(pending.subject, error);
        } else {
            emit artistInfoReady(pending.subject, data.toObject().toVariantMap());
        }
    } else if (kind == QStringLiteral("artistCatalog") && pending.kind == kind) {
        if (!error.isEmpty()) {
            emit artistCatalogReady(pending.subject,
                                    QVariantMap {
                                        { QStringLiteral("artistName"), pending.subject },
                                        { QStringLiteral("resolved"), false },
                                        { QStringLiteral("fromCache"), false },
                                        { QStringLiteral("error"), error },
                                    });
        } else {
            emit artistCatalogReady(pending.subject, data.toObject().toVariantMap());
        }
    } else if (kind == QStringLiteral("localArtistForSource") && pending.kind == kind) {
        emit localArtistSourceReady(int(requestId), error.isEmpty() ? data.toString() : QString());
    } else if (kind == QStringLiteral("artistSourceCatalog") && pending.kind == kind) {
        const QVariantMap result = error.isEmpty() ? data.toObject().toVariantMap()
            : QVariantMap {{ QStringLiteral("providerId"), pending.provider },
                           { QStringLiteral("status"), QStringLiteral("unavailable") }};
        emit artistSourceCatalogReady(pending.subject, pending.provider, pending.generation,
                                     int(requestId), result);
    } else if (kind == QStringLiteral("warmArtistPhotos") && pending.kind == kind) {
        if (!error.isEmpty()) {
            emit artistPhotosWarmed(cachedArtistPhotos());
        } else {
            emit artistPhotosWarmed(
                data.toObject().value(QStringLiteral("photos")).toObject().toVariantMap());
        }
    } else if (kind == QStringLiteral("autoeqSearch")) {
        if (!error.isEmpty()) {
            emit autoEqSearchFailed(error);
        } else {
            emit autoEqSearchReady(data.toArray().toVariantList());
        }
    } else if (kind == QStringLiteral("autoeqProfile")) {
        if (!error.isEmpty()) {
            emit autoEqProfileFailed(error);
        } else {
            emit autoEqProfileReady(data.toObject().toVariantMap());
        }
    } else if (kind == QStringLiteral("coverPalette") && pending.kind == kind) {
        m_coverPaletteInFlight.remove(pending.subject);
        const QVariantMap palette = error.isEmpty() && data.isObject()
            ? data.toObject().toVariantMap()
            : QVariantMap {};
        if (m_coverPaletteCache.size() >= 120) {
            m_coverPaletteCache.clear();
        }
        m_coverPaletteCache.insert(pending.subject, palette);
        emit coverPaletteReady(pending.subject, palette);
    } else if (kind == QStringLiteral("moodInstall")) {
        refreshJobs();
        emit moodInstallFinished(data.toObject().value(QStringLiteral("analysisJobId")).toString(), error);
    } else if (kind == QStringLiteral("checkUpdates") && pending.kind == kind) {
        if (!error.isEmpty())
            emit updateFailed(error);
        else
            emit updateReady(data.toObject().toVariantMap());
    } else if (kind == QStringLiteral("compareLyrics") && pending.kind == kind) {
        emit lyricComparisonReady(requestId, data.toArray().toVariantList(), error);
    } else if (kind == QStringLiteral("localAlignPrepare")) {
        if (error.isEmpty()) {
            const QVariantMap next = data.toObject().toVariantMap();
            if (!next.isEmpty() && next != m_localAlignStatus) {
                m_localAlignStatus = next;
                emit localAlignStatusChanged();
            }
        }
        emit localAlignPrepareFinished(error);
    } else if (kind == QStringLiteral("localAlignRemove")) {
        if (error.isEmpty()) {
            const QVariantMap next = data.toObject().toVariantMap();
            if (!next.isEmpty() && next != m_localAlignStatus) {
                m_localAlignStatus = next;
                emit localAlignStatusChanged();
            }
        }
        emit localAlignRemoveFinished(error);
    } else if (kind == QStringLiteral("plugins_catalogue")) {
        const bool complete = requestId == m_marketplaceRequestId;
        const bool preview = requestId == m_marketplaceCachedRequestId && m_marketplaceRequestId > 0;
        if (pending.kind != kind || (!complete && !preview))
            return;
        if (complete) {
            m_marketplaceRequestId = 0;
            m_marketplaceCachedRequestId = 0;
        }
        if (error.isEmpty()) {
            const auto object = data.toObject();
            m_marketplacePlugins = object.value(QStringLiteral("entries")).toArray().toVariantList();
            m_marketplaceRepositories = object.value(QStringLiteral("repositories")).toArray().toVariantList();
            emit marketplacePluginsChanged();
        }
        if (complete)
            emit marketplaceCatalogueFinished(error);
    } else if (kind == QStringLiteral("plugins_marketplace")) {
        if (!error.isEmpty()) {
            emit marketplaceFailed(error);
        } else {
            m_marketplacePlugins = data.toArray().toVariantList();
            emit marketplacePluginsChanged();
        }
    } else if (kind == QStringLiteral("plugin_install")) {
        refreshPlugins();
        if (!error.isEmpty()) {
            emit pluginInstallFailed(error);
        } else {
            emit pluginInstalled(data.toObject().toVariantMap());
        }
    } else if (kind == QStringLiteral("plugin_connect")) {
        refreshPlugins();
        if (!error.isEmpty()) {
            emit pluginConnectionFailed(pending.subject, error);
        } else {
            emit pluginConnected(pending.subject, data.toObject().toVariantMap());
        }
    } else if (kind == QStringLiteral("plugin_disconnect")) {
        refreshPlugins();
        if (!error.isEmpty()) {
            emit pluginConnectionFailed(pending.subject, error);
        } else {
            emit pluginDisconnected(pending.subject, data.toObject().toVariantMap());
        }
    } else if (kind == QStringLiteral("plugin_config")) {
        refreshPlugins();
        if (!error.isEmpty()) {
            emit pluginConfigFailed(pending.subject, error);
        } else {
            emit pluginConfigSaved(pending.subject, data.toObject().toVariantMap());
        }
    } else if (kind == QStringLiteral("plugin_search")) {
        if (pending.kind == QStringLiteral("plugin_catalog_search")) {
            emit pluginCatalogSearchFinished(int(requestId), pending.subject, data.toObject().toVariantMap(), error);
            return;
        }
        if (requestId != m_pluginSearchRequestId || pending.kind != kind)
            return;
        m_pluginSearchRequestId = 0;
        if (!error.isEmpty()) {
            emit pluginSearchFailed(pending.subject, error);
        } else {
            emit pluginSearchReady(pending.subject, data.toObject().toVariantMap());
        }
    } else if (kind == QStringLiteral("plugin_health")) {
        if (pending.kind != kind || m_pluginHealthRequests.value(pending.subject) != requestId)
            return;
        m_pluginHealthRequests.remove(pending.subject);
        if (!error.isEmpty()) {
            emit pluginHealthReady(pending.subject, QStringLiteral("unavailable"));
        } else {
            emit pluginHealthReady(pending.subject,
                                   data.toObject().value(QStringLiteral("status")).toString());
        }
    } else if (kind == QStringLiteral("plugin_auth_status")
               || kind == QStringLiteral("plugin_auth_start")
               || kind == QStringLiteral("plugin_auth_logout")) {
        if (pending.kind != kind)
            return;
        if (!error.isEmpty()) {
            emit pluginAuthFailed(requestId, pending.subject, error);
        } else {
            emit pluginAuthReady(requestId, pending.subject, data.toObject().toVariantMap());
        }
    } else if (kind == QStringLiteral("plugin_home")) {
        if (pending.kind != kind || m_pluginHomeRequests.value(pending.subject) != requestId)
            return;
        m_pluginHomeRequests.remove(pending.subject);
        if (!error.isEmpty()) {
            emit pluginHomeFailed(pending.subject, error);
        } else {
            emit pluginHomeReady(pending.subject, data.toObject().toVariantMap());
        }
    } else if (kind == QStringLiteral("plugin_user_library")) {
        if (pending.kind == kind)
            emit pluginUserLibraryReady(QString::number(requestId), pending.subject, pending.collectionKind,
                                        pending.collectionPage, data.toObject().toVariantMap(), error);
    } else if (kind == QStringLiteral("plugin_lyrics")) {
        if (pending.kind == kind)
            emit pluginLyricsReady(requestId, pending.subject, data.toObject().toVariantMap(), error);
    } else if (kind == QStringLiteral("plugin_artist_tracks")) {
        if (pending.kind == kind)
            emit pluginArtistTracksReady(QString::number(requestId), pending.subject, pending.collectionKind,
                                         pending.collectionPage, data.toObject().toVariantMap(), error);
    } else if (kind == QStringLiteral("plugin_artist")) {
        if (pending.kind.isEmpty()) return; // the owning browse view cancelled this ID
        if (pending.kind == QStringLiteral("plugin_artist_link")) {
            emit pluginArtistLinkFinished(int(requestId), pending.subject, pending.collectionKind,
                                           data.toObject().toVariantMap(), error);
            return;
        }
        if (!error.isEmpty()) {
            emit pluginArtistFailed(pending.subject, error);
        } else {
            emit pluginArtistReady(pending.subject, data.toObject().toVariantMap());
        }
    } else if (kind == QStringLiteral("plugin_detail")) {
        if (pending.kind == QStringLiteral("plugin_artist_release")) {
            emit pluginArtistReleaseFinished(int(requestId), pending.subject, pending.collectionKind,
                                              data.toObject().toVariantMap(), error);
            return;
        }
        const QStringList parts = pending.subject.split(QChar(0x1f), Qt::KeepEmptyParts);
        const QString pluginId = parts.value(0);
        const QString detailKind = parts.value(1);
        const QString remoteId = parts.mid(2).join(QChar(0x1f));
        if (requestId != m_pluginDetailRequestId || pending.kind != kind)
            return;
        m_pluginDetailRequestId = 0;
        if (!error.isEmpty()) {
            emit pluginDetailFailed(pluginId, detailKind, remoteId, error);
        } else {
            emit pluginDetailReady(pluginId, detailKind, remoteId, data.toObject().toVariantMap());
        }
    } else if (kind == QStringLiteral("plugin_play")) {
        if (pending.kind == kind && requestId == m_pluginPlayRequestId) {
            m_pluginPlayRequestId = 0;
            m_pluginNextSourceId.clear();
            m_pluginPreviousPending = false;
            const QString playbackError = error.isEmpty() ? QString()
                : tr("%1 · Vuelve a pulsar la pista para reintentar.").arg(error);
            // The status and toast use the same message so only this retry can
            // dismiss its own failure notification.
            emit pluginPlayFinished(pending.subject, playbackError, data.toObject().toVariantMap());
            emit pluginPlayPendingChanged();
            if (!playbackError.isEmpty()) {
                emit errorOccurred(playbackError);
            } else {
                refreshPlayer(QueueRefresh::Deferred);
                queueNeedsRefresh = true;
            }
        }
    } else if (kind == QStringLiteral("plugin_download")) {
        if (pending.kind != kind)
            return;
        if (!error.isEmpty()) {
            emit pluginDownloadFailed(error);
        } else {
            refreshLibrary();
            refreshJobs();
            emit pluginDownloadFinished(data.toObject().toVariantMap());
        }
        const qsizetype separator = pending.subject.indexOf(QChar('/'));
        emit pluginTrackDownloadSettled(int(requestId), pending.subject.left(separator),
                                        pending.subject.mid(separator + 1), error.isEmpty());
    } else if (kind == QStringLiteral("plugin_album_download")) {
        const QStringList parts = pending.subject.split(QChar(0x1f), Qt::KeepEmptyParts);
        const QString pluginId = parts.value(0);
        const QString remoteId = parts.value(1);
        if (!error.isEmpty()) {
            refreshLibrary();
            refreshJobs();
            emit pluginDownloadAlbumFailed(pluginId, remoteId, error);
        } else {
            refreshLibrary();
            refreshJobs();
            emit pluginDownloadAlbumFinished(pluginId, remoteId,
                                             data.toObject().toVariantMap());
        }
    } else if (kind == QStringLiteral("plugin_import_playlist")
               || kind == QStringLiteral("plugin_import_likes")
               || kind == QStringLiteral("plugin_import_subscriptions")) {
        const QString importKind = kind == QStringLiteral("plugin_import_likes")
            ? QStringLiteral("likes")
            : (kind == QStringLiteral("plugin_import_subscriptions")
                   ? QStringLiteral("subscriptions")
                   : QStringLiteral("playlist"));
        if (!error.isEmpty()) {
            emit pluginImportFailed(importKind, error);
        } else {
            refreshLibrary();
            emit pluginImportFinished(importKind, data.toObject().toVariantMap());
        }
    } else if (!error.isEmpty()) {
        emit errorOccurred(error);
    }
}

bool CoreBridge::command(const QVariantMap &command)
{
    if (!m_ready) {
        if (!bootError().isEmpty()) {
            emit errorOccurred(bootError());
        }
        return false;
    }
    const QString action = command.value(QStringLiteral("kind")).toString();
    if (action == QStringLiteral("next")) {
        if (!m_pluginNextSourceId.isEmpty())
            return cancelPluginPlay();
        if (m_pluginPreviousPending)
            cancelPluginPlay();
        const QString request = rustString(plugin_next_request(**m_core->core));
        if (!request.isEmpty())
            return beginPluginPlay(request, {}, true);
    } else if (action == QStringLiteral("previous")) {
        if (m_pluginPreviousPending)
            return cancelPluginPlay();
        if (!m_pluginNextSourceId.isEmpty())
            cancelPluginPlay();
        const QString request = rustString(plugin_previous_request(**m_core->core));
        if (!request.isEmpty())
            return beginPluginPlay(request, {}, false, true);
    } else if ((m_pluginPreviousPending || !m_pluginNextSourceId.isEmpty())
               && (action == QStringLiteral("stop") || action == QStringLiteral("pause")
                   || action == QStringLiteral("toggle") || action == QStringLiteral("seek"))) {
        cancelPluginPlay();
    }
    const QByteArray payload =
        QJsonDocument(QJsonObject::fromVariantMap(command)).toJson(QJsonDocument::Compact);
    const QString raw = rustString(dispatch_command_json(**m_core->core, rustStr(payload)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    const bool queueRefreshed = applyPlayerSnapshot(data.toObject().toVariantMap());
    const bool transportOnly = action == QStringLiteral("pause")
        || action == QStringLiteral("resume")
        || action == QStringLiteral("toggle")
        || action == QStringLiteral("stop")
        || action == QStringLiteral("next")
        || action == QStringLiteral("previous")
        || action == QStringLiteral("seek")
        || action == QStringLiteral("set_volume")
        || action == QStringLiteral("set_loop")
        || action == QStringLiteral("set_sleep_timer");
    if (!transportOnly && !queueRefreshed) {
        refreshQueue();
    }
    refreshProgress();
    return true;
}

bool CoreBridge::patchSettings(const QVariantMap &patch)
{
    if (!m_ready) {
        return false;
    }
    const QByteArray payload =
        QJsonDocument(QJsonObject::fromVariantMap(patch)).toJson(QJsonDocument::Compact);
    const QString raw = rustString(patch_settings_json(**m_core->core, rustStr(payload)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    applySettingsPayload(data);
    return true;
}

bool CoreBridge::toggleSavedArtist(const QString &name, const QString &provider, const QString &remoteId)
{
    if (!m_ready)
        return false;
    const QByteArray nameUtf8 = name.toUtf8(), providerUtf8 = provider.toUtf8(), idUtf8 = remoteId.toUtf8();
    const QString raw = rustString(toggle_saved_artist_json(
        **m_core->core, rustStr(nameUtf8), rustStr(providerUtf8), rustStr(idUtf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true))
        return false;
    applySettingsPayload(data);
    return true;
}

bool CoreBridge::replaceSettings(const QVariantMap &settings)
{
    if (!m_ready) {
        return false;
    }
    const QByteArray payload =
        QJsonDocument(QJsonObject::fromVariantMap(settings)).toJson(QJsonDocument::Compact);
    const QString raw = rustString(replace_settings_json(**m_core->core, rustStr(payload)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    applySettingsPayload(data);
    return true;
}

void CoreBridge::applySettingsPayload(const QJsonValue &data)
{
    if (!data.isObject()) {
        refreshSettings();
        return;
    }
    const QVariantMap next = data.toObject().toVariantMap();
    if (next.isEmpty()) {
        return;
    }
    m_lastSettingsJson.clear();
    if (next == m_settings) {
        return;
    }
    m_settings = next;
    emit settingsChanged();
}

void CoreBridge::applyQueuePayload(const QJsonValue &data)
{
    const QJsonObject object = data.toObject();
    if (object.contains(QStringLiteral("snapshot"))) {
        const QueueRefresh refresh = object.contains(QStringLiteral("queue"))
            ? QueueRefresh::Deferred
            : QueueRefresh::Immediate;
        applyPlayerSnapshot(object.value(QStringLiteral("snapshot")).toObject().toVariantMap(), refresh);
    }
    if (object.contains(QStringLiteral("queue"))) {
        m_lastQueueJson.clear();
        const QVariantList next = object.value(QStringLiteral("queue")).toArray().toVariantList();
        if (next != m_queue) {
            m_queue = next;
            emit queueChanged();
        }
    }
}

bool CoreBridge::applyLibraryPayload(const QJsonValue &data)
{
    const auto object = data.toObject();
    if (object.value(QStringLiteral("reloadLibrary")).toBool()) return refreshLibrary();
    const auto patch = object.value(QStringLiteral("libraryPatch")).toObject();
    if (patch.isEmpty() || m_library.isEmpty()) {
        return refreshLibrary(); // A removed directory may invalidate exact local mappings.
    }
    const auto folders = QStringLiteral("folders");
    const auto playlists = QStringLiteral("customPlaylists");
    const auto remote = QStringLiteral("remoteTracks");
    // Validate every section before publishing anything; a malformed patch is
    // never a replacement for the current library.
    for (auto it = patch.begin(); it != patch.end(); ++it) {
        if ((it.key() != folders && it.key() != playlists && it.key() != remote)
            || !it.value().isArray()) {
            return refreshLibrary();
        }
    }
    const auto merge = [this, &patch](const QString &key) {
        if (!patch.contains(key)) return false;
        const auto rows = patch.value(key).toArray().toVariantList();
        if (m_library.value(key).toList() == rows) return false;
        m_library.insert(key, rows);
        return true;
    };
    const bool foldersChanged = merge(folders), listsChanged = merge(playlists),
               remoteChanged = merge(remote);
    if (!foldersChanged && !listsChanged && !remoteChanged) return true;
    m_lastLibraryJson.clear();
    if (foldersChanged) emit libraryFoldersChanged();
    if (listsChanged) emit libraryCustomPlaylistsChanged();
    if (remoteChanged) emit libraryRemoteTracksChanged();
    emit libraryChanged(); // Existing native consumers can still request the combined snapshot.
    return true;
}

void CoreBridge::updateTrackInLibrary(const QVariantMap &track)
{
    const qint64 trackId = track.value(QStringLiteral("id")).toLongLong();
    const QString path = track.value(QStringLiteral("path")).toString();
    if (trackId <= 0 || path.isEmpty()) {
        return;
    }
    const QString tracksKey = QStringLiteral("tracks");
    QVariantList tracks = m_library.value(tracksKey).toList();
    for (int i = 0; i < tracks.size(); ++i) {
        const QVariantMap previous = tracks.at(i).toMap();
        if (previous.value(QStringLiteral("id")).toLongLong() != trackId) {
            continue;
        }
        // A delayed statistics update must not replace another song if
        // SQLite has reused the ID since the library snapshot.
        if (previous.value(QStringLiteral("path")).toString() != path) {
            return;
        }
        QVariantMap updated = previous;
        for (auto it = track.constBegin(); it != track.constEnd(); ++it) {
            updated.insert(it.key(), it.value());
        }
        if (updated != previous) {
            m_lastLibraryJson.clear();
            tracks[i] = updated;
            m_library.insert(tracksKey, tracks);
            emit libraryCatalogChanged();
            emit libraryChanged();
        }
        return;
    }
}

bool CoreBridge::addFolder(const QString &path)
{
    if (!m_ready) {
        return false;
    }
    const QByteArray utf8 = path.toUtf8();
    const QString raw = rustString(library_add_folder_json(**m_core->core, rustStr(utf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    applyLibraryPayload(data);
    return true;
}

bool CoreBridge::removeFolder(qint64 folderId)
{
    if (!m_ready) {
        return false;
    }
    const QString raw = rustString(library_remove_folder_json(**m_core->core, qint64(folderId)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    // The deletion has committed even if the subsequent read fails. Retry only
    // the canonical read, not the deletion; notify the user if the view is stale.
    if (!applyLibraryPayload(data) && !m_libraryRefreshRetryScheduled) {
        m_libraryRefreshRetryScheduled = true;
        QTimer::singleShot(500, this, [this] {
            m_libraryRefreshRetryScheduled = false;
            if (m_ready && !refreshLibrary())
                emit errorOccurred(tr("Se quitó la carpeta, pero no se pudo actualizar la biblioteca. Vuelve a abrir Ciacco para actualizar la vista."));
        });
    }
    return true;
}

void CoreBridge::prepareLibraryWatch(bool preview)
{
    if (!m_ready || m_smokeMode || m_libraryWatchPrepared)
        return;
    m_libraryWatchPrepared = true;
    restore_library_watch_preference(**m_core->core, preview);
    refreshLibraryWatchStatus();
}

void CoreBridge::refreshLibraryWatchStatus()
{
    const QVariantMap next = parseMap(rustString(library_watch_status_json(**m_core->core)));
    if (next != m_libraryWatchStatus) {
        m_libraryWatchStatus = next;
        emit libraryWatchStatusChanged();
    }
}

QVariantMap CoreBridge::setLibraryWatchPreference(bool enabled)
{
    if (!m_libraryWatchPrepared) {
        return {{QStringLiteral("ok"), false},
                {QStringLiteral("code"), QStringLiteral("unsupported")},
                {QStringLiteral("status"), m_libraryWatchStatus}};
    }
    const QVariantMap reply = parseMap(rustString(set_library_watch_preference_json(**m_core->core, enabled)));
    const QVariantMap next = reply.value(QStringLiteral("status")).toMap();
    if (!next.isEmpty() && next != m_libraryWatchStatus) {
        m_libraryWatchStatus = next;
        emit libraryWatchStatusChanged();
    }
    return reply;
}

bool CoreBridge::scanLibrary(bool full)
{
    if (!m_ready) {
        return false;
    }
    const QString raw = rustString(start_library_scan(**m_core->core, full));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    refreshJobs();
    return true;
}

bool CoreBridge::analyzeLibrary(bool force)
{
    if (!m_ready) {
        return false;
    }
    const QString raw = rustString(analyze_library_json(**m_core->core, force));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    refreshJobs();
    return true;
}

bool CoreBridge::installMoodModel()
{
    if (!m_ready) {
        return false;
    }
    const QString raw = rustString(start_mood_install(**m_core->core));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    const qint64 requestId = qint64(data.toObject().value(QStringLiteral("requestId")).toDouble());
    if (requestId <= 0) {
        return false;
    }
    m_pending.insert(requestId, PendingRequest { QStringLiteral("moodInstall"), -1, QString() });
    return true;
}

bool CoreBridge::cancelJob(const QString &jobId)
{
    if (!m_ready) {
        return false;
    }
    const QByteArray utf8 = jobId.toUtf8();
    const QString raw = rustString(cancel_job_json(**m_core->core, rustStr(utf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    refreshJobs();
    return true;
}

void CoreBridge::refreshLocalAlignStatus(const QString &plan)
{
    if (!m_ready) {
        return;
    }
    const QByteArray planUtf8 = plan.toUtf8();
    const QString raw = rustString(local_align_status_json(**m_core->core, rustStr(planUtf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, false)) {
        return;
    }
    const QVariantMap next = data.toObject().toVariantMap();
    if (next.isEmpty() || next == m_localAlignStatus) {
        return;
    }
    m_localAlignStatus = next;
    emit localAlignStatusChanged();
}

int CoreBridge::prepareLocalAlign(const QString &plan)
{
    if (!m_ready) {
        return -1;
    }
    const QByteArray planUtf8 = plan.toUtf8();
    const QString raw = rustString(local_align_prepare_request(**m_core->core, rustStr(planUtf8)));
    return trackAsyncRequest(raw, QStringLiteral("localAlignPrepare"));
}

bool CoreBridge::cancelLocalAlignDownload()
{
    if (!m_ready) {
        return false;
    }
    return local_align_cancel_download(**m_core->core);
}

int CoreBridge::removeLocalAlignModel()
{
    if (!m_ready) {
        return -1;
    }
    const QString raw = rustString(local_align_remove_request(**m_core->core));
    return trackAsyncRequest(raw, QStringLiteral("localAlignRemove"));
}

bool CoreBridge::startLibraryAlign()
{
    if (!m_ready) {
        return false;
    }
    const QString raw = rustString(start_local_align_library_json(**m_core->core));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    refreshJobs();
    return true;
}

bool CoreBridge::setRating(qint64 trackId, int rating)
{
    if (!m_ready) {
        return false;
    }
    const QString raw = rustString(set_track_rating_json(**m_core->core, trackId, rating));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    updateTrackInLibrary(data.toObject().toVariantMap());
    return true;
}

bool CoreBridge::setLove(qint64 trackId, bool loved)
{
    if (!m_ready) {
        return false;
    }
    const QString raw = rustString(set_track_love_json(**m_core->core, trackId, loved ? 1 : 0));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    updateTrackInLibrary(data.toObject().toVariantMap());
    return true;
}

bool CoreBridge::tryPlayLocalListing(TrackListingModel *listing, int index, const QVariantMap &exclusions)
{
    if (!listing || !listing->catalog()) return false;
    if (index < 0 || index >= listing->count()) return true;
    QVariantList ids;
    bool contextEligible;
    if (!listing->localRowIds(ids, contextEligible)) return false;
    const auto id = ids.at(index).toLongLong();
    if (id > 0 && (ids.size() == 1 || contextEligible)) {
        const auto pool = listing->catalog()->stationCandidates(listing->at(index).toMap(), exclusions);
        if (ids.size() == 1) playLocalStation(id, pool);
        else playLocalContext(ids, index, pool);
    } else {
        playTracks(ids, index);
    }
    return true;
}

bool CoreBridge::playTracks(const QVariantList &trackIds, int startIndex)
{
    if (!m_ready) {
        return false;
    }
    const QString ids = idsJson(trackIds);
    const QByteArray idsUtf8 = ids.toUtf8();
    if (m_pluginPreviousPending || !m_pluginNextSourceId.isEmpty())
        cancelPluginPlay();
    const QString raw = rustString(
        play_tracks_json(**m_core->core, rustStr(idsUtf8), size_t(startIndex < 0 ? 0 : startIndex)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, false)) {
        emit errorOccurred(tr("%1 · Reintenta o elige otra pista.").arg(error));
        return false;
    }
    applyPlayerSnapshot(data.toObject().toVariantMap());
    refreshQueue();
    return true;
}

bool CoreBridge::playLocalStation(qint64 trackId, const QVariantList &candidates)
{
    if (!m_ready || trackId <= 0)
        return false;
    const QByteArray ids = idsJson(candidates).toUtf8();
    const QString raw = rustString(
        play_local_station_json(**m_core->core, trackId, rustStr(ids)));
    return applyUnifiedPlaybackResult(raw, true);
}

bool CoreBridge::playLocalContext(const QVariantList &trackIds, int startIndex,
                                  const QVariantList &candidates)
{
    if (!m_ready || startIndex < 0)
        return false;
    const QByteArray context = idsJson(trackIds).toUtf8();
    const QByteArray pool = idsJson(candidates).toUtf8();
    const QString raw = rustString(
        play_local_context_json(**m_core->core, rustStr(context), size_t(startIndex), rustStr(pool)));
    return applyUnifiedPlaybackResult(raw, true);
}

bool CoreBridge::enqueueTracks(const QVariantList &trackIds)
{
    if (!m_ready) {
        return false;
    }
    const QString ids = idsJson(trackIds);
    const QByteArray idsUtf8 = ids.toUtf8();
    const QString raw = rustString(enqueue_tracks_json(**m_core->core, rustStr(idsUtf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    applyPlayerSnapshot(data.toObject().toVariantMap());
    refreshQueue();
    return true;
}

bool CoreBridge::playPath(const QString &path)
{
    if (!m_ready) {
        return false;
    }
    if (m_pluginPreviousPending || !m_pluginNextSourceId.isEmpty())
        cancelPluginPlay();
    const QByteArray utf8 = path.toUtf8();
    const QString raw = rustString(play_path_json(**m_core->core, rustStr(utf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    applyQueuePayload(data);
    return true;
}

bool CoreBridge::openPaths(const QStringList &paths)
{
    if (!m_ready || paths.isEmpty()) {
        return false;
    }
    if (m_pluginPreviousPending || !m_pluginNextSourceId.isEmpty())
        cancelPluginPlay();
    QJsonArray array;
    for (const QString &path : paths) {
        array.append(path);
    }
    const QByteArray payload = QJsonDocument(array).toJson(QJsonDocument::Compact);
    const QString raw = rustString(open_paths_json(**m_core->core, rustStr(payload)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    applyQueuePayload(data);
    return true;
}

bool CoreBridge::playQueueIndex(int index)
{
    if (!m_ready || index < 0) {
        return false;
    }
    if (m_pluginPreviousPending || !m_pluginNextSourceId.isEmpty())
        cancelPluginPlay();
    const QString raw = rustString(queue_play_index_json(**m_core->core, size_t(index)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, false)) {
        emit errorOccurred(tr("%1 · Reintenta o elige otra pista.").arg(error));
        return false;
    }
    applyQueuePayload(data);
    refreshProgress();
    return true;
}

bool CoreBridge::queueRemove(int index)
{
    if (!m_ready || index < 0) {
        return false;
    }
    const QString raw = rustString(queue_remove_json(**m_core->core, size_t(index)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    applyQueuePayload(data);
    return true;
}

bool CoreBridge::queueMove(int from, int to)
{
    if (!m_ready || from < 0 || to < 0) {
        return false;
    }
    const QString raw = rustString(queue_move_json(**m_core->core, size_t(from), size_t(to)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    applyQueuePayload(data);
    return true;
}

bool CoreBridge::queueClear()
{
    if (!m_ready) {
        return false;
    }
    const QString raw = rustString(queue_clear_json(**m_core->core));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    applyQueuePayload(data);
    return true;
}

bool CoreBridge::queueClearExceptCurrent()
{
    if (!m_ready)
        return false;
    // The player keeps the active occurrence atomically, including while paused
    // or shuffled. Replaying it here would lose its position and session.
    QJsonValue data;
    const QString raw = rustString(queue_clear_except_current_json(**m_core->core));
    if (!applyEnvelope(raw, &data, nullptr, true))
        return false;
    applyQueuePayload(data);
    return true;
}

// The returned path, not the entered title, identifies the saved playlist:
// the backend sanitizes filenames and resolves collisions on disk.
QVariantMap CoreBridge::applyPlaylistRecord(const QString &raw)
{
    QJsonValue data;
    if (!applyEnvelope(raw, &data, nullptr, true))
        return {};
    applyLibraryPayload(data);
    return data.toObject().value(QStringLiteral("playlist")).toObject().toVariantMap();
}

bool CoreBridge::createPlaylist(const QString &name, const QVariantList &trackIds)
{
    return !createPlaylistRecord(name, trackIds).isEmpty();
}

QVariantMap CoreBridge::createPlaylistRecord(const QString &name, const QVariantList &trackIds)
{
    if (!m_ready)
        return {};
    const QByteArray nameUtf8 = name.toUtf8();
    const QByteArray idsUtf8 = idsJson(trackIds).toUtf8();
    return applyPlaylistRecord(rustString(
        create_playlist_json(**m_core->core, rustStr(nameUtf8), rustStr(idsUtf8))));
}

QVariantMap CoreBridge::saveQueuePlaylist(const QString &name)
{
    if (!m_ready)
        return {};
    const QByteArray nameUtf8 = name.toUtf8();
    return applyPlaylistRecord(rustString(
        save_queue_playlist_json(**m_core->core, rustStr(nameUtf8))));
}

bool CoreBridge::addPlaylistTrack(const QString &playlistPath, qint64 trackId)
{
    if (!m_ready) {
        return false;
    }
    const QByteArray pathUtf8 = playlistPath.toUtf8();
    const QString raw = rustString(
        add_playlist_track_json(**m_core->core, rustStr(pathUtf8), trackId));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    applyLibraryPayload(data);
    return data.toObject().value(QStringLiteral("added")).toBool();
}

QVariantMap CoreBridge::localRecommendationExclusions()
{
    if (!m_ready)
        return {};
    const QString raw = rustString(local_recommendation_exclusions_json(**m_core->core));
    QJsonValue data;
    QString error;
    return applyEnvelope(raw, &data, &error, false) ? data.toObject().toVariantMap() : QVariantMap{};
}

bool CoreBridge::recommendationExcluded(const QString &kind, const QString &provider, const QString &target)
{
    if (!m_ready)
        return false;
    const QByteArray k = kind.toUtf8(), p = provider.toUtf8(), t = target.toUtf8();
    const QString raw = rustString(recommendation_excluded_json(
        **m_core->core, rustStr(k), rustStr(p), rustStr(t)));
    QJsonValue data;
    QString error;
    return applyEnvelope(raw, &data, &error, false) && data.toBool();
}

bool CoreBridge::setRecommendationExclusion(const QString &kind, const QString &provider, const QString &target,
                                            const QString &credit, bool excluded)
{
    if (!m_ready)
        return false;
    const QByteArray k = kind.toUtf8(), p = provider.toUtf8(), t = target.toUtf8(), c = credit.toUtf8();
    const QString raw = rustString(set_recommendation_exclusion_json(
        **m_core->core, rustStr(k), rustStr(p), rustStr(t), rustStr(c), excluded));
    QJsonValue data;
    QString error;
    return applyEnvelope(raw, &data, &error, false);
}

QString CoreBridge::pluginTrackReaction(const QString &pluginId, const QString &remoteId)
{
    if (!m_ready)
        return {};
    const QByteArray plugin = pluginId.toUtf8(), remote = remoteId.toUtf8();
    const QString raw = rustString(plugin_track_reaction_json(
        **m_core->core, rustStr(plugin), rustStr(remote)));
    QJsonValue data;
    QString error;
    return applyEnvelope(raw, &data, &error, false) ? data.toString() : QString{};
}

bool CoreBridge::setPluginTrackReaction(const QString &pluginId, const QString &remoteId,
                                       const QString &reaction)
{
    if (!m_ready)
        return false;
    const QByteArray plugin = pluginId.toUtf8(), remote = remoteId.toUtf8(), state = reaction.toUtf8();
    const QString raw = rustString(set_plugin_track_reaction_json(
        **m_core->core, rustStr(plugin), rustStr(remote), rustStr(state)));
    QJsonValue data;
    QString error;
    return applyEnvelope(raw, &data, &error, false);
}

bool CoreBridge::setPluginTrackReactionWithEvidence(const QString &pluginId, const QString &remoteId,
                                                   const QString &reaction, const QVariantMap &metadata)
{
    if (!m_ready)
        return false;
    const QByteArray plugin = pluginId.toUtf8(), remote = remoteId.toUtf8(), state = reaction.toUtf8();
    const QByteArray hint = QJsonDocument(QJsonObject::fromVariantMap(metadata)).toJson(QJsonDocument::Compact);
    const QString raw = rustString(set_plugin_track_reaction_evidence_json(
        **m_core->core, rustStr(plugin), rustStr(remote), rustStr(state), rustStr(hint)));
    QJsonValue data;
    QString error;
    return applyEnvelope(raw, &data, &error, false);
}

QVariantMap CoreBridge::saveRemotePlaylistTrack(const QString &playlistPath, const QString &name,
                                                     const QString &pluginId, const QVariantMap &track)
{
    if (!m_ready)
        return {};
    const QByteArray path = playlistPath.toUtf8(), title = name.toUtf8(), source = pluginId.toUtf8();
    const QByteArray metadata = QJsonDocument(QJsonObject::fromVariantMap(track)).toJson(QJsonDocument::Compact);
    const QString raw = rustString(save_remote_playlist_track_json(
        **m_core->core, rustStr(path), rustStr(title), rustStr(source), rustStr(metadata)));
    if (playlistPath.isEmpty())
        return applyPlaylistRecord(raw);
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true))
        return {};
    applyLibraryPayload(data);
    return {{QStringLiteral("added"), data.toObject().value(QStringLiteral("added")).toBool()}};
}

bool CoreBridge::removeRemotePlaylistTrack(const QString &playlistPath, const QString &uri)
{
    if (!m_ready)
        return false;
    const QByteArray path = playlistPath.toUtf8(), remote = uri.toUtf8();
    const QString raw = rustString(remove_remote_playlist_track_json(
        **m_core->core, rustStr(path), rustStr(remote)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true))
        return false;
    applyLibraryPayload(data);
    return data.toObject().value(QStringLiteral("removed")).toBool();
}

bool CoreBridge::removePlaylistTrack(const QString &playlistPath, qint64 trackId,
                                     const QString &expectedTrackPath)
{
    if (!m_ready) {
        return false;
    }
    const QByteArray playlistUtf8 = playlistPath.toUtf8();
    const QByteArray trackUtf8 = expectedTrackPath.toUtf8();
    const QString raw = rustString(remove_playlist_track_json(
        **m_core->core, rustStr(playlistUtf8), trackId, rustStr(trackUtf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    applyLibraryPayload(data);
    if (!data.toObject().value(QStringLiteral("removed")).toBool()) {
        emit errorOccurred(tr("La canción ya no está en la lista."));
        return false;
    }
    return true;
}

bool CoreBridge::setPlaylistTracks(const QString &playlistPath, const QVariantList &trackIds)
{
    if (!m_ready) {
        return false;
    }
    const QByteArray pathUtf8 = playlistPath.toUtf8();
    const QString ids = idsJson(trackIds);
    const QByteArray idsUtf8 = ids.toUtf8();
    const QString raw = rustString(
        set_playlist_tracks_json(**m_core->core, rustStr(pathUtf8), rustStr(idsUtf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    applyLibraryPayload(data);
    return true;
}

bool CoreBridge::renamePlaylist(const QString &playlistPath, const QString &name)
{
    return !renamePlaylistRecord(playlistPath, name).isEmpty();
}

QVariantMap CoreBridge::renamePlaylistRecord(const QString &playlistPath, const QString &name)
{
    if (!m_ready)
        return {};
    const QByteArray pathUtf8 = playlistPath.toUtf8();
    const QByteArray nameUtf8 = name.toUtf8();
    return applyPlaylistRecord(rustString(
        rename_playlist_json(**m_core->core, rustStr(pathUtf8), rustStr(nameUtf8))));
}

bool CoreBridge::deletePlaylist(const QString &playlistPath)
{
    if (!m_ready) {
        return false;
    }
    const QByteArray pathUtf8 = playlistPath.toUtf8();
    const QString raw = rustString(delete_playlist_json(**m_core->core, rustStr(pathUtf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    applyLibraryPayload(data);
    return true;
}

QVariantList CoreBridge::playlistEntries(const QString &playlistPath)
{
    if (!m_ready) {
        return {};
    }
    const QByteArray pathUtf8 = playlistPath.toUtf8();
    const QString raw = rustString(playlist_entries_json(**m_core->core, rustStr(pathUtf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return {};
    }
    return data.toObject().value(QStringLiteral("tracks")).toArray().toVariantList();
}

qint64 CoreBridge::requestLyrics(qint64 trackId, bool force)
{
    if (!m_ready) {
        return -1;
    }
    const QString raw = rustString(lyrics_request(**m_core->core, trackId, force));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return -1;
    }
    const qint64 requestId = qint64(data.toObject().value(QStringLiteral("requestId")).toDouble());
    if (requestId <= 0) {
        return -1;
    }
    m_pending.insert(requestId, PendingRequest { QStringLiteral("lyrics"), trackId, QString() });
    return requestId;
}

QVariantMap CoreBridge::requestAlignment(qint64 trackId, const QString &optionsJson)
{
    if (!m_ready) {
        return { { QStringLiteral("error"), tr("La biblioteca todavía no está disponible.") } };
    }
    const QByteArray payload = optionsJson.toUtf8();
    const QString raw = rustString(align_lyrics_request(**m_core->core, trackId, rustStr(payload)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, false)) {
        return { { QStringLiteral("error"), error } };
    }
    const qint64 requestId = qint64(data.toObject().value(QStringLiteral("requestId")).toDouble());
    if (requestId <= 0) {
        return { { QStringLiteral("error"), tr("El motor local no aceptó la sincronización.") } };
    }
    m_pending.insert(requestId, PendingRequest { QStringLiteral("align"), trackId, QString() });
    return { { QStringLiteral("requestId"), requestId } };
}

int CoreBridge::compareLyrics(qint64 trackId, const QString &expectedPath)
{
    if (!m_ready)
        return -1;
    const QByteArray path = expectedPath.toUtf8();
    return trackAsyncRequest(rustString(compare_lyrics_request(**m_core->core, trackId, rustStr(path))),
                             QStringLiteral("compareLyrics"));
}

bool CoreBridge::exportLyricsCopy(qint64 trackId, const QUrl &destination, const QString &lrc)
{
    if (!m_ready || !destination.isLocalFile())
        return false;
    const QByteArray path = destination.toLocalFile().toUtf8();
    const QByteArray text = lrc.toUtf8();
    const QString raw = rustString(export_lyrics_copy_json(**m_core->core, trackId,
                                                           rustStr(path), rustStr(text)));
    QString error;
    return applyEnvelope(raw, nullptr, &error, true);
}

bool CoreBridge::saveLyrics(qint64 trackId, const QString &lrc, bool saveSidecar)
{
    if (!m_ready) {
        return false;
    }
    const QByteArray lrcUtf8 = lrc.toUtf8();
    const QString raw = rustString(save_lyrics_json(**m_core->core, trackId, rustStr(lrcUtf8), saveSidecar));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    const QString savedPath = data.toObject().value(QStringLiteral("savedPath")).toString();
    emit lyricsSaved(trackId, savedPath);
    refreshLibrary();
    return true;
}

QVariantMap CoreBridge::savedRemoteLyrics(const QString &path)
{
    if (!m_ready) {
        return {};
    }
    const QByteArray pathUtf8 = path.toUtf8();
    const QString raw =
        rustString(saved_remote_lyrics_json(**m_core->core, rustStr(pathUtf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return {};
    }
    return data.toObject().toVariantMap();
}

QVariantMap CoreBridge::saveRemoteLyrics(const QString &path, const QString &lrc,
                                         const QString &source)
{
    if (!m_ready) {
        return {};
    }
    const QByteArray pathUtf8 = path.toUtf8();
    const QByteArray lrcUtf8 = lrc.toUtf8();
    const QByteArray sourceUtf8 = source.toUtf8();
    const QString raw = rustString(save_remote_lyrics_json(
        **m_core->core, rustStr(pathUtf8), rustStr(lrcUtf8), rustStr(sourceUtf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return {};
    }
    return data.toObject().toVariantMap();
}

QVariantMap CoreBridge::restoreRemoteLyrics(const QString &path)
{
    if (!m_ready) {
        return {};
    }
    const QByteArray pathUtf8 = path.toUtf8();
    const QString raw =
        rustString(restore_remote_lyrics_json(**m_core->core, rustStr(pathUtf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return {};
    }
    return data.toObject().toVariantMap();
}

QVariantMap CoreBridge::applyLyricsVersion(qint64 trackId, const QString &expectedPath,
                                           const QString &lrc, const QString &source)
{
    if (!m_ready) {
        return {};
    }
    const QByteArray pathUtf8 = expectedPath.toUtf8();
    const QByteArray lrcUtf8 = lrc.toUtf8();
    const QByteArray sourceUtf8 = source.toUtf8();
    const QString raw = rustString(apply_lyrics_version_json(
        **m_core->core, trackId, rustStr(pathUtf8), rustStr(lrcUtf8), rustStr(sourceUtf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return {};
    }
    return data.toObject().toVariantMap();
}

QVariantMap CoreBridge::restoreLyricsVersion(qint64 trackId, const QString &expectedPath)
{
    if (!m_ready) {
        return {};
    }
    const QByteArray pathUtf8 = expectedPath.toUtf8();
    const QString raw = rustString(restore_lyrics_version_json(
        **m_core->core, trackId, rustStr(pathUtf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return {};
    }
    return data.toObject().toVariantMap();
}

bool CoreBridge::lyricsPreviousAvailable(qint64 trackId, const QString &expectedPath)
{
    if (!m_ready) {
        return false;
    }
    const QByteArray pathUtf8 = expectedPath.toUtf8();
    const QString raw = rustString(lyrics_previous_available_json(
        **m_core->core, trackId, rustStr(pathUtf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    return data.toObject().value(QStringLiteral("available")).toBool();
}

int CoreBridge::requestArtistInfo(const QString &artist, int refreshDays)
{
    if (!m_ready) {
        return -1;
    }
    const QByteArray artistUtf8 = artist.toUtf8();
    const QString raw = rustString(
        artist_info_request(**m_core->core, rustStr(artistUtf8), refreshDays));
    QJsonValue data;
    // The artist pane owns feedback, including a failure to start the lookup.
    if (!applyEnvelope(raw, &data, nullptr, false)) {
        return -1;
    }
    const qint64 requestId = qint64(data.toObject().value(QStringLiteral("requestId")).toDouble());
    if (requestId <= 0) {
        return -1;
    }
    m_pending.insert(requestId, PendingRequest { QStringLiteral("artistInfo"), -1, artist });
    return int(requestId);
}

int CoreBridge::requestArtistCatalog(const QString &artistName,
                                     const QStringList &localAlbums,
                                     bool forceRefresh)
{
    const QString trimmed = artistName.trimmed();
    if (!m_ready || trimmed.isEmpty()) {
        return -1;
    }
    const QByteArray artistUtf8 = trimmed.toUtf8();
    const QByteArray albumsUtf8 =
        QJsonDocument(QJsonArray::fromStringList(localAlbums)).toJson(QJsonDocument::Compact);
    const QString raw = rustString(artist_catalog_request(
        **m_core->core, rustStr(artistUtf8), rustStr(albumsUtf8), forceRefresh));
    QJsonValue data;
    // The artist view owns feedback and offline fallback, including start failures.
    if (!applyEnvelope(raw, &data, nullptr, false)) {
        return -1;
    }
    const qint64 requestId = qint64(data.toObject().value(QStringLiteral("requestId")).toDouble());
    if (requestId <= 0) {
        return -1;
    }
    m_pending.insert(requestId, PendingRequest { QStringLiteral("artistCatalog"), -1, trimmed });
    return int(requestId);
}

void CoreBridge::cancelArtistRoute()
{
    if (m_ready) cancel_artist_route(**m_core->core);
}

int CoreBridge::requestLocalArtistForSource(const QString &provider, const QString &remoteId, const QString &candidate)
{
    if (!m_ready || provider.isEmpty() || remoteId.isEmpty()) return -1;
    const QByteArray providerUtf8 = provider.toUtf8(), idUtf8 = remoteId.toUtf8(), candidateUtf8 = candidate.toUtf8();
    QJsonValue data;
    if (!applyEnvelope(rustString(local_artist_for_source_request(
            **m_core->core, rustStr(providerUtf8), rustStr(idUtf8), rustStr(candidateUtf8))), &data, nullptr, false)) return -1;
    const int requestId = data.toObject().value(QStringLiteral("requestId")).toInt(-1);
    if (requestId > 0)
        m_pending.insert(requestId, PendingRequest { QStringLiteral("localArtistForSource"), -1, {} });
    return requestId;
}

void CoreBridge::setArtistSourceGeneration(int generation)
{
    if (m_ready && generation > 0)
        set_artist_source_generation(**m_core->core, quint64(generation));
}

int CoreBridge::requestArtistSourceCatalog(const QString &artist, const QString &provider, int generation)
{
    if (!m_ready || artist.isEmpty() || provider.isEmpty() || generation <= 0) return -1;
    const QByteArray artistUtf8 = artist.toUtf8(), providerUtf8 = provider.toUtf8();
    QJsonValue data;
    if (!applyEnvelope(rustString(artist_source_catalog_request(
            **m_core->core, rustStr(artistUtf8), rustStr(providerUtf8), quint64(generation))),
            &data, nullptr, false)) return -1;
    const int requestId = data.toObject().value(QStringLiteral("requestId")).toInt(-1);
    if (requestId <= 0) return -1;
    PendingRequest pending { QStringLiteral("artistSourceCatalog"), -1, artist };
    pending.provider = provider;
    pending.generation = generation;
    m_pending.insert(requestId, pending);
    return requestId;
}

QVariantMap CoreBridge::cachedArtistPhotos() const
{
    if (!m_ready) {
        return {};
    }
    const rust::String raw = cached_artist_photos_json(**m_core->core);
    return parseMapBytes(copyRaw(raw));
}

int CoreBridge::warmArtistPhotos(const QStringList &artistNames, int limit)
{
    if (!m_ready || artistNames.isEmpty() || limit <= 0) {
        return -1;
    }
    const QByteArray namesUtf8 =
        QJsonDocument(QJsonArray::fromStringList(artistNames)).toJson(QJsonDocument::Compact);
    const QString raw = rustString(
        warm_artist_photos_request(**m_core->core, rustStr(namesUtf8), size_t(limit)));
    QJsonValue data;
    // Background photo warming must never surface global error toasts.
    if (!applyEnvelope(raw, &data, nullptr, false)) {
        return -1;
    }
    const qint64 requestId = qint64(data.toObject().value(QStringLiteral("requestId")).toDouble());
    if (requestId <= 0) {
        return -1;
    }
    m_pending.insert(requestId, PendingRequest { QStringLiteral("warmArtistPhotos"), -1, QString() });
    return int(requestId);
}

// Parse a local preview only. Do not pass a path to Rust, claim a device,
// install a model or update settings when the chooser returns.
QVariantMap CoreBridge::previewAutoEqFile(const QUrl &url) const
{
    constexpr qint64 maxBytes = 64 * 1024;
    const auto failure = [](const QString &message) {
        return QVariantMap {{ QStringLiteral("error"), message }};
    };
    const auto invalidFile = failure(tr("Elige un archivo .txt local de AutoEQ."));
    if (!url.isValid() || !url.isLocalFile() || !url.authority().isEmpty()
        || url.hasQuery() || url.hasFragment()) {
        return invalidFile;
    }
    const QString path = QDir::fromNativeSeparators(url.toLocalFile());
    if (!QDir::isAbsolutePath(path) || path.startsWith(QStringLiteral("//"))
        || path.contains(QChar::Null) || !path.endsWith(QStringLiteral(".txt"), Qt::CaseInsensitive)) {
        return invalidFile;
    }
#ifdef Q_OS_WIN
    // Reject UNC, device paths and alternate streams before probing the file.
    if (path.size() < 4 || !path.at(0).isLetter() || path.mid(1, 2) != QStringLiteral(":/")
        || path.indexOf(QLatin1Char(':'), 2) != -1) {
        return invalidFile;
    }
#endif
    const QFileInfo info(path);
    if (!info.isNativePath() || info.isSymLink() || !info.isFile()) {
        return invalidFile;
    }
    const auto tooLarge = failure(tr("El perfil AutoEQ supera los 64 KiB."));
    const qint64 size = info.size();
    if (size > maxBytes) {
        return tooLarge;
    }
    QFile file(path);
    if (!file.open(QIODevice::ReadOnly | QIODevice::Unbuffered) || file.isSequential()) {
        return failure(tr("No se pudo abrir el archivo AutoEQ."));
    }
    // Bound the actual read as well, even if the file grew after the stat.
    const QByteArray text = file.read(maxBytes + 1);
    if (text.size() > maxBytes) {
        return tooLarge;
    }
    if (file.error() != QFileDevice::NoError || text.size() != size || file.size() != size) {
        return failure(tr("No se pudo leer el perfil completo. Vuelve a seleccionarlo."));
    }
    if (text.isEmpty() || !text.isValidUtf8()) {
        return failure(tr("El perfil debe contener texto UTF-8."));
    }
    const QByteArray name = info.fileName().toUtf8();
    const QVariantMap result = parseMap(rustString(
        autoeq_import_profile_text_json(rustStr(name), rustStr(text))));
    if (!result.value(QStringLiteral("ok")).toBool()) {
        return failure(result.value(QStringLiteral("error"),
                                    tr("El archivo no contiene un perfil AutoEQ válido.")).toString());
    }
    return result.value(QStringLiteral("data")).toMap();
}

int CoreBridge::searchAutoEq(const QString &query)
{
    if (!m_ready) {
        return -1;
    }
    const QByteArray queryUtf8 = query.toUtf8();
    const QString raw = rustString(autoeq_search_request(**m_core->core, rustStr(queryUtf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return -1;
    }
    const qint64 requestId = qint64(data.toObject().value(QStringLiteral("requestId")).toDouble());
    if (requestId <= 0) {
        return -1;
    }
    m_pending.insert(requestId, PendingRequest { QStringLiteral("autoeqSearch"), -1, QString() });
    return int(requestId);
}

int CoreBridge::loadAutoEqProfile(const QString &modelPath)
{
    if (!m_ready) {
        return -1;
    }
    const QByteArray pathUtf8 = modelPath.toUtf8();
    const QString raw = rustString(autoeq_profile_request(**m_core->core, rustStr(pathUtf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return -1;
    }
    const qint64 requestId = qint64(data.toObject().value(QStringLiteral("requestId")).toDouble());
    if (requestId <= 0) {
        return -1;
    }
    m_pending.insert(requestId, PendingRequest { QStringLiteral("autoeqProfile"), -1, modelPath });
    return int(requestId);
}

QVariantMap CoreBridge::coverPalette(const QString &artworkPath)
{
    if (!m_ready || artworkPath.isEmpty()) {
        return {};
    }
    const auto cached = m_coverPaletteCache.constFind(artworkPath);
    if (cached != m_coverPaletteCache.cend()) {
        return cached.value();
    }
    if (m_coverPaletteInFlight.contains(artworkPath)) {
        return {};
    }
    const QByteArray pathUtf8 = artworkPath.toUtf8();
    const QString raw = rustString(cover_palette_request(**m_core->core, rustStr(pathUtf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, false)) {
        return {};
    }
    const qint64 requestId = qint64(data.toObject().value(QStringLiteral("requestId")).toDouble());
    if (requestId <= 0) {
        return {};
    }
    m_pending.insert(requestId, PendingRequest { QStringLiteral("coverPalette"), -1, artworkPath });
    m_coverPaletteInFlight.insert(artworkPath, requestId);
    return {};
}

QVariantMap CoreBridge::trackEqOverride(qint64 trackId)
{
    if (!m_ready || trackId <= 0) {
        return {};
    }
    const QString raw = rustString(track_eq_override_json(**m_core->core, trackId));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, false)) {
        return {};
    }
    return data.toObject().toVariantMap();
}

bool CoreBridge::saveTrackEqOverride(qint64 trackId, const QVariantMap &eq)
{
    if (!m_ready || trackId <= 0) {
        return false;
    }
    const QByteArray eqJson = QJsonDocument(QJsonObject::fromVariantMap(eq)).toJson(QJsonDocument::Compact);
    const QString raw = rustString(
        save_track_eq_override_json(**m_core->core, trackId, rustStr(eqJson)));
    QJsonValue data;
    QString error;
    return applyEnvelope(raw, &data, &error, true);
}

bool CoreBridge::deleteTrackEqOverride(qint64 trackId)
{
    if (!m_ready || trackId <= 0) {
        return false;
    }
    const QString raw = rustString(delete_track_eq_override_json(**m_core->core, trackId));
    QJsonValue data;
    QString error;
    return applyEnvelope(raw, &data, &error, true);
}

QVariantList CoreBridge::similarTracks(qint64 trackId, int limit)
{
    if (!m_ready || trackId <= 0) {
        return {};
    }
    const QString raw = rustString(
        similar_tracks_json(**m_core->core, trackId, quint64(qMax(1, limit))));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return {};
    }
    QVariantList result;
    const QJsonArray items = data.toArray();
    result.reserve(items.size());
    for (const QJsonValue &item : items) {
        QVariantMap track = item.toObject().value(QStringLiteral("track")).toObject().toVariantMap();
        if (track.isEmpty()) {
            continue;
        }
        track.insert(QStringLiteral("similarity"),
                     item.toObject().value(QStringLiteral("score")).toDouble());
        result.append(track);
    }
    return result;
}

bool CoreBridge::startSync()
{
    if (!m_ready) {
        return false;
    }
    const QString raw = rustString(start_sync_server_json(**m_core->core));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    m_lastSyncJson.clear();
    m_syncInfo = data.toObject().toVariantMap();
    emit syncInfoChanged();
    return true;
}

bool CoreBridge::stopSync()
{
    if (!m_ready) {
        return false;
    }
    const QString raw = rustString(stop_sync_server_json(**m_core->core));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    m_lastSyncJson.clear();
    m_syncInfo = QVariantMap();
    emit syncInfoChanged();
    refreshSyncStatus();
    return true;
}

void CoreBridge::refreshSyncStatus()
{
    if (!m_ready) {
        return;
    }
    const bool relevant = m_settings.value(QStringLiteral("syncEnabled")).toBool()
        || m_syncInfo.value(QStringLiteral("running")).toBool();
    if (!relevant) {
        return;
    }
    const rust::String raw = sync_status_json(**m_core->core);
    if (matchesRaw(raw, m_lastSyncJson)) {
        return;
    }
    const QByteArray bytes = copyRaw(raw);
    const QVariantMap next = parseMapBytes(bytes);
    if (next.isEmpty()) {
        return;
    }
    m_lastSyncJson = bytes;
    if (next == m_syncInfo) {
        return;
    }
    m_syncInfo = next;
    emit syncInfoChanged();
}

QString CoreBridge::renderSyncQr(bool wan)
{
    const QString svg = m_syncInfo.value(wan ? QStringLiteral("wanQrSvg")
                                             : QStringLiteral("qrSvg")).toString();
    if (svg.isEmpty()) {
        return {};
    }
    QSvgRenderer renderer(svg.toUtf8());
    if (!renderer.isValid()) {
        return {};
    }
    QImage image(512, 512, QImage::Format_ARGB32_Premultiplied);
    image.fill(Qt::white);
    QPainter painter(&image);
    renderer.render(&painter);
    painter.end();
    const QString path = QDir(m_appData).filePath(
        wan ? QStringLiteral("sync-wan-qr.png") : QStringLiteral("sync-qr.png"));
    if (!image.save(path, "PNG")) {
        return {};
    }
    return QUrl::fromLocalFile(path).toString();
}

void CoreBridge::checkForUpdates()
{
    // Smoke runs must stay offline and isolated from live release services.
    if (!m_ready || m_smokeMode) {
        return;
    }
    const QString raw = rustString(check_for_updates_request(**m_core->core));
    if (trackAsyncRequest(raw, QStringLiteral("checkUpdates")) <= 0)
        emit updateFailed(parseMap(raw).value(QStringLiteral("error")).toString());
}

void CoreBridge::updateDiscord(bool playing, qint64 positionMs)
{
    if (!m_ready || m_smokeMode) {
        return;
    }
    update_discord_presence(**m_core->core, playing, quint64(positionMs < 0 ? 0 : positionMs));
}

void CoreBridge::initMediaControls(quint64 hwnd)
{
    if (!m_ready || m_smokeMode) {
        return;
    }
    const QString raw = rustString(init_media_controls_json(**m_core->core, size_t(hwnd)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, false)) {
        emit errorOccurred(error);
    }
}

QStringList CoreBridge::outputDevices()
{
    QStringList names;
    const QVariantList values = parseListRust(output_devices_json());
    for (const QVariant &value : values) {
        names.append(value.toString());
    }
    return names;
}

bool CoreBridge::copyToClipboard(const QString &text)
{
    if (QClipboard *clipboard = QGuiApplication::clipboard()) {
        clipboard->setText(text);
        return true;
    }
    return false;
}

int CoreBridge::trackAsyncRequest(const QString &raw, const QString &kind, const QString &subject)
{
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return -1;
    }
    const qint64 requestId = qint64(data.toObject().value(QStringLiteral("requestId")).toDouble());
    if (requestId <= 0) {
        return -1;
    }
    m_pending.insert(requestId, PendingRequest { kind, -1, subject });
    return int(requestId);
}

void CoreBridge::refreshPlugins()
{
    if (!m_ready) {
        return;
    }
    const rust::String raw = plugins_list_json(**m_core->core);
    if (matchesRaw(raw, m_lastPluginsJson)) {
        return;
    }
    const QByteArray bytes = copyRaw(raw);
    QJsonValue data;
    QString error;
    if (!applyEnvelope(QString::fromUtf8(bytes), &data, &error, false)) {
        return;
    }
    m_lastPluginsJson = bytes;
    const QVariantList next = data.toArray().toVariantList();
    if (next == m_plugins) {
        return;
    }
    m_plugins = next;
    emit pluginsChanged();
}

int CoreBridge::fetchMarketplace()
{
    if (!m_ready) {
        return -1;
    }
    const QString raw = rustString(plugins_marketplace_request(**m_core->core));
    return trackAsyncRequest(raw, QStringLiteral("plugins_marketplace"));
}

QVariantMap CoreBridge::normalizePluginRegistry(const QString &address)
{
    const QByteArray utf8 = address.toUtf8();
    const QString raw = rustString(normalize_plugin_registry_json(rustStr(utf8)));
    QString error;
    QJsonValue data;
    if (!applyEnvelope(raw, &data, &error, false))
        return {{QStringLiteral("error"), error}};
    return {{QStringLiteral("address"), data.toString()}};
}

int CoreBridge::installMarketplacePlugin(const QString &pluginId, const QString &reviewedSha256)
{
    if (!m_ready || pluginId.isEmpty() || reviewedSha256.isEmpty())
        return -1;
    // Only an entry in the last displayed catalogue can reach the verified
    // installer. The UI cannot substitute a URL after the permission review.
    for (const auto &value : std::as_const(m_marketplacePlugins)) {
        const auto entry = value.toMap();
        if (entry.value(QStringLiteral("id")).toString() == pluginId
            && entry.value(QStringLiteral("sha256")).toString() == reviewedSha256) {
            const QByteArray payload = QJsonDocument::fromVariant(entry).toJson(QJsonDocument::Compact);
            const QString raw = rustString(plugin_catalogue_install_request(**m_core->core, rustStr(payload)));
            return trackAsyncRequest(raw, QStringLiteral("plugin_install"), pluginId);
        }
    }
    return -1;
}

int CoreBridge::fetchMarketplaceMode(const QString &mode, const QString &address)
{
    if (!m_ready)
        return -1;
    m_marketplaceCachedRequestId = 0;
    QByteArray modeUtf8 = mode.toUtf8();
    QByteArray cacheMode = QByteArrayLiteral("cache");
#ifdef QUICK_TEST_SOURCE_DIR
    // The loopback test exercises a configured synthetic catalogue only.
    // The shipped application never reads this environment variable.
    if (qEnvironmentVariableIntValue("CIACCO_TEST_REGISTRY_PORT") > 0) {
        modeUtf8.prepend("configured:");
        cacheMode.prepend("configured:");
    }
#endif
    const QByteArray addressUtf8 = address.toUtf8();
    const QString raw = rustString(plugins_catalogue_request(
        **m_core->core, rustStr(modeUtf8), rustStr(addressUtf8)));
    const int request = trackAsyncRequest(raw, QStringLiteral("plugins_catalogue"));
    m_marketplaceRequestId = request > 0 ? request : 0;
    if (request > 0 && mode != QStringLiteral("cache") && m_marketplacePlugins.isEmpty()) {
        // Show last good rows during a cold/offline open without waiting on sockets.
        const QString cached = rustString(plugins_catalogue_request(
            **m_core->core, rustStr(cacheMode), rustStr("")));
        const int preview = trackAsyncRequest(cached, QStringLiteral("plugins_catalogue"));
        m_marketplaceCachedRequestId = preview > 0 ? preview : 0;
    }
    return request;
}

QVariantList CoreBridge::bundledPlugins()
{
    if (!m_ready) {
        return {};
    }
    if (m_bundledPlugins.isEmpty()) {
        const QString raw = rustString(plugins_bundled_catalog_json(**m_core->core));
        QJsonValue data;
        QString error;
        if (!applyEnvelope(raw, &data, &error, false)) {
            return {};
        }
        m_bundledPlugins = data.toArray().toVariantList();
    }
    return m_bundledPlugins;
}

int CoreBridge::installBundledPlugin(const QString &pluginId)
{
    if (!m_ready) {
        return -1;
    }
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QString raw =
        rustString(plugin_install_bundled_request(**m_core->core, rustStr(idUtf8)));
    return trackAsyncRequest(raw, QStringLiteral("plugin_install"), pluginId);
}

int CoreBridge::installPluginPath(const QString &path)
{
    if (!m_ready) {
        return -1;
    }
    const QByteArray pathUtf8 = path.toUtf8();
    const QString raw = rustString(plugin_install_path_request(**m_core->core, rustStr(pathUtf8)));
    return trackAsyncRequest(raw, QStringLiteral("plugin_install"), path);
}

int CoreBridge::installPlugin(const QString &url, const QString &sha256)
{
    if (!m_ready) {
        return -1;
    }
    const QByteArray urlUtf8 = url.toUtf8();
    const QByteArray shaUtf8 = sha256.toUtf8();
    const QString raw =
        rustString(plugin_install_request(**m_core->core, rustStr(urlUtf8), rustStr(shaUtf8)));
    return trackAsyncRequest(raw, QStringLiteral("plugin_install"), url);
}

int CoreBridge::connectPlugin(const QString &pluginId)
{
    if (!m_ready || pluginId.trimmed().isEmpty()) {
        return -1;
    }
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QString raw = rustString(plugin_connect_request(**m_core->core, rustStr(idUtf8)));
    return trackAsyncRequest(raw, QStringLiteral("plugin_connect"), pluginId);
}

int CoreBridge::disconnectPlugin(const QString &pluginId)
{
    if (!m_ready || pluginId.trimmed().isEmpty()) {
        return -1;
    }
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QString raw = rustString(plugin_disconnect_request(**m_core->core, rustStr(idUtf8)));
    return trackAsyncRequest(raw, QStringLiteral("plugin_disconnect"), pluginId);
}

bool CoreBridge::uninstallPlugin(const QString &pluginId)
{
    if (!m_ready) {
        return false;
    }
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QString raw = rustString(plugin_uninstall_json(**m_core->core, rustStr(idUtf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    refreshPlugins();
    return true;
}

int CoreBridge::setPluginConfigAsync(const QString &pluginId, bool enabled, const QVariantMap &config)
{
    if (!m_ready || pluginId.trimmed().isEmpty()) {
        return -1;
    }
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QByteArray configUtf8 =
        QJsonDocument(QJsonObject::fromVariantMap(config)).toJson(QJsonDocument::Compact);
    const QString raw = rustString(plugin_set_config_request(
        **m_core->core, rustStr(idUtf8), enabled, rustStr(configUtf8)));
    return trackAsyncRequest(raw, QStringLiteral("plugin_config"), pluginId);
}

bool CoreBridge::setPluginConfig(const QString &pluginId, bool enabled, const QVariantMap &config)
{
    if (!m_ready) {
        return false;
    }
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QByteArray configUtf8 =
        QJsonDocument(QJsonObject::fromVariantMap(config)).toJson(QJsonDocument::Compact);
    const QString raw = rustString(
        plugin_set_config_json(**m_core->core, rustStr(idUtf8), enabled, rustStr(configUtf8)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    refreshPlugins();
    return true;
}

int CoreBridge::searchPlugin(const QString &pluginId, const QString &query, const QString &kind, int page)
{
    return requestPluginSearch(pluginId, query, kind, page, false);
}

int CoreBridge::searchPluginCatalog(const QString &pluginId, const QString &query, const QString &kind, int page)
{
    return requestPluginSearch(pluginId, query, kind, page, true);
}

int CoreBridge::requestPluginSearch(const QString &pluginId, const QString &query, const QString &kind, int page, bool catalogue)
{
    if (!m_ready) {
        return -1;
    }
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QByteArray queryUtf8 = query.toUtf8();
    const QByteArray kindUtf8 = kind.toUtf8();
    const QString raw = rustString(plugin_search_request(
        **m_core->core,
        rustStr(idUtf8),
        rustStr(queryUtf8),
        rustStr(kindUtf8),
        quint32(qMax(0, page))));
    const int request = trackAsyncRequest(raw, catalogue ? QStringLiteral("plugin_catalog_search")
                                                         : QStringLiteral("plugin_search"), pluginId);
    if (!catalogue)
        m_pluginSearchRequestId = request > 0 ? request : 0;
    return request;
}

int CoreBridge::checkPluginHealth(const QString &pluginId)
{
    if (!m_ready)
        return -1;
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QString raw = rustString(plugin_health_request(**m_core->core, rustStr(idUtf8)));
    const int request = trackAsyncRequest(raw, QStringLiteral("plugin_health"), pluginId);
    if (request > 0)
        m_pluginHealthRequests.insert(pluginId, request);
    return request;
}

int CoreBridge::requestPluginAuthStatus(const QString &pluginId)
{
    if (!m_ready || pluginId.trimmed().isEmpty())
        return -1;
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QString raw = rustString(plugin_auth_status_request(**m_core->core, rustStr(idUtf8)));
    return trackAsyncRequest(raw, QStringLiteral("plugin_auth_status"), pluginId);
}

int CoreBridge::beginPluginAuth(const QString &pluginId)
{
    if (!m_ready || pluginId.trimmed().isEmpty())
        return -1;
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QString raw = rustString(plugin_auth_start_request(**m_core->core, rustStr(idUtf8)));
    return trackAsyncRequest(raw, QStringLiteral("plugin_auth_start"), pluginId);
}

int CoreBridge::logoutPluginAuth(const QString &pluginId)
{
    if (!m_ready || pluginId.trimmed().isEmpty())
        return -1;
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QString raw = rustString(plugin_auth_logout_request(**m_core->core, rustStr(idUtf8)));
    return trackAsyncRequest(raw, QStringLiteral("plugin_auth_logout"), pluginId);
}

int CoreBridge::fetchPluginHome(const QString &pluginId)
{
    if (!m_ready) {
        return -1;
    }
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QString raw = rustString(plugin_home_request(**m_core->core, rustStr(idUtf8)));
    const int request = trackAsyncRequest(raw, QStringLiteral("plugin_home"), pluginId);
    if (request > 0)
        m_pluginHomeRequests.insert(pluginId, request);
    return request;
}

QString CoreBridge::requestPluginUserLibrary(const QString &pluginId, const QString &kind, qint64 page)
{
    if (!m_ready || pluginId.isEmpty() || page < 0 || page > 0xffffffffLL
        || (kind != QStringLiteral("playlists") && kind != QStringLiteral("likes")))
        return {};

    const QByteArray idUtf8 = pluginId.toUtf8();
    const QByteArray kindUtf8 = kind.toUtf8();
    const QString raw = rustString(plugin_user_library_request(
        **m_core->core, rustStr(idUtf8), rustStr(kindUtf8), quint32(page)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, false))
        return {};
    const auto requestId = qint64(data.toObject().value(QStringLiteral("requestId")).toDouble());
    if (requestId <= 0)
        return {};
    m_pending.insert(requestId, PendingRequest{QStringLiteral("plugin_user_library"), -1, pluginId, kind, page});
    return QString::number(requestId);
}

int CoreBridge::requestPluginLyrics(const QString &pluginId, const QString &remoteId)
{
    if (!m_ready)
        return -1;
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QByteArray remoteUtf8 = remoteId.toUtf8();
    const QString raw = rustString(plugin_lyrics_request(
        **m_core->core, rustStr(idUtf8), rustStr(remoteUtf8)));
    return trackAsyncRequest(raw, QStringLiteral("plugin_lyrics"),
                             QStringLiteral("plugin://") + pluginId + QLatin1Char('/') + remoteId);
}

QString CoreBridge::requestPluginArtistTracks(const QString &pluginId, const QString &artistId, qint64 page, int generation)
{
    const QString artist = artistId.trimmed();
    if (!m_ready || pluginId.isEmpty() || artist.isEmpty() || page < 0 || page > 0xffffffffLL || generation < 0)
        return {};
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QByteArray artistUtf8 = artist.toUtf8();
    const QString raw = rustString(plugin_artist_tracks_request(
        **m_core->core, rustStr(idUtf8), rustStr(artistUtf8), quint32(page), quint64(generation)));
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, false))
        return {};
    const auto requestId = qint64(data.toObject().value(QStringLiteral("requestId")).toDouble());
    if (requestId <= 0)
        return {};
    m_pending.insert(requestId, PendingRequest{QStringLiteral("plugin_artist_tracks"), -1, pluginId, artist, page});
    return QString::number(requestId);
}

void CoreBridge::cancelArtistBrowse(qint64 requestId)
{
    if (!m_ready || requestId <= 0) return;
    auto pending = m_pending.find(requestId);
    if (pending == m_pending.end()) return;
    const QString kind = pending->kind;
    if (kind != QStringLiteral("plugin_artist") && kind != QStringLiteral("plugin_artist_tracks")
        && !(kind == QStringLiteral("plugin_detail") && pending->subject.section(QChar(0x1f), 1, 1) == QStringLiteral("artist")))
        return;
    cancel_artist_read(**m_core->core, quint64(requestId));
    m_pending.erase(pending);
    if (m_pluginDetailRequestId == requestId) m_pluginDetailRequestId = 0;
}

int CoreBridge::openPluginArtist(const QString &pluginId, const QString &remoteId)
{
    if (!m_ready) {
        return -1;
    }
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QByteArray remoteUtf8 = remoteId.toUtf8();
    const QString raw = rustString(plugin_artist_request(
        **m_core->core, rustStr(idUtf8), rustStr(remoteUtf8)));
    return trackAsyncRequest(raw, QStringLiteral("plugin_artist"), pluginId);
}

int CoreBridge::requestPluginArtistLink(const QString &pluginId, const QString &remoteId)
{
    if (!m_ready || pluginId.isEmpty() || remoteId.isEmpty())
        return -1;
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QByteArray remoteUtf8 = remoteId.toUtf8();
    const QString raw = rustString(plugin_artist_request(
        **m_core->core, rustStr(idUtf8), rustStr(remoteUtf8)));
    const int request = trackAsyncRequest(raw, QStringLiteral("plugin_artist_link"), pluginId);
    if (request > 0)
        m_pending[request].collectionKind = remoteId;
    return request;
}

int CoreBridge::requestPluginArtistRelease(const QString &pluginId, const QString &remoteId)
{
    if (!m_ready || pluginId.isEmpty() || remoteId.isEmpty())
        return -1;
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QByteArray remoteUtf8 = remoteId.toUtf8();
    const QByteArray kindUtf8 = QByteArrayLiteral("album");
    const QString raw = rustString(plugin_detail_request(
        **m_core->core, rustStr(idUtf8), rustStr(kindUtf8), rustStr(remoteUtf8)));
    const int request = trackAsyncRequest(raw, QStringLiteral("plugin_artist_release"), pluginId);
    if (request > 0)
        m_pending[request].collectionKind = remoteId;
    return request;
}

int CoreBridge::openPluginDetail(const QString &pluginId, const QString &kind, const QString &remoteId)
{
    if (!m_ready) {
        return -1;
    }
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QByteArray kindUtf8 = kind.toUtf8();
    const QByteArray remoteUtf8 = remoteId.toUtf8();
    const QString raw = rustString(plugin_detail_request(
        **m_core->core, rustStr(idUtf8), rustStr(kindUtf8), rustStr(remoteUtf8)));
    const QString normalizedKind = kind.trimmed().toLower();
    const QString normalizedRemote = remoteId.trimmed();
    const QString subject = pluginId + QChar(0x1f) + normalizedKind + QChar(0x1f) + normalizedRemote;
    const int request = trackAsyncRequest(raw, QStringLiteral("plugin_detail"), subject);
    m_pluginDetailRequestId = request > 0 ? request : 0;
    return request;
}

bool CoreBridge::playPluginTrack(const QString &pluginId,
                                 const QString &remoteId,
                                 const QString &title,
                                 const QString &artist,
                                 const QString &album,
                                 qint64 durationMs,
                                 const QString &artworkUrl)
{
    if (!m_ready) {
        return false;
    }
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QByteArray remoteUtf8 = remoteId.toUtf8();
    const QByteArray titleUtf8 = title.toUtf8();
    const QByteArray artistUtf8 = artist.toUtf8();
    const QByteArray albumUtf8 = album.toUtf8();
    const QByteArray artworkUtf8 = artworkUrl.toUtf8();
    const QString raw = rustString(plugin_play_request(
        **m_core->core,
        rustStr(idUtf8),
        rustStr(remoteUtf8),
        rustStr(titleUtf8),
        rustStr(artistUtf8),
        rustStr(albumUtf8),
        qint64(qMax<qint64>(0, durationMs)),
        rustStr(artworkUtf8)));
    return beginPluginPlay(raw, pluginId);
}

bool CoreBridge::playPluginTracks(const QString &pluginId, const QVariantList &rows, int startIndex,
                                  bool preserveQueue)
{
    if (!m_ready || startIndex < 0 || startIndex >= rows.size() || rows.size() > 4000)
        return false;
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QByteArray payload = QJsonDocument(QJsonArray::fromVariantList(rows)).toJson(QJsonDocument::Compact);
    const QString raw = rustString(plugin_play_queue_request(
        **m_core->core, rustStr(idUtf8), rustStr(payload), size_t(startIndex), preserveQueue));
    return beginPluginPlay(raw, pluginId);
}

bool CoreBridge::playUnifiedTracks(const QVariantList &rows, int startIndex)
{
    if (!m_ready || startIndex < 0 || startIndex >= rows.size() || rows.size() > 4000)
        return false;
    const QByteArray payload =
        QJsonDocument(QJsonArray::fromVariantList(rows)).toJson(QJsonDocument::Compact);
    const QString raw = rustString(unified_play_queue_request(
        **m_core->core, rustStr(payload), size_t(startIndex)));
    return applyUnifiedPlaybackResult(raw, true);
}

bool CoreBridge::enqueueUnified(const QVariantList &rows)
{
    if (!m_ready || rows.isEmpty() || rows.size() > 4000)
        return false;
    const QByteArray payload =
        QJsonDocument(QJsonArray::fromVariantList(rows)).toJson(QJsonDocument::Compact);
    const QString raw = rustString(unified_enqueue_request(**m_core->core, rustStr(payload)));
    return applyUnifiedPlaybackResult(raw, false);
}

bool CoreBridge::applyUnifiedPlaybackResult(const QString &raw, bool replaceTransport)
{
    QJsonValue data;
    QString error;
    if (!applyEnvelope(raw, &data, &error, true)) {
        return false;
    }
    const QVariantMap map = data.toObject().toVariantMap();
    if (map.contains(QStringLiteral("requestId"))) {
        return beginPluginPlay(raw, map.value(QStringLiteral("pluginId")).toString());
    }
    if (replaceTransport && pluginPlayPending()) {
        cancelPluginPlay();
    }
    applyPlayerSnapshot(map);
    refreshQueue();
    refreshProgress();
    return true;
}

bool CoreBridge::playPluginQueueIndex(const QString &pluginId, int index, const QString &entryId)
{
    if (!m_ready || index < 0 || entryId.isEmpty())
        return false;
    const QByteArray entryUtf8 = entryId.toUtf8();
    const QString raw = rustString(plugin_play_queue_index_request(
        **m_core->core, size_t(index), rustStr(entryUtf8)));
    return beginPluginPlay(raw, pluginId);
}

bool CoreBridge::beginPluginPlay(const QString &raw, const QString &pluginId, bool advancing, bool previous)
{
    const QString source = advancing || previous
        ? QJsonDocument::fromJson(raw.toUtf8()).object().value(QStringLiteral("data"))
              .toObject().value(QStringLiteral("pluginId")).toString()
        : pluginId;
    const int requestId = trackAsyncRequest(raw, QStringLiteral("plugin_play"), source);
    if (requestId <= 0) {
        return false;
    }
    const bool wasPending = pluginPlayPending();
    const QString oldNext = m_pluginNextSourceId;
    const bool oldPrevious = m_pluginPreviousPending;
    m_pluginPlayRequestId = requestId;
    m_pluginNextSourceId = advancing ? source : QString();
    m_pluginPreviousPending = previous;
    if (!wasPending || oldNext != m_pluginNextSourceId || oldPrevious != previous) {
        emit pluginPlayPendingChanged();
    }
    return true;
}

bool CoreBridge::cancelPluginPlay()
{
    if (!m_ready || !pluginPlayPending()
        || !cancel_plugin_play(**m_core->core, quint64(m_pluginPlayRequestId))) {
        return false;
    }
    m_pending.remove(m_pluginPlayRequestId);
    m_pluginPlayRequestId = 0;
    m_pluginNextSourceId.clear();
    m_pluginPreviousPending = false;
    emit pluginPlayPendingChanged();
    return true;
}

int CoreBridge::downloadPluginTrack(const QString &pluginId,
                                    const QString &remoteId,
                                    const QString &title,
                                    const QString &artist,
                                    const QString &album,
                                    qint64 durationMs,
                                    const QString &artworkUrl)
{
    if (!m_ready) {
        return -1;
    }
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QByteArray remoteUtf8 = remoteId.toUtf8();
    const QByteArray titleUtf8 = title.toUtf8();
    const QByteArray artistUtf8 = artist.toUtf8();
    const QByteArray albumUtf8 = album.toUtf8();
    const QByteArray artworkUtf8 = artworkUrl.toUtf8();
    const QString raw = rustString(plugin_download_request(
        **m_core->core,
        rustStr(idUtf8),
        rustStr(remoteUtf8),
        rustStr(titleUtf8),
        rustStr(artistUtf8),
        rustStr(albumUtf8),
        qint64(qMax<qint64>(0, durationMs)),
        rustStr(artworkUtf8)));
    return trackAsyncRequest(raw, QStringLiteral("plugin_download"), pluginId + QChar('/') + remoteId.trimmed());
}

int CoreBridge::downloadPluginAlbum(const QString &pluginId, const QString &remoteId)
{
    if (!m_ready || pluginId.isEmpty() || remoteId.isEmpty()) {
        return -1;
    }
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QByteArray remoteUtf8 = remoteId.toUtf8();
    const QString raw = rustString(plugin_download_album_request(
        **m_core->core,
        rustStr(idUtf8),
        rustStr(remoteUtf8)));
    const QString subject = pluginId + QChar(0x1f) + remoteId;
    return trackAsyncRequest(raw, QStringLiteral("plugin_album_download"), subject);
}

int CoreBridge::importPluginPlaylist(const QString &pluginId, const QString &remoteId)
{
    if (!m_ready) {
        return -1;
    }
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QByteArray remoteUtf8 = remoteId.toUtf8();
    const QString raw = rustString(
        plugin_import_playlist_request(**m_core->core, rustStr(idUtf8), rustStr(remoteUtf8)));
    return trackAsyncRequest(raw, QStringLiteral("plugin_import_playlist"), pluginId);
}

int CoreBridge::importPluginLikes(const QString &pluginId)
{
    if (!m_ready) {
        return -1;
    }
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QString raw = rustString(plugin_import_likes_request(**m_core->core, rustStr(idUtf8)));
    return trackAsyncRequest(raw, QStringLiteral("plugin_import_likes"), pluginId);
}

int CoreBridge::importPluginSubscriptions(const QString &pluginId)
{
    if (!m_ready) {
        return -1;
    }
    const QByteArray idUtf8 = pluginId.toUtf8();
    const QString raw =
        rustString(plugin_import_subscriptions_request(**m_core->core, rustStr(idUtf8)));
    return trackAsyncRequest(raw, QStringLiteral("plugin_import_subscriptions"), pluginId);
}
