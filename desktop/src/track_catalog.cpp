#include "track_catalog.h"
#include "qml_text.h"

#include <QCollator>
#include <QJSValue>
#include <QLocale>
#include <QRegularExpression>
#include <QSet>
#include <array>
#include <algorithm>
#include <utility>

namespace {
using Ranked = QList<std::pair<qint64, int>>;

// Width is 8 or 12. Equal scores keep source order, like QML's stable sort.
void keep(Ranked &top, int limit, qint64 score, int row)
{
    if (top.size() == limit && score <= top.constLast().first)
        return;
    auto pos = std::find_if(top.begin(), top.end(), [score](const auto &v) { return score > v.first; });
    top.insert(pos, {score, row});
    if (top.size() > limit) top.removeLast();
}

QList<int> indices(const Ranked &ranked)
{
    QList<int> out;
    for (const auto &v : ranked) out.append(v.second);
    return out;
}

QString stripMarks(QString text, bool spanishSort = false)
{
    static const QRegularExpression marks(QStringLiteral("[\\x{0300}-\\x{036f}]"));
    text = text.normalized(QString::NormalizationForm_D);
    if (spanishSort)
        text.replace(QStringLiteral("n\u0303"), QStringLiteral("\u00f1"));
    return text.remove(marks);
}

} // namespace

QString ciaccoCollectionSortText(QString text, bool spanish)
{
    text = stripMarks(QLocale().toLower(text), spanish);
    static const QRegularExpression runs(QStringLiteral("[0-9]+"));
    auto it = runs.globalMatch(text);
    if (!it.hasNext()) return text;
    QString result;
    qsizetype offset = 0;
    while (it.hasNext()) {
        const auto m = it.next();
        result += QStringView{text}.sliced(offset, m.capturedStart() - offset);
        auto digits = m.capturedView();
        while (digits.size() > 1 && digits.front() == QLatin1Char('0')) digits = digits.sliced(1);
        result += QString::number(digits.size()).rightJustified(10, QLatin1Char('0'));
        result += digits;
        offset = m.capturedEnd();
    }
    result += QStringView{text}.sliced(offset);
    return result;
}

void TrackCatalog::setLibrarySource(QObject *source)
{
    if (m_source == source) return;
    disconnect(m_connection);
    disconnect(m_destroyed);
    m_source = source;
    if (source) {
        m_connection = source->metaObject()->indexOfSignal("libraryCatalogChanged()") >= 0
            ? connect(source, SIGNAL(libraryCatalogChanged()), this, SLOT(refresh()))
            : connect(source, SIGNAL(libraryChanged()), this, SLOT(refresh()));
        m_destroyed = connect(source, &QObject::destroyed, this, [this] {
            m_source.clear();
            refresh();
            emit librarySourceChanged();
        });
    }
    refresh();
    emit librarySourceChanged();
}

void TrackCatalog::refresh()
{
    const QVariant value = m_source ? m_source->property("library") : QVariant{};
    // QML fixture sources expose a JS object; the production bridge already
    // returns QVariantMap, sharing the underlying QList and maps without V4.
    const QVariantMap library = value.metaType() == QMetaType::fromType<QJSValue>()
        ? value.value<QJSValue>().toVariant().toMap() : value.toMap();
    const auto rows = library.value(QStringLiteral("tracks")).toList();
    const auto albums = library.value(QStringLiteral("albums")).toList();
    const auto artists = library.value(QStringLiteral("artists")).toList();
    if (artists != m_artists) {
        m_artists = artists;
        Ranked top;
        for (int i = 0; i < artists.size(); ++i)
            keep(top, 5, artists.at(i).toMap().value(QStringLiteral("trackCount")).toLongLong(), i);
        QVariantList home;
        for (const auto &entry : std::as_const(top)) home.append(artists.at(entry.second));
        if (m_homeArtists != home) {
            m_homeArtists = home;
            emit homeArtistsChanged();
        }
    }
    const bool albumsChanged = albums != m_albums;
    if (albumsChanged) {
        m_albums = albums;
        m_albumRows.clear();
        m_albumRows.reserve(albums.size());
        for (int i = 0; i < albums.size(); ++i) {
            const auto key = albums.at(i).toMap().value(QStringLiteral("albumKey")).toString();
            if (!m_albumRows.contains(key)) m_albumRows.insert(key, i);
        }
    }
    if (m_rows == rows) {
        if (albumsChanged) emit albumCatalogChanged();
        return;
    }
    m_albumTracksIndexed = false;
    m_tracksByAlbum.clear();
    m_rows = rows;
    m_duration = 0;
    m_ids.clear();
    m_ids.reserve(rows.size());
    m_favorites.clear();
    Ranked recent, played, added;
    for (int i = 0; i < rows.size(); ++i) {
        const auto row = rows.at(i).toMap();
        const auto id = row.constFind(QStringLiteral("id"));
        if (id != row.cend()) m_ids.insert(id.value().toLongLong(), i);
        m_duration += row.value(QStringLiteral("durationMs")).toLongLong();
        if (row.value(QStringLiteral("love")).toInt() > 0) m_favorites.append(i);
        const auto last = row.value(QStringLiteral("dateLastPlayed")).toLongLong();
        const auto plays = row.value(QStringLiteral("playCount")).toLongLong();
        if (last > 0) keep(recent, 8, last, i);
        if (plays > 0) keep(played, 8, plays, i);
        keep(added, 12, row.value(QStringLiteral("dateAdded")).toLongLong(), i);
    }
    m_recent = indices(recent);
    m_played = indices(played);
    m_added = indices(added);
    if (albumsChanged) emit albumCatalogChanged();
    emit changed();
}

QVariant TrackCatalog::albumFor(const QString &key) const
{
    const auto it = m_albumRows.constFind(key);
    return it == m_albumRows.cend() ? QVariant{} : m_albums.at(it.value());
}

QVariantList TrackCatalog::albumTracks(const QString &key) const
{
    // Build on first album use, never on a playback tick or a track-only startup.
    if (!m_albumTracksIndexed) {
        for (int i = 0; i < m_rows.size(); ++i) {
            const auto album = m_rows.at(i).toMap().value(QStringLiteral("albumKey")).toString();
            m_tracksByAlbum[album].append(i);
        }
        m_albumTracksIndexed = true;
    }
    auto rows = m_tracksByAlbum.value(key);
    std::stable_sort(rows.begin(), rows.end(), [this](int lhs, int rhs) {
        const auto a = m_rows.at(lhs).toMap(), b = m_rows.at(rhs).toMap();
        const auto ad = a.value(QStringLiteral("discNumber")).toInt();
        const auto bd = b.value(QStringLiteral("discNumber")).toInt();
        return ad != bd ? ad < bd : a.value(QStringLiteral("trackNumber")).toInt() < b.value(QStringLiteral("trackNumber")).toInt();
    });
    return pick(rows);
}

QVariantList TrackCatalog::topAlbums(const QString &mode, int limit) const
{
    QList<int> rows;
    rows.reserve(m_albums.size());
    for (int i = 0; i < m_albums.size(); ++i) rows.append(i);
    const auto wanted = std::clamp(limit, 0, int(rows.size()));
    const auto field = mode == QStringLiteral("year") ? QStringLiteral("year")
                     : mode == QStringLiteral("added") ? QStringLiteral("dateAdded") : QString();
    const QCollator collator;
    std::partial_sort(rows.begin(), rows.begin() + wanted, rows.end(), [&](int lhs, int rhs) {
        const auto a = m_albums.at(lhs).toMap(), b = m_albums.at(rhs).toMap();
        if (!field.isEmpty()) {
            const auto x = a.value(field).toLongLong(), y = b.value(field).toLongLong();
            return x == y ? lhs < rhs : x > y;
        }
        const auto cmp = collator.compare(a.value(QStringLiteral("title")).toString(), b.value(QStringLiteral("title")).toString());
        return cmp == 0 ? lhs < rhs : cmp < 0;
    });
    QVariantList result;
    result.reserve(wanted);
    for (int i = 0; i < wanted; ++i) result.append(m_albums.at(rows.at(i)));
    return result;
}


QVariantList TrackCatalog::pick(const QList<int> &indices) const
{
    QVariantList result;
    result.reserve(indices.size());
    for (int row : indices) result.append(m_rows.at(row));
    return result;
}

QVariant TrackCatalog::byId(qint64 id) const
{
    const auto it = m_ids.constFind(id);
    return it == m_ids.cend() ? QVariant{} : m_rows.at(it.value());
}

QVariantList TrackCatalog::stationCandidates(const QVariantMap &seed, const QVariantMap &exclusions) const
{
    constexpr int limit = 15;
    const auto paths = exclusions.value(QStringLiteral("tracks")).toStringList();
    const auto artists = exclusions.value(QStringLiteral("artists")).toStringList();
    const QSet<QString> excludedPaths(paths.begin(), paths.end()), excludedArtists(artists.begin(), artists.end());
    QSet<QString> seedCredits;
    for (const auto &name : seed.value(QStringLiteral("artists")).toStringList()) {
        const auto credit = ciaccoJsTrimmed(name).toLower();
        if (!credit.isEmpty()) seedCredits.insert(credit);
    }
    const auto seedId = seed.value(QStringLiteral("id")).toLongLong();
    std::array<QVariantList, 4> pools;
    for (const auto &value : m_rows) {
        const auto row = value.toMap();
        const auto id = row.value(QStringLiteral("id")).toLongLong();
        const auto path = row.value(QStringLiteral("path")).toString();
        if (id <= 0 || id == seedId || path.isEmpty() || path.contains(QStringLiteral("://"))
            || excludedPaths.contains(path)) continue;
        bool match = false, excluded = false;
        for (const auto &name : row.value(QStringLiteral("artists")).toStringList()) {
            const auto credit = ciaccoJsTrimmed(name).toLower();
            if (excludedArtists.contains(credit)) { excluded = true; break; }
            match |= seedCredits.contains(credit);
        }
        if (excluded) continue;
        auto &pool = pools[(match ? 0 : 2) + (row.value(QStringLiteral("love")).toInt() > 0 ? 0 : 1)];
        if (pool.size() < limit) pool.append(id);
        if (pools.front().size() == limit) break;
    }
    QVariantList result;
    for (const auto &pool : pools) {
        for (const auto &id : pool) {
            result.append(id);
            if (result.size() == limit) return result;
        }
    }
    return result;
}

void TrackListingModel::setCatalog(TrackCatalog *value)
{
    if (m_catalog == value) return;
    disconnect(m_connection);
    disconnect(m_destroyed);
    m_catalog = value;
    if (value) {
        m_connection = connect(value, &TrackCatalog::changed, this, &TrackListingModel::rebuild);
        m_destroyed = connect(value, &QObject::destroyed, this, [this] {
            m_catalog.clear();
            rebuild();
            emit catalogChanged();
        });
    }
    rebuild();
    emit catalogChanged();
}

void TrackListingModel::setSuppliedRows(const QVariantList &value)
{
    if (m_supplied == value) return;
    m_supplied = value;
    if (!m_catalog) rebuild();
    emit suppliedRowsChanged();
}

void TrackListingModel::setSortMode(const QString &value)
{
    if (m_sort == value) return;
    m_sort = value;
    rebuild();
    emit sortModeChanged();
}

void TrackListingModel::setAscending(bool value)
{
    if (m_ascending == value) return;
    m_ascending = value;
    rebuild();
    emit ascendingChanged();
}

void TrackListingModel::setFilter(const QString &value)
{
    if (m_filter == value) return;
    m_filter = value;
    rebuild();
    emit filterChanged();
}

void TrackListingModel::setUnknownArtist(const QString &value)
{
    if (m_unknownArtist == value) return;
    m_unknownArtist = value;
    if (m_sort == QStringLiteral("artist")) rebuild();
    emit unknownArtistChanged();
}

int TrackListingModel::rowCount(const QModelIndex &parent) const { return parent.isValid() ? 0 : count(); }
QHash<int, QByteArray> TrackListingModel::roleNames() const { return {{Qt::UserRole + 1, "trackData"}}; }
QVariant TrackListingModel::data(const QModelIndex &index, int role) const
{
    return index.isValid() && role == Qt::UserRole + 1 ? at(index.row()) : QVariant{};
}
QVariant TrackListingModel::at(int index) const
{
    return index >= 0 && index < count() ? m_projectedRows.at(m_order.at(index)) : QVariant{};
}
QVariantList TrackListingModel::snapshot() const
{
    QVariantList result;
    result.reserve(count());
    for (const auto i : m_order) result.append(m_projectedRows.at(i));
    return result;
}
bool TrackListingModel::localRowIds(QVariantList &ids, bool &contextEligible) const
{
    ids.reserve(count());
    contextEligible = count() <= 4000;
    for (const auto i : m_order) {
        const auto row = m_projectedRows.at(i).toMap();
        const auto path = row.value(QStringLiteral("path")).toString();
        if (path.startsWith(QStringLiteral("plugin://"))) return false;
        const auto id = row.value(QStringLiteral("id")).toLongLong();
        if (contextEligible && (id <= 0 || path.contains(QStringLiteral("://")))) contextEligible = false;
        ids.append(id);
    }
    return true;
}

int TrackListingModel::indexOf(const QString &path, const QVariant &id) const
{
    int firstId = -1;
    for (int i = 0; i < count(); ++i) {
        const auto row = m_projectedRows.at(m_order.at(i)).toMap();
        if (!path.isEmpty() && row.value(QStringLiteral("path")).toString() == path) return i;
        if (firstId < 0 && !id.isNull() && row.value(QStringLiteral("id")) == id) firstId = i;
    }
    return firstId;
}

void TrackListingModel::rebuild()
{
    const auto input = rows();
    const bool spanish = QLocale().language() == QLocale::Spanish;
    const QCollator collator;
    QString numericField;
    if (m_sort == QStringLiteral("year")) numericField = QStringLiteral("year");
    else if (m_sort == QStringLiteral("duration")) numericField = QStringLiteral("durationMs");
    else if (m_sort == QStringLiteral("added")) numericField = QStringLiteral("dateAdded");
    else if (m_sort == QStringLiteral("plays")) numericField = QStringLiteral("playCount");
    struct Key { int row; qint64 number; QString text; };
    QList<Key> keys;
    keys.reserve(input.size());
    qint64 duration = 0;
    for (int i = 0; i < input.size(); ++i) {
        const auto row = input.at(i).toMap();
        if (!m_filter.isEmpty()) {
            const QStringList parts = {row.value(QStringLiteral("title")).toString(),
                row.value(QStringLiteral("albumTitle")).toString(), row.value(QStringLiteral("fileName")).toString(),
                row.value(QStringLiteral("artists")).toStringList().join(QLatin1Char(' ')),
                row.value(QStringLiteral("genres")).toStringList().join(QLatin1Char(' ')),
                row.value(QStringLiteral("_metaLabel")).toString()};
            if (!stripMarks(parts.join(QLatin1Char(' '))).toLower().contains(m_filter)) continue;
        }
        duration += std::max(qint64(0), row.value(QStringLiteral("durationMs")).toLongLong());
        if (!numericField.isEmpty()) {
            keys.append({i, row.value(numericField).toLongLong(), {}});
        } else {
            QString name;
            if (m_sort == QStringLiteral("artist")) {
                name = row.value(QStringLiteral("artists")).toStringList().join(QStringLiteral(", "));
                if (name.isEmpty()) name = row.value(QStringLiteral("albumArtists")).toStringList().join(QStringLiteral(", "));
                if (name.isEmpty()) name = m_unknownArtist;
            } else if (m_sort == QStringLiteral("album")) {
                name = row.value(QStringLiteral("albumTitle")).toString();
            } else {
                name = row.value(QStringLiteral("title")).toString();
                if (name.isEmpty()) name = row.value(QStringLiteral("fileName")).toString();
            }
            keys.append({i, 0, ciaccoCollectionSortText(name, spanish)});
        }
    }
    std::sort(keys.begin(), keys.end(), [&](const Key &a, const Key &b) {
        const int cmp = numericField.isEmpty() ? collator.compare(a.text, b.text)
            : a.number < b.number ? -1 : a.number > b.number ? 1 : 0;
        return cmp ? (m_ascending ? cmp < 0 : cmp > 0) : a.row < b.row;
    });
    // Each model index identifies a rank/slot, not a recording. Replacing its
    // trackData (including a new order) must rebind the existing delegate so
    // scroll/focus is preserved and the row can retire actions for the old ID.
    // Transport and navigation still use the recording's explicit ID and path.
    const bool reset = keys.size() != m_order.size();
    if (reset) beginResetModel();
    m_projectedRows = input;
    m_order.clear();
    m_order.reserve(keys.size());
    for (const auto &key : std::as_const(keys)) m_order.append(key.row);
    m_duration = duration;
    if (reset) endResetModel();
    else if (count()) emit dataChanged(index(0), index(count() - 1), {Qt::UserRole + 1});
    emit projectionChanged();
}
