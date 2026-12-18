// SPDX-License-Identifier: MIT
#pragma once

#include <QAbstractListModel>
#include <QHash>
#include <QVariantMap>
#include <QVector>

// Structured read model for track statistics. A row retains only identity and
// statistics, never artwork, tags, paths to lyrics or the complete track map.
// Owner must reset this alongside a structural library replacement.
class TrackStatisticsModel final : public QAbstractListModel {
public:
    enum Role { TrackId = Qt::UserRole + 1, PlayCount, SkipCount, LastPlayed, Love, Rating };
    explicit TrackStatisticsModel(QObject *parent = nullptr) : QAbstractListModel(parent) {}

    int rowCount(const QModelIndex &parent = {}) const override {
        return parent.isValid() ? 0 : int(m_rows.size());
    }

    QHash<int, QByteArray> roleNames() const override {
        return {{TrackId, "trackId"}, {PlayCount, "playCount"}, {SkipCount, "skipCount"},
                {LastPlayed, "dateLastPlayed"}, {Love, "love"}, {Rating, "rating"}};
    }

    QVariant data(const QModelIndex &idx, int role) const override {
        if (!idx.isValid() || idx.model() != this || idx.column() != 0
            || idx.row() < 0 || idx.row() >= m_rows.size())
            return {};
        const Item &item = m_rows.at(idx.row());
        if (role == TrackId)
            return item.id;
        if (role >= PlayCount && role <= Rating)
            return item.value[role - PlayCount];
        return {};
    }

    void replace(const QVariantList &tracks) {
        QVector<Item> rows;
        QHash<qint64, int> index;
        rows.reserve(tracks.size());
        index.reserve(tracks.size());
        for (const auto &value : tracks) {
            const QVariantMap track = value.toMap();
            Item next;
            next.id = track.value(QStringLiteral("id")).toLongLong();
            next.path = track.value(QStringLiteral("path")).toString();
            if (next.id <= 0 || next.path.isEmpty() || index.contains(next.id))
                continue;
            for (int i = 0; i < fieldCount; ++i)
                next.value[i] = track.value(QLatin1StringView(fields[i])).toLongLong();
            index.insert(next.id, int(rows.size()));
            rows.push_back(std::move(next));
        }
        beginResetModel();
        m_rows.swap(rows);
        m_index.swap(index);
        endResetModel();
    }

    // Partial patches must not clear unrelated statistics. Matching both id
    // and path prevents a delayed event from mutating a recycled SQLite id.
    bool applyDelta(const QVariantMap &patch) {
        const qint64 id = patch.value(QStringLiteral("id")).toLongLong();
        const auto it = m_index.constFind(id);
        if (it == m_index.cend())
            return false;
        const int row = it.value();
        Item &item = m_rows[row];
        if (item.path != patch.value(QStringLiteral("path")).toString())
            return false;
        QList<int> roles;
        for (int i = 0; i < fieldCount; ++i) {
            const auto incoming = patch.constFind(QLatin1StringView(fields[i]).toString());
            if (incoming == patch.cend())
                continue;
            bool ok = false;
            const qint64 next = incoming.value().toLongLong(&ok);
            if (ok && item.value[i] != next) {
                item.value[i] = next;
                roles.append(PlayCount + i);
            }
        }
        if (roles.isEmpty())
            return false;
        const QModelIndex changed = index(row, 0);
        emit dataChanged(changed, changed, roles);
        return true;
    }

private:
    static constexpr int fieldCount = 5;
    static constexpr const char *fields[fieldCount] = {
        "playCount", "skipCount", "dateLastPlayed", "love", "rating"
    };
    struct Item {
        qint64 id = -1;
        QString path;
        qint64 value[fieldCount]{};
    };
    QVector<Item> m_rows;
    QHash<qint64, int> m_index;
};
