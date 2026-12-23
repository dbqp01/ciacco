#include <QApplication>
#include <QDir>
#include <QElapsedTimer>
#include <QFile>
#include <QFileInfo>
#include <QGuiApplication>
#include <QIcon>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QPixmapCache>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickStyle>
#include <QQuickWindow>
#include <QSaveFile>
#include <QScreen>
#include <QSGRendererInterface>
#include <QStandardPaths>
#include <QStyleHints>
#include <QTimer>

#include <atomic>
#include <memory>

#ifdef Q_OS_WIN
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <psapi.h>
#endif

#include "core_bridge.h"
#include "track_catalog.h"
#include "album_listing_model.h"
#include "artist_listing_model.h"
#include "desktop-ffi/src/lib.rs.h"
#include "profile_network.h"
#include "shell_controller.h"
#include "synesthesia_pass.h"
#include "startup_problem.h"

namespace {

struct Options {
    QString appData;
    QString legacyAppDataSpelling;
    QString playlists;
    QString captureDir;
    QString importFolder;
    QStringList files;
    bool tray = false;
    bool smoke = false;
    bool watchLibrary = false;
    bool qaFrameCount = false;
    bool jamLab = false;
    bool audio = true;
    bool agentApi = true;
    bool sync = true;
    bool routeSmoke = false;
    int qaProbeMs = 1000;
};

Options parseArguments(const QStringList &arguments)
{
    Options options;
    for (int i = 1; i < arguments.size(); ++i) {
        const QString argument = arguments.at(i);
        const bool hasNext = i + 1 < arguments.size();
        if (argument == QStringLiteral("--app-data") && hasNext) {
            options.legacyAppDataSpelling = arguments.at(++i);
            options.appData = QFileInfo(options.legacyAppDataSpelling).absoluteFilePath();
        } else if (argument == QStringLiteral("--playlists") && hasNext) {
            options.playlists = QFileInfo(arguments.at(++i)).absoluteFilePath();
        } else if (argument == QStringLiteral("--capture-dir") && hasNext) {
            options.captureDir = QFileInfo(arguments.at(++i)).absoluteFilePath();
        } else if (argument == QStringLiteral("--import") && hasNext) {
            options.importFolder = QFileInfo(arguments.at(++i)).absoluteFilePath();
        } else if (argument == QStringLiteral("--tray")) {
            options.tray = true;
        } else if (argument == QStringLiteral("--smoke")) {
            options.smoke = true;
        } else if (argument == QStringLiteral("--watch-library")) {
            options.watchLibrary = true;
        } else if (argument == QStringLiteral("--qa-frame-count")) {
            options.qaFrameCount = true;
        } else if (argument.startsWith(QStringLiteral("--qa-probe-ms="))) {
            options.qaProbeMs = qBound(50, argument.mid(14).toInt(), 2000);
        } else if (argument.startsWith(QStringLiteral("--smoke-route="))) {
            options.routeSmoke = true;
        } else if (argument == QStringLiteral("--jam-lab")) {
            options.jamLab = true;
        } else if (argument == QStringLiteral("--no-audio")) {
            options.audio = false;
        } else if (argument == QStringLiteral("--no-agent-api")) {
            options.agentApi = false;
        } else if (argument == QStringLiteral("--no-sync")) {
            options.sync = false;
        } else if (!argument.startsWith(QLatin1Char('-'))) {
            const QFileInfo info(argument);
            if (info.isFile()) {
                options.files.append(info.absoluteFilePath());
            }
        }
    }
    return options;
}

QString rustStringValue(const rust::String &value)
{
    return QString::fromUtf8(value.data(), int(value.size()));
}

rust::Str rustStr(const QByteArray &bytes)
{
    return rust::Str(bytes.constData(), size_t(bytes.size()));
}

void startFrameProbe(QQuickWindow *window, const QString &profile, int probeMs, const CoreBridge *bridge)
{
    const auto frames = std::make_shared<std::atomic<quint64>>(0);
    QObject::connect(window, &QQuickWindow::afterFrameEnd, window, [frames] {
        frames->fetch_add(1, std::memory_order_relaxed);
    }, Qt::DirectConnection);
    auto *timer = new QTimer(window);
    QElapsedTimer elapsed;
    elapsed.start();
    const QString path = QDir(profile).filePath(QStringLiteral(".qa-frame-count.json"));
    QObject::connect(timer, &QTimer::timeout, window, [window, frames, path, elapsed, bridge] {
        QSaveFile file(path);
        if (!file.open(QIODevice::WriteOnly))
            return;
        QJsonArray clocks;
        for (const QObject *object : window->findChildren<QObject *>()) {
            const QString type = QString::fromLatin1(object->metaObject()->className());
            if (!(type.contains(QStringLiteral("Animation")) || type.contains(QStringLiteral("Timer")))
                || !object->property("running").toBool()) {
                continue;
            }
            QStringList route;
            for (const QObject *node = object; node != nullptr && node != window && route.size() < 8;
                 node = node->parent()) {
                route.append(node->objectName().isEmpty()
                    ? QString::fromLatin1(node->metaObject()->className()) : node->objectName());
            }
            clocks.append(route.join(QLatin1Char('/')));
            if (clocks.size() >= 40)
                break;
        }
        QVariant phase;
        QMetaObject::invokeMethod(window, "qaSmokePhase", Q_RETURN_ARG(QVariant, phase));
        const auto *store = window->property("store").value<QObject *>();
        QJsonObject sample {
            {QStringLiteral("activeClocks"), clocks},
            {QStringLiteral("frames"), qint64(frames->load(std::memory_order_relaxed))},
            {QStringLiteral("graphicsApi"), int(window->rendererInterface()->graphicsApi())},
            {QStringLiteral("renderingOnD3D11"), window->rendererInterface()->graphicsApi() == QSGRendererInterface::Direct3D11},
            {QStringLiteral("active"), window->isActive()},
            {QStringLiteral("visible"), window->isVisible()},
            {QStringLiteral("exposed"), window->isExposed()},
            {QStringLiteral("width"), window->width()},
            {QStringLiteral("height"), window->height()},
            {QStringLiteral("dpr"), window->devicePixelRatio()},
            {QStringLiteral("screenHz"), window->screen() ? window->screen()->refreshRate() : 0},
            {QStringLiteral("elapsedMs"), elapsed.elapsed()},
            {QStringLiteral("phase"), phase.toString()},
        };
        if (store) {
            sample.insert(QStringLiteral("tracks"), store->property("trackCount").toInt());
            sample.insert(QStringLiteral("playing"), store->property("playing").toBool());
            sample.insert(QStringLiteral("positionMs"), store->property("positionMs").toDouble());
            sample.insert(QStringLiteral("queueCount"), bridge ? bridge->queue().size() : 0);
        }
        file.write(QJsonDocument(sample).toJson(QJsonDocument::Compact));
        file.commit();
    });
    timer->start(probeMs);
}

} // namespace

int main(int argc, char *argv[])
{
    const bool traceStartup = qEnvironmentVariableIntValue("CIACCO_QA_STARTUP_TIMING") == 1;
    QElapsedTimer startup;
    startup.start();
    QString traceFile;
    const auto traceStage = [&startup, &traceFile, traceStartup](const char *stage) {
        if (!traceStartup || traceFile.isEmpty())
            return;
        const auto ms = startup.elapsed();
        const QByteArray phase(stage);
        QByteArray record = phase + ' ' + QByteArray::number(ms) + '\n';
#ifdef Q_OS_WIN
        PROCESS_MEMORY_COUNTERS_EX counters{};
        if (K32GetProcessMemoryInfo(GetCurrentProcess(),
                reinterpret_cast<PROCESS_MEMORY_COUNTERS *>(&counters), sizeof(counters))) {
            record += phase + "_private_kib " + QByteArray::number(qulonglong(counters.PrivateUsage / 1024)) + '\n';
            record += phase + "_resident_kib " + QByteArray::number(qulonglong(counters.WorkingSetSize / 1024)) + '\n';
        }
#endif
        QFile output(traceFile);
        if (output.open(QIODevice::WriteOnly | QIODevice::Append))
            output.write(record);
    };
    QGuiApplication::setHighDpiScaleFactorRoundingPolicy(
        Qt::HighDpiScaleFactorRoundingPolicy::PassThrough);

    QApplication app(argc, argv);
    // Bound Qt's global decoded pixmap cache to 24 MiB so large covers never grow RAM unboundedly.
    QPixmapCache::setCacheLimit(24 * 1024);
    QApplication::setQuitOnLastWindowClosed(false);
    QGuiApplication::setDesktopFileName(QStringLiteral("Ciacco"));
    QCoreApplication::setOrganizationName(QStringLiteral("Ciacco"));
    QCoreApplication::setApplicationName(QStringLiteral("Ciacco"));

    const QString coreVersion = rustStringValue(::core_version());
    QCoreApplication::setApplicationVersion(coreVersion);

    QQuickStyle::setStyle(QStringLiteral("Basic"));

    Options options = parseArguments(QCoreApplication::arguments());
    const bool explicitAppData = !options.appData.isEmpty();
    if (!explicitAppData) {
        options.appData = rustStringValue(::default_app_data_dir());
    }
    if (options.playlists.isEmpty()) {
        const QByteArray appDataUtf8 = options.appData.toUtf8();
        options.playlists = explicitAppData
            ? QDir(options.appData).filePath(QStringLiteral("Playlists"))
            : rustStringValue(::default_playlists_dir(rustStr(appDataUtf8)));
    }
    app.setWindowIcon(QIcon(QStringLiteral(":/assets/ciacco-mark.png")));

    ShellController shell(options.appData, options.tray);
    using Instance = ShellController::InstanceResult;
    constexpr int startupFailed = 6;
    for (;;) {
        const auto result = shell.claimSingleInstance(options.files, options.legacyAppDataSpelling);
        if (result == Instance::Forwarded)
            return 0;
        if (result == Instance::Primary)
            break;
        const auto problem = result == Instance::Busy
            ? StartupProblem::desktopBusy() : StartupProblem::profileUnavailable();
        if (!problem.retry(options.smoke))
            return startupFailed;
    }

    if (traceStartup && explicitAppData
        && QFileInfo(options.appData).canonicalFilePath().compare(
            QFileInfo(rustStringValue(::default_app_data_dir())).canonicalFilePath(),
            Qt::CaseInsensitive) != 0) {
        traceFile = QDir(options.appData).filePath(QStringLiteral(".qa-startup-timing.log"));
        traceStage("profile_claimed");
    }

    // Never offer onboarding, tray commands or imports without a working core.
    // Keep the desktop claim while retrying; discard each failed bridge first.
    std::unique_ptr<CoreBridge> instance;
    for (;;) {
        instance = std::make_unique<CoreBridge>(options.appData, options.playlists, options.audio,
                                                options.agentApi, options.sync, options.smoke);
        if (instance->ready())
            break;
        const auto problem = instance->bootProblem();
        instance.reset();
        if (!problem.retry(options.smoke))
            return startupFailed;
    }
    traceStage("core_ready");
    CoreBridge &bridge = *instance;
    // Restore explicit consent on normal starts only. The QA preview flag
    // enables this launch without saving consent to the profile.
    if (!options.smoke && !options.routeSmoke)
        bridge.prepareLibraryWatch(options.watchLibrary);
    bridge.setJamLabRequested(options.jamLab && explicitAppData && !options.sync && options.agentApi);
    if (!options.captureDir.isEmpty())
        QDir().mkpath(options.captureDir);

    shell.setCoreBridge(&bridge);
    QObject::connect(&shell, &ShellController::openPathsRequested, &bridge, &CoreBridge::openPaths);
    // Persist pending debounced QML edits before shutdown rejects patchSettings.
    QObject::connect(&app, &QCoreApplication::aboutToQuit, &app, [&shell, &bridge]() {
        shell.flushPendingEdits();
        bridge.shutdown();
    });

    qmlRegisterType<TrackCatalog>("Ciacco.Desktop", 5, 0, "TrackCatalog");
    qmlRegisterType<AlbumListingModel>("Ciacco.Desktop", 5, 0, "AlbumListingModel");
    qmlRegisterType<ArtistListingModel>("Ciacco.Desktop", 5, 0, "ArtistListingModel");
    qmlRegisterType<TrackListingModel>("Ciacco.Desktop", 5, 0, "TrackListingModel");
    qmlRegisterType<SynesthesiaPass>("Ciacco.Desktop", 5, 0, "SynesthesiaPass");

    const auto internetEnabled = [&bridge] {
        return bridge.settings().value(QStringLiteral("internetEnabled"), true).toBool();
    };
    ProfileNetworkPolicy profileNetwork(internetEnabled());
    QObject::connect(&bridge, &CoreBridge::settingsChanged, &profileNetwork, [&] {
        profileNetwork.setEnabled(internetEnabled());
    });
    ProfileNetworkFactory networkFactory(profileNetwork);
    QQmlApplicationEngine engine;
    shell.setQmlEngine(&engine);
    // The shell restores the user's actual bounds before the first show.
    // Presenting eagerly creates a swap chain at Main.qml's fallback size
    // and then resizes it, alongside the full-window effect textures.
    engine.setInitialProperties({{QStringLiteral("visible"), false}});
    engine.setNetworkAccessManagerFactory(&networkFactory);
    engine.rootContext()->setContextProperty(QStringLiteral("core"), &bridge);
    engine.rootContext()->setContextProperty(QStringLiteral("shell"), &shell);
    engine.rootContext()->setContextProperty(QStringLiteral("smokeMode"), options.smoke);
    engine.rootContext()->setContextProperty(QStringLiteral("captureDir"), options.captureDir);
    QObject::connect(
        &engine,
        &QQmlApplicationEngine::objectCreationFailed,
        &app,
        []() { QCoreApplication::exit(-1); },
        Qt::QueuedConnection);
    if (traceStartup) {
        QObject::connect(&engine, &QQmlApplicationEngine::objectCreated, &app,
                         [&app, traceStage](QObject *object, const QUrl &) {
            if (auto *window = qobject_cast<QQuickWindow *>(object)) {
                QObject::connect(window, &QQuickWindow::frameSwapped, &app,
                                 [traceStage] { traceStage("first_frame"); },
                                 Qt::ConnectionType(Qt::QueuedConnection | Qt::SingleShotConnection));
            }
        });
        traceStage("qml_begin");
    }
    engine.loadFromModule(QStringLiteral("Ciacco.Desktop"), QStringLiteral("Main"));
    traceStage("qml_return");
    if (!engine.rootObjects().isEmpty()) {
        shell.attachWindow(engine.rootObjects().constFirst());
        traceStage("shell_attached");
    }

    const bool qaFrameProbe = options.qaFrameCount && explicitAppData
                              && QDir::cleanPath(options.appData).compare(
                                  QDir::cleanPath(rustStringValue(::default_app_data_dir())),
                                  Qt::CaseInsensitive) != 0;
    QTimer::singleShot(350, &app, [&bridge, &engine, options, qaFrameProbe]() {
        if (engine.rootObjects().isEmpty()) {
            return;
        }
        auto *window = qobject_cast<QQuickWindow *>(engine.rootObjects().constFirst());
        if (!window) {
            return;
        }
        if (qaFrameProbe)
            startFrameProbe(window, options.appData, options.qaProbeMs, &bridge);
        bridge.initMediaControls(quint64(window->winId()));
        if (!options.importFolder.isEmpty()) {
            if (bridge.addFolder(options.importFolder)) {
                bridge.scanLibrary(true);
            }
        }
        if (!options.files.isEmpty()) {
            bridge.openPaths(options.files);
        }
    });

    if (options.smoke) {
        QTimer::singleShot(options.routeSmoke ? 300000 : 120000, &app,
                           []() { QCoreApplication::exit(3); });
    }

    const int exitCode = app.exec();
    // Ensure OsMediaControls drops before engine destroys QQuickWindow/HWND.
    bridge.shutdown();
    return exitCode;
}
