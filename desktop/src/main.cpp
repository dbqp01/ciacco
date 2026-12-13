#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>

#include "desktop-ffi/src/lib.rs.h"

int main(int argc, char *argv[])
{
    QGuiApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("Ciacco"));
    app.setApplicationVersion(QStringLiteral("5.0.0"));

    const rust::String rustVer = core_version();
    const QString coreVersion = QString::fromUtf8(rustVer.data(), int(rustVer.size()));

    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty(QStringLiteral("ciaccoCoreVersion"), coreVersion);
    QObject::connect(
        &engine,
        &QQmlApplicationEngine::objectCreationFailed,
        &app,
        []() { QCoreApplication::exit(-1); },
        Qt::QueuedConnection
    );
    engine.loadFromModule("Ciacco.Desktop", "Main");

    return app.exec();
}
