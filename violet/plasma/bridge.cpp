// SPDX-License-Identifier: GPL-3.0-or-later
#include <QQmlExtensionPlugin>
#include <QtDBus>
#include <QtQml>

#ifdef VIOLET_AUDIO
namespace Audio {
static const QString service = "org.violet.Audio";
static const QString path = "/org/violet/Audio";
static const QString api = service;
static const char *typeName = "Audio";
#else
namespace Music {
static const char *typeName = "Stereo";
static const QString service = "org.mpris.MediaPlayer2.VioletStereo";
static const QString path = "/org/mpris/MediaPlayer2";
static const QString api = "org.violet.Stereo";

#endif
class Client : public QObject {
    Q_OBJECT
public:
    Client() {
        auto bus = QDBusConnection::sessionBus();
        bus.connect(service, path, api, "Update", this, SIGNAL(update(QString,QString)));
        auto watcher = new QDBusServiceWatcher(service, bus, QDBusServiceWatcher::WatchForOwnerChange, this);
        connect(watcher, &QDBusServiceWatcher::serviceOwnerChanged, this,
                [this](QString, QString, QString owner) {
            if (owner.isEmpty()) emit error("Service offline · click to reconnect");
            else send("sync");
        });
    }
    Q_INVOKABLE void send(QString action, QString value = {}) {
        auto request = QDBusMessage::createMethodCall(service, path, api, "Command");
        request << action << value;
        auto pending = new QDBusPendingCallWatcher(QDBusConnection::sessionBus().asyncCall(request), this);
        connect(pending, &QDBusPendingCallWatcher::finished, this, [this, pending] {
            if (pending->isError()) emit error(pending->error().message());
            pending->deleteLater();
        });
    }
signals:
    void update(QString kind, QString json);
    void error(QString message);
};

class Plugin : public QQmlExtensionPlugin {
    Q_OBJECT
    Q_PLUGIN_METADATA(IID QQmlExtensionInterface_iid)
public:
    void registerTypes(const char *uri) override { qmlRegisterType<Client>(uri, 1, 0, typeName); }
};
}
#include "bridge.moc"
