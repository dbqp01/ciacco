#pragma once

#include <QByteArray>
#include <QObject>
#include <QPointer>
#include <QScreen>
#include <QUrl>
#include <QVariantMap>

#include <memory>

class QAction;
class QLocalServer;
class QLockFile;
class QMenu;
class QQmlEngine;
class QQuickWindow;
class QSettings;
class QSystemTrayIcon;
class QTimer;
class CoreBridge;

/// Native Windows shell concerns that QML cannot own: tray icon, single-instance
/// forwarding, persisted window bounds, native dialogs and screenshot capture.
class ShellController final : public QObject
{
    Q_OBJECT
    Q_PROPERTY(bool windowVisible READ windowVisible NOTIFY windowVisibleChanged)
    Q_PROPERTY(bool quitting READ quitting NOTIFY quittingChanged)
    Q_PROPERTY(bool startInTray READ startInTray CONSTANT)
    Q_PROPERTY(QString appDataDir READ appDataDir CONSTANT)
    Q_PROPERTY(QScreen *mainScreen READ mainScreen NOTIFY mainScreenChanged)

public:
    ShellController(const QString &appDataDir, bool startInTray, QObject *parent = nullptr);
    ~ShellController() override;

    bool windowVisible() const { return m_windowVisible; }
    bool quitting() const { return m_quitting; }
    bool startInTray() const { return m_startInTray; }
    QString appDataDir() const { return m_appDataDir; }
    QScreen *mainScreen() const;

    enum class InstanceResult { Primary, Forwarded, Busy, Unavailable };
    InstanceResult claimSingleInstance(const QStringList &forwardArguments,
                                       const QString &legacyAppDataSpelling = {});
    void setCoreBridge(CoreBridge *bridge);
    void setQmlEngine(QQmlEngine *engine);

    Q_INVOKABLE void attachWindow(QObject *window);
    // The native desktop keyboard policy is installed on the real window.
    // Isolated component tests may explicitly attach it to their test window.
    Q_INVOKABLE void setDesktopKeyboardWindow(QObject *window);
    Q_INVOKABLE void showWindow();
    Q_INVOKABLE void hideToTray();
    Q_INVOKABLE void minimize();
    Q_INVOKABLE void toggleMaximize();
    Q_INVOKABLE void quit();
    // Persist pending debounced QML edits before CoreBridge shuts down.
    Q_INVOKABLE void flushPendingEdits();
    Q_INVOKABLE bool captureWindow(QObject *window, const QString &path);
    // QA only: ask Windows to decommit free heap pages and trim the working set.
    Q_INVOKABLE void qaTrimHeap();
    Q_INVOKABLE void openExternal(const QString &pathOrUrl);
    Q_INVOKABLE QString localFolderPath(const QUrl &url) const;
    Q_INVOKABLE QUrl localFolderUrl(const QString &input) const;
    Q_INVOKABLE bool revealPath(const QString &path);
    Q_INVOKABLE void notify(const QString &title, const QString &message);
    Q_INVOKABLE QVariantMap loadBounds(const QString &key) const;
    Q_INVOKABLE void saveBounds(const QString &key, int x, int y, int width, int height);

signals:
    void mainScreenChanged();
    void windowVisibleChanged();
    void quittingChanged();
    void openPathsRequested(const QStringList &paths);

protected:
    bool eventFilter(QObject *watched, QEvent *event) override;

private:
    void createTray();
    void updateTrayState();
    void saveWindowBounds();
    void restoreWindowBounds();
    void handleServerConnection();
    void processForwardedPayload(const QByteArray &payload);
    void updateVisibleState(bool visible);
    void scheduleResourceRelease();
    void releaseHiddenResources();
    bool isWindowHiddenOrMinimized() const;

    QString m_appDataDir;
    bool m_startInTray = false;
    bool m_windowVisible = true;
    bool m_quitting = false;
    bool m_resourcesReleased = false;
    QPointer<QQuickWindow> m_window;
    QPointer<QQuickWindow> m_keyboardWindow;
    QPointer<QQmlEngine> m_qmlEngine;
    QPointer<CoreBridge> m_bridge;
    QTimer *m_releaseTimer = nullptr;
    QSystemTrayIcon *m_tray = nullptr;
    QMenu *m_trayMenu = nullptr;
    QAction *m_playAction = nullptr;
    std::unique_ptr<QLockFile> m_instanceLock;
    QLocalServer *m_server = nullptr;
    QStringList m_pendingPaths;
    bool m_pendingActivation = false;
    QSettings *m_settings = nullptr;
};
