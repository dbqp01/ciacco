#pragma once

#include <QAbstractListModel>
#include <QHash>
#include <QPointer>
#include <QVariantList>

QString ciaccoCollectionSortText(QString text, bool spanish);

// Local library order and metadata stay authoritative in CoreBridge. This index
// shares its QVariantList and stores row numbers, not a second catalog of maps.
class TrackCatalog : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QObject *librarySource READ librarySource WRITE setLibrarySource NOTIFY librarySourceChanged)
    Q_PROPERTY(int count READ count NOTIFY changed)
    Q_PROPERTY(int albumCount READ albumCount NOTIFY albumCatalogChanged)
    Q_PROPERTY(QVariantList homeArtists READ homeArtists NOTIFY homeArtistsChanged)
    Q_PROPERTY(double totalHours READ totalHours NOTIFY changed)
    Q_PROPERTY(QVariantList recent READ recent NOTIFY changed)
    Q_PROPERTY(QVariantList mostPlayed READ mostPlayed NOTIFY changed)
    Q_PROPERTY(QVariantList added READ added NOTIFY changed)
    Q_PROPERTY(QVariantList favorites READ favorites NOTIFY changed)

public:
    using QObject::QObject;
    QObject *librarySource() const { return m_source; }
    void setLibrarySource(QObject *source);
    const QVariantList &rows() const { return m_rows; }
    int count() const { return int(m_rows.size()); }
    int albumCount() const { return int(m_albums.size()); }
    const QVariantList &albums() const { return m_albums; }
    Q_INVOKABLE QVariant albumFor(const QString &key) const;
    Q_INVOKABLE QVariantList albumTracks(const QString &key) const;
    Q_INVOKABLE QVariantList topAlbums(const QString &mode, int limit) const;
    double totalHours() const { return m_duration / 3600000.0; }
    QVariantList recent() const { return pick(m_recent); }
    QVariantList homeArtists() const { return m_homeArtists; }
    QVariantList mostPlayed() const { return pick(m_played); }
    QVariantList added() const { return pick(m_added); }
    QVariantList favorites() const { return pick(m_favorites); }
    Q_INVOKABLE QVariant byId(qint64 id) const;
    Q_INVOKABLE QVariantList stationCandidates(const QVariantMap &seed, const QVariantMap &exclusions) const;

signals:
    void librarySourceChanged();
    void albumCatalogChanged();
    void homeArtistsChanged();
    void changed();

private slots:
    void refresh();

private:
    QVariantList pick(const QList<int> &indices) const;
    QPointer<QObject> m_source;
    QMetaObject::Connection m_connection, m_destroyed;
    QVariantList m_rows, m_albums, m_artists, m_homeArtists;
    QHash<QString, int> m_albumRows;
    mutable QHash<QString, QList<int>> m_tracksByAlbum;
    mutable bool m_albumTracksIndexed = false;
    QHash<qint64, int> m_ids;
    QList<int> m_recent, m_played, m_added, m_favorites;
    qint64 m_duration = 0;
};

// A view owns its projection, never its own copy of the native source rows.
// Hybrid identity and merge policy stay upstream; ordering is stable for ties.
class TrackListingModel : public QAbstractListModel
{
    Q_OBJECT
    Q_PROPERTY(TrackCatalog *catalog READ catalog WRITE setCatalog NOTIFY catalogChanged)
    Q_PROPERTY(QVariantList suppliedRows READ suppliedRows WRITE setSuppliedRows NOTIFY suppliedRowsChanged)
    Q_PROPERTY(QString sortMode READ sortMode WRITE setSortMode NOTIFY sortModeChanged)
    Q_PROPERTY(bool ascending READ ascending WRITE setAscending NOTIFY ascendingChanged)
    Q_PROPERTY(QString filter READ filter WRITE setFilter NOTIFY filterChanged)
    Q_PROPERTY(QString unknownArtist READ unknownArtist WRITE setUnknownArtist NOTIFY unknownArtistChanged)
    Q_PROPERTY(int count READ count NOTIFY projectionChanged)
    Q_PROPERTY(int sourceCount READ sourceCount NOTIFY projectionChanged)
    Q_PROPERTY(double durationMs READ durationMs NOTIFY projectionChanged)

public:
    using QAbstractListModel::QAbstractListModel;
    TrackCatalog *catalog() const { return m_catalog; }
    void setCatalog(TrackCatalog *value);
    QVariantList suppliedRows() const { return m_supplied; }
    void setSuppliedRows(const QVariantList &value);
    QString sortMode() const { return m_sort; }
    void setSortMode(const QString &value);
    bool ascending() const { return m_ascending; }
    void setAscending(bool value);
    QString filter() const { return m_filter; }
    void setFilter(const QString &value);
    QString unknownArtist() const { return m_unknownArtist; }
    void setUnknownArtist(const QString &value);
    int count() const { return int(m_order.size()); }
    int sourceCount() const { return int(m_projectedRows.size()); }
    double durationMs() const { return m_duration; }
    int rowCount(const QModelIndex &parent = {}) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;
    Q_INVOKABLE QVariant at(int index) const;
    Q_INVOKABLE QVariantList snapshot() const;
    // Ordered scalar IDs, with the same physical-local eligibility rules as Store.playLocalRow.
    // A plugin URI leaves the mixed-source transport entirely to its established resolver.
    bool localRowIds(QVariantList &ids, bool &contextEligible) const;
    Q_INVOKABLE int indexOf(const QString &path, const QVariant &id) const;

signals:
    void catalogChanged();
    void suppliedRowsChanged();
    void sortModeChanged();
    void ascendingChanged();
    void filterChanged();
    void unknownArtistChanged();
    void projectionChanged();

private:
    const QVariantList &rows() const { return m_catalog ? m_catalog->rows() : m_supplied; }
    void rebuild();
    QPointer<TrackCatalog> m_catalog;
    QMetaObject::Connection m_connection, m_destroyed;
    QVariantList m_supplied;
    // Keep row indices and their backing snapshot in the same generation across signals.
    QVariantList m_projectedRows;
    QList<int> m_order;
    QString m_sort = QStringLiteral("title");
    bool m_ascending = true;
    QString m_filter, m_unknownArtist;
    qint64 m_duration = 0;
};
