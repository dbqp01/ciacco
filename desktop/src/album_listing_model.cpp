#include "album_listing_model.h"

#include <QCollator>
#include <QLocale>
#include <QSet>
#include <algorithm>
#include <utility>

void AlbumListingModel::setCatalog(TrackCatalog *value)
{
    if (m_catalog == value) return;
    disconnect(m_connection);
    disconnect(m_destroyed);
    m_catalog = value;
    if (value) {
        m_connection = connect(value, &TrackCatalog::albumCatalogChanged, this, &AlbumListingModel::rebuild);
        m_destroyed = connect(value, &QObject::destroyed, this, [this] {
            m_catalog.clear();
            rebuild();
            emit catalogChanged();
        });
    }
    rebuild();
    emit catalogChanged();
}

void AlbumListingModel::setSuppliedRows(const QVariantList &value)
{
    if (m_supplied == value) return;
    m_supplied = value;
    rebuild();
    emit suppliedRowsChanged();
}

void AlbumListingModel::setSortMode(const QString &value)
{
    if (m_sort == value) return;
    m_sort = value;
    rebuild();
    emit sortModeChanged();
}

void AlbumListingModel::setIncludeLocal(bool value)
{
    if (m_includeLocal == value) return;
    m_includeLocal = value;
    rebuild();
    emit includeLocalChanged();
}

void AlbumListingModel::setUnknownArtist(const QString &value)
{
    if (m_unknownArtist == value) return;
    m_unknownArtist = value;
    if (m_sort == QStringLiteral("artist")) rebuild();
    emit unknownArtistChanged();
}

int AlbumListingModel::rowCount(const QModelIndex &parent) const { return parent.isValid() ? 0 : count(); }
QHash<int, QByteArray> AlbumListingModel::roleNames() const { return {{Qt::UserRole + 1, "albumData"}}; }

QVariant AlbumListingModel::data(const QModelIndex &index, int role) const
{
    return index.isValid() && role == Qt::UserRole + 1 ? at(index.row()) : QVariant{};
}

QVariant AlbumListingModel::at(int index) const
{
    if (index < 0 || index >= count()) return {};
    const auto row = m_order.at(index);
    return row < 0 ? m_remote.at(~row) : m_local.at(row);
}

void AlbumListingModel::rebuild()
{
    const auto local = m_includeLocal && m_catalog ? m_catalog->albums() : QVariantList{};
    const auto remote = m_supplied;
    const bool byArtist = m_sort == QStringLiteral("artist");
    const bool dated = m_sort == QStringLiteral("releaseYear");
    const bool byYear = dated || m_sort == QStringLiteral("year");
    const bool byAdded = m_sort == QStringLiteral("dateAdded");
    const bool spanish = QLocale().language() == QLocale::Spanish;
    struct SortRow { int row; qint64 number; QString key; };
    QList<SortRow> keys;
    keys.reserve(local.size() + remote.size());
    QSet<QString> localKeys;
    auto append = [&](const QVariantList &source, bool isLocal) {
        for (int i = 0; i < source.size(); ++i) {
            const auto item = source.at(i).toMap();
            const auto yearValue = item.value(QStringLiteral("year"));
            const auto year = yearValue.toLongLong();
            if (dated && (year < 1 || year > 9999 || yearValue.toDouble() != double(year)
                          || yearValue.metaType() == QMetaType::fromType<QString>()
                          || yearValue.metaType() == QMetaType::fromType<bool>())) continue;
            if (isLocal) {
                const auto key = item.value(QStringLiteral("albumKey")).toString();
                if (key.isEmpty() || localKeys.contains(key)) continue;
                localKeys.insert(key);
                if (item.value(QStringLiteral("title")).toString().isEmpty()) continue;
            }
            const auto n = byYear ? year : byAdded ? item.value(QStringLiteral("dateAdded")).toLongLong() : 0;
            QString text;
            if (byArtist) {
                auto credits = item.value(QStringLiteral("albumArtists")).toStringList();
                if (credits.isEmpty()) credits = item.value(QStringLiteral("artists")).toStringList();
                text = credits.isEmpty() ? m_unknownArtist : credits.join(QStringLiteral(", "));
            } else if (!byAdded) {
                text = item.value(QStringLiteral("title")).toString();
            }
            keys.append({isLocal ? i : ~i, n, byAdded ? QString{} : ciaccoCollectionSortText(std::move(text), spanish)});
        }
    };
    append(local, true);
    append(remote, false);
    const QCollator collator;
    std::stable_sort(keys.begin(), keys.end(), [&](const SortRow &a, const SortRow &b) {
        if (a.number != b.number) return a.number > b.number;
        return !byAdded && collator.compare(a.key, b.key) < 0;
    });
    const bool reset = keys.size() != count();
    if (reset) beginResetModel();
    m_local = local;
    m_remote = remote;
    m_order.clear();
    m_order.reserve(keys.size());
    for (const auto &entry : std::as_const(keys)) m_order.append(entry.row);
    if (reset) endResetModel();
    else if (count()) emit dataChanged(index(0), index(count() - 1), {Qt::UserRole + 1});
    emit projectionChanged();
}
