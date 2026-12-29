// SPDX-License-Identifier: GPL-3.0-or-later
#include <QQmlExtensionPlugin>
#include <QtQml>
#include <QProcess>

#ifdef VIOLET_QURAN
namespace Quran {
constexpr auto script = "../code/recitation.py";
#elif defined(VIOLET_CODEX)
namespace Codex {
constexpr auto script = "../code/threads.py";
#else
namespace Monitor {
constexpr auto script = "../code/monitor.py";
#endif
class Reader : public QObject {
    Q_OBJECT
    QProcess worker;
    bool pending = false;
public:
    Reader() {
        connect(&worker, &QProcess::readyReadStandardOutput, this, [this] {
            while (worker.canReadLine()) {
                pending = false;
                emit sample(QString::fromUtf8(worker.readLine()));
            }
        });
        connect(&worker, &QProcess::errorOccurred, this, [this] {
            pending = false;
            emit failed();
        });
        connect(&worker, QOverload<int,QProcess::ExitStatus>::of(&QProcess::finished),
                this, [this] { pending = false; emit failed(); });
    }
    ~Reader() override {
        worker.disconnect(this);
        worker.closeWriteChannel();
        if (worker.state() != QProcess::NotRunning && !worker.waitForFinished(100)) worker.kill();
    }
    void request(const QJsonArray &args) {
        if (worker.state() == QProcess::NotRunning) {
            auto path = qmlContext(this)->resolvedUrl(QUrl(script)).toLocalFile();
            worker.start("/usr/bin/python3", {"-I", "-B", path});
        }
        pending = true;
        worker.write(QJsonDocument(args).toJson(QJsonDocument::Compact) + "\n");
    }
#ifdef VIOLET_QURAN
    Q_INVOKABLE void command(const QString &action, const QString &value) {
        request({action, value});
    }
#elif defined(VIOLET_CODEX)
    Q_INVOKABLE void poll(int limit) {
        if (!pending) request({"poll", limit});
    }
    Q_INVOKABLE void resume(QString thread, QString command) {
        request({"resume", thread, command});
    }
#else
    Q_INVOKABLE void poll(QString adapter, bool latency, int detail) {
        if (!pending) request({adapter, latency, detail});
    }
    Q_INVOKABLE void openProcesses() {
        if (!QProcess::startDetached("plasma-systemmonitor", QStringList())) emit failed();
    }
#endif
signals:
    void sample(QString data);
    void failed();
};

class Plugin : public QQmlExtensionPlugin {
    Q_OBJECT
    Q_PLUGIN_METADATA(IID QQmlExtensionInterface_iid)
public:
    void registerTypes(const char *uri) override { qmlRegisterType<Reader>(uri, 1, 0, "Reader"); }
};
}
#include "monitorbridge.moc"
