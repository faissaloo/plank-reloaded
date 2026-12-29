// SPDX-License-Identifier: GPL-3.0-or-later
#include <QQmlExtensionPlugin>
#include <QtQml>
#include <QProcess>

namespace Monitor {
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
    Q_INVOKABLE void poll(QString adapter, bool latency, int detail) {
        if (pending) return;
        if (worker.state() == QProcess::NotRunning) {
            auto path = qmlContext(this)->resolvedUrl(QUrl("../code/monitor.py")).toLocalFile();
            worker.start("/usr/bin/python3", {"-I", "-B", path});
        }
        pending = true;
        worker.write(QJsonDocument(QJsonArray{adapter, latency, detail}).toJson(QJsonDocument::Compact) + "\n");
    }
    Q_INVOKABLE void openProcesses() {
        if (!QProcess::startDetached("plasma-systemmonitor", QStringList())) emit failed();
    }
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
