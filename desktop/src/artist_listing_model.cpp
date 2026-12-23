#include "artist_listing_model.h"
#include "qml_text.h"

#include <QJSValue>
#include <utility>

namespace {
QString artwork(const QVariantMap &row)
{
    const auto value = row.value(QStringLiteral("artworkId"));
    if (!value.isValid() || value.isNull()) return {};
    if (value.metaType() != QMetaType::fromType<QString>() && !value.toBool()) return {};
    return value.toString();
}
void addCover(QHash<QString, QString> &covers, const QString &name, const QString &path)
{
    const auto key = name.toLower();
    if (!covers.contains(key)) covers.insert(key, path);
}
} // namespace

void ArtistListingModel::setLibrarySource(QObject *source)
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

void ArtistListingModel::refresh()
{
    const auto v = m_source ? m_source->property("library") : QVariant{};
    // Only QML fixtures supply QJSValue. Production shares native QVariantList backing.
    const auto library = v.metaType() == QMetaType::fromType<QJSValue>()
        ? v.value<QJSValue>().toVariant().toMap() : v.toMap();
    const auto artists = library.value(QStringLiteral("artists")).toList();
    const auto albums = library.value(QStringLiteral("albums")).toList();
    const auto tracks = library.value(QStringLiteral("tracks")).toList();
    const bool artistChange = m_artists != artists;
    if (m_albums != albums || m_tracks != tracks) {
        m_albums = albums;
        m_tracks = tracks;
        indexCovers();
    }
    if (artistChange) {
        beginResetModel();
        m_artists = artists;
        indexNames();
        rebuild();
    }
}

void ArtistListingModel::indexCovers()
{
    m_covers.clear();
    m_sleeves.clear();
    for (const auto &v : std::as_const(m_albums)) {
        const auto row = v.toMap();
        const auto path = artwork(row);
        if (path.isEmpty()) continue;
        const auto key = row.value(QStringLiteral("albumKey")).toString();
        if (!key.isEmpty()) m_sleeves.insert(key, path);
        auto names = row.value(QStringLiteral("albumArtists")).toStringList();
        if (names.isEmpty()) {
            names = row.value(QStringLiteral("artists")).toStringList();
            if (names.size() != 1) continue;
        }
        for (const auto &name : std::as_const(names)) addCover(m_covers, name, path);
    }
    m_trackCoversPending = !m_tracks.isEmpty();
    ++m_coverRevision;
    emit coversChanged();
}

void ArtistListingModel::indexTrackCovers()
{
    // Album-owner art is final. Walk tracks only on a miss, once per revision.
    // A guest fallback may still lose to a later lead; finish this pass before returning.
    m_trackCoversPending = false;
    QHash<QString, QString> guests;
    for (const auto &v : std::as_const(m_tracks)) {
        const auto row = v.toMap();
        auto path = artwork(row);
        if (path.isEmpty()) path = m_sleeves.value(row.value(QStringLiteral("albumKey")).toString());
        if (path.isEmpty()) continue;
        const auto owners = row.value(QStringLiteral("albumArtists")).toStringList();
        for (const auto &name : owners) addCover(m_covers, name, path);
        const auto credits = row.value(QStringLiteral("artists")).toStringList();
        for (qsizetype i = 0; i < credits.size(); ++i)
            addCover(i == 0 ? m_covers : guests, credits.at(i), path);
    }
    for (auto i = guests.cbegin(); i != guests.cend(); ++i)
        if (!m_covers.contains(i.key())) m_covers.insert(i.key(), i.value());
}

void ArtistListingModel::indexNames()
{
    m_nameIndex.clear();
    m_nameIndex.reserve(m_artists.size());
    for (int i = 0; i < m_artists.size(); ++i) {
        const auto key = m_artists.at(i).toMap().value(QStringLiteral("name")).toString().toLower();
        if (!m_nameIndex.contains(key)) m_nameIndex.insert(key, i);
    }
}

void ArtistListingModel::setBookmarks(const QVariantList &v)
{
    if (m_bookmarks == v) return;
    beginResetModel();
    m_bookmarks = v;
    rebuild();
    emit bookmarksChanged();
}

void ArtistListingModel::setSources(const QVariantList &v)
{
    if (m_sources == v) return;
    beginResetModel();
    m_sources = v;
    m_sourceIndex.clear();
    for (const auto &value : v) {
        const auto source = value.toMap();
        const auto id = source.value(QStringLiteral("id")).toString();
        if (!m_sourceIndex.contains(id)) m_sourceIndex.insert(id, source);
    }
    rebuild();
    emit sourcesChanged();
}

void ArtistListingModel::setHiddenNames(const QStringList &v)
{
    if (m_hiddenNames == v) return;
    beginResetModel();
    m_hiddenNames = v;
    m_hidden.clear();
    for (const auto &name : v) {
        const auto key = ciaccoJsTrimmed(name).toLower();
        if (!key.isEmpty()) m_hidden.insert(key);
    }
    rebuild();
    emit hiddenNamesChanged();
}

void ArtistListingModel::setMode(const QString &v)
{
    if (m_mode == v) return;
    beginResetModel();
    m_mode = v;
    rebuild();
    emit modeChanged();
}

void ArtistListingModel::setUnavailableLabel(const QString &v)
{
    if (m_unavailableLabel == v) return;
    beginResetModel();
    m_unavailableLabel = v;
    rebuild();
    emit unavailableLabelChanged();
}

void ArtistListingModel::rebuild()
{
    QList<Row> rows;
    const bool saved = m_mode == QStringLiteral("saved");
    const bool hiddenOnly = m_mode == QStringLiteral("hidden");
    int hiddenCount = 0;
    rows.reserve(saved ? m_bookmarks.size() : m_artists.size() + m_bookmarks.size());
    for (int i = 0; i < m_artists.size(); ++i) {
        const bool hidden = !m_hidden.isEmpty() && m_hidden.contains(
            ciaccoJsTrimmed(m_artists.at(i).toMap().value(QStringLiteral("name")).toString()).toLower());
        if (hidden) ++hiddenCount;
        if (!saved && hiddenOnly == hidden) rows.append({i, false});
    }
    if (!hiddenOnly) {
        for (int i = 0; i < m_bookmarks.size(); ++i) {
            if (saved || !m_bookmarks.at(i).toMap().value(QStringLiteral("providerId")).toString().isEmpty())
                rows.append({i, true});
        }
    }
    m_rows = std::move(rows);
    m_hiddenCount = hiddenCount;
    ++m_revision;
    endResetModel();
    emit projectionChanged();
}

QVariant ArtistListingModel::at(int index) const
{
    if (index < 0 || index >= m_rows.size()) return {};
    const auto &row = m_rows.at(index);
    if (!row.bookmark) {
        auto artist = m_artists.at(row.index).toMap();
        artist.insert(QStringLiteral("local"), true);
        if (m_mode == QStringLiteral("hidden")) artist.insert(QStringLiteral("hidden"), true);
        return artist;
    }
    const auto ref = m_bookmarks.at(row.index).toMap();
    const auto provider = ref.value(QStringLiteral("providerId")).toString();
    const auto name = ref.value(QStringLiteral("name")).toString();
    if (provider.isEmpty()) {
        const auto hit = m_nameIndex.constFind(name.toLower());
        QVariantMap artist = hit == m_nameIndex.cend() ? QVariantMap{{"name", name}, {"trackCount", 0}}
                                                      : m_artists.at(hit.value()).toMap();
        artist.insert(QStringLiteral("local"), true);
        artist.insert(QStringLiteral("savedReference"), ref);
        return artist;
    }
    const auto source = m_sourceIndex.value(provider, {{"id", provider}});
    const auto label = source.value(QStringLiteral("name")).toString();
    return QVariantMap{{"kind", "artist"}, {"local", false}, {"name", name},
                       {"remoteId", ref.value(QStringLiteral("remoteId"))}, {"source", source},
                       {"savedReference", ref}, {"_metaLabel", label.isEmpty() ? m_unavailableLabel : label}};
}

QString ArtistListingModel::localName(const QString &name) const
{
    const auto key = ciaccoJsTrimmed(name).toLower();
    if (key.isEmpty()) return {};
    const auto hit = m_nameIndex.constFind(key);
    return hit == m_nameIndex.cend() ? QString{} : m_artists.at(hit.value()).toMap().value(QStringLiteral("name")).toString();
}

QString ArtistListingModel::libraryArtwork(const QString &credit)
{
    if (credit.isEmpty()) return {};
    const auto key = credit.toLower();
    auto it = m_covers.constFind(key);
    if (it != m_covers.cend()) return it.value();
    if (m_trackCoversPending) indexTrackCovers();
    return m_covers.value(key);
}

int ArtistListingModel::rowCount(const QModelIndex &parent) const { return parent.isValid() ? 0 : count(); }

QVariant ArtistListingModel::data(const QModelIndex &index, int role) const
{
    return index.isValid() && role == Qt::UserRole ? at(index.row()) : QVariant{};
}

QHash<int, QByteArray> ArtistListingModel::roleNames() const { return {{Qt::UserRole, "entry"}}; }
