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
#include <QLockFile>
#include <QMenu>
#include <QPixmapCache>
#include <QProcess>
#include <QQmlEngine>
#include <QQuickItem>
#include <QQuickWindow>
#include <QKeyEvent>
#include <QRect>
#include <QScreen>
#include <QSettings>
#include <QSystemTrayIcon>
#include <QTimer>
#include <QUrl>
#include <QVariantMap>
#include <QWindow>

#include <optional>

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

QRect fitToAvailableScreen(QRect saved, QSize minimum = {})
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
    saved.setSize(saved.size().expandedTo(minimum).boundedTo(available.size()));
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
    , m_releaseTimer(new QTimer(this))
{
    m_releaseTimer->setSingleShot(true);
    m_releaseTimer->setInterval(4000);
    connect(m_releaseTimer, &QTimer::timeout, this, &ShellController::releaseHiddenResources);
}

ShellController::~ShellController()
{
    if (m_releaseTimer)
        m_releaseTimer->stop();
    setDesktopKeyboardWindow(nullptr);
    saveWindowBounds();
    if (m_instanceLock)
        m_settings->sync();
    if (m_server) {
        m_server->close();
    }
    if (m_tray) {
        m_tray->hide();
    }
    delete m_trayMenu;
}

ShellController::InstanceResult ShellController::claimSingleInstance(
    const QStringList &forwardArguments, const QString &legacyAppDataSpelling)
{
    if (m_instanceLock)
        return InstanceResult::Primary;
    if (m_appDataDir.isEmpty() || !QDir().mkpath(m_appDataDir))
        return InstanceResult::Unavailable;

    const QString canonical = QFileInfo(m_appDataDir).canonicalFilePath();
    if (canonical.isEmpty())
        return InstanceResult::Unavailable;

    QString key = QDir::cleanPath(canonical);
#ifdef Q_OS_WIN
    key = key.toCaseFolded();
#endif
    auto serverName = [](const QString &path) {
        const auto digest = QCryptographicHash::hash(path.toUtf8(), QCryptographicHash::Sha1).toHex();
        return QStringLiteral("ciacco-desktop-") + QString::fromLatin1(digest.left(24));
    };
    const QString name = serverName(key);
    // Older Qt builds hashed the input spelling verbatim, including Windows
    // slashes. Try that endpoint too, but only bind the canonical one.
    QStringList candidates { name, serverName(QDir::toNativeSeparators(canonical)) };
    if (QDir::isAbsolutePath(m_appDataDir))
        candidates.append(serverName(m_appDataDir));
    // QFileInfo normalizes the CLI option before boot. Retain the original
    // spelling only as a legacy handoff candidate for the very same profile.
    if (legacyAppDataSpelling != m_appDataDir && QDir::isAbsolutePath(legacyAppDataSpelling)) {
        const QString legacyCanonical = QFileInfo(legacyAppDataSpelling).canonicalFilePath();
#ifdef Q_OS_WIN
        const bool sameProfile = legacyCanonical.compare(canonical, Qt::CaseInsensitive) == 0;
#else
        const bool sameProfile = legacyCanonical == canonical;
#endif
        if (sameProfile)
            candidates.append(serverName(legacyAppDataSpelling));
    }
    candidates.removeDuplicates();

    auto forward = [&]() -> std::optional<InstanceResult> {
        for (const QString &candidate : candidates) {
            QLocalSocket socket;
            socket.connectToServer(candidate);
            if (!socket.waitForConnected(250))
                continue;
            // An empty invocation is still a request to restore the window.
            const QByteArray payload = forwardArguments.join(QLatin1Char('\n')).toUtf8() + '\n';
            if (socket.write(payload) != payload.size())
                return InstanceResult::Busy;
            while (socket.bytesToWrite() > 0) {
                if (!socket.waitForBytesWritten(1000))
                    return InstanceResult::Busy;
            }
            socket.disconnectFromServer();
            return InstanceResult::Forwarded;
        }
        return std::nullopt;
    };

    if (const auto result = forward())
        return *result;

    // On Windows multiple named pipe servers can listen on the same name.
    // The lock, not a failed probe, elects the only desktop allowed to boot.
    auto lock = std::make_unique<QLockFile>(
        QDir(canonical).filePath(QStringLiteral(".ciacco-desktop-v5.lock")));
    lock->setStaleLockTime(0);
    if (!lock->tryLock(350)) {
        if (lock->error() != QLockFile::LockFailedError)
            return InstanceResult::Unavailable;
        // A simultaneous launch may have claimed the lock just before listen().
        return forward().value_or(InstanceResult::Busy);
    }

    auto server = std::make_unique<QLocalServer>(this);
    server->setSocketOptions(QLocalServer::UserAccessOption);
    if (!server->listen(name))
        return forward().value_or(InstanceResult::Unavailable);

    m_instanceLock = std::move(lock);
    m_server = server.release();
    connect(m_server, &QLocalServer::newConnection, this, &ShellController::handleServerConnection);
    return InstanceResult::Primary;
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

void ShellController::setQmlEngine(QQmlEngine *engine)
{
    m_qmlEngine = engine;
}

void ShellController::handleServerConnection()
{
    // Newline-joined payloads are a byte stream: accumulate each connection
    // asynchronously until the sender disconnects (EOF) or the deadline fires.
    // A trailing newline cannot delimit the end because it also separates
    // paths. Nothing here may block the GUI event loop.
    constexpr int kReadDeadlineMs = 3000;
    constexpr qint64 kMaxPayloadBytes = 8 * 1024 * 1024;
    while (m_server && m_server->hasPendingConnections()) {
        QLocalSocket *socket = m_server->nextPendingConnection();
        if (!socket)
            continue;

        struct Forwarded {
            QByteArray payload;
            qint64 bytesRead = 0;
            bool overflowed = false;
            bool finished = false;
        };
        auto state = std::make_shared<Forwarded>();
        auto *timer = new QTimer(socket);
        timer->setSingleShot(true);

        auto drain = [socket, state, kMaxPayloadBytes]() {
            const QByteArray chunk = socket->readAll();
            state->bytesRead += chunk.size();
            if (state->bytesRead > kMaxPayloadBytes) {
                state->overflowed = true;
                state->payload.clear();
            } else {
                state->payload.append(chunk);
            }
        };
        auto finish = [this, socket, timer, state](bool deliver) {
            if (state->finished)
                return;
            state->finished = true;
            timer->stop();
            socket->disconnect(this);
            socket->disconnectFromServer();
            socket->deleteLater();
            if (!deliver || state->overflowed)
                return;
            processForwardedPayload(state->payload);
            state->payload.clear();
        };

        connect(socket, &QLocalSocket::readyRead, this, [drain, finish, state]() {
            if (state->finished)
                return;
            drain();
            if (state->overflowed)
                finish(false);
        });
        connect(socket, &QLocalSocket::disconnected, this, [drain, finish, state]() {
            if (state->finished)
                return;
            // Read everything still buffered before treating EOF as the end.
            drain();
            finish(!state->overflowed);
        });
        connect(timer, &QTimer::timeout, this, [finish]() { finish(true); });

        timer->start(kReadDeadlineMs);
        drain();
        if (state->overflowed)
            finish(false);
        else if (socket->state() == QLocalSocket::UnconnectedState)
            finish(true);
    }
}

void ShellController::processForwardedPayload(const QByteArray &payload)
{
    QStringList paths;
    for (const QByteArray &line : payload.split('\n')) {
        const QString candidate = QString::fromUtf8(line).trimmed();
        if (!candidate.isEmpty() && QFileInfo(candidate).isFile()) {
            paths.append(QFileInfo(candidate).absoluteFilePath());
        }
    }
    if (!m_window) {
        // Recovery runs before QML exists. Keep dropped/opened files until
        // retry succeeds, and bring the actionable dialog to the front.
        m_pendingActivation = true;
        m_pendingPaths.append(paths);
        if (auto *dialog = QApplication::activeModalWidget()) {
            dialog->raise();
            dialog->activateWindow();
        }
    } else {
        if (!paths.isEmpty())
            emit openPathsRequested(paths);
        showWindow();
    }
}

void ShellController::setDesktopKeyboardWindow(QObject *object)
{
    if (qApp) qApp->removeEventFilter(this);
    m_keyboardWindow = qobject_cast<QQuickWindow *>(object);
    if (qApp && m_keyboardWindow) qApp->installEventFilter(this);
}

bool ShellController::eventFilter(QObject *watched, QEvent *event)
{
    if (!m_keyboardWindow || (event->type() != QEvent::ShortcutOverride
            && event->type() != QEvent::KeyPress && event->type() != QEvent::KeyRelease))
        return QObject::eventFilter(watched, event);
    auto *window = qobject_cast<QQuickWindow *>(watched);
    if (!window) {
        if (auto *item = qobject_cast<QQuickItem *>(watched)) window = item->window();
    }
    if (window != m_keyboardWindow) return QObject::eventFilter(watched, event);

    auto *key = static_cast<QKeyEvent *>(event);
    // Tab and Shift+Tab are inert in Ciacco. Do not affect OS shortcuts such
    // as Alt+Tab or native dialogs, and do not start Qt focus traversal.
    const bool tab = (key->key() == Qt::Key_Tab || key->key() == Qt::Key_Backtab)
        && !(key->modifiers() & (Qt::ControlModifier | Qt::AltModifier | Qt::MetaModifier));
    const bool space = key->key() == Qt::Key_Space && key->modifiers() == Qt::NoModifier
        && window->property("desktopSpaceTransport").toBool();
    if (!tab && !space) return QObject::eventFilter(watched, event);
    event->accept();
    if (space && event->type() == QEvent::KeyPress && !key->isAutoRepeat())
        QMetaObject::invokeMethod(window, "desktopTogglePlayback", Qt::DirectConnection);
    return true;
}

QScreen *ShellController::mainScreen() const
{
    return m_window && m_window->screen() ? m_window->screen() : QGuiApplication::primaryScreen();
}

void ShellController::attachWindow(QObject *object)
{
    auto *window = qobject_cast<QQuickWindow *>(object);
    if (!window || m_window == window) {
        return;
    }
    m_window = window;
    connect(window, &QWindow::screenChanged, this, &ShellController::mainScreenChanged);
    emit mainScreenChanged();
    setDesktopKeyboardWindow(window);
    window->setIcon(QIcon(QString::fromLatin1(kTrayIcon)));
#ifdef Q_OS_WIN
    if (HWND hwnd = reinterpret_cast<HWND>(window->winId())) {
        const auto updateFrame = [window]() {
            const HWND native = reinterpret_cast<HWND>(window->winId());
            const bool expanded = window->windowState() == Qt::WindowMaximized;
            const DWORD corner = expanded ? 1u /* DWMWCP_DONOTROUND */ : DWMWCP_ROUND;
            constexpr DWORD dwmBorderColor = 34;
            const DWORD border = expanded ? 0xFFFFFFFEu /* NONE */ : 0xFFFFFFFFu /* DEFAULT */;
            DwmSetWindowAttribute(native, DWMWA_WINDOW_CORNER_PREFERENCE, &corner, sizeof(corner));
            DwmSetWindowAttribute(native, dwmBorderColor, &border, sizeof(border));
        };
        connect(window, &QWindow::windowStateChanged, this, updateFrame);
        updateFrame();
        const BOOL darkMode = TRUE;
        DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &darkMode, sizeof(darkMode));
    }
#endif
    restoreWindowBounds();
    connect(window, &QWindow::visibleChanged, this, [this, window]() {
        updateVisibleState(window->isVisible());
        scheduleResourceRelease();
    });
    connect(window, &QWindow::windowStateChanged, this, [this]() {
        scheduleResourceRelease();
    });
    connect(window, &QObject::destroyed, this, [this]() {
        if (m_releaseTimer)
            m_releaseTimer->stop();
        m_resourcesReleased = false;
        m_window = nullptr;
        updateVisibleState(false);
    });
    if (m_startInTray && m_tray && !m_pendingActivation)
        hideToTray();
    else
        showWindow();
    m_pendingActivation = false;
    if (!m_pendingPaths.isEmpty()) {
        const QStringList paths = m_pendingPaths;
        m_pendingPaths.clear();
        QTimer::singleShot(0, this, [this, paths]() { emit openPathsRequested(paths); });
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

void ShellController::flushPendingEdits()
{
    for (QWindow *window : QGuiApplication::topLevelWindows()) {
        const auto loaders = window->findChildren<QObject *>(QStringLiteral("eqDrawer"));
        for (QObject *loader : loaders) {
            if (QObject *view = loader->property("item").value<QObject *>())
                QMetaObject::invokeMethod(view, "flushEq", Qt::DirectConnection);
        }
    }
}

void ShellController::quit()
{
    if (m_quitting) {
        return;
    }
    m_quitting = true;
    if (m_releaseTimer)
        m_releaseTimer->stop();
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

bool ShellController::isWindowHiddenOrMinimized() const
{
    return !m_window || !m_window->isVisible() || (m_window->windowStates() & Qt::WindowMinimized);
}

void ShellController::scheduleResourceRelease()
{
    if (!m_releaseTimer) {
        return;
    }
    if (m_quitting || !m_window) {
        m_releaseTimer->stop();
        return;
    }
    if (isWindowHiddenOrMinimized()) {
        // Debounce so brief minimizes or Alt-Tab never flush warm caches.
        if (!m_releaseTimer->isActive()) {
            m_releaseTimer->start();
        }
        return;
    }
    m_releaseTimer->stop();
    if (m_resourcesReleased) {
        m_resourcesReleased = false;
        m_window->update();
    }
}

void ShellController::releaseHiddenResources()
{
    if (m_quitting || !m_window || !isWindowHiddenOrMinimized()) {
        return;
    }
    m_resourcesReleased = true;
    QPixmapCache::clear();
    m_window->releaseResources();
    if (QQmlEngine *engine = m_qmlEngine ? m_qmlEngine.data() : qmlEngine(m_window)) {
        engine->collectGarbage();
    }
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

void ShellController::qaTrimHeap()
{
#ifdef Q_OS_WIN
    HeapCompact(GetProcessHeap(), 0);
    SetProcessWorkingSetSize(GetCurrentProcess(), static_cast<SIZE_T>(-1),
                             static_cast<SIZE_T>(-1));
#endif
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

QUrl ShellController::localFolderUrl(const QString &input) const
{
    // The manual field accepts a native, absolute directory, never a URL.
    // In particular, do not resolve relative paths against Ciacco's cwd or
    // probe a network share while validating text. The picker still supports UNC.
    const QString path = QDir::fromNativeSeparators(input.trimmed());
    if (!QDir::isAbsolutePath(path) || path.startsWith(QLatin1Char(':'))
        || path.startsWith(QStringLiteral("//")))
        return {};
#ifdef Q_OS_WIN
    if (path.size() < 3 || !path.at(0).isLetter() || path.at(1) != QLatin1Char(':')
        || path.at(2) != QLatin1Char('/'))
        return {};
#endif
    const QFileInfo info(path);
    if (!info.isDir())
        return {};
    // Encode literal # and % exactly once, like the native FolderDialog.
    return QUrl::fromLocalFile(info.absoluteFilePath());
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
    // Restore using the destination monitor's minimum. Otherwise Windows can
    // grow a saved compact rectangle past the taskbar after it was positioned.
    if (auto *target = QGuiApplication::screenAt(geometry.center()); target && target != m_window->screen())
        m_window->setScreen(target);
    m_window->setGeometry(fitToAvailableScreen(geometry, m_window->minimumSize()));
}
