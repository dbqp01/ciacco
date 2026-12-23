#pragma once

#include "track_catalog.h"

// A catalog shares the original local rows; only loaded provider rows enter
// from QML. Delegates receive one row at a time, without cloning the library.
class AlbumListingModel : public QAbstractListModel
{
    Q_OBJECT
    Q_PROPERTY(TrackCatalog *catalog READ catalog WRITE setCatalog NOTIFY catalogChanged)
    Q_PROPERTY(QVariantList suppliedRows READ suppliedRows WRITE setSuppliedRows NOTIFY suppliedRowsChanged)
    Q_PROPERTY(bool includeLocal READ includeLocal WRITE setIncludeLocal NOTIFY includeLocalChanged)
    Q_PROPERTY(QString sortMode READ sortMode WRITE setSortMode NOTIFY sortModeChanged)
    Q_PROPERTY(QString unknownArtist READ unknownArtist WRITE setUnknownArtist NOTIFY unknownArtistChanged)
    Q_PROPERTY(int count READ count NOTIFY projectionChanged)
    Q_PROPERTY(QVariant first READ first NOTIFY projectionChanged)

public:
    using QAbstractListModel::QAbstractListModel;
    TrackCatalog *catalog() const { return m_catalog; }
    const QVariantList &suppliedRows() const { return m_supplied; }
    bool includeLocal() const { return m_includeLocal; }
    QString sortMode() const { return m_sort; }
    QString unknownArtist() const { return m_unknownArtist; }
    int count() const { return int(m_order.size()); }
    QVariant first() const { return at(0); }
    Q_INVOKABLE QVariant at(int i) const;
    void setCatalog(TrackCatalog *value);
    void setSuppliedRows(const QVariantList &value);
    void setIncludeLocal(bool value);
    void setSortMode(const QString &value);
    void setUnknownArtist(const QString &value);
    int rowCount(const QModelIndex &parent = {}) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

signals:
    void catalogChanged();
    void suppliedRowsChanged();
    void includeLocalChanged();
    void sortModeChanged();
    void unknownArtistChanged();
    void projectionChanged();

private:
    void rebuild();
    QPointer<TrackCatalog> m_catalog;
    QMetaObject::Connection m_connection, m_destroyed;
    QVariantList m_local, m_remote, m_supplied;
    QList<int> m_order; // local index (>=0), or complement of remote index (<0).
    QString m_sort = QStringLiteral("title"), m_unknownArtist;
    bool m_includeLocal = true;
};
