#include "startup_problem.h"

#include <QApplication>
#include <QCoreApplication>
#include <QCryptographicHash>
#include <QDir>
#include <QElapsedTimer>
#include <QFile>
#include <QFileInfo>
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

    struct ProcessGuard {
        QProcess process;
        ~ProcessGuard()
        {
            if (process.state() != QProcess::NotRunning) {
                process.kill();
                process.waitForFinished(5000);
            }
        }
    };

    static QString primaryServerName(const QString &profile)
    {
        QString key = QDir::cleanPath(QFileInfo(profile).canonicalFilePath());
#ifdef Q_OS_WIN
        key = key.toCaseFolded();
#endif
        const auto digest = QCryptographicHash::hash(key.toUtf8(), QCryptographicHash::Sha1).toHex();
        return QStringLiteral("ciacco-desktop-") + QString::fromLatin1(digest.left(24));
    }

    static bool probeWritten(const QString &path)
    {
        QFile file(path);
        return file.open(QIODevice::ReadOnly) && file.size() > 0
            && QJsonDocument::fromJson(file.readAll()).isObject();
    }

    static bool queuedCountIs(const QString &path, int expected)
    {
        QFile file(path);
        if (!file.open(QIODevice::ReadOnly))
            return false;
        const auto document = QJsonDocument::fromJson(file.readAll());
        return document.isObject()
            && document.object().value(QStringLiteral("queueCount")).toInt(-1) == expected;
    }

    static bool writeAll(QLocalSocket &socket, const QByteArray &bytes)
    {
        qint64 offset = 0;
        while (offset < bytes.size()) {
            const qint64 written = socket.write(bytes.constData() + offset, bytes.size() - offset);
            if (written <= 0)
                return false;
            offset += written;
            while (socket.bytesToWrite() > 0) {
                if (socket.state() != QLocalSocket::ConnectedState
                    || !socket.waitForBytesWritten(10000))
                    return false;
            }
        }
        return true;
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

    void splitLargeForwardReachesPrimary()
    {
        QTemporaryDir temp;
        QVERIFY(temp.isValid());
        const QString captures = temp.filePath("captures");
        ProcessGuard primary;
        primary.process.start(CIACCO_EXECUTABLE,
            { "--app-data", temp.path(), "--playlists", temp.path() + "/Playlists",
              "--capture-dir", captures, "--no-audio", "--no-sync", "--no-agent-api",
              "--qa-frame-count", "--qa-probe-ms=50" });
        QVERIFY(primary.process.waitForStarted(5000));
        const QString probe = temp.filePath(".qa-frame-count.json");
        QTRY_VERIFY_WITH_TIMEOUT(probeWritten(probe), 30000);
        QCOMPARE(primary.process.state(), QProcess::Running);

        QDir dir(temp.filePath("payload"));
        QVERIFY(dir.mkpath("."));
        QStringList paths;
        constexpr int kCount = 1200;
        // Keep individual paths below legacy MAX_PATH while the joined payload
        // exceeds 128 KiB, far beyond the named-pipe buffer.
        const int nameLength = qMax(16, 220 - int(dir.path().size()) - 9);
        for (int i = 0; i < kCount; ++i) {
            const QString name = QString::number(i).rightJustified(4, QLatin1Char('0'))
                + QString(nameLength, QChar('a' + i % 26)) + QStringLiteral(".wav");
            const QString path = dir.filePath(name);
            writeFixture(path, "x");
            paths.append(path);
        }
        const QByteArray payload = paths.join(QLatin1Char('\n')).toUtf8() + '\n';
        QVERIFY(payload.size() > 128 * 1024);

        QLocalSocket socket;
        socket.connectToServer(primaryServerName(temp.path()));
        QVERIFY2(socket.waitForConnected(5000), qPrintable(socket.errorString()));
        QVERIFY(writeAll(socket, payload.left(payload.size() / 2)));
        QTest::qWait(100);
        QVERIFY(writeAll(socket, payload.mid(payload.size() / 2)));
        QTRY_VERIFY_WITH_TIMEOUT(queuedCountIs(probe, int(paths.size())), 30000);
        socket.disconnectFromServer();
        primary.process.kill();
        QVERIFY(primary.process.waitForFinished(5000));
    }

    void forwardedPayloadDrainsBeforeExit()
    {
        QTemporaryDir temp;
        QVERIFY(temp.isValid());
        QLocalServer fake;
        fake.setSocketOptions(QLocalServer::UserAccessOption);
        QVERIFY2(fake.listen(primaryServerName(temp.path())), qPrintable(fake.errorString()));

        QDir dir(temp.filePath("payload"));
        QVERIFY(dir.mkpath("."));
        QStringList files;
        // Windows CreateProcess limits the whole command line to 32,767
        // characters, so the forwarded payload cannot exceed the pipe buffer
        // by much; 135 paths stay just under that limit while still forcing
        // the sender to wait for writes on named pipes.
        constexpr int kCount = 135;
        const int nameLength = qMax(16, 220 - int(dir.path().size()) - 9);
        for (int i = 0; i < kCount; ++i) {
            const QString name = QString::number(i).rightJustified(4, QLatin1Char('0'))
                + QString(nameLength, QChar('a' + i % 26)) + QStringLiteral(".wav");
            const QString path = dir.filePath(name);
            writeFixture(path, "x");
            files.append(QFileInfo(path).absoluteFilePath());
        }
        const QByteArray expected = files.join(QLatin1Char('\n')).toUtf8() + '\n';
        QVERIFY(expected.size() > 16 * 1024);

        const QString captures = temp.filePath("captures");
        ProcessGuard child;
        child.process.start(CIACCO_EXECUTABLE, arguments(temp.path(), captures) + files);
        QVERIFY(child.process.waitForStarted(5000));
        QVERIFY(fake.waitForNewConnection(10000));
        auto *peer = fake.nextPendingConnection();
        QVERIFY(peer);

        // Leave the pipe unread briefly so the sender hits backpressure and
        // must keep waiting for writes to drain before reporting Forwarded.
        QTest::qSleep(250);

        QByteArray received;
        QElapsedTimer deadline;
        deadline.start();
        for (;;) {
            if (peer->bytesAvailable() > 0) {
                received += peer->readAll();
                continue;
            }
            const auto state = peer->state();
            if (state != QLocalSocket::ConnectedState && state != QLocalSocket::ClosingState)
                break;
            const int remaining = 15000 - int(deadline.elapsed());
            if (remaining <= 0)
                break;
            if (!peer->waitForReadyRead(qMin(remaining, 1000)) && peer->bytesAvailable() == 0) {
                const auto after = peer->state();
                if (after != QLocalSocket::ConnectedState && after != QLocalSocket::ClosingState)
                    break;
            }
        }
        received += peer->readAll();
        QVERIFY2(received == expected,
                 qPrintable(QStringLiteral("received %1 of %2 forwarded bytes")
                                .arg(int(received.size())).arg(int(expected.size()))));
        QTRY_COMPARE_WITH_TIMEOUT(child.process.state(), QProcess::NotRunning, 5000);
        QCOMPARE(child.process.exitStatus(), QProcess::NormalExit);
        QCOMPARE(child.process.exitCode(), 0);
        QVERIFY(!QFile::exists(captures));
    }

    void stalledClientDoesNotBlockForwarding()
    {
        QTemporaryDir temp;
        QVERIFY(temp.isValid());
        const QString captures = temp.filePath("captures");
        ProcessGuard primary;
        primary.process.start(CIACCO_EXECUTABLE,
            { "--app-data", temp.path(), "--playlists", temp.path() + "/Playlists",
              "--capture-dir", captures, "--no-audio", "--no-sync", "--no-agent-api",
              "--qa-frame-count", "--qa-probe-ms=50" });
        QVERIFY(primary.process.waitForStarted(5000));
        const QString probe = temp.filePath(".qa-frame-count.json");
        QTRY_VERIFY_WITH_TIMEOUT(probeWritten(probe), 30000);
        QCOMPARE(primary.process.state(), QProcess::Running);

        // A client that connects, sends partial data and stays open must not
        // stall the primary's event loop while another launch is forwarded.
        QLocalSocket stalled;
        stalled.connectToServer(primaryServerName(temp.path()));
        QVERIFY2(stalled.waitForConnected(5000), qPrintable(stalled.errorString()));
        QCOMPARE(stalled.write("partial"), qint64(7));
        QVERIFY(stalled.waitForBytesWritten(1000));
        QTest::qWait(200);

        const QString track = temp.filePath("track.wav");
        writeFixture(track, "x");
        const QByteArray payload = QFileInfo(track).absoluteFilePath().toUtf8() + '\n';
        QLocalSocket second;
        second.connectToServer(primaryServerName(temp.path()));
        QVERIFY2(second.waitForConnected(5000), qPrintable(second.errorString()));
        QElapsedTimer elapsed;
        elapsed.start();
        QVERIFY(writeAll(second, payload));
        second.disconnectFromServer();
        QTRY_VERIFY_WITH_TIMEOUT(queuedCountIs(probe, 1), 5000);
        QVERIFY2(elapsed.elapsed() < 2000,
                 qPrintable(QStringLiteral("forward took %1 ms").arg(elapsed.elapsed())));
        QCOMPARE(stalled.state(), QLocalSocket::ConnectedState);
        stalled.disconnectFromServer();
        primary.process.kill();
        QVERIFY(primary.process.waitForFinished(5000));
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
