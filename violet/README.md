# Violet Dock

![Wayland screenshot of the Violet shelf](preview.png)

Violet is a Rust implementation of the bottom launcher in the Violet KDE concept. It lives alongside the Vala dock in this local fork of [Plank Reloaded](https://github.com/zquestz/plank-reloaded) at upstream commit `051f98b`. It follows Plank’s pinned item, hover zoom and running indicator model and reads a subset of its launcher format. The original Meson build still builds the X11 dock. Violet has its own Cargo build.

## Build and run

Use a current stable Rust toolchain, EGL and OpenGL ES 3. The same binary chooses Wayland when a Wayland socket is advertised and X11 when only DISPLAY is available. Wayland requires libwayland-client, libwayland-egl and wlr-layer-shell. X11 needs a composited desktop with an ARGB visual and Shape. The menus use Hack or DejaVu Sans Mono. GIO launches desktop files. Dolphin opens the trash.

The settings window uses Qt 5.15. On Ubuntu, build with qtbase5-dev, qtdeclarative5-dev and libgl-dev. Install qml-module-qtquick-controls2, qml-module-qtquick-layouts, qml-module-qtquick-dialogs and qtwayland5 for the editor. Keep both Violet executables in the same directory.

```sh
cargo build --workspace --release --locked
install -Dm755 target/release/violet-dock ~/.local/bin/violet-dock
install -Dm755 target/release/violet-settings ~/.local/bin/violet-settings
install -Dm755 target/release/live-icon ~/.local/bin/live-icon
install -Dm644 violet-dock.desktop ~/.local/share/applications/violet-dock.desktop
~/.local/bin/violet-dock
```

The renderer is logged at startup. A name like llvmpipe indicates software rendering. Use one instance per session. The dock uses the bottom of one compositor-selected Wayland output or the combined X screen. Restart after X11 monitor layout changes.

## Controls

* Click an icon to launch, focus or minimize it. Middle-click requests another launch. Right-click to pick a window, minimize, close, pin or unpin. X11 uses EWMH. Plasma Wayland requires the compositor to expose org_kde_plasma_window_management v13 or newer. Other Wayland sessions have launcher mode. Matching uses the desktop ID, its short name or StartupWMClass.
* Drag a Plasma task button to the bottom edge, wait for the shelf to open and release in the gap to pin its launcher. A drag from the panel copies a reference and leaves the panel intact. The shelf expands to preview an insertion and contracts when a pin crosses the removal threshold. Moving back reverses the preview. New icons grow from the shelf with their reflections and shadows, then settle before auto-hide resumes. Reordering keeps the existing icons at full size.
* Shelf → Minimize into dock is enabled by default. Violet publishes the app icon position, or its location on the bottom edge when hidden. Unmatched windows keep their system targets and remain available in the dock’s Minimized windows menu. On X11, disabling the switch restores the latest panel target. On Plasma Wayland the compositor selects between panels.
* Drag pins to reorder. Release outside the shelf when the removal cue appears to unpin. The original file stays put. A running app can still appear until it exits. Drag the right divider vertically to resize.
* Drop local desktop files, folders or documents from a file manager. Applications go before the divider. Files and folders go after it. Click a folder to browse its contents and subfolders. Middle-click opens it directly. File entries in stacks reveal their location in Dolphin. Dropping a file pins a reference without moving or launching it.
* Right-click → Dock settings opens a separate window. Shelf pairs sliders with editable numbers for size, magnification, thickness, reflection and RGB. Type a hex colour or use the picker. The default is #42434C. Auto-hide slides the shelf out of view and back when the pointer touches the bottom edge.
* In Motion, check any combination of Bounce, Backflip, Spin, Jelly and Tumble for launches. Only Bounce lifts the icon, with progressively smaller rebounds. Intensity controls launch motion. Zero disables it. Turns start at 45% and double at 95%.
* Choose Puff, Disintegrate, Explosion, Glitch and Fire for removals. Clear all boxes in either group to disable its effects. Preview plays a sample without opening an application or removing a pin.
* Each group has its own Randomize switch. With it off, all checked effects play together. With it on, each event or preview draws a nonempty subset of the checked effects. Animate icons and transitions controls motion globally.

Changes and pin order save automatically in `$XDG_CONFIG_HOME/violet-dock/settings.json`, normally under ~/.config. Earlier single-effect settings still load.

## World Clock

[Install the Plasma 5 widget](plasma/README.md) to display a configurable list of cities and local times with day differences and offsets from London.

## Live icons

The dock supports the [Live Icons v1 draft](live-icons/SPEC.md) with embedded hover and launch animations. See [live-icons](live-icons/README.md) for the reusable Rust crate, GLB profile and installation commands. The dock loads installed models and renders poses into depth-buffered GPU textures for both the upright view and the reflection. It falls back to PNGs when no model is available. Mesh rotations and deformation require a model. Blender sources, generated models and application mappings are maintained in the separate Violet theme project.

## Pins

The first slot is a regular application pin. Only Trash is fixed, at the right end. It opens Dolphin at `trash:/`. The default application order is in `src/pins.rs`. Some icons have alternative launchers, including Thunderbird for mail and VLC for music.

To replace the application pins, pass trusted Plank dockitem files in display order. Name each after a PNG in `assets`, excluding `start-here` and `trash`. For example, create `kate.dockitem` with

```ini
[PlankDockItemPreferences]
Launcher=file:///usr/share/applications/org.kde.kate.desktop
```

Run `./target/release/violet-dock kate.dockitem`. The supported launcher value is a literal absolute desktop file path with an optional `file://` prefix. URL escapes and remote locations are unsupported. GIO handles the selected desktop file.

## Rendering and tests

Fire, Explosion and Disintegrate use a GPU particle pass. The model renderer stores the depth and surface normal at each visible point. Irregular fractures are grouped in 3D, and the fire front chars the surface before releasing ash. Disintegrate releases roughly one grain per logical pixel. PNG icons use their alpha silhouette with a flat surface.

The GLES vertex shader projects a receding deck above a separate front lip. The fragment shader shades the bevel, shadows and fading mirrored textures. Icons use premultiplied alpha and mipmaps. Wayland frame callbacks drive zoom transitions. The dock sleeps on the event queue when idle.

Run `cargo test --workspace --locked` and `cargo clippy --workspace --all-targets --locked -- -D warnings`. The preview was captured under headless Sway with Mesa llvmpipe. To check the Plasma integration, launch a pinned app, check its light, then click twice to minimize and restore it.

Code is GPL-3.0-or-later. The Violet artwork is copied from the theme’s icons and controls. The Ubuntu Circle of Friends belongs to Canonical. KMail and Spectacle incorporate cropped, perspective-mapped Ubuntu wallpaper photographs, Clouds by Tibor Mokánszki and Northan lights by Hajime Mizuno, under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). The same license applies to those adaptations. See the theme README for further credits.
