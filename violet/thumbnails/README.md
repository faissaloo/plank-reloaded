# Violet Thumbnails

Violet uses the thumbnail plugins already installed with Dolphin on KDE Frameworks 5. The Rust renderer adds offscreen model previews and presents the results of those plugins in elementary Files through Tumbler.

| Files | Dolphin | elementary Files |
| --- | --- | --- |
| Windows EXE and DLL | KDE Windows executable plugin | The same icon, extracted with KDE and `wrestool` |
| GLB, OBJ and STL | Violet model plugin | Same GPU renderer |
| Albums | KDE embedded artwork | Artwork in a record sleeve, with a waveform fallback |
| Videos | KDE video preview | Filmstrip with a KDE still, additional frames and duration |
| Folders | KDE directory preview | Violet folder with up to two visible samples |

The Windows extractor only reads icon resources. An executable without an embedded icon retains its ordinary file icon. The GLB reader shares Violet's live icon loader. It supports embedded textures, static triangle geometry and the initial pose. OBJ and STL use a shaded material. Binary and ASCII STL previews assume Z is up, as in most slicers. Flat XY drawings face the viewer. Models are limited to 32 MiB. Rendering uses surfaceless Mesa EGL and OpenGL ES 3. Set `VIOLET_PREVIEW_DEBUG=1` to log the rendering device.

## Install for the current user

On Ubuntu 24.04 use a recent Rust toolchain with edition 2024 support, a C++17 compiler, Qt 5 development tools, `libkf5kio-dev`, `libkf5coreaddons-dev`, `kio-extras`, `ffmpegthumbs`, `icoutils`, FFmpeg, Mesa EGL, DejaVu Sans and Tumbler. Run `./install.sh` in this directory. The installer places executables under `~/.local/bin` and registers the model plugin and a freedesktop thumbnailer. Keep `wrestool` on the desktop session PATH. Reopen file managers if they were already running. In Dolphin, enable previews and check **Violet 3D Models** under preview settings if you have a custom plugin list.

For elementary Files 7.3.3 apply `elementary-7.3.3.patch` with `patch -p1` at the root of the upstream source before rebuilding the application and libcore. The patch allows generated previews on closed folders and uses the completed thumbnail in the column inspector. Stock Files overrides directory thumbnails with a themed icon. Open and drag-target states retain their themed icons.

Tumbler's desktop thumbnailer must be enabled. It requests previews for local files and caches them by URI and modification time. Existing cached previews may remain until the file changes. For folders only the first 96 entries are considered, without following symlinks, descending into subfolders or opening dotfiles. Folder contents can change without updating the parent directory timestamp.

## Check the build

Run `./test.sh` with ImageMagick installed. Optionally pass the absolute path of a Windows executable with an embedded icon to compare the result pixel for pixel against KDE. The tests use temporary files and generate video test patterns and silent audio locally.

To inspect one result, run `~/.local/bin/violet-thumbnailer "$PWD/../live-icons/examples/case.glb" /tmp/case-preview.png 256`. The renderer expects an absolute input path, a separate output path and an edge size between 16 and 512 pixels.
