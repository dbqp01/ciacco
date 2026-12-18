#pragma once

#include <QObject>
#include <QQmlNetworkAccessManagerFactory>
#include <atomic>

// The QML engine may create managers in both GUI and image-loader threads.
class ProfileNetworkPolicy final : public QObject
{
    Q_OBJECT
public:
    explicit ProfileNetworkPolicy(bool enabled, QObject *parent = nullptr);
    quint64 stamp() const { return m_stamp.load(std::memory_order_acquire); }
    void setEnabled(bool enabled);

signals:
    void revoked(quint64 stamp);

private:
    std::atomic<quint64> m_stamp;
};

class ProfileNetworkFactory final : public QQmlNetworkAccessManagerFactory
{
public:
    explicit ProfileNetworkFactory(ProfileNetworkPolicy &policy) : m_policy(policy) {}
    QNetworkAccessManager *create(QObject *parent) override;

private:
    ProfileNetworkPolicy &m_policy;
};
