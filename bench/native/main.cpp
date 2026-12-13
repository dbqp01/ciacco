// Native (C++) harness for the Ciacco Qt Quick mock.
// Loads the same QML as bench/mock and measures frame pacing, process CPU and
// RAM with the Windows API. Python is not in the process, so the numbers are
// not inflated by an interpreter or by QTest ticks.

#include <QCommandLineParser>
#include <QCoreApplication>
#include <QDir>
#include <QElapsedTimer>
#include <QEventLoop>
#include <QFile>
#include <QFileInfo>
#include <QGuiApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickItem>
#include <QQuickWindow>
#include <QSGRendererInterface>
#include <QStringList>
#include <QSurfaceFormat>
#include <QTimer>
#include <QUrl>
#include <QVariantList>
#include <QVariantMap>
#include <QVector>

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstring>
#include <vector>

#ifdef Q_OS_WIN
#  define WIN32_LEAN_AND_MEAN
#  include <windows.h>
#  include <psapi.h>
#endif

namespace {

int logicalCpus()
{
#ifdef Q_OS_WIN
    SYSTEM_INFO si;
    GetSystemInfo(&si);
    return int(si.dwNumberOfProcessors);
#else
    return 1;
#endif
}

double cpuSeconds()
{
#ifdef Q_OS_WIN
    FILETIME creation, exit, kernel, user;
    if (!GetProcessTimes(GetCurrentProcess(), &creation, &exit, &kernel, &user))
        return 0.0;
    ULARGE_INTEGER k, u;
    k.LowPart = kernel.dwLowDateTime;
    k.HighPart = kernel.dwHighDateTime;
    u.LowPart = user.dwLowDateTime;
    u.HighPart = user.dwHighDateTime;
    return double(k.QuadPart + u.QuadPart) / 1e7;
#else
    return 0.0;
#endif
}

double ramMb()
{
#ifdef Q_OS_WIN
    PROCESS_MEMORY_COUNTERS_EX pmc{};
    pmc.cb = sizeof(pmc);
    if (GetProcessMemoryInfo(GetCurrentProcess(),
                             reinterpret_cast<PROCESS_MEMORY_COUNTERS *>(&pmc), sizeof(pmc)))
        return double(pmc.PrivateUsage) / (1024.0 * 1024.0);
#endif
    return 0.0;
}

void waitMs(int ms)
{
    QEventLoop loop;
    QTimer::singleShot(ms, &loop, &QEventLoop::quit);
    loop.exec();
}

struct Scenario
{
    QString label;
    QString view;
    bool playing = true;
    bool effects = true;
    bool queue = false;
    bool floating = false;
    int intervalMs = 16;
    bool scroll = false;
    bool cycle = false;
    int load = 0;
    int warmupMs = 0;
    bool syn = true;
    int cycleMs = 1200;
};

// Synthetic catalog used only to stress the track list with realistic sizes.
QVariantList syntheticTracks(int n)
{
    static const char *titles[] = {
        "La Casa Verde", "A Dos Palmos del Suelo", "Un Día Cualquiera", "Saturnz Barz",
        "Andromeda", "Let Me Out", "La Utopía", "Se Va", "Chaparrita", "Jueves",
        "Happy Piscis", "Piscis", "Red Stone", "Pastel Room", "Lofi Window", "Flores",
        "Los Hombres También Lloran", "Toscano", "Mérida Coffee Club", "Café"
    };
    static const char *artists[] = {
        "Rupatrupa", "Gorillaz", "Cyclo", "El Cuarteto de Nos", "Happy Piscis",
        "Mérida Coffee Club", "Toscano"
    };
    static const char *albums[] = {
        "La Casa Verde", "Humanz", "La Utopía en que Vivimos", "La Playlist de mi Chaparrita",
        "Jueves", "Happy Piscis", "Red Stone", "Pastel Room", "Lofi Window",
        "Flores", "Los Hombres También Lloran", "Toscano", "Mérida Coffee Club"
    };
    static const char *covers[] = {
        "../assets/cover-01.webp", "../assets/cover-02.webp", "../assets/cover-03.webp",
        "../assets/cover-04.webp", "../assets/cover-05.webp", "../assets/cover-06.webp",
        "../assets/cover-07.webp", "../assets/cover-08.webp", "../assets/cover-09.webp",
        "../assets/cover-10.webp", "../assets/cover-11.webp", "../assets/cover-12.webp",
        "../assets/la-casa-verde.png"
    };
    static const char *accents[] = {
        "#a8a39a", "#b58cff", "#a8d96e", "#ff6b8a", "#c8c8c8", "#e8d84a", "#d94b4b",
        "#e8a8c8", "#9ab8d8", "#d8a8b8", "#e86b4a", "#5a8ad8", "#c85a4a"
    };
    constexpr int titleCount = int(sizeof(titles) / sizeof(titles[0]));
    constexpr int artistCount = int(sizeof(artists) / sizeof(artists[0]));
    constexpr int albumCount = int(sizeof(albums) / sizeof(albums[0]));
    constexpr int coverCount = int(sizeof(covers) / sizeof(covers[0]));
    constexpr int accentCount = int(sizeof(accents) / sizeof(accents[0]));

    QVariantList list;
    list.reserve(n);
    for (int i = 0; i < n; ++i) {
        QString title = QString::fromUtf8(titles[i % titleCount]);
        if (i >= titleCount)
            title += QStringLiteral(" (%1)").arg(i / titleCount + 1);
        QVariantMap track;
        track.insert(QStringLiteral("index"), i);
        track.insert(QStringLiteral("title"), title);
        track.insert(QStringLiteral("artist"), QString::fromUtf8(artists[i % artistCount]));
        track.insert(QStringLiteral("album"), QString::fromUtf8(albums[i % albumCount]));
        track.insert(QStringLiteral("cover"), QString::fromUtf8(covers[i % coverCount]));
        track.insert(QStringLiteral("accent"), QString::fromUtf8(accents[i % accentCount]));
        track.insert(QStringLiteral("duration"), 140000 + (i * 7919) % 220000);
        list.append(track);
    }
    return list;
}

class Bench
{
public:
    explicit Bench(QGuiApplication &app);

    bool load(const QString &view, const QString &theme, bool effects, bool playing,
              const QString &query, int positionMs);
    QJsonObject run(const Scenario &s);
    void suite();
    void tour();
    int interactive();
    void startDriver();

    void setOutputDir(const QString &dir) { m_outDir = dir; }
    void setSeconds(int seconds) { m_secondsMs = seconds * 1000; }
    void setWarmup(int ms) { m_warmupMs = ms; }
    void setShot(bool on) { m_shot = on; }

private:
    void setState(const Scenario &s);
    void onFrame();
    void scrollStep();
    void cycleStep();
    void updateHud();
    QString screenshotPath(const QString &label) const;

    QGuiApplication &m_app;
    QQmlApplicationEngine m_engine;
    QQuickWindow *m_root = nullptr;
    QObject *m_store = nullptr;
    QObject *m_ticker = nullptr;

    QElapsedTimer m_lifetime;
    QElapsedTimer m_clock;
    QElapsedTimer m_scrollClock;
    QElapsedTimer m_hudClock;
    qint64 m_startupNs = -1;

    QVector<qint64> m_frameTimes; // lifetime clock, for the HUD
    QVector<qint64> m_stamps;     // measure clock, for the results

    bool m_measuring = false;
    bool m_shot = false;
    int m_secondsMs = 6000;
    int m_warmupMs = 1500;
    int m_exposedSamples = 0;
    int m_exposedTrue = 0;
    double m_hudCpu0 = 0.0;

    QTimer m_driverTimer;
    QTimer m_cycleTimer;
    QTimer m_hudTimer;
    QTimer m_sampleTimer;
    bool m_scrolling = false;
    int m_intervalMs = 16;
    qint64 m_tickCount = 0;
    QStringList m_cycleViews;
    int m_cycleIndex = 0;

    QVariantList m_benchTracks;
    int m_benchTracksN = -1;
    QString m_outDir = QStringLiteral("out");
};

Bench::Bench(QGuiApplication &app)
    : m_app(app)
{
    QObject::connect(&m_driverTimer, &QTimer::timeout, [this] {
        ++m_tickCount;
        if (m_store)
            QMetaObject::invokeMethod(m_store, "tick");
        if (m_scrolling)
            scrollStep();
    });
    QObject::connect(&m_cycleTimer, &QTimer::timeout, [this] { cycleStep(); });
    QObject::connect(&m_hudTimer, &QTimer::timeout, [this] { updateHud(); });
    QObject::connect(&m_sampleTimer, &QTimer::timeout, [this] {
        if (!m_measuring)
            return;
        ++m_exposedSamples;
        if (m_root && m_root->isExposed())
            ++m_exposedTrue;
    });
    m_cycleViews = {QStringLiteral("home"), QStringLiteral("albums"), QStringLiteral("artists"),
                    QStringLiteral("tracks"), QStringLiteral("search"),
                    QStringLiteral("nowplaying")};
}

bool Bench::load(const QString &view, const QString &theme, bool effects, bool playing,
                 const QString &query, int positionMs)
{
    m_lifetime.start();
    auto *ctx = m_engine.rootContext();
    ctx->setContextProperty(QStringLiteral("benchMockView"), view);
    ctx->setContextProperty(QStringLiteral("benchMockTheme"), theme);
    ctx->setContextProperty(QStringLiteral("benchMockEffects"), effects);
    ctx->setContextProperty(QStringLiteral("benchMockPlaying"), playing);
    ctx->setContextProperty(QStringLiteral("benchMockQuery"), query);
    ctx->setContextProperty(QStringLiteral("benchMockPosition"), positionMs);
    ctx->setContextProperty(QStringLiteral("benchMockMode"), true);

    // Canonical path: with ".." in the URL the engine compiles Store.qml twice
    // (Mock.qml and the Loader resolve it to different URLs) and the typed
    // `store` assignment fails silently.
    const QString qmlFile =
        QFileInfo(QStringLiteral(MOCK_QML_DIR "/Mock.qml")).canonicalFilePath();
    m_engine.load(QUrl::fromLocalFile(qmlFile));
    if (m_engine.rootObjects().isEmpty()) {
        std::fprintf(stderr, "QML did not load\n");
        return false;
    }
    m_root = qobject_cast<QQuickWindow *>(m_engine.rootObjects().constFirst());
    if (!m_root) {
        std::fprintf(stderr, "root object is not a Window\n");
        return false;
    }
    QObject::connect(m_root, &QQuickWindow::frameSwapped, m_root, [this] { onFrame(); });
    m_store = m_root->findChild<QObject *>(QStringLiteral("store"));
    if (!m_store) {
        std::fprintf(stderr, "store not found\n");
        return false;
    }
    m_ticker = m_root->findChild<QObject *>(QStringLiteral("ticker"));
    m_root->setFlags(m_root->flags() | Qt::WindowStaysOnTopHint);
    m_root->show();
    m_root->raise();

    for (int i = 0; i < 500 && m_startupNs < 0; ++i)
        waitMs(10);
    if (m_root->rendererInterface())
        std::printf("graphics api: %d (0 unknown, 3 OpenGL, 4 D3D11, 5 D3D12, 6 Vulkan)\n",
                    int(m_root->rendererInterface()->graphicsApi()));
    std::fflush(stdout);
    return true;
}

void Bench::startDriver()
{
    // One C++ timer drives playback and scrolling, so a scenario produces at
    // most one update per tick (the QML timer would add extra presents).
    if (m_ticker)
        m_ticker->setProperty("running", false);
    else
        std::fprintf(stderr, "ticker not found; QML timer still drives playback\n");
    m_driverTimer.start(m_intervalMs);
}

void Bench::onFrame()
{
    const qint64 now = m_lifetime.nsecsElapsed();
    if (m_startupNs < 0)
        m_startupNs = now;
    m_frameTimes.append(now);
    if (m_frameTimes.size() > 4096)
        m_frameTimes.remove(0, 2048);
    if (m_measuring)
        m_stamps.append(m_clock.nsecsElapsed());
}

void Bench::setState(const Scenario &s)
{
    if (s.load != m_benchTracksN) {
        m_benchTracksN = s.load;
        m_benchTracks = s.load > 0 ? syntheticTracks(s.load) : QVariantList();
    }
    m_store->setProperty("benchTracks", m_benchTracks);
    m_store->setProperty("playing", s.playing);
    m_store->setProperty("effects", s.effects);
    m_store->setProperty("synesthesia", s.syn);
    m_store->setProperty("lite", !s.effects);
    m_store->setProperty("queueOpen", s.queue);
    m_store->setProperty("floatingOpen", s.floating);
    m_store->setProperty("query", QString());
    m_store->setProperty("positionMs", 46200);
    m_store->setProperty("lastTick", 0);
    m_store->setProperty("section", s.view);
    m_intervalMs = s.intervalMs;
    m_driverTimer.setInterval(s.intervalMs);
    m_scrolling = false;
    m_root->setProperty("tickMs", s.intervalMs);
    m_root->raise();
    waitMs(700);
}

void Bench::scrollStep()
{
    if (!m_root)
        return;
    auto *list = m_root->findChild<QQuickItem *>(QStringLiteral("tracksList"));
    if (!list)
        return;
    const double range = list->property("contentHeight").toDouble() - list->height();
    if (range < 1.0)
        return;
    const double t = m_scrollClock.elapsed() / 1000.0;
    double pos = std::fmod(t * 1600.0, 2.0 * range);
    if (pos > range)
        pos = 2.0 * range - pos;
    list->setProperty("contentY", pos);
}

void Bench::cycleStep()
{
    if (!m_measuring || !m_store)
        return;
    m_cycleIndex = (m_cycleIndex + 1) % m_cycleViews.size();
    m_store->setProperty("section", m_cycleViews.at(m_cycleIndex));
}

void Bench::updateHud()
{
    if (!m_root)
        return;
    const qint64 now = m_lifetime.nsecsElapsed();
    int framesLastSecond = 0;
    for (auto it = m_frameTimes.crbegin(); it != m_frameTimes.crend(); ++it) {
        if (now - *it > 1000000000LL)
            break;
        ++framesLastSecond;
    }
    double cpuPct = 0.0;
    const double dt = m_hudClock.isValid() ? m_hudClock.elapsed() / 1000.0 : 0.0;
    const double cpuNow = cpuSeconds();
    if (dt > 0.05)
        cpuPct = (cpuNow - m_hudCpu0) / dt * 100.0;
    m_hudCpu0 = cpuNow;
    m_hudClock.start();
    m_root->setProperty("hudText",
                        QString::asprintf("%4.0f fps · %4.1f%% core · %5.0f MB", double(framesLastSecond),
                                          cpuPct, ramMb()));
}

QString Bench::screenshotPath(const QString &label) const
{
    QDir().mkpath(m_outDir);
    return m_outDir + QStringLiteral("/native-") + label + QStringLiteral(".png");
}

QJsonObject Bench::run(const Scenario &s)
{
    setState(s);
    m_scrolling = s.scroll;
    m_scrollClock.start();
    if (s.cycle) {
        m_cycleIndex = 0;
        m_cycleTimer.start(s.cycleMs);
    }
    waitMs(s.warmupMs > 0 ? s.warmupMs : m_warmupMs);

    m_stamps.clear();
    m_tickCount = 0;
    m_exposedSamples = 0;
    m_exposedTrue = 0;
    m_clock.start();
    m_measuring = true;
    m_sampleTimer.start(100);
    m_hudTimer.start(500);
    m_hudCpu0 = cpuSeconds();
    m_hudClock.start();
    const double cpu0 = cpuSeconds();
    QElapsedTimer wall;
    wall.start();

    waitMs(m_secondsMs);

    m_measuring = false;
    m_scrolling = false;
    m_sampleTimer.stop();
    m_hudTimer.stop();
    m_cycleTimer.stop();
    const double wallSeconds = wall.elapsed() / 1000.0;
    const double cpu = cpuSeconds() - cpu0;
    const double cpus = double(logicalCpus());

    int bins = int(std::floor(wallSeconds));
    std::vector<int> counts(std::max(0, bins), 0);
    std::vector<double> deltas;
    deltas.reserve(std::max(0, int(m_stamps.size()) - 1));
    for (int i = 0; i < m_stamps.size(); ++i) {
        const int bin = int(m_stamps[i] / 1000000000LL);
        if (bin >= 0 && bin < bins)
            ++counts[bin];
        if (i > 0)
            deltas.push_back((m_stamps[i] - m_stamps[i - 1]) / 1e6);
    }
    double fpsP05 = 0.0;
    if (!counts.empty()) {
        auto sorted = counts;
        std::sort(sorted.begin(), sorted.end());
        fpsP05 = sorted[std::min<int>(int(sorted.size()) - 1, int(std::floor(0.05 * (sorted.size() - 1))))];
    }
    double frameP95 = 0.0;
    if (!deltas.empty()) {
        auto sorted = deltas;
        std::sort(sorted.begin(), sorted.end());
        frameP95 = sorted[std::min<int>(int(sorted.size()) - 1, int(std::floor(0.95 * (sorted.size() - 1))))];
    }
    const double fps = wallSeconds > 0.0 ? double(m_stamps.size()) / wallSeconds : 0.0;

    QJsonObject o;
    o[QStringLiteral("label")] = s.label;
    o[QStringLiteral("view")] = s.view;
    o[QStringLiteral("seconds")] = wallSeconds;
    o[QStringLiteral("fps_mean")] = fps;
    o[QStringLiteral("fps_p05")] = fpsP05;
    o[QStringLiteral("frame_p95_ms")] = frameP95;
    o[QStringLiteral("cpu_one_core_pct")] = wallSeconds > 0.0 ? cpu / wallSeconds * 100.0 : 0.0;
    o[QStringLiteral("cpu_total_pct")] = wallSeconds > 0.0 ? cpu / wallSeconds * 100.0 / cpus : 0.0;
    o[QStringLiteral("ram_mb")] = ramMb();
    o[QStringLiteral("startup_ms")] = m_startupNs >= 0 ? m_startupNs / 1e6 : 0.0;
    o[QStringLiteral("exposed")] = m_exposedSamples > 0 ? double(m_exposedTrue) / m_exposedSamples : 1.0;
    o[QStringLiteral("interval_ms")] = s.intervalMs;
    o[QStringLiteral("load")] = s.load;
    o[QStringLiteral("scroll")] = s.scroll;
    o[QStringLiteral("cycle")] = s.cycle;
    o[QStringLiteral("syn")] = s.syn;

    if (m_shot) {
        const QString path = screenshotPath(s.label);
        m_root->grabWindow().save(path);
    }

    std::printf("%-26s %6.1f fps  p05 %5.1f  p95 %5.1f ms  cpu %6.2f%% core "
                "(%5.2f%% total)  ram %5.0f MB  exp %3.0f%%  ticks/s %5.1f\n",
                qPrintable(s.label), fps, fpsP05, frameP95,
                wallSeconds > 0.0 ? cpu / wallSeconds * 100.0 : 0.0,
                wallSeconds > 0.0 ? cpu / wallSeconds * 100.0 / cpus : 0.0, ramMb(),
                m_exposedSamples > 0 ? double(m_exposedTrue) / m_exposedSamples * 100.0 : 100.0,
                wallSeconds > 0.0 ? double(m_tickCount) / wallSeconds : 0.0);
    std::fflush(stdout);
    return o;
}

void Bench::suite()
{
    const Scenario scenarios[] = {
        {QStringLiteral("home-60"), QStringLiteral("home"), true, true, false, false, 16, false, false, 0},
        {QStringLiteral("home-60-nosyn"), QStringLiteral("home"), true, true, false, false, 16, false, false, 0, 0, false},
        {QStringLiteral("home-144"), QStringLiteral("home"), true, true, false, false, 6, false, false, 0},
        {QStringLiteral("home-144-nosyn"), QStringLiteral("home"), true, true, false, false, 6, false, false, 0, 0, false},
        {QStringLiteral("albums-60"), QStringLiteral("albums"), true, true, false, false, 16, false, false, 0},
        {QStringLiteral("artists-60"), QStringLiteral("artists"), true, true, false, false, 16, false, false, 0},
        {QStringLiteral("tracks-20-60"), QStringLiteral("tracks"), true, true, false, false, 16, false, false, 0},
        {QStringLiteral("tracks-416-60"), QStringLiteral("tracks"), true, true, false, false, 16, false, false, 416},
        {QStringLiteral("tracks-scroll-416-60"), QStringLiteral("tracks"), true, true, false, false, 16, true, false, 416},
        {QStringLiteral("tracks-scroll-416-144"), QStringLiteral("tracks"), true, true, false, false, 6, true, false, 416},
        {QStringLiteral("tracks-scroll-416-144-nosyn"), QStringLiteral("tracks"), true, true, false, false, 6, true, false, 416, 0, false},
        {QStringLiteral("tracks-5000-60"), QStringLiteral("tracks"), true, true, false, false, 16, false, false, 5000},
        {QStringLiteral("tracks-scroll-5000-60"), QStringLiteral("tracks"), true, true, false, false, 16, true, false, 5000},
        {QStringLiteral("nowplaying-60"), QStringLiteral("nowplaying"), true, true, false, false, 16, false, false, 0},
        {QStringLiteral("nowplaying-144"), QStringLiteral("nowplaying"), true, true, false, false, 6, false, false, 0},
        {QStringLiteral("nowplaying-144-nosyn"), QStringLiteral("nowplaying"), true, true, false, false, 6, false, false, 0, 0, false},
        {QStringLiteral("nowplaying-lite-60"), QStringLiteral("nowplaying"), true, false, false, false, 16, false, false, 0},
        {QStringLiteral("queue-60"), QStringLiteral("home"), true, true, true, false, 16, false, false, 0},
        {QStringLiteral("floating-60"), QStringLiteral("home"), true, true, false, true, 16, false, false, 0},
        {QStringLiteral("cycle-60"), QStringLiteral("home"), true, true, false, false, 16, false, true, 416},
        {QStringLiteral("cycle-144"), QStringLiteral("home"), true, true, false, false, 6, false, true, 416},
        {QStringLiteral("cycle-fast-144"), QStringLiteral("home"), true, true, false, false, 6, false, true, 416, 0, true, 450},
        {QStringLiteral("home-idle"), QStringLiteral("home"), false, true, false, false, 16, false, false, 0, 4000},
    };

    QDir().mkpath(m_outDir);
    QJsonArray all;
    for (const Scenario &s : scenarios)
        all.append(run(s));

    const QString path = m_outDir + QStringLiteral("/suite-native.json");
    QFile f(path);
    if (f.open(QIODevice::WriteOnly))
        f.write(QJsonDocument(all).toJson(QJsonDocument::Indented));
    std::printf("\nJSON: %s\n", qPrintable(QFileInfo(f).absoluteFilePath()));
}

void Bench::tour()
{
    QDir().mkpath(m_outDir + QStringLiteral("/native-tour"));
    static const char *views[] = {"home", "albums", "artists", "tracks", "settings", "search",
                                  "nowplaying"};
    for (const char *view : views) {
        Scenario s;
        s.label = QString::fromLatin1(view);
        s.view = QString::fromUtf8(view);
        setState(s);
        const QString path = m_outDir + QStringLiteral("/native-tour/") + s.label
                             + QStringLiteral(".png");
        m_root->grabWindow().save(path);
    }
    Scenario light;
    light.label = QStringLiteral("home-light");
    light.view = QStringLiteral("home");
    setState(light);
    m_store->setProperty("dark", false);
    waitMs(400);
    m_root->grabWindow().save(m_outDir + QStringLiteral("/native-tour/home-light.png"));
    m_store->setProperty("dark", true);

    Scenario floating;
    floating.label = QStringLiteral("floating");
    floating.view = QStringLiteral("home");
    floating.floating = true;
    setState(floating);
    waitMs(400);
    // The floating player is its own top-level Window, so grab it directly.
    for (QWindow *w : QGuiApplication::topLevelWindows()) {
        if (w->title() == QStringLiteral("Ciacco flotante")) {
            if (auto *qw = qobject_cast<QQuickWindow *>(w))
                qw->grabWindow().save(m_outDir + QStringLiteral("/native-tour/floating.png"));
        }
    }
    std::printf("tour saved to %s/native-tour\n", qPrintable(m_outDir));
}

int Bench::interactive()
{
    m_hudCpu0 = cpuSeconds();
    m_hudClock.start();
    m_hudTimer.start(500);
    return m_app.exec();
}

} // namespace

int main(int argc, char *argv[])
{
    for (int i = 1; i < argc; ++i) {
        if (std::strcmp(argv[i], "--no-vsync") == 0)
            qputenv("QSG_NO_VSYNC", "1");
        else if (std::strcmp(argv[i], "--basic-loop") == 0)
            qputenv("QSG_RENDER_LOOP", "basic");
    }

    QSurfaceFormat fmt;
    fmt.setAlphaBufferSize(8);
    QSurfaceFormat::setDefaultFormat(fmt);

    QGuiApplication app(argc, argv);
    QCoreApplication::setApplicationName(QStringLiteral("ciacco-native-bench"));

    QCommandLineParser parser;
    parser.setApplicationDescription(QStringLiteral("Native Qt Quick bench for the Ciacco mock"));
    parser.addHelpOption();
    parser.addOption({QStringLiteral("suite"), QStringLiteral("Run the full scenario suite")});
    parser.addOption({QStringLiteral("tour"), QStringLiteral("Save screenshots of every view")});
    parser.addOption({QStringLiteral("interactive"), QStringLiteral("Open the mock without measuring")});
    parser.addOption({QStringLiteral("view"), QStringLiteral("Initial view"), QStringLiteral("view"),
                      QStringLiteral("home")});
    parser.addOption({QStringLiteral("theme"), QStringLiteral("dark|light"), QStringLiteral("theme"),
                      QStringLiteral("dark")});
    parser.addOption({QStringLiteral("seconds"), QStringLiteral("Measure seconds"),
                      QStringLiteral("seconds"), QStringLiteral("6")});
    parser.addOption({QStringLiteral("warmup"), QStringLiteral("Warmup milliseconds"),
                      QStringLiteral("ms"), QStringLiteral("1500")});
    parser.addOption({QStringLiteral("interval"), QStringLiteral("Tick interval in ms"),
                      QStringLiteral("ms"), QStringLiteral("16")});
    parser.addOption({QStringLiteral("load"), QStringLiteral("Synthetic track count (0 = mock data)"),
                      QStringLiteral("n"), QStringLiteral("0")});
    parser.addOption({QStringLiteral("out"), QStringLiteral("Output directory"), QStringLiteral("dir"),
                      QStringLiteral("out")});
    parser.addOption({QStringLiteral("stopped"), QStringLiteral("Start paused")});
    parser.addOption({QStringLiteral("no-effects"), QStringLiteral("Effects off (Lite)")});
    parser.addOption({QStringLiteral("no-syn"), QStringLiteral("Synesthesia layer off")});
    parser.addOption({QStringLiteral("queue"), QStringLiteral("Queue panel open")});
    parser.addOption({QStringLiteral("floating"), QStringLiteral("Floating window open")});
    parser.addOption({QStringLiteral("scroll"), QStringLiteral("Drive the track list scroll")});
    parser.addOption({QStringLiteral("cycle"), QStringLiteral("Cycle through views")});
    parser.addOption({QStringLiteral("shot"), QStringLiteral("Save a screenshot after measuring")});
    parser.addOption({QStringLiteral("no-vsync"), QStringLiteral("Disable vsync (before Qt starts)")});
    parser.addOption({QStringLiteral("basic-loop"), QStringLiteral("Use the basic render loop")});
    parser.process(app);

    Bench bench(app);
    bench.setOutputDir(parser.value(QStringLiteral("out")));
    bench.setSeconds(parser.value(QStringLiteral("seconds")).toInt());
    bench.setWarmup(parser.value(QStringLiteral("warmup")).toInt());
    bench.setShot(parser.isSet(QStringLiteral("shot")));

    const QString view = parser.value(QStringLiteral("view"));
    if (!bench.load(view, parser.value(QStringLiteral("theme")),
                    !parser.isSet(QStringLiteral("no-effects")),
                    !parser.isSet(QStringLiteral("stopped")), QString(), 46200))
        return 1;

    if (parser.isSet(QStringLiteral("suite"))) {
        bench.startDriver();
        bench.suite();
        return 0;
    }
    if (parser.isSet(QStringLiteral("tour"))) {
        bench.tour();
        return 0;
    }
    if (parser.isSet(QStringLiteral("interactive")))
        return bench.interactive();

    Scenario s;
    s.label = QStringLiteral("single");
    s.view = view;
    s.playing = !parser.isSet(QStringLiteral("stopped"));
    s.effects = !parser.isSet(QStringLiteral("no-effects"));
    s.syn = !parser.isSet(QStringLiteral("no-syn"));
    s.queue = parser.isSet(QStringLiteral("queue"));
    s.floating = parser.isSet(QStringLiteral("floating"));
    s.intervalMs = parser.value(QStringLiteral("interval")).toInt();
    s.scroll = parser.isSet(QStringLiteral("scroll"));
    s.cycle = parser.isSet(QStringLiteral("cycle"));
    s.load = parser.value(QStringLiteral("load")).toInt();
    bench.startDriver();
    bench.run(s);
    return 0;
}
