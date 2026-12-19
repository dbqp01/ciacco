#include "core_bridge.h"
#include "shell_controller.h"
#include "synesthesia_pass.h"

#include <QApplication>
#include <QDataStream>
#include <QDateTime>
#include <QDesktopServices>
#include <QDir>
#include <QFile>
#include <QQmlContext>
#include <QQmlEngine>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QMouseEvent>
#include <QLoggingCategory>
#include <QPointingDevice>
#include <QPointer>
#include <QQuickItem>
#include <QQuickStyle>
#include <QQuickWindow>
#include <QRegularExpression>
#include <QStandardPaths>
#include <QTemporaryDir>
#include <QtQuickTest/quicktest.h>
#include <QtTest/QTest>
#include <QWheelEvent>
#include <algorithm>
#include <atomic>
#include <cstdio>

#ifdef CIACCO_UI_PRIVATE_PICK_TRACE
#include <QtQuick/private/qquickitem_p.h>
#include <QtQuick/private/qquickwindow_p.h>
#endif

// Trace only a single opted-in integration-test click. Do not change delivery.
class UiTestApplication final : public QApplication
{
public:
    using QApplication::QApplication;

    void beginPointerTrace(QQuickItem *item)
    {
        m_window = item ? item->window() : nullptr;
#ifdef CIACCO_UI_PRIVATE_PICK_TRACE
        m_target = item;
#endif
        m_trace = {};
        m_events = {};
        m_qtMessages = {};
        m_pathAddresses.clear();
        if (!m_window) return;
        const QPointF center = item->mapToScene({item->width() / 2, item->height() / 2});
        QJsonArray candidates;
        QJsonArray targetPath;
        for (auto *ancestor = item; ancestor && targetPath.size() < 20; ancestor = ancestor->parentItem()) {
            const QPointF local = ancestor->mapFromScene(center);
            // Put the compact path before noisier routing detail: QTest caps a failure message.
            const auto origin = ancestor->mapToScene({0, 0});
            const int state = (ancestor->boundingRect().contains(local) ? 1 : 0)
                            | (ancestor->contains(local) ? 2 : 0) | (ancestor->clip() ? 4 : 0)
                            | (ancestor->isVisible() ? 8 : 0) | (ancestor->isEnabled() ? 16 : 0);
            targetPath.append(QJsonArray{label(ancestor), rounded(local.x()), rounded(local.y()),
                                        rounded(origin.x()), rounded(origin.y()), rounded(ancestor->width()),
                                        rounded(ancestor->height()), state, ancestor->z()});
            m_pathAddresses.append(QString::number(reinterpret_cast<quintptr>(ancestor), 16));
        }
        findMouseTargets(m_window->contentItem(), center, candidates);
        m_trace = {{"platform", platformName()}, {"dpr", m_window->devicePixelRatio()},
                   {"center", point(center)}, {"targetLocal", point(item->mapFromScene(center))},
                   {"modal", label(modalWindow())}, {"mouseTargetsByZ", candidates}, {"ancestors", targetPath}, {"ancestorFields", "item,lx,ly,x,y,w,h,bounds1+contains2+clip4+visible8+enabled16,z"}};
        if (qEnvironmentVariableIntValue("CIACCO_QA_PRECISION_QT_TRACE") == 1) {
            s_activeTrace = this;
            s_previousHandler.store(qInstallMessageHandler(recordQtMessage));
            // Enable only for this click and keep the output in its failure detail.
            QLoggingCategory::setFilterRules(QStringLiteral(
                "qt.quick.pointer.localization.debug=true\n"
                "qt.quick.effectiveclip.debug=true\n"
                "qt.quick.mouse.debug=true\n"
                "qt.quick.mouse.target.debug=true"));
        }
    }

    QString endPointerTrace()
    {
        if (s_activeTrace == this) {
            QLoggingCategory::setFilterRules({});
            qInstallMessageHandler(s_previousHandler.load());
            s_activeTrace = nullptr;
            m_trace.insert("qtPathMessages", m_qtMessages);
        }
#ifdef CIACCO_UI_PRIVATE_PICK_TRACE
        if (m_window && m_target) m_trace.insert("actualQtPickAfterClick", qtPick());
        m_target = nullptr;
#endif
        m_window = nullptr;
        m_trace.insert("events", m_events);
        return QString::fromUtf8(QJsonDocument(m_trace).toJson(QJsonDocument::Compact));
    }

    bool notify(QObject *receiver, QEvent *event) override
    {
        if (!m_window || (event->type() != QEvent::MouseButtonPress
                          && event->type() != QEvent::MouseButtonRelease
                          && event->type() != QEvent::MouseButtonDblClick))
            return QApplication::notify(receiver, event);
        auto *mouse = static_cast<QMouseEvent *>(event);
        const char *phase = event->type() == QEvent::MouseButtonPress ? "press"
            : (event->type() == QEvent::MouseButtonDblClick ? "double" : "release");
        QJsonObject entry {{"event", phase},
                           {"receiver", label(receiver)}, {"expectedWindow", receiver == m_window.data()},
                           {"local", point(mouse->position())}, {"global", point(mouse->globalPosition())},
                           {"scene", point(mouse->scenePosition())},
                           {"grabBefore", label(mouse->exclusivePointGrabber())}};
        const bool notified = QApplication::notify(receiver, event);
        entry.insert("notified", notified);
        entry.insert("accepted", event->isAccepted());
        entry.insert("grabAfter", label(mouse->exclusivePointGrabber()));
        if (m_window) entry.insert("mouseGrabber", label(m_window->mouseGrabberItem()));
        if (m_events.size() < 24) m_events.append(entry);
        return notified;
    }

private:
#ifdef CIACCO_UI_PRIVATE_PICK_TRACE
    QJsonObject qtPick() const
    {
        const auto *agent = QQuickWindowPrivate::get(m_window.data())->deliveryAgentPrivate();
        if (!agent || !agent->rootItem) return {{"unavailable", true}};
        const auto center = m_target->mapToScene({m_target->width() / 2, m_target->height() / 2}).toPoint();
        // Inspect Qt's real candidate list only AFTER measuring the original click.
        // This separate event is never dispatched and cannot make the click pass.
        QMouseEvent probe(QEvent::MouseButtonPress, center, m_window->mapToGlobal(center),
                          Qt::LeftButton, Qt::LeftButton, Qt::NoModifier);
        const auto candidates = agent->pointerTargets(agent->rootItem, &probe, probe.point(0), true, false);
        QJsonArray labels;
        for (auto *item : candidates) {
            if (labels.size() == 8) break;
            labels.append(label(item));
        }
        QJsonArray path;
        for (auto *item = m_target.data(); item && path.size() < 12; item = item->parentItem()) {
            const auto *priv = QQuickItemPrivate::get(item);
            const auto *parent = item->parentItem();
            const auto paintIndex = parent ? QQuickItemPrivate::get(parent)->paintOrderChildItems().indexOf(item) : 0;
            const int flags = (priv->culled ? 1 : 0)
                | ((priv->extra.isAllocated() && priv->extra->subsceneDeliveryAgent) ? 2 : 0)
                | (priv->filtersChildMouseEvents ? 4 : 0) | (priv->hasPointerHandlers() ? 8 : 0)
                | (priv->eventHandlingChildrenWithinBoundsSet ? 16 : 0)
                | (priv->eventHandlingChildrenWithinBounds ? 32 : 0);
            path.append(QJsonArray{label(item), int(paintIndex), flags, qint64(item->acceptedMouseButtons().toInt())});
        }
        return {{"scene", point(probe.scenePosition())}, {"targetIndex", int(candidates.indexOf(m_target.data()))},
                {"front", labels}, {"path", path},
                {"fields", "item,paintRank,cull1+subscene2+filter4+handlers8+cached16+inside32,buttons"}};
    }

    QPointer<QQuickItem> m_target;
#endif

    static void recordQtMessage(QtMsgType type, const QMessageLogContext &context, const QString &message)
    {
        const QByteArrayView category(context.category ? context.category : "");
        auto *trace = s_activeTrace;
        if (trace && type == QtDebugMsg && (category == "qt.quick.pointer.localization"
                    || category == "qt.quick.effectiveclip" || category == "qt.quick.mouse"
                    || category == "qt.quick.mouse.target")) {
            static const QRegularExpression addresses(QStringLiteral("\\b0x([0-9a-fA-F]+)\\b"));
            // Qt prints the tested item first, followed by its parent. Matching a
            // parent address would flood this trace with siblings of the target.
            const auto item = addresses.match(message);
            if (item.hasMatch() && trace->m_pathAddresses.contains(item.captured(1), Qt::CaseInsensitive)
                && trace->m_qtMessages.size() < 6) {
                auto clean = message;
                clean.replace(addresses, QStringLiteral("<item>"));
                trace->m_qtMessages.append(clean.left(160));
            }
            return;
        }
        if (auto handler = s_previousHandler.load()) handler(type, context, message);
        else std::fprintf(stderr, "%s\n", qPrintable(qFormatLogMessage(type, context, message)));
    }

    static qreal rounded(qreal value) { return qRound64(value * 10.0) / 10.0; }

    static QJsonArray point(const QPointF &p) { return {p.x(), p.y()}; }

    static QString label(const QObject *object)
    {
        if (!object) return {};
        auto name = QString::fromLatin1(object->metaObject()->className());
        if (!object->objectName().isEmpty()) name += ':' + object->objectName();
        return name;
    }

    static void findMouseTargets(QQuickItem *item, const QPointF &scene, QJsonArray &targets)
    {
        if (targets.size() >= 12 || !item->isVisible() || !item->isEnabled()) return;
        const auto local = item->mapFromScene(scene);
        const bool contains = item->contains(local);
        if (item->clip() && !contains) return;
        auto children = item->childItems();
        std::stable_sort(children.begin(), children.end(), [](auto *a, auto *b) { return a->z() < b->z(); });
        for (auto i = children.crbegin(); i != children.crend(); ++i)
            findMouseTargets(*i, scene, targets);
        if (targets.size() < 12 && contains && item->acceptedMouseButtons().testFlag(Qt::LeftButton))
            targets.append(QJsonObject{{"item", label(item)}, {"parent", label(item->parentItem())},
                                      {"z", item->z()}, {"local", point(local)}, {"opacity", item->opacity()}});
    }

    QPointer<QQuickWindow> m_window;
    QJsonObject m_trace;
    QJsonArray m_events;
    QJsonArray m_qtMessages;
    QStringList m_pathAddresses;
    inline static thread_local UiTestApplication *s_activeTrace = nullptr;
    inline static std::atomic<QtMessageHandler> s_previousHandler = nullptr;
};

// This runner never claims the desktop instance or opens a user profile. The
// production QML and bridge run together against a short silent PCM fixture.
class UiSetup final : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QUrl openedFolder READ openedFolder NOTIFY openedFolderChanged)

public:
    Q_INVOKABLE void beginPointerTrace(QQuickItem *item) const
    {
        static_cast<UiTestApplication *>(qApp)->beginPointerTrace(item);
    }

    Q_INVOKABLE QString endPointerTrace() const
    {
        return static_cast<UiTestApplication *>(qApp)->endPointerTrace();
    }

    QUrl openedFolder() const { return m_openedFolder; }

    // The Quick Test case owns Main, not the separate no-focus tool window.
    Q_INVOKABLE bool clickFloatingControl(QObject *target) const
    {
        auto *item = qobject_cast<QQuickItem *>(target);
        auto *window = item ? item->window() : nullptr;
        if (!window || window->objectName() != QStringLiteral("floatingPlayer")
            || !window->isVisible() || !item->isVisible() || !item->isEnabled())
            return false;
        const QPoint point = item->mapToScene({item->width() / 2, item->height() / 2}).toPoint();
        QTest::mouseClick(window, Qt::LeftButton, Qt::NoModifier, point);
        return true;
    }

    // QA-only adapter: exercise Qt's pixel/phase path rather than an angle-only wheel.
    Q_INVOKABLE bool precisionPacket(QQuickItem *target, int x, int y, int phase) const
    {
        if (!target || !target->window() || phase < Qt::ScrollBegin || phase > Qt::ScrollEnd)
            return false;
        const auto pos = target->mapToScene(QPointF(target->width() / 2, target->height() / 2));
        static QPointingDevice pad(QStringLiteral("precision-qa"), 12345, QInputDevice::DeviceType::TouchPad,
                                   QPointingDevice::PointerType::Finger,
                                   QInputDevice::Capability::Position | QInputDevice::Capability::PixelScroll,
                                   2, 0);
        const auto global = target->window()->mapToGlobal(pos);
        QWheelEvent ev(pos, global, QPoint(x, y), QPoint(x, y), Qt::NoButton, Qt::NoModifier,
                       static_cast<Qt::ScrollPhase>(phase), false, Qt::MouseEventSynthesizedBySystem, &pad);
        ev.setTimestamp(QDateTime::currentMSecsSinceEpoch());
        QCoreApplication::sendEvent(target->window(), &ev);
        return true;
    }
    // Tests can inspect bytes only for this engine's own silent fixture.
    Q_INVOKABLE QString studioFixtureSidecarHex(bool backup) const
    {
        QFile fixture(m_studioSidecar + (backup ? QStringLiteral(".bak") : QString()));
        return fixture.open(QIODevice::ReadOnly) ? QString::fromLatin1(fixture.readAll().toHex())
                                                : QString();
    }

    Q_INVOKABLE QUrl createHighlightsFixture() const { return createAlbumFixture(false); }
    Q_INVOKABLE QUrl createGenreFixture() const { return createAlbumFixture(true); }
    Q_INVOKABLE QUrl createLongTitleFixture() const
    {
        // Still spans two lines under narrow UI fonts at the 960 px viewport.
        return createAlbumFixture(false, "Horizonte de estudio: segunda toma de madrugada con las ventanas abiertas, "
                                         "las luces del puerto encendidas, el último tren que pasa junto al río, "
                                         "el rumor de la lluvia y la ciudad al fondo");
    }

    // No provider, network, paths or executable code supplied by QML. This
    // fixture exists only in ciacco_ui_tests, under its current temporary root.
    Q_INVOKABLE QString createHomePluginFixture(bool expanded) const
    {
        if (!m_profiles.isValid() || m_run < 1)
            return {};
        const QDir dir(m_profiles.filePath(QString::number(m_run)
                       + (expanded ? QStringLiteral("/source-v2") : QStringLiteral("/source-v1"))));
        if (!dir.mkpath(QStringLiteral(".")))
            return {};
        const QByteArray capabilities = expanded ? R"(["home","search","stream"])"
                                                 : R"(["home","search"])";
        const QByteArray manifest = QByteArray(R"({"id":"fixture-home","name":"Fixture Home",
            "version":"1","apiVersion":1,"runtime":"js","entry":"index.js","sessionOnly":true,
            "defaultEnabled":true,"capabilities":)") + capabilities + "}";
        const QByteArray script = R"JS(
            globalThis.plugin = {
                getHome() {
                    return {shelves:[{id:"night",title:"Night",items:[
                        {kind:"artist",remoteId:"who",name:"Fixture Artist"},
                        {kind:"album",remoteId:"record",title:"Fixture Album"},
                        {kind:"playlist",remoteId:"collection",title:"Fixture Playlist"},
                        {kind:"track",remoteId:"solo",title:"Fixture Track"}
                    ]}]};
                },
                getArtist(id) {
                    return { artist:{remoteId:id,name:"Fixture Artist"}, description:"Biography",
                             albums:[{remoteId:"record",title:"Fixture Album"}] };
                },
                getAlbum(id) {
                    return { album:{remoteId:id,title:"Fixture Album"},
                             tracks:[{remoteId:"solo",title:"Fixture Track"}] };
                },
                getPlaylist(id) {
                    return { playlist:{remoteId:id,title:"Fixture Playlist"}, incomplete:true };
                }
            };
        )JS";
        const auto write = [&](const QString &name, const QByteArray &bytes) {
            QFile file(dir.filePath(name));
            return file.open(QIODevice::WriteOnly | QIODevice::NewOnly)
                && file.write(bytes) == bytes.size() && file.flush();
        };
        if (!write(QStringLiteral("manifest.json"), manifest)
            || !write(QStringLiteral("index.js"), script))
            return {};
        return dir.path();
    }

    // Isolated catalog fixture; never accepts a host or path from QML.
    Q_INVOKABLE QString nativeRegistryAddress(bool unavailable = false) const
    {
        bool ok = false;
        const int port = qEnvironmentVariableIntValue("CIACCO_TEST_REGISTRY_PORT", &ok);
        if (!m_profiles.isValid() || m_run < 1 || !ok || port < 1 || port > 65535)
            return {};
        return QStringLiteral("http://127.0.0.1:%1/%2registry.json")
            .arg(port).arg(unavailable ? QStringLiteral("missing/") : QString());
    }

    // Test-only manifest for the synthetic HTTP fixture. The port is chosen
    // by a loopback server controlled by the test harness, never by QML.
    Q_INVOKABLE QString createNativeHttpPluginFixture(bool browser = false) const
    {
        bool ok = false;
        const int port = qEnvironmentVariableIntValue(browser ? "CIACCO_TEST_NATIVE_BROWSER_PORT"
                                                              : "CIACCO_TEST_NATIVE_SOURCE_PORT", &ok);
        if (!m_profiles.isValid() || m_run < 1 || !ok || port < 1 || port > 65535)
            return {};
        const QDir dir(m_profiles.filePath(QString::number(m_run) + QStringLiteral("/native-http-fixture")));
        if (!dir.mkpath(QStringLiteral(".")))
            return {};
        const QByteArray body = QByteArrayLiteral(
            "{\"id\":\"native-qa\",\"name\":\"Synthetic Source\",\"version\":\"1\","
            "\"apiVersion\":1,\"runtime\":\"http\",\"sessionOnly\":true,\"defaultEnabled\":true,"
            "\"allowLocalhost\":true,\"capabilities\":[\"home\",\"search\",\"health\",\"stream\",\"lyrics\"],"
            "\"endpoint\":\"http://127.0.0.1:") + QByteArray::number(port) + QByteArrayLiteral("\"}");
        QFile file(dir.filePath(QStringLiteral("manifest.json")));
        if (!file.open(QIODevice::WriteOnly | QIODevice::NewOnly)
            || file.write(body) != body.size() || !file.flush())
            return {};
        return dir.path();
    }

    // Two distinct manifests, both confined to ephemeral loopback test servers.
    Q_INVOKABLE QString createUnifiedLibraryFixture(bool peer) const
    {
        bool ok = false;
        const int port = qEnvironmentVariableIntValue(peer ? "CIACCO_TEST_UNIFIED_PEER_PORT"
                                                         : "CIACCO_TEST_UNIFIED_PRIMARY_PORT", &ok);
        if (!m_profiles.isValid() || m_run < 1 || !ok || port < 1 || port > 65535)
            return {};
        const QDir dir(m_profiles.filePath(QString::number(m_run)
                         + (peer ? QStringLiteral("/unified-peer") : QStringLiteral("/unified-source"))));
        if (!dir.mkpath(QStringLiteral(".")))
            return {};
        const QJsonObject spec {
            {QStringLiteral("id"), peer ? QStringLiteral("fixture-rio") : QStringLiteral("fixture-nube")},
            {QStringLiteral("name"), peer ? QStringLiteral("Catálogo Río") : QStringLiteral("Catálogo Nube")},
            {QStringLiteral("version"), QStringLiteral("1")},
            {QStringLiteral("apiVersion"), 1},
            {QStringLiteral("runtime"), QStringLiteral("http")},
            {QStringLiteral("defaultEnabled"), false},
            {QStringLiteral("allowLocalhost"), true},
            {QStringLiteral("endpoint"), QStringLiteral("http://127.0.0.1:%1").arg(port)},
            {QStringLiteral("capabilities"), QJsonArray{QStringLiteral("home"), QStringLiteral("search"), QStringLiteral("stream"), QStringLiteral("download")}},
            {QStringLiteral("configSchema"), QJsonArray{QJsonObject{
                {QStringLiteral("key"), QStringLiteral("baseUrl")},
                {QStringLiteral("label"), QStringLiteral("Local test service")},
                {QStringLiteral("type"), QStringLiteral("url")}}}},
        };
        const QByteArray bytes = QJsonDocument(spec).toJson(QJsonDocument::Compact);
        QFile file(dir.filePath(QStringLiteral("manifest.json")));
        if (!file.open(QIODevice::WriteOnly | QIODevice::NewOnly)
            || file.write(bytes) != bytes.size() || !file.flush())
            return {};
        return dir.path();
    }

    // Search-only peer on the same delayed unified loopback server, so this
    // test never consumes the peer's server-wide /v1/home counter.
    Q_INVOKABLE QString createSearchPeerFixture() const
    {
        bool ok = false;
        const int port = qEnvironmentVariableIntValue("CIACCO_TEST_UNIFIED_PEER_PORT", &ok);
        if (!m_profiles.isValid() || m_run < 1 || !ok || port < 1 || port > 65535)
            return {};
        const QDir dir(m_profiles.filePath(QString::number(m_run)
                         + QStringLiteral("/search-peer")));
        if (!dir.mkpath(QStringLiteral(".")))
            return {};
        const QJsonObject spec {
            {QStringLiteral("id"), QStringLiteral("fixture-rio-search")},
            {QStringLiteral("name"), QStringLiteral("Catálogo Río")},
            {QStringLiteral("version"), QStringLiteral("1")},
            {QStringLiteral("apiVersion"), 1},
            {QStringLiteral("runtime"), QStringLiteral("http")},
            {QStringLiteral("defaultEnabled"), false},
            {QStringLiteral("allowLocalhost"), true},
            {QStringLiteral("endpoint"), QStringLiteral("http://127.0.0.1:%1").arg(port)},
            {QStringLiteral("capabilities"), QJsonArray{QStringLiteral("search"), QStringLiteral("stream")}},
        };
        const QByteArray bytes = QJsonDocument(spec).toJson(QJsonDocument::Compact);
        QFile file(dir.filePath(QStringLiteral("manifest.json")));
        if (!file.open(QIODevice::WriteOnly | QIODevice::NewOnly)
            || file.write(bytes) != bytes.size() || !file.flush())
            return {};
        return dir.path();
    }

    Q_INVOKABLE int isolatedRefusedPort() const
    {
        bool ok = false;
        const int port = qEnvironmentVariableIntValue("CIACCO_TEST_UNIFIED_REFUSED_PORT", &ok);
        return ok && port >= 1 && port <= 65535 ? port : 0;
    }

    // Engine-local text files only. No file name, content or directory comes
    // from QML, and the production reader is exercised even for invalid bytes.
    Q_INVOKABLE QVariantMap createAutoEqFixtures() const
    {
        if (!m_profiles.isValid() || m_run < 1)
            return {};
        const QDir root(m_profiles.filePath(QString::number(m_run) + QStringLiteral("/AutoEQPreview")));
        if (!root.mkpath(QStringLiteral("Directorio.txt"))
            || !root.mkpath(QStringLiteral("Música #1 100% +")))
            return {};
        QVariantMap urls;
        const auto location = [&](const QString &name) {
            return QUrl::fromLocalFile(root.filePath(name));
        };
        const auto write = [&](const QString &key, const QString &name, const QByteArray &bytes) {
            QFile file(root.filePath(name));
            if (!file.open(QIODevice::WriteOnly | QIODevice::NewOnly)
                || file.write(bytes) != bytes.size() || !file.flush())
                return false;
            urls.insert(key, location(name));
            return true;
        };
        const QByteArray valid =
            "\xef\xbb\xbf" "Preamp: -6.25 dB\r\n"
            "Filter 1: ON LSC Fc 105 Hz Gain 6.5 dB Q 0.75\r\n"
            "Filter 2: ON PK Fc 8800 Hz Gain 5.25 dB Q 1.5\r\n"
            "Filter 3: OFF PK Fc 900 Hz Gain 19 dB Q 1.0\r\n";
        const QByteArray graphic = "GraphicEQ: 20 6; 100 3; 1000 -2; 10000 0; 20000 -6;\r\n";
        const QByteArray limit = valid.leftJustified(64 * 1024, ' ');
        if (!write(QStringLiteral("valid"), QStringLiteral("Café #7 100% + ParametricEQ.txt"), valid)
            || !write(QStringLiteral("nested"), QStringLiteral("Música #1 100% +/Límite.txt"), valid)
            || !write(QStringLiteral("graphic"), QStringLiteral("Curva GraphicEQ.TXT"), graphic)
            || !write(QStringLiteral("limit"), QStringLiteral("Límite.txt"), limit)
            || !write(QStringLiteral("over"), QStringLiteral("Exceso.txt"), limit + " ")
            || !write(QStringLiteral("badUtf8"), QStringLiteral("Bytes.txt"), valid + "\xc3")
            || !write(QStringLiteral("empty"), QStringLiteral("Vacío.txt"), {})
            || !write(QStringLiteral("bad"), QStringLiteral("Texto.txt"), "<b>Texto</b>")
            || !write(QStringLiteral("wrong"), QStringLiteral("Extensión.csv"), valid))
            return {};
        urls.insert(QStringLiteral("folder"), QUrl::fromLocalFile(root.absolutePath()));
        urls.insert(QStringLiteral("directory"), location(QStringLiteral("Directorio.txt")));
        urls.insert(QStringLiteral("missing"), location(QStringLiteral("Ausente.txt")));
        return urls;
    }

    // Read-only source, outside the app-managed subfolder. These hooks are
    // confined to this engine's temporary files and accept no paths from QML.
    Q_INVOKABLE bool createExternalPlaylistFixture() const
    {
        if (!m_profiles.isValid() || m_run < 1)
            return false;
        const QDir root(m_profiles.filePath(QString::number(m_run)));
        if (!root.mkpath(QStringLiteral("Playlists/Rutas")))
            return false;
        QFile file(root.filePath(QStringLiteral("Playlists/Rutas/Viaje #7.m3u8")));
        const QByteArray content =
            "\xef\xbb\xbf#EXTM3U\r\n"
            "#EXTINF:4,Sur\r\n../../Estudio #2 100% +/A solas/Sur.wav\r\n"
            "../../ESTUDIO #2 100% +/LUZ.wav\r\n"
            "../../Estudio #2 100% +/Ausente.wav\r\n"
            "../../Estudio #2 100% +/A solas/Sur.wav\r\n"
            "../../Estudio #2 100% +/A solas 2/Mar.wav\r\n";
        return file.open(QIODevice::WriteOnly | QIODevice::NewOnly)
            && file.write(content) == content.size() && file.flush();
    }

    Q_INVOKABLE QString externalPlaylistHex() const
    {
        if (!m_profiles.isValid() || m_run < 1)
            return {};
        const QDir root(m_profiles.filePath(QString::number(m_run)));
        QFile file(root.filePath(QStringLiteral("Playlists/Rutas/Viaje #7.m3u8")));
        return file.open(QIODevice::ReadOnly) ? QString::fromLatin1(file.readAll().toHex()) : QString();
    }

    // Opt in to an editable playlist with two copies of each of two tracks.
    // Return the exact bytes expected after removing only Sur, not a re-encoding.
    Q_INVOKABLE QString createEditablePlaylistFixture() const
    {
        if (!m_profiles.isValid() || m_run < 1)
            return {};
        const QDir root(m_profiles.filePath(QString::number(m_run)));
        if (!root.mkpath(QStringLiteral("Playlists/Ciacco")))
            return {};
        QFile file(root.filePath(QStringLiteral("Playlists/Ciacco/Prueba de mezcla.m3u8")));
        const QByteArray header = "\xef\xbb\xbf#EXTM3U\r\n#CIACCO-CREATED:1700000000\r\n";
        const QByteArray first = "#EXTINF:4,Sur\r\n../../Estudio #2 100% +/A solas/Sur.wav\r\n";
        const QByteArray middle =
            "#EXTINF:4,Luz\n../../Estudio #2 100% +/Luz.wav\n"
            "# Sin resolver\r\n../../Estudio #2 100% +/Ausente.wav\r\n";
        const QByteArray again = "#EXTINF:4,Repetida\r\n../../Estudio #2 100% +/A solas/./Sur.wav\r\n";
        const QByteArray tail = "# Otro disco\r\n../../Estudio #2 100% +/A solas 2/Mar.wav\r\n"
                                "../../Estudio #2 100% +/Luz.wav";
        const QByteArray content = header + first + middle + again + tail;
        if (!file.open(QIODevice::WriteOnly | QIODevice::NewOnly)
            || file.write(content) != content.size() || !file.flush())
            return {};
        return QString::fromLatin1((header + middle + tail).toHex());
    }

    Q_INVOKABLE QString editablePlaylistHex() const
    {
        if (!m_profiles.isValid() || m_run < 1)
            return {};
        const QDir root(m_profiles.filePath(QString::number(m_run)));
        QFile file(root.filePath(QStringLiteral("Playlists/Ciacco/Prueba de mezcla.m3u8")));
        return file.open(QIODevice::ReadOnly) ? QString::fromLatin1(file.readAll().toHex()) : QString();
    }

    // A watched root with a loose file, grandchildren and similar prefixes.
    // Nothing is written next to the source WAV used by the picker journeys.
    Q_INVOKABLE QUrl createFolderTreeFixture() const
    {
        if (!m_profiles.isValid() || m_run < 1)
            return {};
        const QDir root(m_profiles.filePath(QString::number(m_run) + QStringLiteral("/Estudio #2 100% +")));
        if (!root.mkpath(QStringLiteral("A solas/En vivo")) || !root.mkpath(QStringLiteral("A solas 2")))
            return {};
        for (const QString &name : {QStringLiteral("Luz.wav"), QStringLiteral("A solas/Sur.wav"),
                                    QStringLiteral("A solas/En vivo/Norte.wav"), QStringLiteral("A solas 2/Mar.wav")}) {
            if (!QFile::copy(m_silentWav, root.filePath(name)))
                return {};
        }
        return QUrl::fromLocalFile(root.absolutePath());
    }

private:
    // Opt into mixed tags in a separate directory, never on the shared WAV.
    QUrl createAlbumFixture(bool withGenres, const QByteArray &firstTitle = "Umbral") const
    {
        if (!m_profiles.isValid() || m_run < 1)
            return {};
        const QDir root(m_profiles.filePath(QString::number(m_run)));
        const QDir album(root.filePath(withGenres ? QStringLiteral("Genero") : QStringLiteral("Par de estudio")));
        QFile source(m_silentWav);
        if (!source.open(QIODevice::ReadOnly) || !root.mkpath(album.absolutePath()))
            return {};
        const QByteArray pcm = source.readAll();
        if (!pcm.startsWith("RIFF") || pcm.size() < 44)
            return {};

        for (int track : {1, 2}) {
            QByteArray info;
            QDataStream tags(&info, QIODevice::WriteOnly);
            tags.setByteOrder(QDataStream::LittleEndian);
            tags.writeRawData("INFO", 4);
            const auto field = [&](const char *id, QByteArray value) {
                value.append('\0');
                tags.writeRawData(id, 4);
                tags << quint32(value.size());
                if (value.size() % 2)
                    value.append('\0'); // RIFF padding is not part of the declared size.
                tags.writeRawData(value.constData(), value.size());
            };
            field("IART", "Darsena");
            field("IPRD", "Par de estudio");
            field("INAM", track == 1 ? firstTitle : QByteArray("Amanecer"));
            field("IPRT", QByteArray::number(track));
            if (withGenres)
                field("IGNR", track == 1 ? "Ambient;Jazz;jAzZ" : "Ambient;Soul");

            // Deliberately invert filename order, so index order can't replace track order.
            QFile file(album.filePath(track == 1 ? QStringLiteral("B.wav") : QStringLiteral("A.wav")));
            if (!file.open(QIODevice::WriteOnly) || tags.status() != QDataStream::Ok)
                return {};
            QDataStream out(&file);
            out.setByteOrder(QDataStream::LittleEndian);
            out.writeRawData("RIFF", 4);
            out << quint32(pcm.size() + info.size()); // LIST header offsets the 8-byte RIFF header.
            out.writeRawData(pcm.constData() + 8, pcm.size() - 8);
            out.writeRawData("LIST", 4);
            out << quint32(info.size());
            out.writeRawData(info.constData(), info.size());
            if (out.status() != QDataStream::Ok || !file.flush())
                return {};
        }
        return QUrl::fromLocalFile(album.absolutePath());
    }

signals:
    void openedFolderChanged();

public slots:
    void applicationAvailable()
    {
        QQuickStyle::setStyle(QStringLiteral("Basic"));
        QStandardPaths::setTestModeEnabled(true);
        QCoreApplication::setAttribute(Qt::AA_DontUseNativeDialogs);
        QDesktopServices::setUrlHandler(QStringLiteral("file"), this, "captureOpen");
    }

    void captureOpen(const QUrl &url)
    {
        m_openedFolder = url;
        emit openedFolderChanged();
    }

    void qmlEngineAvailable(QQmlEngine *engine)
    {
        if (!m_profiles.isValid())
            qFatal("Cannot create temporary profile");
        const QDir root(m_profiles.filePath(QString::number(++m_run)));
        const auto music = root.filePath(QStringLiteral("Música #1 100% +"));
        const auto empty = root.filePath(QStringLiteral("Vacía"));
        if (!root.mkpath(QStringLiteral("Playlists")) || !root.mkpath(empty)
            || !root.mkpath(music))
            qFatal("Cannot create music fixture");

        m_studioSidecar = QDir(music).filePath(QStringLiteral("Primer acorde.lrc"));
        QFile audio(QDir(music).filePath(QStringLiteral("Primer acorde.wav")));
        if (!audio.open(QIODevice::WriteOnly))
            qFatal("Cannot create WAV fixture");
        QDataStream wav(&audio);
        wav.setByteOrder(QDataStream::LittleEndian);
        constexpr quint32 samples = 44100 * 4;
        constexpr quint32 size = samples * 2;
        wav.writeRawData("RIFF", 4);
        wav << quint32(size + 36);
        wav.writeRawData("WAVEfmt ", 8);
        wav << quint32(16) << quint16(1) << quint16(1) << quint32(44100)
            << quint32(88200) << quint16(2) << quint16(16);
        wav.writeRawData("data", 4);
        wav << size;
        if (audio.write(QByteArray(size, 0)) != size || wav.status() != QDataStream::Ok)
            qFatal("Cannot write WAV fixture");
        audio.close();
        m_silentWav = audio.fileName();

        const bool jamLab = qEnvironmentVariableIntValue("CIACCO_TEST_JAM_LAB") == 1;
        auto *bridge = new CoreBridge(root.path(), root.filePath(QStringLiteral("Playlists")),
                                      false, jamLab, false, true, engine);
        bridge->setJamLabRequested(jamLab);
        // UI integration fixtures stay offline even when a test exercises the
        // real bridge; automatic lyric lookup would otherwise reach LRCLIB.
        bridge->patchSettings({ { QStringLiteral("downloadLyricsOnline"), false } });
        auto *shell = new ShellController(root.path(), false, engine);
        shell->setCoreBridge(bridge);
        qmlRegisterType<SynesthesiaPass>("Ciacco.Desktop", 5, 0, "SynesthesiaPass");
        auto *context = engine->rootContext();
        context->setContextProperty(QStringLiteral("core"), bridge);
        context->setContextProperty(QStringLiteral("shell"), shell);
        context->setContextProperty(QStringLiteral("smokeMode"), false);
        context->setContextProperty(QStringLiteral("captureDir"), qEnvironmentVariable("CIACCO_TEST_CAPTURES"));
        context->setContextProperty(QStringLiteral("fixture"), this);
        context->setContextProperty(QStringLiteral("musicFolder"), QUrl::fromLocalFile(music));
        context->setContextProperty(QStringLiteral("emptyFolder"), QUrl::fromLocalFile(empty));
        context->setContextProperty(QStringLiteral("missingFolder"),
                                    QUrl::fromLocalFile(root.filePath(QStringLiteral("Ausente"))));
    }

    void cleanupTestCase()
    {
        QDesktopServices::unsetUrlHandler(QStringLiteral("file"));
    }

private:
    QTemporaryDir m_profiles;
    int m_run = 0;
    QUrl m_openedFolder;
    QString m_studioSidecar;
    QString m_silentWav;
};

// QWindows shell fixtures instantiate a tray QMenu, which needs widgets.
int main(int argc, char **argv)
{
    QTEST_SET_MAIN_SOURCE_PATH
    QCoreApplication::setAttribute(Qt::AA_DisableShaderDiskCache);
    UiTestApplication app(argc, argv);
    QApplication::setQuitOnLastWindowClosed(false);
    UiSetup setup;
    return quick_test_main_with_setup(argc, argv, "ciacco_ui", QUICK_TEST_SOURCE_DIR, &setup);
}

#include "quick_main.moc"
