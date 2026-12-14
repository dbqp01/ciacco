#include "shell_controller.h"

#include "core_bridge.h"

#include <QAction>
#include <QApplication>
#include <QCoreApplication>
#include <QCryptographicHash>
#include <QDesktopServices>
#include <QDir>
#include <QFileInfo>
#include <QGuiApplication>
#include <QIcon>
#include <QImage>
#include <QLocalServer>
#include <QLocalSocket>
#include <QMenu>
#include <QProcess>
#include <QQuickWindow>
#include <QRect>
#include <QScreen>
#include <QSettings>
#include <QSystemTrayIcon>
#include <QUrl>
#include <QVariantMap>
#include <QWindow>

#ifdef Q_OS_WIN
#include <windows.h>
#include <dwmapi.h>
#ifndef DWMWA_USE_IMMERSIVE_DARK_MODE
#define DWMWA_USE_IMMERSIVE_DARK_MODE 20
#endif
#ifndef DWMWA_WINDOW_CORNER_PREFERENCE
#define DWMWA_WINDOW_CORNER_PREFERENCE 33
#endif
#ifndef DWMWCP_ROUND
#define DWMWCP_ROUND 2
#endif
#endif

namespace {
constexpr const char *kTrayIcon = ":/assets/ciacco-mark.png";

QRect primaryWorkArea()
{
    if (const auto *screen = QGuiApplication::primaryScreen()) {
        const QRect available = screen->availableGeometry();
        if (available.isValid()) {
            return available;
        }
    }
    return QRect(0, 0, 1536, 864);
}

QRect fitToAvailableScreen(QRect saved)
{
    const auto *centerScreen = QGuiApplication::screenAt(saved.center());
    QRect available = centerScreen ? centerScreen->availableGeometry() : QRect();
    if (!available.isValid()) {
        qint64 bestArea = 0;
        for (const auto *screen : QGuiApplication::screens()) {
            const QRect workArea = screen->availableGeometry();
            const QRect overlap = workArea.intersected(saved);
            const qint64 area = qint64(overlap.width()) * overlap.height();
            if (overlap.isValid() && area > bestArea) {
                bestArea = area;
                available = workArea;
            }
        }
    }

    const bool offScreen = !available.isValid();
    if (offScreen) {
        available = primaryWorkArea();
    }
    saved.setSize(saved.size().boundedTo(available.size()));
    if (offScreen) {
        saved.moveCenter(available.center());
    } else {
        // Account for taskbars, a smaller work area and DPI changes since saving.
        saved.moveTopLeft(QPoint(qBound(available.left(), saved.left(),
                                        available.right() - saved.width() + 1),
                                 qBound(available.top(), saved.top(),
                                        available.bottom() - saved.height() + 1)));
    }
    return saved;
}
}

ShellController::ShellController(const QString &appDataDir, bool startInTray, QObject *parent)
    : QObject(parent)
    , m_appDataDir(appDataDir)
    , m_startInTray(startInTray)
    , m_windowVisible(!startInTray)
    , m_settings(new QSettings(QDir(appDataDir).filePath(QStringLiteral("shell.ini")),
                               QSettings::IniFormat,
                               this))
{
}

ShellController::~ShellController()
{
    saveWindowBounds();
    if (m_server) {
        m_server->close();
    }
    if (m_tray) {
        m_tray->hide();
    }
    delete m_trayMenu;
}

bool ShellController::claimSingleInstance(const QStringList &forwardArguments)
{
    const QByteArray digest =
        QCryptographicHash::hash(m_appDataDir.toUtf8(), QCryptographicHash::Sha1).toHex();
    const QString serverName = QStringLiteral("ciacco-desktop-") + QString::fromLatin1(digest.left(24));

    QLocalSocket probe;
    probe.connectToServer(serverName);
    if (probe.waitForConnected(250)) {
        QByteArray payload;
        for (const QString &argument : forwardArguments) {
            payload += argument.toUtf8();
            payload += '\n';
        }
        probe.write(payload);
        probe.waitForBytesWritten(1000);
        probe.disconnectFromServer();
        return false;
    }

    QLocalServer::removeServer(serverName);
    m_server = new QLocalServer(this);
    m_server->setSocketOptions(QLocalServer::UserAccessOption);
    if (!m_server->listen(serverName)) {
        qWarning("Ciacco: single-instance server unavailable: %s",
                 qPrintable(m_server->errorString()));
        return true;
    }
    connect(m_server, &QLocalServer::newConnection, this, &ShellController::handleServerConnection);
    return true;
}

void ShellController::setCoreBridge(CoreBridge *bridge)
{
    m_bridge = bridge;
    if (!m_bridge) {
        return;
    }
    connect(m_bridge, &CoreBridge::playerChanged, this, &ShellController::updateTrayState);
    createTray();
    updateTrayState();
}

void ShellController::handleServerConnection()
{
    while (m_server && m_server->hasPendingConnections()) {
        QLocalSocket *socket = m_server->nextPendingConnection();
        if (!socket) {
            continue;
        }
        socket->waitForReadyRead(200);
        const QByteArray payload = socket->readAll();
        QStringList paths;
        for (const QByteArray &line : payload.split('\n')) {
            const QString candidate = QString::fromUtf8(line).trimmed();
            if (!candidate.isEmpty() && QFileInfo(candidate).isFile()) {
                paths.append(QFileInfo(candidate).absoluteFilePath());
            }
        }
        if (!paths.isEmpty()) {
            emit openPathsRequested(paths);
        }
        showWindow();
        socket->disconnectFromServer();
        socket->deleteLater();
    }
}

void ShellController::attachWindow(QObject *object)
{
    auto *window = qobject_cast<QQuickWindow *>(object);
    if (!window || m_window == window) {
        return;
    }
    m_window = window;
    window->setIcon(QIcon(QString::fromLatin1(kTrayIcon)));
#ifdef Q_OS_WIN
    if (HWND hwnd = reinterpret_cast<HWND>(window->winId())) {
        const DWORD round = DWMWCP_ROUND;
        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round, sizeof(round));
        const BOOL darkMode = TRUE;
        DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &darkMode, sizeof(darkMode));
    }
#endif
    restoreWindowBounds();
    connect(window, &QWindow::visibleChanged, this, [this, window]() {
        updateVisibleState(window->isVisible());
    });
    connect(window, &QObject::destroyed, this, [this]() {
        m_window = nullptr;
        updateVisibleState(false);
    });
    if (m_startInTray && m_tray) {
        hideToTray();
    } else {
        showWindow();
    }
}

void ShellController::createTray()
{
    if (m_tray || !QSystemTrayIcon::isSystemTrayAvailable()) {
        if (!m_tray && m_startInTray) {
            m_windowVisible = true;
            emit windowVisibleChanged();
        }
        return;
    }

    m_tray = new QSystemTrayIcon(QIcon(QString::fromLatin1(kTrayIcon)), this);
    m_tray->setToolTip(QStringLiteral("Ciacco"));

    m_trayMenu = new QMenu();
    QAction *showAction = m_trayMenu->addAction(QStringLiteral("Abrir Ciacco"));
    connect(showAction, &QAction::triggered, this, &ShellController::showWindow);

    m_trayMenu->addSeparator();
    m_playAction = m_trayMenu->addAction(QStringLiteral("Reproducir / Pausar"));
    connect(m_playAction, &QAction::triggered, this, [this]() {
        if (m_bridge) {
            m_bridge->command(QVariantMap { { QStringLiteral("kind"), QStringLiteral("toggle") } });
        }
    });
    QAction *nextAction = m_trayMenu->addAction(QStringLiteral("Siguiente"));
    connect(nextAction, &QAction::triggered, this, [this]() {
        if (m_bridge) {
            m_bridge->command(QVariantMap { { QStringLiteral("kind"), QStringLiteral("next") } });
        }
    });

    m_trayMenu->addSeparator();
    QAction *quitAction = m_trayMenu->addAction(QStringLiteral("Salir de Ciacco"));
    connect(quitAction, &QAction::triggered, this, &ShellController::quit);

    m_tray->setContextMenu(m_trayMenu);
    connect(m_tray, &QSystemTrayIcon::activated, this,
            [this](QSystemTrayIcon::ActivationReason reason) {
                if (reason == QSystemTrayIcon::Trigger || reason == QSystemTrayIcon::DoubleClick) {
                    if (m_windowVisible) {
                        hideToTray();
                    } else {
                        showWindow();
                    }
                } else if (reason == QSystemTrayIcon::MiddleClick && m_bridge) {
                    m_bridge->command(
                        QVariantMap { { QStringLiteral("kind"), QStringLiteral("toggle") } });
                }
            });
    m_tray->show();
}

void ShellController::updateTrayState()
{
    if (!m_tray || !m_bridge) {
        return;
    }
    const QVariantMap player = m_bridge->player();
    const bool playing = player.value(QStringLiteral("playing")).toBool()
        && !player.value(QStringLiteral("paused")).toBool();
    if (m_playAction) {
        m_playAction->setText(playing ? QStringLiteral("Pausar") : QStringLiteral("Reproducir"));
    }
    const QString title = player.value(QStringLiteral("title")).toString();
    const QString artist = player.value(QStringLiteral("artist")).toString();
    if (title.isEmpty()) {
        m_tray->setToolTip(QStringLiteral("Ciacco"));
    } else if (artist.isEmpty()) {
        m_tray->setToolTip(QStringLiteral("Ciacco — %1").arg(title));
    } else {
        m_tray->setToolTip(QStringLiteral("Ciacco — %1 · %2").arg(title, artist));
    }
}

void ShellController::showWindow()
{
    if (!m_window) {
        m_windowVisible = true;
        emit windowVisibleChanged();
        return;
    }
    if (m_window->visibility() == QWindow::Minimized) {
        m_window->showNormal();
    } else {
        m_window->show();
    }
    m_window->raise();
    m_window->requestActivate();
    updateVisibleState(true);
}

void ShellController::hideToTray()
{
    if (!m_window) {
        return;
    }
    saveWindowBounds();
    if (!m_tray) {
        m_window->showMinimized();
        return;
    }
    m_window->hide();
    updateVisibleState(false);
    static bool hinted = false;
    if (!hinted) {
        hinted = true;
        m_tray->showMessage(QStringLiteral("Ciacco sigue en la bandeja"),
                            QStringLiteral("Usa el icono de la bandeja para volver a abrir la app."),
                            QSystemTrayIcon::Information,
                            4500);
    }
}

void ShellController::minimize()
{
    if (m_window) {
        m_window->showMinimized();
    }
}

void ShellController::toggleMaximize()
{
    if (!m_window) {
        return;
    }
    if (m_window->visibility() == QWindow::Maximized) {
        m_window->showNormal();
    } else {
        m_window->showMaximized();
    }
}

void ShellController::quit()
{
    if (m_quitting) {
        return;
    }
    m_quitting = true;
    emit quittingChanged();
    saveWindowBounds();
    if (m_tray) {
        m_tray->hide();
    }
    QCoreApplication::quit();
}

void ShellController::updateVisibleState(bool visible)
{
    if (m_windowVisible == visible) {
        return;
    }
    m_windowVisible = visible;
    emit windowVisibleChanged();
}

bool ShellController::captureWindow(QObject *object, const QString &path)
{
    auto *window = qobject_cast<QQuickWindow *>(object);
    if (!window || path.isEmpty()) {
        return false;
    }
    const QImage image = window->grabWindow();
    if (image.isNull()) {
        return false;
    }
    const QFileInfo info(path);
    if (!QDir().mkpath(info.absolutePath())) {
        return false;
    }
    return image.save(path);
}

void ShellController::openExternal(const QString &pathOrUrl)
{
    const QFileInfo local(pathOrUrl);
    if (local.exists()) {
        QDesktopServices::openUrl(QUrl::fromLocalFile(local.absoluteFilePath()));
        return;
    }
    QDesktopServices::openUrl(QUrl::fromUserInput(pathOrUrl));
}

QString ShellController::localFolderPath(const QUrl &url) const
{
    // FolderDialog provides a URL, not a native path. Let Qt decode it once:
    // slicing "file:///" corrupts Unix roots, UNC shares and literal % escapes.
    if (!url.isLocalFile())
        return {};
    const QString path = url.toLocalFile();
    return QDir::isAbsolutePath(path) ? QDir::toNativeSeparators(path) : QString();
}

bool ShellController::revealPath(const QString &path)
{
    const QFileInfo info(path);
    if (path.isEmpty() || !info.exists())
        return false;
    if (info.isDir())
        return QDesktopServices::openUrl(QUrl::fromLocalFile(info.absoluteFilePath()));
#ifdef Q_OS_WIN
    return QProcess::startDetached(QStringLiteral("explorer.exe"),
                                   { QStringLiteral("/select,"), QDir::toNativeSeparators(info.absoluteFilePath()) });
#else
    return QDesktopServices::openUrl(QUrl::fromLocalFile(info.absolutePath()));
#endif
}

void ShellController::notify(const QString &title, const QString &message)
{
    if (m_tray) {
        m_tray->showMessage(title, message, QSystemTrayIcon::Information, 4000);
    }
}

QVariantMap ShellController::loadBounds(const QString &key) const
{
    m_settings->beginGroup(QStringLiteral("bounds/%1").arg(key));
    const bool hasX = m_settings->contains(QStringLiteral("x"));
    const QVariantMap bounds {
        { QStringLiteral("x"), m_settings->value(QStringLiteral("x")).toInt() },
        { QStringLiteral("y"), m_settings->value(QStringLiteral("y")).toInt() },
        { QStringLiteral("width"), m_settings->value(QStringLiteral("width")).toInt() },
        { QStringLiteral("height"), m_settings->value(QStringLiteral("height")).toInt() },
    };
    m_settings->endGroup();
    if (!hasX || bounds.value(QStringLiteral("width")).toInt() <= 0
        || bounds.value(QStringLiteral("height")).toInt() <= 0) {
        return {};
    }
    const QRect fitted = fitToAvailableScreen(QRect(
        bounds.value(QStringLiteral("x")).toInt(),
        bounds.value(QStringLiteral("y")).toInt(),
        bounds.value(QStringLiteral("width")).toInt(),
        bounds.value(QStringLiteral("height")).toInt()));
    return {
        { QStringLiteral("x"), fitted.x() },
        { QStringLiteral("y"), fitted.y() },
        { QStringLiteral("width"), fitted.width() },
        { QStringLiteral("height"), fitted.height() },
    };
}

void ShellController::saveBounds(const QString &key, int x, int y, int width, int height)
{
    if (width <= 0 || height <= 0) {
        return;
    }
    m_settings->beginGroup(QStringLiteral("bounds/%1").arg(key));
    m_settings->setValue(QStringLiteral("x"), x);
    m_settings->setValue(QStringLiteral("y"), y);
    m_settings->setValue(QStringLiteral("width"), width);
    m_settings->setValue(QStringLiteral("height"), height);
    m_settings->endGroup();
}

void ShellController::saveWindowBounds()
{
    if (!m_window || m_window->visibility() == QWindow::Minimized
        || m_window->visibility() == QWindow::Maximized
        || m_window->visibility() == QWindow::FullScreen) {
        return;
    }
    const QRect geometry = m_window->geometry();
    saveBounds(QStringLiteral("main"), geometry.x(), geometry.y(), geometry.width(), geometry.height());
}

void ShellController::restoreWindowBounds()
{
    if (!m_window) {
        return;
    }
    const QVariantMap bounds = loadBounds(QStringLiteral("main"));
    QRect geometry;
    if (!bounds.isEmpty()) {
        geometry = QRect(bounds.value(QStringLiteral("x")).toInt(),
                         bounds.value(QStringLiteral("y")).toInt(),
                         bounds.value(QStringLiteral("width")).toInt(),
                         bounds.value(QStringLiteral("height")).toInt());
    } else {
        const QRect available = primaryWorkArea();
        geometry.setSize(QSize(1536, 864).boundedTo(available.size()));
        geometry.moveCenter(available.center());
    }
    m_window->setGeometry(geometry);
}
