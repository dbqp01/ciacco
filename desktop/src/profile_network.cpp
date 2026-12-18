#include "profile_network.h"

#include <QList>
#include <QNetworkAccessManager>
#include <QNetworkReply>
#include <QNetworkRequest>
#include <QPointer>

#include <algorithm>

ProfileNetworkPolicy::ProfileNetworkPolicy(bool enabled, QObject *parent)
    : QObject(parent), m_stamp(enabled ? 1 : 0)
{}

void ProfileNetworkPolicy::setEnabled(bool enabled)
{
    const quint64 previous = stamp();
    if (bool(previous & 1) == enabled)
        return;
    m_stamp.store(previous + 1, std::memory_order_release);
    if (!enabled)
        emit revoked(previous);
}

namespace {
class ProfileNetworkManager final : public QNetworkAccessManager
{
public:
    ProfileNetworkManager(const ProfileNetworkPolicy &policy, QObject *parent)
        : QNetworkAccessManager(parent), m_policy(policy)
    {
        connect(&policy, &ProfileNetworkPolicy::revoked, this, [this](quint64 stamp) {
            const auto replies = m_requests;
            for (const auto &[reply, revision] : replies) {
                if (reply && !reply->isFinished() && revision <= stamp)
                    reply->abort();
            }
        });
    }

protected:
    QNetworkReply *createRequest(Operation operation, const QNetworkRequest &request,
                                 QIODevice *outgoing) override
    {
        const auto scheme = request.url().scheme();
        const bool remote = scheme == QStringLiteral("http") || scheme == QStringLiteral("https")
                            || scheme == QStringLiteral("ftp");
        if (!remote)
            return QNetworkAccessManager::createRequest(operation, request, outgoing);
        const auto stamp = m_policy.stamp();
        if (!(stamp & 1)) {
            // A deliberately invalid URL gives QML its normal reply/error path
            // without resolving or dialing the caller's address.
            return QNetworkAccessManager::createRequest(GetOperation, QNetworkRequest(QUrl()));
        }
        auto *reply = QNetworkAccessManager::createRequest(operation, request, outgoing);
        m_requests.erase(std::remove_if(m_requests.begin(), m_requests.end(), [](const auto &entry) {
            return !entry.first || entry.first->isFinished();
        }), m_requests.end());
        m_requests.append({ QPointer<QNetworkReply>(reply), stamp });
        return reply;
    }

private:
    const ProfileNetworkPolicy &m_policy;
    QList<std::pair<QPointer<QNetworkReply>, quint64>> m_requests;
};
}

QNetworkAccessManager *ProfileNetworkFactory::create(QObject *parent)
{
    return new ProfileNetworkManager(m_policy, parent);
}
