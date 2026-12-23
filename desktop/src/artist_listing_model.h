#pragma once

#include <QAbstractListModel>
#include <QHash>
#include <QPointer>
#include <QSet>
#include <QStringList>
#include <QVariantList>

// Projection of indexed local credits and explicit bookmarks. A bookmark's
// opaque source/remote IDs are never normalized or used to merge two rows.
class ArtistListingModel : public QAbstractListModel
{
    Q_OBJECT
    Q_PROPERTY(QObject *librarySource READ librarySource WRITE setLibrarySource NOTIFY librarySourceChanged)
    Q_PROPERTY(QVariantList bookmarks READ bookmarks WRITE setBookmarks NOTIFY bookmarksChanged)
    Q_PROPERTY(QVariantList sources READ sources WRITE setSources NOTIFY sourcesChanged)
    Q_PROPERTY(QStringList hiddenNames READ hiddenNames WRITE setHiddenNames NOTIFY hiddenNamesChanged)
    Q_PROPERTY(QString mode READ mode WRITE setMode NOTIFY modeChanged)
    Q_PROPERTY(QString unavailableLabel READ unavailableLabel WRITE setUnavailableLabel NOTIFY unavailableLabelChanged)
    Q_PROPERTY(int count READ count NOTIFY projectionChanged)
    Q_PROPERTY(int hiddenCount READ hiddenCount NOTIFY projectionChanged)
    Q_PROPERTY(int revision READ revision NOTIFY projectionChanged)
    Q_PROPERTY(int coverRevision READ coverRevision NOTIFY coversChanged)

public:
    using QAbstractListModel::QAbstractListModel;
    QObject *librarySource() const { return m_source; }
    void setLibrarySource(QObject *source);
    QVariantList bookmarks() const { return m_bookmarks; }
    void setBookmarks(const QVariantList &value);
    QVariantList sources() const { return m_sources; }
    void setSources(const QVariantList &value);
    QStringList hiddenNames() const { return m_hiddenNames; }
    void setHiddenNames(const QStringList &value);
    QString mode() const { return m_mode; }
    void setMode(const QString &value);
    QString unavailableLabel() const { return m_unavailableLabel; }
    void setUnavailableLabel(const QString &value);
    int count() const { return int(m_rows.size()); }
    int revision() const { return m_revision; }
    int coverRevision() const { return m_coverRevision; }
    int hiddenCount() const { return m_hiddenCount; }
    int rowCount(const QModelIndex &parent = {}) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;
    Q_INVOKABLE QVariant at(int index) const;
    Q_INVOKABLE QString localName(const QString &name) const;
    Q_INVOKABLE QString libraryArtwork(const QString &localCredit);

signals:
    void librarySourceChanged();
    void bookmarksChanged();
    void sourcesChanged();
    void hiddenNamesChanged();
    void modeChanged();
    void unavailableLabelChanged();
    void projectionChanged();
    void coversChanged();

private slots:
    void refresh();

private:
    struct Row { int index; bool bookmark; };
    void rebuild();
    void indexCovers();
    void indexTrackCovers();
    void indexNames();

    QPointer<QObject> m_source;
    QMetaObject::Connection m_connection, m_destroyed;
    QVariantList m_artists, m_albums, m_tracks, m_bookmarks, m_sources;
    QStringList m_hiddenNames;
    QString m_mode, m_unavailableLabel;
    QHash<QString, int> m_nameIndex;
    QHash<QString, QVariantMap> m_sourceIndex;
    QSet<QString> m_hidden;
    QHash<QString, QString> m_covers, m_sleeves;
    bool m_trackCoversPending = false;
    QList<Row> m_rows;
    int m_hiddenCount = 0, m_revision = 0, m_coverRevision = 0;
};
