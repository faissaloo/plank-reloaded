# Violet Dock

![Wayland screenshot of the Violet shelf](preview.png)

Violet is a Rust implementation of the bottom launcher in the Violet KDE concept. It lives alongside the Vala dock in this local fork of [Plank Reloaded](https://github.com/zquestz/plank-reloaded) at upstream commit `051f98b`. It follows Plank’s pinned item, hover zoom and running indicator model and reads a subset of its launcher format. The original Meson build still builds the X11 dock. Violet has its own Cargo build.

## Run on Plasma Wayland

Use a current stable Rust toolchain, libwayland-client, libwayland-egl, EGL and a driver supporting OpenGL ES 3. The compositor must provide wlr-layer-shell. From this directory run

```sh
cargo build --release --locked
./target/release/violet-dock
```

The executable embeds the icons and shaders. It logs the GLES renderer at startup. A name like llvmpipe means the driver is rendering in software. Press Ctrl+C to quit. The dock reserves space at the bottom of one compositor-selected output and leaves the keyboard alone. An existing bottom panel can affect placement.

To make the application available in Plasma’s menu, optionally install both files for your user with `~/.local/bin` on the desktop session’s PATH.

```sh
install -Dm755 target/release/violet-dock ~/.local/bin/violet-dock
install -Dm644 violet-dock.desktop ~/.local/share/applications/violet-dock.desktop
```

The desktop entry declares the Plasma window management interface. If KWin exposes version 13 or later, a light marks matching pinned apps. Left-click requests activation or minimizes the active window. Middle-click always launches. Without that interface the dock logs launcher mode and both buttons launch. Matching uses the desktop ID or its final component. Multiple windows share one pin. Unpinned windows, drag reordering, auto-hide, docklets and Plank’s preference UI are outside this version.

## Optional X11 session support

Build with `cargo build --release --locked --features x11` to include both backends. Install as above. When DISPLAY is set and no Wayland socket is specified, Violet opens a transparent X11 dock window at the bottom center of the X screen. Both click buttons launch in this mode. Running indicators and window activation require Plasma Wayland. Restart after changing the monitor layout.

## Pins

The silver launcher opens KRunner. The bin opens Dolphin at `trash:/`. Between them, installed applications are selected in the order in `src/pins.rs`. Some icons have alternative launchers, including Thunderbird for mail and VLC for music.

To replace the middle pins, pass trusted Plank dockitem files in display order. Name each after a PNG in `assets`, excluding `start-here` and `trash`. For example, create `kate.dockitem` with

```ini
[PlankDockItemPreferences]
Launcher=file:///usr/share/applications/org.kde.kate.desktop
```

Run `./target/release/violet-dock kate.dockitem`. The supported launcher value is a literal absolute desktop file path with an optional `file://` prefix. URL escapes and remote locations are unsupported. GIO handles the selected desktop file.

## Rendering and tests

The GLES vertex shader projects a receding deck above a separate front lip. The fragment shader shades the bevel, shadows and fading mirrored textures. Icons use premultiplied alpha and mipmaps. Wayland frame callbacks drive zoom transitions. The dock sleeps on the event queue when idle.

Run `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`. The preview was captured under headless Sway with Mesa llvmpipe. To check the Plasma integration, launch a pinned app, check its light, then click twice to minimize and restore it.

Code is GPL-3.0-or-later. The Violet artwork is copied from the theme’s icons and controls. The Ubuntu Circle of Friends belongs to Canonical. KMail and Spectacle incorporate cropped, perspective-mapped Ubuntu wallpaper photographs, Clouds by Tibor Mokánszki and Northan lights by Hajime Mizuno, under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). The same license applies to those adaptations. See the theme README for further credits.
