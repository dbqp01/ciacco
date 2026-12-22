#pragma once

#include <QQuickItem>
#include <QRectF>
#include <QVariantMap>
#include <QVector2D>
#include <array>

// Native Qt 6 RHI Pass 1 for Synesthesia: packs up to 28 pelusas directly into
// a std140 uniform buffer (zero Canvas, zero per-frame texture uploads).
class SynesthesiaPass : public QQuickItem {
    Q_OBJECT

public:
    static constexpr int kMaxOrbs = 28;

    struct UniformData {
        float qtMatrix[16] = {};
        float qtOpacity = 1.0f;
        float uTime = 0.0f;
        float uAspect = 16.0f / 9.0f;
        float uDuck = 0.0f;
        float uOrganic = 0.65f;
        float uTimbre = 0.25f;
        float uPower = 1.05f;
        float uOrbCount = 0.0f;
        std::array<float, kMaxOrbs * 4> uOrbPos = {};
        std::array<float, kMaxOrbs * 4> uOrbCol = {};
        std::array<float, kMaxOrbs * 4> uOrbMeta = {};
        std::array<float, 4> uInkBase = {};  // RGB, gain (zero for bokeh)
        std::array<float, 4> uInkEdge = {};  // RGB, morph time
        std::array<float, 4> uInkBands = {};
        std::array<float, 4> uInkView = {};
        std::array<float, 7 * 4> uInkPlate = {}; // six lobes and a cutout
    };

    explicit SynesthesiaPass(QQuickItem *parent = nullptr);

    Q_INVOKABLE void syncFrame(const QVariantMap &frame, qreal aspect, QVector2D reading);

protected:
    QSGNode *updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *data) override;

private:
    UniformData m_data;
    QRectF m_lastRect;
    bool m_dirty = true;
};
