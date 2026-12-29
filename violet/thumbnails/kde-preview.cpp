// SPDX-License-Identifier: GPL-3.0-or-later
// Use the installed Dolphin plugins without recursing into KIO's shared thumbnail cache.
#include <KIO/ThumbnailCreator>
#include <KPluginFactory>
#include <QCoreApplication>
#include <QFile>
#include <QImage>
#include <QMimeDatabase>
#include <memory>

int main(int argc, char **argv)
{
    QCoreApplication app(argc, argv);
    const auto args = app.arguments();
    if (args.size() != 4) return 1;
    const auto path = args[1];
    const auto type = QMimeDatabase().mimeTypeForFile(path).name();
    const auto size = qBound(16, args[2].toInt(), 512);
    const auto name = args[3];
    if (!QStringList{"windowsexethumbnail", "audiothumbnail", "ffmpegthumbs", "jpegthumbnail", "imagethumbnail"}.contains(name)) return 1;
    const KPluginMetaData md("kf5/thumbcreator/" + name);
    auto result = KPluginFactory::instantiatePlugin<KIO::ThumbnailCreator>(md);
    if (!result) return 2;
    std::unique_ptr<KIO::ThumbnailCreator> creator(result.plugin);
    auto image = creator->create(KIO::ThumbnailRequest(QUrl::fromLocalFile(path), QSize(size,size), type, 1, 0)).image();
    if (image.isNull()) return 3;
    QFile output;
    if (!output.open(stdout,QIODevice::WriteOnly)) return 4;
    return image.scaled(size,size,Qt::KeepAspectRatio,Qt::SmoothTransformation).save(&output,"PNG") ? 0 : 5;
}
