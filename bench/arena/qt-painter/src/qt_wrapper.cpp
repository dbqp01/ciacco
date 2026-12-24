#include <QImage>
#include <QPainter>
#include <QRectF>

#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <limits>
#include <memory>
#include <utility>
#include <vector>

struct QtQuad {
    std::uint32_t image;
    float x;
    float y;
    float w;
    float h;
    float opacity;
};

struct QtRenderer {
    std::vector<QImage> images;
    QImage target;
    std::unique_ptr<QPainter> painter;
};

static inline std::uint32_t premultiply(std::uint32_t channel, std::uint32_t alpha) {
    const std::uint32_t product = channel * alpha + 128u;
    return (product + (product >> 8)) >> 8;
}

extern "C" {

void *qt_renderer_create(std::size_t image_capacity) {
    try {
        auto renderer = std::make_unique<QtRenderer>();
        renderer->images.reserve(image_capacity);
        return renderer.release();
    } catch (...) {
        return nullptr;
    }
}

void qt_renderer_destroy(void *opaque) {
    delete static_cast<QtRenderer *>(opaque);
}

int qt_renderer_add_image(
    void *opaque,
    std::uint32_t width,
    std::uint32_t height,
    const std::uint8_t *rgba,
    std::size_t rgba_len
) {
    auto *renderer = static_cast<QtRenderer *>(opaque);
    if (!renderer || !rgba || width == 0 || height == 0
        || width > static_cast<std::uint32_t>(std::numeric_limits<int>::max())
        || height > static_cast<std::uint32_t>(std::numeric_limits<int>::max())) {
        return 0;
    }

    const std::size_t pixel_count =
        static_cast<std::size_t>(width) * static_cast<std::size_t>(height);
    if (pixel_count > std::numeric_limits<std::size_t>::max() / 4
        || rgba_len != pixel_count * 4) {
        return 0;
    }

    try {
        QImage image(static_cast<int>(width), static_cast<int>(height),
                     QImage::Format_ARGB32_Premultiplied);
        if (image.isNull()
            || image.bytesPerLine() != static_cast<qsizetype>(width) * 4) {
            return 0;
        }

        auto *pixels = reinterpret_cast<std::uint32_t *>(image.bits());
        for (std::size_t i = 0; i < pixel_count; ++i) {
            const std::uint8_t *source = rgba + i * 4;
            const std::uint32_t alpha = source[3];
            pixels[i] = (alpha << 24)
                | (premultiply(source[0], alpha) << 16)
                | (premultiply(source[1], alpha) << 8)
                | premultiply(source[2], alpha);
        }

        renderer->images.emplace_back(std::move(image));
        return 1;
    } catch (...) {
        return 0;
    }
}

int qt_renderer_resize(void *opaque, std::uint32_t width, std::uint32_t height) {
    auto *renderer = static_cast<QtRenderer *>(opaque);
    if (!renderer || width == 0 || height == 0
        || width > static_cast<std::uint32_t>(std::numeric_limits<int>::max())
        || height > static_cast<std::uint32_t>(std::numeric_limits<int>::max())) {
        return 0;
    }
    if (!renderer->target.isNull()
        && renderer->target.width() == static_cast<int>(width)
        && renderer->target.height() == static_cast<int>(height)
        && renderer->painter && renderer->painter->isActive()) {
        return 1;
    }

    try {
        renderer->painter.reset();
        renderer->target = QImage(
            static_cast<int>(width),
            static_cast<int>(height),
            QImage::Format_ARGB32_Premultiplied
        );
        if (renderer->target.isNull()
            || renderer->target.bytesPerLine() != static_cast<qsizetype>(width) * 4) {
            return 0;
        }
        renderer->target.fill(Qt::black);

        renderer->painter = std::make_unique<QPainter>();
        if (!renderer->painter->begin(&renderer->target)) {
            renderer->painter.reset();
            return 0;
        }
        renderer->painter->setRenderHint(QPainter::SmoothPixmapTransform, true);
        return 1;
    } catch (...) {
        renderer->painter.reset();
        return 0;
    }
}

int qt_renderer_draw(void *opaque, const QtQuad *quads, std::size_t quad_count) {
    auto *renderer = static_cast<QtRenderer *>(opaque);
    if (!renderer || !renderer->painter || !renderer->painter->isActive()
        || (quad_count != 0 && !quads)) {
        return 0;
    }

    try {
        QPainter &painter = *renderer->painter;
        painter.setOpacity(1.0);
        painter.setCompositionMode(QPainter::CompositionMode_SourceOver);
        painter.fillRect(renderer->target.rect(), Qt::black);

        for (std::size_t i = 0; i < quad_count; ++i) {
            const QtQuad &quad = quads[i];
            if (quad.image >= renderer->images.size()
                || !std::isfinite(quad.x)
                || !std::isfinite(quad.y)
                || !std::isfinite(quad.w)
                || !std::isfinite(quad.h)
                || !std::isfinite(quad.opacity)
                || quad.w <= 0.0f
                || quad.h <= 0.0f
                || quad.opacity < 0.0f
                || quad.opacity > 1.0f) {
                return 0;
            }

            const QImage &image = renderer->images[quad.image];
            painter.setOpacity(std::clamp(quad.opacity, 0.0f, 1.0f));
            painter.drawImage(
                QRectF(quad.x, quad.y, quad.w, quad.h),
                image,
                QRectF(0.0, 0.0, image.width(), image.height())
            );
        }
        return painter.isActive() ? 1 : 0;
    } catch (...) {
        return 0;
    }
}

const std::uint32_t *qt_renderer_pixels(const void *opaque) {
    const auto *renderer = static_cast<const QtRenderer *>(opaque);
    if (!renderer || renderer->target.isNull()
        || !renderer->painter || !renderer->painter->isActive()) {
        return nullptr;
    }
    return reinterpret_cast<const std::uint32_t *>(renderer->target.constBits());
}

}  // extern "C"
