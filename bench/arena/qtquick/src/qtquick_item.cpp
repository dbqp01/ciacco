#include <QElapsedTimer>
#include <QGuiApplication>
#include <QImage>
#include <QQuickItem>
#include <QQuickWindow>
#include <QSGNode>
#include <QSGOpacityNode>
#include <QSGSimpleTextureNode>
#include <QSGTexture>
#include <QScreen>
#include <QTimer>
#include <QVector>

#include <windows.h>

#include <algorithm>
#include <chrono>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <vector>

struct FfiImage {
    std::uint32_t width;
    std::uint32_t height;
    const std::uint8_t *data;
    std::size_t len;
};

struct FfiQuad {
    std::uint32_t image;
    float x;
    float y;
    float w;
    float h;
    float opacity;
};

struct SceneHandle;

extern "C" {
SceneHandle *arena_scene_new();
void arena_scene_free(SceneHandle *);
std::size_t arena_scene_image_count(const SceneHandle *);
bool arena_scene_image(const SceneHandle *, std::size_t, FfiImage *);
void arena_scene_frame(SceneHandle *, std::uint32_t, std::uint32_t, float,
                       const FfiQuad **, std::size_t *);
}

struct Sample {
    const char *phase;
    double elapsedMs;
    std::uint64_t drawUs;
};

class SceneItem final : public QQuickItem {
public:
    SceneItem(SceneHandle *scene, std::uint32_t physicalWidth,
              std::uint32_t physicalHeight)
        : m_scene(scene), m_physicalWidth(physicalWidth),
          m_physicalHeight(physicalHeight) {
        setFlag(ItemHasContents, true);
        std::size_t count = arena_scene_image_count(scene);
        for (std::size_t i = 0; i < count; ++i) {
            FfiImage raw{};
            if (!arena_scene_image(scene, i, &raw) || raw.width == 0 ||
                raw.height == 0 || raw.len != std::size_t(raw.width) * raw.height * 4) {
                std::fprintf(stderr, "invalid scene image %zu\n", i);
                std::fflush(stderr);
                std::abort();
            }
            QImage straight(raw.data, int(raw.width), int(raw.height),
                            int(raw.width) * 4, QImage::Format_RGBA8888);
            m_images.push_back(
                straight.convertToFormat(QImage::Format_RGBA8888_Premultiplied));
            m_imageSizes.push_back(QSize(int(raw.width), int(raw.height)));
        }
    }

    ~SceneItem() override { clearTextures(); }

    void setSeconds(double seconds) {
        m_seconds = seconds;
        update();
    }

    double lastDrawUs() const { return m_lastDrawUs; }

    void releaseCpuImages() {
        m_images.clear();
        m_images.squeeze();
    }

    void clearTextures() {
        for (QSGTexture *texture : m_textures)
            delete texture;
        m_textures.clear();
        m_nodesRoot = nullptr;
    }

    QSGNode *updatePaintNode(QSGNode *oldNode,
                             UpdatePaintNodeData *) override {
        const auto begin = std::chrono::steady_clock::now();
        QSGNode *root = oldNode;
        if (!root)
            root = new QSGNode;
        m_nodesRoot = root;

        if (m_textures.isEmpty()) {
            if (!window()) {
                std::fprintf(stderr, "SceneItem has no QQuickWindow\n");
                std::fflush(stderr);
                std::abort();
            }
            for (const QImage &image : m_images) {
                QSGTexture *texture = window()->createTextureFromImage(
                    image, QQuickWindow::TextureHasAlphaChannel);
                if (!texture) {
                    std::fprintf(stderr, "createTextureFromImage failed\n");
                    std::fflush(stderr);
                    std::abort();
                }
                texture->setFiltering(QSGTexture::Linear);
                texture->setMipmapFiltering(QSGTexture::None);
                m_textures.push_back(texture);
            }
        }

        const FfiQuad *quads = nullptr;
        std::size_t count = 0;
        arena_scene_frame(m_scene, m_physicalWidth, m_physicalHeight,
                          float(m_seconds), &quads, &count);

        const double dpr = window() ? window()->devicePixelRatio() : 1.0;
        const double scale = 1.0 / std::max(0.01, dpr);
        const QRectF neutral(0.0, 0.0, 0.0, 0.0);
        for (std::size_t i = 0; i < count; ++i) {
            const FfiQuad &quad = quads[i];
            if (quad.image >= std::uint32_t(m_textures.size()) ||
                quad.w <= 0.0f || quad.h <= 0.0f || quad.opacity <= 0.0f)
                continue;
            QSGOpacityNode *opacityNode = nullptr;
            QSGSimpleTextureNode *node = nullptr;
            if (std::size_t(root->childCount()) <= i) {
                opacityNode = new QSGOpacityNode;
                node = new QSGSimpleTextureNode;
                node->setOwnsTexture(false);
                opacityNode->appendChildNode(node);
                root->appendChildNode(opacityNode);
            } else {
                opacityNode = static_cast<QSGOpacityNode *>(root->childAtIndex(i));
                node = static_cast<QSGSimpleTextureNode *>(
                    opacityNode->childAtIndex(0));
            }
            node->setTexture(m_textures[int(quad.image)]);
            node->setFiltering(QSGTexture::Linear);
            node->setSourceRect(
                0.0, 0.0, m_imageSizes[int(quad.image)].width(),
                m_imageSizes[int(quad.image)].height());
            node->setRect(double(quad.x) * scale, double(quad.y) * scale,
                          double(quad.w) * scale, double(quad.h) * scale);
            opacityNode->setOpacity(quad.opacity);
            node->markDirty(QSGNode::DirtyMaterial);
        }
        for (int i = int(count); i < root->childCount(); ++i) {
            auto *opacityNode = static_cast<QSGOpacityNode *>(root->childAtIndex(i));
            auto *node = static_cast<QSGSimpleTextureNode *>(
                opacityNode->childAtIndex(0));
            opacityNode->setOpacity(0.0);
            node->setRect(neutral);
        }
        m_lastDrawUs = std::chrono::duration_cast<std::chrono::microseconds>(
                           std::chrono::steady_clock::now() - begin)
                           .count();
        return root;
    }

private:
    SceneHandle *m_scene;
    std::uint32_t m_physicalWidth;
    std::uint32_t m_physicalHeight;
    QVector<QImage> m_images;
    QVector<QSize> m_imageSizes;
    QVector<QSGTexture *> m_textures;
    QSGNode *m_nodesRoot = nullptr;
    double m_seconds = 0.0;
    std::uint64_t m_lastDrawUs = 0;
};

struct RunState {
    bool bench = false;
    bool portrait = false;
    std::uint32_t physicalWidth = 1120;
    std::uint32_t physicalHeight = 700;
    SceneHandle *scene = nullptr;
    SceneItem *item = nullptr;
    QQuickWindow *window = nullptr;
    QElapsedTimer benchClock;
    QElapsedTimer activeClock;
    QTimer frameTimer;
    QVector<Sample> samples;
    bool started = false;
    bool active = false;
    bool activeStarted = false;
    bool finishRequested = false;
    bool finished = false;

    void finalize() {
        if (finished)
            return;
        finished = true;
        std::printf("phase,elapsed_ms,draw_us\n");
        for (const Sample &sample : samples) {
            std::printf("%s,%.3f,%llu\n", sample.phase, sample.elapsedMs,
                        static_cast<unsigned long long>(sample.drawUs));
        }
        std::fflush(stdout);
        frameTimer.stop();
        if (window)
            window->close();
    }
};

static void adjustPhysicalClient(QQuickWindow *window, std::uint32_t targetW,
                                 std::uint32_t targetH) {
    const HWND hwnd = reinterpret_cast<HWND>(window->winId());
    if (!hwnd)
        return;
    for (int attempt = 0; attempt < 4; ++attempt) {
        RECT rect{};
        if (!GetClientRect(hwnd, &rect))
            return;
        const int actualW = rect.right - rect.left;
        const int actualH = rect.bottom - rect.top;
        if (actualW == int(targetW) && actualH == int(targetH))
            return;
        const double dpr = window->devicePixelRatio();
        const int nextW = window->width() +
                          int(std::lround(double(int(targetW) - actualW) / dpr));
        const int nextH = window->height() +
                          int(std::lround(double(int(targetH) - actualH) / dpr));
        window->setGeometry(window->x(), window->y(), std::max(1, nextW),
                            std::max(1, nextH));
        QCoreApplication::processEvents();
    }
}

extern "C" int qtquick_run(int argc, char **argv) {
    for (int i = 1; i < argc; ++i) {
        if (std::strcmp(argv[i], "--help") == 0)
            return 0;
    }
    QGuiApplication app(argc, argv);
    QQuickWindow::setGraphicsApi(QSGRendererInterface::Direct3D11);

    RunState state;
    for (int i = 1; i < argc; ++i) {
        if (std::strcmp(argv[i], "--bench") == 0)
            state.bench = true;
        else if (std::strcmp(argv[i], "--portrait") == 0)
            state.portrait = true;
    }
    if (state.portrait) {
        state.physicalWidth = 420;
        state.physicalHeight = 820;
    }

    state.scene = arena_scene_new();
    if (!state.scene)
        return 2;

    QQuickWindow window;
    window.setColor(Qt::black);
    window.setTitle(QStringLiteral("Ciacco Qt Quick"));
    const qreal dpr = QGuiApplication::primaryScreen()
                          ? QGuiApplication::primaryScreen()->devicePixelRatio()
                          : 1.0;
    window.setWidth(int(std::lround(state.physicalWidth / dpr)));
    window.setHeight(int(std::lround(state.physicalHeight / dpr)));
    state.window = &window;

    auto *item = new SceneItem(state.scene, state.physicalWidth,
                               state.physicalHeight);
    item->setParentItem(window.contentItem());
    item->setWidth(window.contentItem()->width());
    item->setHeight(window.contentItem()->height());
    state.item = item;
    QObject::connect(window.contentItem(), &QQuickItem::widthChanged, item,
                     [item, &window] { item->setWidth(window.contentItem()->width()); });
    QObject::connect(window.contentItem(), &QQuickItem::heightChanged, item,
                     [item, &window] { item->setHeight(window.contentItem()->height()); });
    QObject::connect(&window, &QQuickWindow::sceneGraphInvalidated, item,
                     [item] { item->clearTextures(); }, Qt::DirectConnection);

    state.frameTimer.setTimerType(Qt::PreciseTimer);
    state.frameTimer.setInterval(16);
    if (state.bench) {
        state.frameTimer.setInterval(16);
        QObject::connect(&state.frameTimer, &QTimer::timeout, &window,
                         [&state]() {
            const double seconds = state.activeClock.nsecsElapsed() / 1e9;
            if (seconds >= 10.0) {
                state.finishRequested = true;
            }
            state.item->setSeconds(std::min(10.0, seconds));
        });
        QObject::connect(&window, &QQuickWindow::afterFrameEnd, &window,
                         [&state]() {
            if (state.finished)
                return;
            if (!state.started) {
                state.started = true;
                state.item->releaseCpuImages();
                state.benchClock.start();
                state.frameTimer.stop();
                QTimer::singleShot(10000, state.window, [&state]() {
                    state.active = true;
                    state.activeClock.start();
                    state.frameTimer.start();
                    state.item->setSeconds(0.0);
                });
            }
            const double elapsed = state.benchClock.nsecsElapsed() / 1e6;
            state.samples.push_back(
                {state.active ? "active" : "idle", elapsed,
                 std::uint64_t(state.item->lastDrawUs())});
            if (state.active && state.finishRequested &&
                state.activeClock.nsecsElapsed() / 1e9 >= 10.0) {
                state.finalize();
            }
        });
    }

    window.show();
    QCoreApplication::processEvents();
    adjustPhysicalClient(&window, state.physicalWidth, state.physicalHeight);
    state.item->setWidth(window.contentItem()->width());
    state.item->setHeight(window.contentItem()->height());
    state.item->setSeconds(0.0);

    const int result = app.exec();
    item->clearTextures();
    arena_scene_free(state.scene);
    return result;
}
