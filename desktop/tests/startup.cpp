#include "startup_problem.h"

#include <QApplication>
#include <QCryptographicHash>
#include <QDir>
#include <QFile>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLocalServer>
#include <QLocalSocket>
#include <QLockFile>
#include <QMessageBox>
#include <QProcess>
#include <QPushButton>
#include <QTcpServer>
#include <QTemporaryDir>
#include <QTimer>
#include <QtTest>

// Exercise the deployed application's entry point, not a mock of boot_core.
// Every launch is offscreen, silent, and confined to a temporary profile.
class StartupTest final : public QObject
{
    Q_OBJECT

    static QStringList arguments(const QString &profile, const QString &captures)
    {
        return { "--app-data", profile, "--playlists", profile + "/Playlists",
                 "--capture-dir", captures, "--smoke", "--no-audio", "--no-sync" };
    }

    static void writeFixture(const QString &path, const QByteArray &bytes)
    {
        QFile file(path);
        QVERIFY(file.open(QIODevice::WriteOnly | QIODevice::NewOnly));
        QCOMPARE(file.write(bytes), bytes.size());
    }

    static void checkBlocked(const QTemporaryDir &temp, const QStringList &extra = {})
    {
        const QString captures = temp.filePath("blocked");
        QProcess app;
        app.start(CIACCO_EXECUTABLE, arguments(temp.path(), captures) + extra);
        QVERIFY(app.waitForFinished(15000));
        QCOMPARE(app.exitStatus(), QProcess::NormalExit);
        QCOMPARE(app.exitCode(), 6);
        QVERIFY(!app.readAllStandardError().contains(temp.path().toUtf8()));
        for (const auto &item : { "blocked", "Playlists", "ciacco-v5.db",
                                  "v5-settings.json", "shell.ini", "Cache" })
            QVERIFY2(!QFile::exists(temp.filePath(item)), item);
    }

private slots:
    void initTestCase()
    {
        QApplication::setQuitOnLastWindowClosed(false);
        QCoreApplication::setAttribute(Qt::AA_DontUseNativeDialogs);
        qputenv("QT_QPA_PLATFORM", "offscreen");
        qputenv("QT_QUICK_BACKEND", "software");
    }

    void actionableMessage()
    {
        const auto problem = StartupProblem::fromCoreError(
            "conflict: agent.json at PRIVATE_PATH is already owned by live process 1234");
        QVERIFY(problem.action.contains("junto al reloj", Qt::CaseInsensitive));
        QVERIFY(!problem.title.contains("PRIVATE_PATH"));
        QVERIFY(!problem.action.contains("PRIVATE_PATH"));
        const auto uncertain = StartupProblem::fromCoreError(
            "conflict: agent.json ownership cannot be verified");
        QVERIFY(uncertain.title.contains("comprobar"));
        QVERIFY(!StartupProblem::fromCoreError("unexpected: PRIVATE_PATH")
                     .title.contains("PRIVATE_PATH"));

        for (auto key : { Qt::Key_Return, Qt::Key_Escape }) {
            bool correctControls = false;
            QTimer::singleShot(0, this, [key, &correctControls]() {
                auto *box = qobject_cast<QMessageBox *>(QApplication::activeModalWidget());
                if (!box)
                    return;
                correctControls = box->defaultButton() && box->escapeButton()
                    && box->defaultButton()->text() == "Reintentar"
                    && box->escapeButton()->text() == "Salir"
                    && box->focusWidget() == box->defaultButton();
                QTest::keyClick(box, key);
            });
            const bool retry = problem.retry(false);
            QVERIFY(correctControls);
            QCOMPARE(retry, key == Qt::Key_Return);
        }
    }

    void previousQtBuildReceivesFiles()
    {
        QTemporaryDir temp;
        QVERIFY(temp.isValid());
        const QString raw = QDir::toNativeSeparators(temp.path() + "/.");
        const QString track = temp.filePath("Música #1 100% +.wav");
        writeFixture(track, "fixture");
        const auto digest = QCryptographicHash::hash(raw.toUtf8(), QCryptographicHash::Sha1).toHex();
        QLocalServer previous;
        previous.setSocketOptions(QLocalServer::UserAccessOption);
        QVERIFY(previous.listen("ciacco-desktop-" + QString::fromLatin1(digest.left(24))));

        const QString captures = temp.filePath("other");
        QProcess child;
        child.start(CIACCO_EXECUTABLE, arguments(raw, captures) + QStringList { track });
        QVERIFY(child.waitForStarted());
        QTRY_VERIFY_WITH_TIMEOUT(previous.hasPendingConnections(), 5000);
        auto *peer = previous.nextPendingConnection();
        QVERIFY(peer);
        QTRY_VERIFY_WITH_TIMEOUT(peer->canReadLine(), 2000);
        QCOMPARE(QString::fromUtf8(peer->readLine()).trimmed(), track);
        QTRY_COMPARE_WITH_TIMEOUT(child.state(), QProcess::NotRunning, 5000);
        QCOMPARE(child.exitCode(), 0);
        QVERIFY(!QFile::exists(captures));
        QVERIFY(!QFile::exists(temp.filePath("ciacco-v5.db")));
    }

    void lockedBeforeListening()
    {
        QTemporaryDir temp;
        QVERIFY(temp.isValid());
        QLockFile lock(temp.filePath(".ciacco-desktop-v5.lock"));
        lock.setStaleLockTime(0);
        QVERIFY(lock.tryLock());
        checkBlocked(temp);
        QVERIFY(lock.isLocked());
    }

    void incompleteMarker()
    {
        QTemporaryDir temp;
        QVERIFY(temp.isValid());
        const QString marker = temp.filePath("agent.json");
        writeFixture(marker, "{\"pid\":");
        checkBlocked(temp);
        QFile file(marker);
        QVERIFY(file.open(QIODevice::ReadOnly));
        QCOMPARE(file.readAll(), QByteArray("{\"pid\":"));
    }

    void legacyOwnerThenRecoveryAndHandoff()
    {
        QTemporaryDir temp;
        QVERIFY(temp.isValid());
        QTcpServer legacy;
        QVERIFY(legacy.listen(QHostAddress::LocalHost, 0));
        const QByteArray owner = QJsonDocument(QJsonObject {
            { "pid", QCoreApplication::applicationPid() }, { "port", int(legacy.serverPort()) }
        }).toJson();
        const QByteArray sentinel = "{\"test\":\"untouched\"}";
        const QString marker = temp.filePath("agent.json");
        const QString session = temp.filePath("v5-session.json");
        writeFixture(marker, owner);
        writeFixture(session, sentinel);

        for (bool disableApi : { false, true }) {
            checkBlocked(temp, disableApi ? QStringList { "--no-agent-api" } : QStringList {});
            QFile ownerFile(marker), sessionFile(session);
            QVERIFY(ownerFile.open(QIODevice::ReadOnly));
            QVERIFY(sessionFile.open(QIODevice::ReadOnly));
            QVERIFY(ownerFile.readAll() == owner);
            QCOMPARE(sessionFile.readAll(), sentinel);
            QVERIFY(!QFile::exists(temp.filePath(".ciacco-desktop-v5.lock")));
        }

        // The stale marker remains in place. Normal boot must handle it without
        // instructing the user to delete anything, even though the PID is live.
        legacy.close();
        const QString captures = temp.filePath("primary");
        QProcess primary;
        primary.start(CIACCO_EXECUTABLE, arguments(temp.path(), captures));
        QVERIFY(primary.waitForStarted());
        QTRY_VERIFY_WITH_TIMEOUT(QFile::exists(captures + "/01-onboarding.png"), 20000);
        QVERIFY(QFile::exists(marker));

        QString alias = temp.path() + "/.";
#ifdef Q_OS_WIN
        alias = QDir::toNativeSeparators(alias.toUpper());
#endif
        const QString secondary = temp.filePath("secondary");
        QProcess duplicate;
        duplicate.start(CIACCO_EXECUTABLE, arguments(alias, secondary)
                                           + QStringList { "--no-agent-api" });
        QVERIFY(duplicate.waitForFinished(5000));
        QCOMPARE(duplicate.exitStatus(), QProcess::NormalExit);
        QCOMPARE(duplicate.exitCode(), 0);
        QVERIFY(!QFile::exists(secondary));
        QCOMPARE(primary.state(), QProcess::Running);

        QVERIFY(primary.waitForFinished(125000));
        QCOMPARE(primary.exitStatus(), QProcess::NormalExit);
        QCOMPARE(primary.exitCode(), 0);
        QVERIFY(!QFile::exists(marker));
        QVERIFY(!QFile::exists(temp.filePath(".ciacco-desktop-v5.lock")));
    }
};

QTEST_MAIN(StartupTest)
#include "startup.moc"
