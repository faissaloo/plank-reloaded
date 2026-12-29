mod drop;
mod editor;
mod models;
mod pins;
mod ui;
use ui::{Launch, Menu, Request, Settings, Task};
mod render;

mod x11;
use anyhow::{Context, Result};
use pins::Pin;
use render::{HEIGHT, Layout, Renderer};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_callback, wl_compositor, wl_pointer, wl_region, wl_registry, wl_seat, wl_surface,
    },
};
use wayland_protocols_plasma::plasma_window_management::client::{
    org_kde_plasma_window as win, org_kde_plasma_window_management as wm,
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1 as shell, zwlr_layer_surface_v1 as layer,
};

use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
    wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
};
delegate_noop!(Dock: ignore WpCursorShapeManagerV1);
delegate_noop!(Dock: ignore WpCursorShapeDeviceV1);

#[derive(Default)]
struct Dock {
    prefs: Settings,
    editor: Option<editor::Editor>,
    hidden_fraction: f32,
    shelf: Option<render::Shelf>,
    context_held: bool,
    apps: Vec<Pin>,
    tasks: Vec<Task>,
    files: Vec<std::path::PathBuf>,
    request: Option<(u32, Request)>,
    menu: Option<Menu>,
    launch: Option<Launch>,
    departure: Option<ui::Departure>,
    last_frame: Option<std::time::Instant>,
    stack: Vec<(std::path::PathBuf, usize)>,
    pose: [f32; 4],
    launch_phase: f32,
    bounce: Option<(usize, f32)>,
    inside: bool,
    dragged: bool,
    origin: (f32, f32),
    resize: Option<(f32, u32)>,
    shifts: std::collections::HashMap<String, ui::PinMotion>,
    incoming: Option<usize>,
    external_drag: bool,
    offer: Option<(
        wayland_client::protocol::wl_data_offer::WlDataOffer,
        &'static str,
    )>,
    transfer: Option<drop::Transfer>,
    xy: (f32, f32),
    serial: u32,
    pins: Vec<Pin>,
    zoom: Vec<f32>,
    hover: Option<usize>,
    pressed: Option<(usize, u32)>,
    width: i32,
    scale: i32,
    dirty: bool,
    waiting: bool,
    closed: bool,
    pointer: Option<wl_pointer::WlPointer>,
    cursors: Option<WpCursorShapeManagerV1>,
    cursor: Option<WpCursorShapeDeviceV1>,
    windows: Vec<Window>,
}
struct Window {
    handle: win::OrgKdePlasmaWindow,
    target: Option<[u32; 4]>,
    id: String,
    flags: u32,
    title: String,
}
fn main() -> Result<()> {
    let mut dock = Dock::init(pins::load()?);

    if std::env::var_os("WAYLAND_DISPLAY").is_none()
        && std::env::var_os("WAYLAND_SOCKET").is_none()
        && std::env::var_os("DISPLAY").is_some()
    {
        return x11::run(dock);
    }
    let conn = Connection::connect_to_env().context("Run Violet in a Wayland session")?;
    let (globals, mut queue) = registry_queue_init::<Dock>(&conn)?;
    let q = &queue.handle();
    let compositor: wl_compositor::WlCompositor = globals.bind(q, 4..=6, ())?;
    let shell: shell::ZwlrLayerShellV1 = globals
        .bind(q, 1..=4, ())
        .context("compositor needs wlr-layer-shell")?;
    let _seat: wl_seat::WlSeat = globals.bind(q, 1..=8, ())?;
    let _drag_device = globals
        .bind::<wayland_client::protocol::wl_data_device_manager::WlDataDeviceManager, _, _>(
            q,
            3..=3,
            (),
        )
        .ok()
        .map(|m| m.get_data_device(&_seat, q, ()));
    let manager = globals.bind::<wm::OrgKdePlasmaWindowManagement, _, _>(q, 13..=16, ());
    if manager.is_err() {
        eprintln!("Plasma window management unavailable. Launcher mode.")
    }
    let surface = compositor.create_surface(q, ());
    let layer = shell.get_layer_surface(
        &surface,
        None,
        shell::Layer::Top,
        "violet-dock".into(),
        q,
        (),
    );
    layer.set_anchor(layer::Anchor::Bottom | layer::Anchor::Left | layer::Anchor::Right);
    layer.set_size(0, HEIGHT as u32);
    layer.set_exclusive_zone(0);
    layer.set_keyboard_interactivity(layer::KeyboardInteractivity::None);
    surface.commit();
    dock.cursors = globals.bind(q, 1..=1, ()).ok();
    let mut renderer = Renderer::new(&conn, &surface)?;
    let mut geometry = None;
    loop {
        if dock.editor.is_some() {
            queue.flush()?;
            if let Some(guard) = queue.prepare_read()
                && dock.wait_display(&guard.connection_fd())?
            {
                guard.read()?;
            }
            queue.dispatch_pending(&mut dock)?;
            dock.read_editor()?;
        } else {
            queue.blocking_dispatch(&mut dock)?;
        }
        dock.receive();
        if dock.closed {
            break;
        }
        if let Some((key, request)) = dock.request.take()
            && let Some(w) = dock
                .windows
                .iter()
                .find(|w| w.handle.id().protocol_id() == key)
        {
            match request {
                Request::Activate => w.handle.set_state(3, 1),
                Request::Minimize => w.handle.set_state(2, 2),
                Request::Close => w.handle.close(),
            }
        }
        if dock.width <= 0 || dock.waiting || !dock.dirty {
            continue;
        }
        dock.animate();
        let layout = dock.layout();
        for i in 0..dock.windows.len() {
            let key = dock.windows[i].handle.id().protocol_id();
            let target = dock
                .tasks
                .iter()
                .find(|t| t.key == key)
                .and_then(|t| dock.minimize_target(&layout, t));
            let window = &mut dock.windows[i];
            if window.target != target {
                if let Some([x, y, w, h]) = target {
                    window.handle.set_minimized_geometry(&surface, x, y, w, h);
                } else {
                    window.handle.unset_minimized_geometry(&surface);
                }
                window.target = target;
            }
        }
        let bounds = dock.region();
        if geometry != Some((bounds, dock.scale)) {
            let (x, y, w, h, reserve) = bounds;
            let region = compositor.create_region(q, ());
            region.add(x, y, w, h);
            surface.set_input_region(Some(&region));
            region.destroy();
            surface.set_buffer_scale(dock.scale);
            layer.set_exclusive_zone(reserve);
            geometry = Some((bounds, dock.scale));
        }
        if dock.dirty {
            surface.frame(q, ());
            dock.waiting = true;
        }
        renderer.draw(&dock)?;
    }
    Ok(())
}

delegate_noop!(Dock: ignore wl_compositor::WlCompositor);
delegate_noop!(Dock: ignore wl_region::WlRegion);
delegate_noop!(Dock: ignore shell::ZwlrLayerShellV1);
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Dock {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<wl_callback::WlCallback, ()> for Dock {
    fn event(
        d: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        d.waiting = false;
    }
}
impl Dispatch<wl_surface::WlSurface, ()> for Dock {
    fn event(
        d: &mut Self,
        _: &wl_surface::WlSurface,
        e: wl_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_surface::Event::PreferredBufferScale { factor } = e {
            d.scale = factor.max(1);
            d.dirty = true
        }
    }
}
impl Dispatch<layer::ZwlrLayerSurfaceV1, ()> for Dock {
    fn event(
        d: &mut Self,
        l: &layer::ZwlrLayerSurfaceV1,
        e: layer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match e {
            layer::Event::Configure { serial, width, .. } => {
                l.ack_configure(serial);
                d.width = width as i32;
                d.dirty = true
            }
            layer::Event::Closed => d.closed = true,
            _ => {}
        }
    }
}
impl Dispatch<wl_seat::WlSeat, ()> for Dock {
    fn event(
        d: &mut Self,
        seat: &wl_seat::WlSeat,
        e: wl_seat::Event,
        _: &(),
        _: &Connection,
        q: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(c),
        } = e
        {
            if c.contains(wl_seat::Capability::Pointer) {
                let p = d.pointer.get_or_insert_with(|| seat.get_pointer(q, ()));
                if let Some(m) = &d.cursors {
                    d.cursor.get_or_insert_with(|| m.get_pointer(p, q, ()));
                }
            } else if let Some(p) = d.pointer.take() {
                if let Some(c) = d.cursor.take() {
                    c.destroy()
                }
                if p.version() >= 3 {
                    p.release()
                }
                d.leave();
                d.pressed = None;
            }
        }
    }
}
impl Dispatch<wl_pointer::WlPointer, ()> for Dock {
    fn event(
        d: &mut Self,
        _: &wl_pointer::WlPointer,
        e: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use wl_pointer::{ButtonState::*, Event::*};
        if let Enter { serial, .. } = e {
            d.serial = serial
        }
        match e {
            Enter {
                surface_x: x,
                surface_y: y,
                ..
            }
            | Motion {
                surface_x: x,
                surface_y: y,
                ..
            } => d.motion(x as f32, y as f32),
            Leave { .. } => {
                d.serial = 0;
                d.leave()
            }
            Button {
                button,
                state: WEnum::Value(state),
                ..
            } => d.button(
                match button {
                    0x110 => 1,
                    0x112 => 2,
                    0x111 => 3,
                    _ => return,
                },
                state == Pressed,
            ),
            _ => return,
        }
        if let Some(c) = &d.cursor
            && d.serial != 0
        {
            c.set_shape(
                d.serial,
                if d.divider() {
                    Shape::NsResize
                } else if d.dragged {
                    Shape::Grabbing
                } else if d.hand() {
                    Shape::Pointer
                } else {
                    Shape::Default
                },
            );
        }
    }
}
impl Dispatch<wm::OrgKdePlasmaWindowManagement, ()> for Dock {
    fn event(
        d: &mut Self,
        m: &wm::OrgKdePlasmaWindowManagement,
        e: wm::Event,
        _: &(),
        _: &Connection,
        q: &QueueHandle<Self>,
    ) {
        if let wm::Event::WindowWithUuid { uuid, .. } = e {
            d.windows.push(Window {
                target: None,
                handle: m.get_window_by_uuid(uuid, q, ()),
                id: String::new(),
                flags: 0,
                title: String::new(),
            })
        }
    }
}
impl Dispatch<win::OrgKdePlasmaWindow, ()> for Dock {
    fn event(
        d: &mut Self,
        h: &win::OrgKdePlasmaWindow,
        e: win::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(i) = d.windows.iter().position(|w| w.handle == *h) else {
            return;
        };
        match e {
            win::Event::TitleChanged { title } => d.windows[i].title = title,
            win::Event::AppIdChanged { app_id } => d.windows[i].id = app_id,
            win::Event::StateChanged { flags } => d.windows[i].flags = flags,
            win::Event::Unmapped => {
                d.windows.swap_remove(i);
                h.destroy()
            }
            _ => return,
        }
        d.tasks = d
            .windows
            .iter()
            .filter(|w| w.flags & 0x1000 == 0)
            .map(|w| Task {
                key: w.handle.id().protocol_id(),
                id: w.id.clone(),
                title: w.title.clone(),
                active: w.flags & 1 != 0,
                minimized: w.flags & 2 != 0,
            })
            .collect();
        d.dirty = true;
    }
}
