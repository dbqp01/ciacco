#include <QApplication>
#include <QDir>
#include <QFileInfo>
#include <QGuiApplication>
#include <QIcon>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickStyle>
#include <QQuickWindow>
#include <QStandardPaths>
#include <QStyleHints>
#include <QTimer>

#include <memory>

#include "core_bridge.h"
#include "desktop-ffi/src/lib.rs.h"
#include "shell_controller.h"
#include "synesthesia_pass.h"
#include "startup_problem.h"

namespace {

struct Options {
    QString appData;
    QString playlists;
    QString captureDir;
    QString importFolder;
    QStringList files;
    bool tray = false;
    bool smoke = false;
    bool audio = true;
    bool agentApi = true;
    bool sync = true;
};

Options parseArguments(const QStringList &arguments)
{
    Options options;
    for (int i = 1; i < arguments.size(); ++i) {
        const QString argument = arguments.at(i);
        const bool hasNext = i + 1 < arguments.size();
        if (argument == QStringLiteral("--app-data") && hasNext) {
            options.appData = QFileInfo(arguments.at(++i)).absoluteFilePath();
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

} // namespace

int main(int argc, char *argv[])
{
    QGuiApplication::setHighDpiScaleFactorRoundingPolicy(
        Qt::HighDpiScaleFactorRoundingPolicy::PassThrough);

    QApplication app(argc, argv);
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
        const auto result = shell.claimSingleInstance(options.files);
        if (result == Instance::Forwarded)
            return 0;
        if (result == Instance::Primary)
            break;
        const auto problem = result == Instance::Busy
            ? StartupProblem::desktopBusy() : StartupProblem::profileUnavailable();
        if (!problem.retry(options.smoke))
            return startupFailed;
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
    CoreBridge &bridge = *instance;
    if (!options.captureDir.isEmpty())
        QDir().mkpath(options.captureDir);

    shell.setCoreBridge(&bridge);
    QObject::connect(&shell, &ShellController::openPathsRequested, &bridge, &CoreBridge::openPaths);

    qmlRegisterType<SynesthesiaPass>("Ciacco.Desktop", 5, 0, "SynesthesiaPass");

    QQmlApplicationEngine engine;
    bridge.installListeningCoverProvider(engine);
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
    engine.loadFromModule(QStringLiteral("Ciacco.Desktop"), QStringLiteral("Main"));

    QTimer::singleShot(350, &app, [&bridge, &shell, &engine, options]() {
        if (engine.rootObjects().isEmpty()) {
            return;
        }
        auto *window = qobject_cast<QQuickWindow *>(engine.rootObjects().constFirst());
        if (!window) {
            return;
        }
        shell.attachWindow(window);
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
        QTimer::singleShot(120000, &app, []() { QCoreApplication::exit(3); });
    }

    return app.exec();
}
