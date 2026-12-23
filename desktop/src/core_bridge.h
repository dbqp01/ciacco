#pragma once

#include "startup_problem.h"
#include "track_catalog.h"

#include <QHash>
#include <QJsonValue>
#include <QObject>
#include <QTimer>
#include <QUrl>
#include <QVariantList>
#include <QVariantMap>

#include <memory>

class CoreHolder;

/// Qt facade over `ciacco-core` (via `desktop-ffi`). All state is real core state;
/// QML never invents library, playback or settings data.
class CoreBridge final : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QVariantMap player READ player NOTIFY playerChanged)
    Q_PROPERTY(QVariantList queue READ queue NOTIFY queueChanged)
    Q_PROPERTY(QVariantMap progress READ progress NOTIFY progressChanged)
    Q_PROPERTY(QVariantMap settings READ settings NOTIFY settingsChanged)
    Q_PROPERTY(QVariantMap library READ library NOTIFY libraryChanged)
    Q_PROPERTY(QVariantMap libraryCatalog READ libraryCatalog NOTIFY libraryCatalogChanged)
    Q_PROPERTY(QVariantList libraryFolders READ libraryFolders NOTIFY libraryFoldersChanged)
    Q_PROPERTY(QVariantList libraryCustomPlaylists READ libraryCustomPlaylists NOTIFY libraryCustomPlaylistsChanged)
    Q_PROPERTY(QVariantList libraryRemoteTracks READ libraryRemoteTracks NOTIFY libraryRemoteTracksChanged)
    Q_PROPERTY(QVariantMap libraryWatchStatus READ libraryWatchStatus NOTIFY libraryWatchStatusChanged)
    Q_PROPERTY(QVariantList jobs READ jobs NOTIFY jobsChanged)
    Q_PROPERTY(QVariantMap syncInfo READ syncInfo NOTIFY syncInfoChanged)
    Q_PROPERTY(QVariantList plugins READ plugins NOTIFY pluginsChanged)
    Q_PROPERTY(QVariantList marketplacePlugins READ marketplacePlugins NOTIFY marketplacePluginsChanged)
    Q_PROPERTY(QVariantList marketplaceRepositories READ marketplaceRepositories NOTIFY marketplacePluginsChanged)
    Q_PROPERTY(bool pluginPlayPending READ pluginPlayPending NOTIFY pluginPlayPendingChanged)
    Q_PROPERTY(QString pluginNextSourceId READ pluginNextSourceId NOTIFY pluginPlayPendingChanged)
    Q_PROPERTY(bool pluginPreviousPending READ pluginPreviousPending NOTIFY pluginPlayPendingChanged)
    Q_PROPERTY(QVariantMap localAlignStatus READ localAlignStatus NOTIFY localAlignStatusChanged)
    Q_PROPERTY(QString bootError READ bootError CONSTANT)
    Q_PROPERTY(QString coreVersion READ coreVersion CONSTANT)
    Q_PROPERTY(QString appVersion READ appVersion CONSTANT)
    Q_PROPERTY(QString qtVersion READ qtVersion CONSTANT)
    Q_PROPERTY(bool systemDark READ systemDark NOTIFY systemDarkChanged)
    Q_PROPERTY(bool ready READ ready NOTIFY readyChanged)
    Q_PROPERTY(bool smokeMode READ smokeMode CONSTANT)
    Q_PROPERTY(bool jamLabAvailable READ jamLabAvailable CONSTANT)

public:
    CoreBridge(const QString &appData,
               const QString &playlists,
               bool enableAudio,
               bool enableAgentApi,
               bool enableSync,
               bool smokeMode,
               QObject *parent = nullptr);
    ~CoreBridge() override;
    void shutdown();

    QVariantMap player() const { return m_player; }
    QVariantList queue() const { return m_queue; }
    QVariantMap progress() const { return m_progress; }
    QVariantMap settings() const { return m_settings; }
    QVariantMap library() const { return m_library; }
    QVariantMap libraryCatalog() const;
    QVariantList libraryFolders() const { return m_library.value(QStringLiteral("folders")).toList(); }
    QVariantList libraryCustomPlaylists() const { return m_library.value(QStringLiteral("customPlaylists")).toList(); }
    QVariantList libraryRemoteTracks() const { return m_library.value(QStringLiteral("remoteTracks")).toList(); }
    QVariantMap libraryWatchStatus() const { return m_libraryWatchStatus; }
    QVariantList jobs() const { return m_jobs; }
    QVariantMap syncInfo() const { return m_syncInfo; }
    QVariantList plugins() const { return m_plugins; }
    QVariantList marketplacePlugins() const { return m_marketplacePlugins; }
    QVariantList marketplaceRepositories() const { return m_marketplaceRepositories; }
    bool pluginPlayPending() const { return m_pluginPlayRequestId != 0; }
    QString pluginNextSourceId() const { return m_pluginNextSourceId; }
    bool pluginPreviousPending() const { return m_pluginPreviousPending; }
    QVariantMap localAlignStatus() const { return m_localAlignStatus; }
    QString bootError() const { return m_bootProblem.title; }
    StartupProblem bootProblem() const { return m_bootProblem; }
    QString coreVersion() const { return m_coreVersion; }
    QString appVersion() const { return m_appVersion; }
    QString qtVersion() const;
    bool systemDark() const { return m_systemDark; }
    bool ready() const { return m_ready; }
    bool smokeMode() const { return m_smokeMode; }
    void prepareLibraryWatch(bool preview);
    void setJamLabRequested(bool enabled) { m_jamLabRequested = enabled; }
    bool jamLabAvailable() const;
    Q_INVOKABLE QVariantMap jamHost(const QString &action, const QVariantMap &payload);

    Q_INVOKABLE bool command(const QVariantMap &command);
    Q_INVOKABLE bool patchSettings(const QVariantMap &patch);
    Q_INVOKABLE bool replaceSettings(const QVariantMap &settings);
    Q_INVOKABLE bool toggleSavedArtist(const QString &name, const QString &provider, const QString &remoteId);
    Q_INVOKABLE void refreshAll();
    Q_INVOKABLE QVariantMap sampleVisualMeters(qint64 expectedTrackId) const;

    Q_INVOKABLE bool addFolder(const QString &path);
    Q_INVOKABLE bool removeFolder(qint64 folderId);
    Q_INVOKABLE bool scanLibrary(bool full);
    Q_INVOKABLE QVariantMap setLibraryWatchPreference(bool enabled);
    Q_INVOKABLE bool analyzeLibrary(bool force);
    Q_INVOKABLE bool installMoodModel();
    Q_INVOKABLE bool cancelJob(const QString &jobId);
    Q_INVOKABLE void refreshLocalAlignStatus(const QString &plan);
    Q_INVOKABLE int prepareLocalAlign(const QString &plan);
    Q_INVOKABLE bool cancelLocalAlignDownload();
    Q_INVOKABLE int removeLocalAlignModel();
    Q_INVOKABLE bool startLibraryAlign();

    Q_INVOKABLE bool setRating(qint64 trackId, int rating);
    Q_INVOKABLE bool setLove(qint64 trackId, bool loved);
    Q_INVOKABLE QVariantMap trackEqOverride(qint64 trackId);
    Q_INVOKABLE bool saveTrackEqOverride(qint64 trackId, const QVariantMap &eq);
    Q_INVOKABLE bool deleteTrackEqOverride(qint64 trackId);
    // Returns true when this local row intent was handled (including a transport error).
    // False means mixed/provider input and only then may the caller use its mixed path.
    Q_INVOKABLE bool tryPlayLocalListing(TrackListingModel *listing, int index, const QVariantMap &exclusions);
    Q_INVOKABLE bool playTracks(const QVariantList &trackIds, int startIndex);
    Q_INVOKABLE bool playLocalStation(qint64 trackId, const QVariantList &candidates);
    Q_INVOKABLE bool playLocalContext(const QVariantList &trackIds, int startIndex,
                                      const QVariantList &candidates);
    Q_INVOKABLE bool enqueueTracks(const QVariantList &trackIds);
    Q_INVOKABLE bool playPath(const QString &path);
    Q_INVOKABLE bool openPaths(const QStringList &paths);
    Q_INVOKABLE bool playQueueIndex(int index);
    Q_INVOKABLE bool queueRemove(int index);
    Q_INVOKABLE bool queueMove(int from, int to);
    Q_INVOKABLE bool queueClear();
    Q_INVOKABLE bool queueClearExceptCurrent();
    Q_INVOKABLE QVariantMap saveQueuePlaylist(const QString &name);

    Q_INVOKABLE bool createPlaylist(const QString &name, const QVariantList &trackIds);
    Q_INVOKABLE QVariantMap createPlaylistRecord(const QString &name, const QVariantList &trackIds);
    Q_INVOKABLE bool addPlaylistTrack(const QString &playlistPath, qint64 trackId);
    Q_INVOKABLE QVariantMap localRecommendationExclusions();
    Q_INVOKABLE bool recommendationExcluded(const QString &kind, const QString &provider, const QString &target);
    Q_INVOKABLE bool setRecommendationExclusion(const QString &kind, const QString &provider, const QString &target,
                                                 const QString &credit, bool excluded);
    Q_INVOKABLE QString pluginTrackReaction(const QString &pluginId, const QString &remoteId);
    Q_INVOKABLE bool setPluginTrackReaction(const QString &pluginId, const QString &remoteId,
                                          const QString &reaction);
    Q_INVOKABLE bool setPluginTrackReactionWithEvidence(const QString &pluginId, const QString &remoteId,
                                                       const QString &reaction, const QVariantMap &metadata);
    Q_INVOKABLE QVariantMap saveRemotePlaylistTrack(const QString &playlistPath, const QString &name,
                                                    const QString &pluginId, const QVariantMap &track);
    Q_INVOKABLE bool removeRemotePlaylistTrack(const QString &playlistPath, const QString &uri);

    Q_INVOKABLE bool removePlaylistTrack(const QString &playlistPath, qint64 trackId,
                                         const QString &expectedTrackPath);
    Q_INVOKABLE bool setPlaylistTracks(const QString &playlistPath, const QVariantList &trackIds);
    Q_INVOKABLE bool renamePlaylist(const QString &playlistPath, const QString &name);
    Q_INVOKABLE QVariantMap renamePlaylistRecord(const QString &playlistPath, const QString &name);
    Q_INVOKABLE bool deletePlaylist(const QString &playlistPath);
    Q_INVOKABLE QVariantList playlistEntries(const QString &playlistPath);

    Q_INVOKABLE qint64 requestLyrics(qint64 trackId, bool force);
    Q_INVOKABLE QVariantMap requestAlignment(qint64 trackId, const QString &optionsJson);
    Q_INVOKABLE bool saveLyrics(qint64 trackId, const QString &lrc, bool saveSidecar);
    Q_INVOKABLE QVariantMap savedRemoteLyrics(const QString &path);
    Q_INVOKABLE QVariantMap saveRemoteLyrics(const QString &path, const QString &lrc,
                                             const QString &source);
    Q_INVOKABLE QVariantMap restoreRemoteLyrics(const QString &path);
    Q_INVOKABLE QVariantMap applyLyricsVersion(qint64 trackId, const QString &expectedPath,
                                               const QString &lrc, const QString &source);
    Q_INVOKABLE QVariantMap restoreLyricsVersion(qint64 trackId, const QString &expectedPath);
    Q_INVOKABLE bool lyricsPreviousAvailable(qint64 trackId, const QString &expectedPath);
    Q_INVOKABLE int compareLyrics(qint64 trackId, const QString &expectedPath);
    Q_INVOKABLE bool exportLyricsCopy(qint64 trackId, const QUrl &destination, const QString &lrc);
    Q_INVOKABLE int requestArtistInfo(const QString &artist, int refreshDays);
    Q_INVOKABLE int requestArtistCatalog(const QString &artistName,
                                         const QStringList &localAlbums = QStringList(),
                                         bool forceRefresh = false);
    Q_INVOKABLE void cancelArtistRoute();
    Q_INVOKABLE int requestLocalArtistForSource(const QString &provider, const QString &remoteId,
                                               const QString &candidate);
    Q_INVOKABLE void setArtistSourceGeneration(int generation);
    Q_INVOKABLE int requestArtistSourceCatalog(const QString &artist, const QString &provider, int generation);
    Q_INVOKABLE QVariantMap cachedArtistPhotos() const;
    Q_INVOKABLE int warmArtistPhotos(const QStringList &artistNames, int limit = 24);
    Q_INVOKABLE QVariantMap previewAutoEqFile(const QUrl &url) const;
    Q_INVOKABLE int searchAutoEq(const QString &query);
    Q_INVOKABLE int loadAutoEqProfile(const QString &modelPath);
    Q_INVOKABLE QVariantMap coverPalette(const QString &artworkPath);
    Q_INVOKABLE QVariantList similarTracks(qint64 trackId, int limit);

    Q_INVOKABLE bool startSync();
    Q_INVOKABLE bool stopSync();
    Q_INVOKABLE void refreshSyncStatus();
    Q_INVOKABLE QString renderSyncQr(bool wan);
    Q_INVOKABLE void checkForUpdates();
    Q_INVOKABLE void updateDiscord(bool playing, qint64 positionMs);
    Q_INVOKABLE void initMediaControls(quint64 hwnd);
    Q_INVOKABLE QStringList outputDevices();
    Q_INVOKABLE bool copyToClipboard(const QString &text);

    Q_INVOKABLE void refreshPlugins();
    Q_INVOKABLE QVariantList bundledPlugins();
    Q_INVOKABLE int installBundledPlugin(const QString &pluginId);
    Q_INVOKABLE int installPluginPath(const QString &path);
    Q_INVOKABLE int fetchMarketplace();
    Q_INVOKABLE int installMarketplacePlugin(const QString &pluginId, const QString &reviewedSha256);
    Q_INVOKABLE int fetchMarketplaceMode(const QString &mode, const QString &address = QString());
    Q_INVOKABLE QVariantMap normalizePluginRegistry(const QString &address);
    Q_INVOKABLE int installPlugin(const QString &url, const QString &sha256);
    Q_INVOKABLE int connectPlugin(const QString &pluginId);
    Q_INVOKABLE int disconnectPlugin(const QString &pluginId);
    Q_INVOKABLE bool uninstallPlugin(const QString &pluginId);
    Q_INVOKABLE bool setPluginConfig(const QString &pluginId, bool enabled, const QVariantMap &config);
    Q_INVOKABLE int setPluginConfigAsync(const QString &pluginId, bool enabled, const QVariantMap &config);
    Q_INVOKABLE int searchPlugin(const QString &pluginId, const QString &query, const QString &kind, int page);
    Q_INVOKABLE int searchPluginCatalog(const QString &pluginId, const QString &query, const QString &kind, int page);
    Q_INVOKABLE int checkPluginHealth(const QString &pluginId);
    Q_INVOKABLE int requestPluginAuthStatus(const QString &pluginId);
    Q_INVOKABLE int beginPluginAuth(const QString &pluginId);
    Q_INVOKABLE int logoutPluginAuth(const QString &pluginId);
    Q_INVOKABLE int fetchPluginHome(const QString &pluginId);
    Q_INVOKABLE QString requestPluginUserLibrary(const QString &pluginId, const QString &kind, qint64 page);
    Q_INVOKABLE int requestPluginLyrics(const QString &pluginId, const QString &remoteId);
    Q_INVOKABLE int openPluginArtist(const QString &pluginId, const QString &remoteId);
    Q_INVOKABLE void cancelArtistBrowse(qint64 requestId);
    Q_INVOKABLE int requestPluginArtistLink(const QString &pluginId, const QString &remoteId);
    Q_INVOKABLE int requestPluginArtistRelease(const QString &pluginId, const QString &remoteId);
    Q_INVOKABLE QString requestPluginArtistTracks(const QString &pluginId, const QString &artistId, qint64 page,
                                                 int generation = 0);
    Q_INVOKABLE int openPluginDetail(const QString &pluginId, const QString &kind, const QString &remoteId);
    Q_INVOKABLE bool playPluginTrack(const QString &pluginId,
                                     const QString &remoteId,
                                     const QString &title,
                                     const QString &artist,
                                     const QString &album,
                                     qint64 durationMs,
                                     const QString &artworkUrl);
    Q_INVOKABLE bool playPluginTracks(const QString &pluginId, const QVariantList &rows, int startIndex,
                                      bool preserveQueue = false);
    Q_INVOKABLE bool playUnifiedTracks(const QVariantList &rows, int startIndex);
    Q_INVOKABLE bool enqueueUnified(const QVariantList &rows);
    Q_INVOKABLE bool playPluginQueueIndex(const QString &pluginId, int index, const QString &entryId);
    Q_INVOKABLE bool cancelPluginPlay();
    Q_INVOKABLE int downloadPluginTrack(const QString &pluginId,
                                        const QString &remoteId,
                                        const QString &title,
                                        const QString &artist,
                                        const QString &album,
                                        qint64 durationMs,
                                        const QString &artworkUrl);
    Q_INVOKABLE int downloadPluginAlbum(const QString &pluginId, const QString &remoteId);
    Q_INVOKABLE int importPluginPlaylist(const QString &pluginId, const QString &remoteId);
    Q_INVOKABLE int importPluginLikes(const QString &pluginId);
    Q_INVOKABLE int importPluginSubscriptions(const QString &pluginId);

signals:
    void readyChanged();
    void systemDarkChanged();
    void playerChanged();
    void queueChanged();
    void progressChanged();
    void pluginPlayPendingChanged();
    void settingsChanged();
    void libraryChanged();
    void libraryCatalogChanged();
    void libraryFoldersChanged();
    void libraryCustomPlaylistsChanged();
    void libraryRemoteTracksChanged();
    void libraryWatchStatusChanged();
    void jobsChanged();
    void syncInfoChanged();
    void errorOccurred(const QString &message);
    void lyricsResponse(qint64 requestId, qint64 trackId, const QString &kind,
                        const QVariantMap &lyrics, const QString &error);
    void lyricsSaved(qint64 trackId, const QString &savedPath);
    void artistInfoReady(const QString &artist, const QVariantMap &info);
    void artistInfoFailed(const QString &artist, const QString &error);
    void artistCatalogReady(const QString &artist, const QVariantMap &payload);
    void localArtistSourceReady(int requestId, const QString &name);
    void artistSourceCatalogReady(const QString &artist, const QString &provider, int generation,
                                  int requestId, const QVariantMap &payload);
    void artistPhotosWarmed(const QVariantMap &photos);
    void autoEqSearchReady(const QVariantList &models);
    void autoEqSearchFailed(const QString &error);
    void autoEqProfileReady(const QVariantMap &profile);
    void autoEqProfileFailed(const QString &error);
    void coverPaletteReady(const QString &artworkPath, const QVariantMap &palette);
    void moodInstallFinished(const QString &analysisJobId, const QString &error);
    void localAlignStatusChanged();
    void localAlignPrepareFinished(const QString &error);
    void localAlignRemoveFinished(const QString &error);
    void updateReady(const QVariantMap &info);
    void updateFailed(const QString &error);
    void lyricComparisonReady(qint64 requestId, const QVariantList &versions, const QString &error);
    void mediaControlAction(const QString &action);
    void pluginPlayFinished(const QString &pluginId, const QString &error, const QVariantMap &result);
    void pluginQueuePlaybackWarning(const QString &entryId, const QString &pluginId,
                                    const QString &title, bool skipped);
    void openPathsRequested(const QStringList &paths);
    void pluginsChanged();
    void marketplacePluginsChanged();
    void marketplaceFailed(const QString &error);
    void marketplaceCatalogueFinished(const QString &error);
    void pluginInstalled(const QVariantMap &info);
    void pluginInstallFailed(const QString &error);
    void pluginConnected(const QString &pluginId, const QVariantMap &info);
    void pluginDisconnected(const QString &pluginId, const QVariantMap &info);
    void pluginConnectionFailed(const QString &pluginId, const QString &error);
    void pluginConfigSaved(const QString &pluginId, const QVariantMap &info);
    void pluginConfigFailed(const QString &pluginId, const QString &error);
    void pluginCatalogSearchFinished(int requestId, const QString &pluginId, const QVariantMap &result, const QString &error);
    void pluginSearchReady(const QString &pluginId, const QVariantMap &result);
    void pluginSearchFailed(const QString &pluginId, const QString &error);
    void pluginHealthReady(const QString &pluginId, const QString &status);
    void pluginAuthReady(qint64 requestId, const QString &pluginId, const QVariantMap &status);
    void pluginAuthFailed(qint64 requestId, const QString &pluginId, const QString &error);
    void pluginHomeReady(const QString &pluginId, const QVariantMap &result);
    void pluginHomeFailed(const QString &pluginId, const QString &error);
    void pluginUserLibraryReady(const QString &requestId, const QString &pluginId, const QString &kind,
                                qint64 page, const QVariantMap &result, const QString &error);
    void pluginLyricsReady(qint64 requestId, const QString &trackPath,
                           const QVariantMap &lyrics, const QString &error);
    void pluginArtistTracksReady(const QString &requestId, const QString &pluginId, const QString &artistId,
                                 qint64 page, const QVariantMap &result, const QString &error);
    void pluginArtistReady(const QString &pluginId, const QVariantMap &result);
    void pluginArtistLinkFinished(int requestId, const QString &pluginId, const QString &artistId,
                                  const QVariantMap &result, const QString &error);
    void pluginArtistReleaseFinished(int requestId, const QString &pluginId, const QString &albumId,
                                     const QVariantMap &result, const QString &error);
    void pluginArtistFailed(const QString &pluginId, const QString &error);
    void pluginDetailReady(const QString &pluginId, const QString &kind, const QString &remoteId, const QVariantMap &result);
    void pluginDetailFailed(const QString &pluginId, const QString &kind, const QString &remoteId, const QString &error);
    void pluginDownloadFinished(const QVariantMap &result);
    void pluginDownloadFailed(const QString &error);
    void pluginTrackDownloadSettled(int requestId, const QString &pluginId, const QString &remoteId, bool ok);
    void pluginDownloadAlbumFinished(const QString &pluginId, const QString &remoteId,
                                     const QVariantMap &result);
    void pluginDownloadAlbumFailed(const QString &pluginId, const QString &remoteId,
                                   const QString &error);
    void pluginImportFinished(const QString &kind, const QVariantMap &summary);
    void pluginImportFailed(const QString &kind, const QString &error);

private:
    enum class QueueRefresh { Immediate, Deferred };

    struct PendingRequest {
        QString kind;
        qint64 trackId = -1;
        QString subject;
        QString collectionKind = {};
        qint64 collectionPage = 0;
        QString provider = {};
        int generation = 0;
    };

    void boot();
    void pollFast();
    void refreshLibraryWatchStatus();
    bool refreshPlayer(QueueRefresh queueRefresh = QueueRefresh::Immediate);
    void refreshProgress();
    void refreshQueue();
    void refreshSettings();
    bool refreshLibrary();
    void refreshJobs();
    void refreshSync();
    void handleEvent(const QVariantMap &event);
    void handleResponse(qint64 requestId, const QString &kind, const QJsonValue &data, const QString &error,
                        bool &queueNeedsRefresh);
    bool applyPlayerSnapshot(const QVariantMap &snapshot,
                             QueueRefresh queueRefresh = QueueRefresh::Immediate,
                             bool invalidateCache = true);
    void applyQueuePayload(const QJsonValue &data);
    bool applyLibraryPayload(const QJsonValue &data);
    QVariantMap applyPlaylistRecord(const QString &raw);
    void applySettingsPayload(const QJsonValue &data);
    void updateTrackInLibrary(const QVariantMap &track);
    bool applyEnvelope(const QString &raw, QJsonValue *data, QString *error, bool reportError);
    bool beginPluginPlay(const QString &raw, const QString &pluginId, bool advancing = false, bool previous = false);
    bool applyUnifiedPlaybackResult(const QString &raw, bool replaceTransport);
    int requestPluginSearch(const QString &pluginId, const QString &query, const QString &kind, int page, bool catalogue);
    int trackAsyncRequest(const QString &raw, const QString &kind, const QString &subject = QString());

    std::unique_ptr<CoreHolder> m_core;
    QTimer m_pollTimer;
    QString m_appData;
    QString m_playlists;
    bool m_enableAudio = true;
    bool m_enableAgentApi = true;
    bool m_enableSync = true;
    bool m_smokeMode = false;
    bool m_jamLabRequested = false;
    bool m_ready = false;
    bool m_systemDark = false;
    StartupProblem m_bootProblem;
    QString m_coreVersion;
    QString m_appVersion;
    QVariantMap m_player;
    QVariantList m_queue;
    QVariantMap m_progress;
    QVariantMap m_settings;
    QVariantMap m_library;
    QVariantMap m_libraryWatchStatus;
    bool m_libraryWatchPrepared = false;
    bool m_libraryRefreshRetryScheduled = false;
    QVariantList m_jobs;
    QVariantMap m_syncInfo;
    QVariantList m_plugins;
    QVariantList m_marketplacePlugins;
    QVariantList m_marketplaceRepositories;
    QVariantList m_bundledPlugins;
    QVariantMap m_localAlignStatus;
    QHash<qint64, PendingRequest> m_pending;
    qint64 m_marketplaceRequestId = 0;
    qint64 m_marketplaceCachedRequestId = 0;
    qint64 m_pluginPlayRequestId = 0;
    QString m_pluginNextSourceId;
    bool m_pluginPreviousPending = false;
    QHash<QString, qint64> m_pluginHomeRequests;
    QHash<QString, qint64> m_pluginHealthRequests;
    QHash<QString, QVariantMap> m_coverPaletteCache;
    QHash<QString, qint64> m_coverPaletteInFlight;
    qint64 m_pluginSearchRequestId = 0;
    qint64 m_pluginDetailRequestId = 0;
    QByteArray m_lastPlayerJson;
    QByteArray m_lastProgressJson;
    QByteArray m_lastQueueJson;
    QByteArray m_lastSettingsJson;
    QByteArray m_lastLibraryJson;
    QByteArray m_lastJobsJson;
    QByteArray m_lastSyncJson;
    QByteArray m_lastPluginsJson;
    int m_tick = 0;
};
