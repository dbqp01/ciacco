#pragma once

#include <QQuickItem>
#include <QVariantMap>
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
    };

    explicit SynesthesiaPass(QQuickItem *parent = nullptr);

    Q_INVOKABLE void syncFrame(const QVariantMap &frame, qreal aspect);

protected:
    QSGNode *updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *data) override;

private:
    UniformData m_data;
    bool m_dirty = true;
};
