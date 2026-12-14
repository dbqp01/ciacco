#include "core_bridge.h"
#include "shell_controller.h"

#include <QDataStream>
#include <QDesktopServices>
#include <QDir>
#include <QFile>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQuickStyle>
#include <QStandardPaths>
#include <QTemporaryDir>
#include <QtQuickTest/quicktest.h>

// This runner never claims the desktop instance or opens a user profile. The
// production QML and bridge run together against a short silent PCM fixture.
class UiSetup final : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QUrl openedFolder READ openedFolder NOTIFY openedFolderChanged)

public:
    QUrl openedFolder() const { return m_openedFolder; }

    // Tests can inspect bytes only for this engine's own silent fixture.
    Q_INVOKABLE QString studioFixtureSidecarHex(bool backup) const
    {
        QFile fixture(m_studioSidecar + (backup ? QStringLiteral(".bak") : QString()));
        return fixture.open(QIODevice::ReadOnly) ? QString::fromLatin1(fixture.readAll().toHex())
                                                : QString();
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

        auto *bridge = new CoreBridge(root.path(), root.filePath(QStringLiteral("Playlists")),
                                      false, false, false, true, engine);
        auto *shell = new ShellController(root.path(), false, engine);
        shell->setCoreBridge(bridge);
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
};

QUICK_TEST_MAIN_WITH_SETUP(ciacco_ui, UiSetup)

#include "quick_main.moc"
