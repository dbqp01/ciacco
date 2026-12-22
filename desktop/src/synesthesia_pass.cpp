#include "synesthesia_pass.h"

#include <QSGGeometry>
#include <QSGGeometryNode>
#include <QSGMaterial>
#include <QSGMaterialShader>
#include <QVariantList>
#include <algorithm>
#include <cstddef>
#include <cstring>
#include <functional>

namespace {

// Match the std140 blocks in the vertex and fragment shader packages.
static_assert(offsetof(SynesthesiaPass::UniformData, uOrbPos) == 96);
static_assert(sizeof(SynesthesiaPass::UniformData) ==
              96 + (3 * SynesthesiaPass::kMaxOrbs + 11) * 4 * sizeof(float));

class SynesthesiaShader final : public QSGMaterialShader {
public:
    SynesthesiaShader()
    {
        setShaderFileName(VertexStage,
            QStringLiteral(":/qt/qml/Ciacco/Desktop/qml/effects/shaders/syn_orbs.vert.qsb"));
        setShaderFileName(FragmentStage,
            QStringLiteral(":/qt/qml/Ciacco/Desktop/qml/effects/shaders/syn_orbs.frag.qsb"));
    }

    bool updateUniformData(RenderState &state, QSGMaterial *newMaterial, QSGMaterial *) override;
};

class SynesthesiaMaterial final : public QSGMaterial {
public:
    SynesthesiaPass::UniformData data;

    QSGMaterialType *type() const override
    {
        static QSGMaterialType s_type;
        return &s_type;
    }

    QSGMaterialShader *createShader(QSGRendererInterface::RenderMode) const override
    {
        return new SynesthesiaShader();
    }

    int compare(const QSGMaterial *other) const override
    {
        // Do not batch surface instances with independent sampled uniforms.
        if (this == other)
            return 0;
        return std::less<const QSGMaterial *>{}(this, other) ? -1 : 1;
    }
};

bool SynesthesiaShader::updateUniformData(RenderState &state, QSGMaterial *newMaterial,
                                         QSGMaterial *oldMaterial)
{
    auto *mat = static_cast<SynesthesiaMaterial *>(newMaterial);
    QByteArray *buf = state.uniformData();
    if (!buf || buf->size() < int(sizeof(SynesthesiaPass::UniformData))) {
        return false;
    }

    // A new sampled frame replaces only the material data; the Qt transform
    // and opacity belong to the persistent render-state region of the buffer.
    if (!oldMaterial || state.isMatrixDirty()) {
        const QMatrix4x4 matrix = state.combinedMatrix();
        std::memcpy(buf->data(), matrix.constData(), sizeof(mat->data.qtMatrix));
    }
    if (!oldMaterial || state.isOpacityDirty()) {
        const float opacity = state.opacity();
        std::memcpy(buf->data() + offsetof(SynesthesiaPass::UniformData, qtOpacity),
                    &opacity, sizeof(opacity));
    }
    constexpr auto materialOffset = offsetof(SynesthesiaPass::UniformData, uTime);
    const auto *snapshot = reinterpret_cast<const char *>(&mat->data);
    std::memcpy(buf->data() + materialOffset, snapshot + materialOffset,
                sizeof(mat->data) - materialOffset);
    return true;
}

} // namespace

SynesthesiaPass::SynesthesiaPass(QQuickItem *parent)
    : QQuickItem(parent)
{
    setFlag(ItemHasContents, true);
}

void SynesthesiaPass::syncFrame(const QVariantMap &frame, qreal aspect, QVector2D reading)
{
    m_data.uTime = frame.value(QStringLiteral("time")).toFloat();
    m_data.uAspect = std::max(0.5f, float(aspect));
    m_data.uDuck = frame.value(QStringLiteral("bassDuck")).toFloat();
    m_data.uOrganic = frame.value(QStringLiteral("organic"), 0.65).toFloat();
    m_data.uTimbre = frame.value(QStringLiteral("timbre"), 0.25).toFloat();
    m_data.uPower = frame.value(QStringLiteral("power"), 1.05).toFloat();

    m_data.uInkBase[3] = 0;
    if (frame.value(QStringLiteral("rorschach")).toBool()) {
        const auto colors = frame.value(QStringLiteral("auroraCur")).toList();
        const auto base = colors.value(0).toList();
        const auto edge = colors.value(3).toList();
        for (int i = 0; i < 3; ++i) {
            m_data.uInkBase[i] = base.value(i).toFloat();
            m_data.uInkEdge[i] = edge.value(i).toFloat();
        }
        const auto motion = frame.value(QStringLiteral("inkMotion")).toMap();
        const auto score = frame.value(QStringLiteral("score")).toMap();
        m_data.uInkBase[3] = frame.value(QStringLiteral("auroraOpacity")).toFloat();
        m_data.uInkEdge[3] = motion.value(QStringLiteral("phase")).toFloat();
        m_data.uInkBands = {frame.value(QStringLiteral("low")).toFloat(),
                            frame.value(QStringLiteral("mid")).toFloat(),
                            frame.value(QStringLiteral("high")).toFloat(),
                            motion.value(QStringLiteral("grain")).toFloat()};
        m_data.uInkView = {reading.x(), reading.y(), score.value(QStringLiteral("width")).toFloat(),
                           motion.value(QStringLiteral("breadth")).toFloat()};
        auto plate = frame.value(QStringLiteral("lenses")).toList();
        plate.append(frame.value(QStringLiteral("inkSlit")));
        for (int i = 0; i < 7; ++i) {
            const auto lens = plate.value(i).toList();
            for (int j = 0; j < 4; ++j)
                m_data.uInkPlate[4 * i + j] = lens.value(j).toFloat();
        }
    }

    const float ambientGain = frame.value(QStringLiteral("ambientGain"), 1.0).toFloat();
    const QVariantList orbs = frame.value(QStringLiteral("orbs")).toList();
    int active = 0;

    for (const QVariant &entry : orbs) {
        if (active >= kMaxOrbs) break;
        const QVariantMap o = entry.toMap();
        const QString kind = o.value(QStringLiteral("kind")).toString();
        const bool isAmbient = (kind == QStringLiteral("ambient"));
        const float alpha = o.value(QStringLiteral("alpha")).toFloat() * (isAmbient ? ambientGain : 1.0f);
        if (alpha <= 0.002f) continue;

        const QVariantList col = o.value(QStringLiteral("color")).toList();
        const float r = col.size() > 0 ? col[0].toFloat() : 0.5f;
        const float g = col.size() > 1 ? col[1].toFloat() : 0.5f;
        const float b = col.size() > 2 ? col[2].toFloat() : 0.5f;

        const int base = active * 4;
        m_data.uOrbPos[base + 0] = o.value(QStringLiteral("x")).toFloat();
        m_data.uOrbPos[base + 1] = o.value(QStringLiteral("y")).toFloat();
        m_data.uOrbPos[base + 2] = o.value(QStringLiteral("radius")).toFloat();
        m_data.uOrbPos[base + 3] = o.value(QStringLiteral("softness"), 2.0).toFloat();

        m_data.uOrbCol[base + 0] = r;
        m_data.uOrbCol[base + 1] = g;
        m_data.uOrbCol[base + 2] = b;
        m_data.uOrbCol[base + 3] = alpha;

        m_data.uOrbMeta[base + 0] = o.value(QStringLiteral("band")).toFloat();
        m_data.uOrbMeta[base + 1] = isAmbient ? 1.0f : 0.0f;
        m_data.uOrbMeta[base + 2] = o.value(QStringLiteral("seed"), 0.37).toFloat();
        m_data.uOrbMeta[base + 3] = o.value(QStringLiteral("focusZ"), 0.5).toFloat();
        ++active;
    }

    m_data.uOrbCount = float(active);
    m_dirty = true;
    update();
}

QSGNode *SynesthesiaPass::updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *)
{
    auto *node = static_cast<QSGGeometryNode *>(oldNode);
    const bool created = !node;
    if (created) {
        node = new QSGGeometryNode();
        auto *geom = new QSGGeometry(QSGGeometry::defaultAttributes_TexturedPoint2D(), 4);
        geom->setDrawingMode(QSGGeometry::DrawTriangleStrip);
        node->setGeometry(geom);
        node->setFlag(QSGNode::OwnsGeometry);

        auto *mat = new SynesthesiaMaterial();
        mat->setFlag(QSGMaterial::Blending, false);
        node->setMaterial(mat);
        node->setFlag(QSGNode::OwnsMaterial);
    }

    const QRectF rect = boundingRect();
    if (created || rect != m_lastRect) {
        QSGGeometry::updateTexturedRectGeometry(node->geometry(), rect, QRectF(0.0, 0.0, 1.0, 1.0));
        node->markDirty(QSGNode::DirtyGeometry);
        m_lastRect = rect;
    }

    // Replay the last sampled frame after scene-graph recreation, including
    // when the sampler is asleep because playback is paused.
    if (created || m_dirty) {
        static_cast<SynesthesiaMaterial *>(node->material())->data = m_data;
        node->markDirty(QSGNode::DirtyMaterial);
        m_dirty = false;
    }
    return node;
}
