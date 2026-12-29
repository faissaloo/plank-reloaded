// SPDX-License-Identifier: GPL-3.0-or-later
#include <KIO/ThumbnailCreator>
#include <KPluginFactory>
#include <QDir>
#include <QImage>
#include <QProcess>
#include <QTemporaryFile>

class ModelPreview final : public KIO::ThumbnailCreator {
    Q_OBJECT
public:
    ModelPreview(QObject *parent, const QVariantList &args) : ThumbnailCreator(parent, args) {}
    KIO::ThumbnailResult create(const KIO::ThumbnailRequest &request) override {
        QTemporaryFile out;
        if (!request.url().isLocalFile() || !out.open()) return KIO::ThumbnailResult::fail();
        out.close();
        const auto size = request.targetSize();
        QProcess renderer;
        renderer.start(QDir::homePath()+"/.local/bin/violet-thumbnailer",
                       {request.url().toLocalFile(), out.fileName(), QString::number(qMax(size.width(),size.height()))});
        if (!renderer.waitForFinished(12000) || renderer.exitCode()!=0) return KIO::ThumbnailResult::fail();
        QImage image(out.fileName(),"PNG");
        return image.isNull() ? KIO::ThumbnailResult::fail() : KIO::ThumbnailResult::pass(image);
    }
};
K_PLUGIN_CLASS_WITH_JSON(ModelPreview, "models.json")
#include "kde-model.moc"
