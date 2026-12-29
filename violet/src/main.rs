mod pins;
mod render;
#[cfg(feature = "x11")]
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
    id: String,
    flags: u32,
}
impl Dock {
    fn window(&self, i: usize) -> Option<&Window> {
        self.windows
            .iter()
            .filter(|w| w.flags & 0x1000 == 0 && self.pins[i].matches(&w.id))
            .max_by_key(|w| w.flags & 1)
    }
    fn click(&self, i: usize, button: u32) {
        if button == 0x110
            && let Some(w) = self.window(i)
        {
            // Plasma active and minimized flags
            if w.flags & 1 != 0 {
                w.handle.set_state(2, 2)
            } else {
                w.handle.set_state(3, 1)
            }
        } else {
            self.pins[i].launch()
        }
    }
    fn point(&mut self, hit: Option<usize>) {
        if self.hover != hit {
            self.hover = hit;
            self.dirty = true;
        }
    }
    fn animate(&mut self) {
        self.dirty = false;
        for (i, z) in self.zoom.iter_mut().enumerate() {
            let target = if self.hover == Some(i) { 1. } else { 0. };
            *z += (target - *z) * 0.35;
            if (target - *z).abs() < 0.01 {
                *z = target
            } else {
                self.dirty = true
            }
        }
    }
}

fn main() -> Result<()> {
    let pins = pins::load()?;
    #[cfg(feature = "x11")]
    if std::env::var_os("WAYLAND_DISPLAY").is_none()
        && std::env::var_os("WAYLAND_SOCKET").is_none()
        && std::env::var_os("DISPLAY").is_some()
    {
        return x11::run(pins);
    }
    let conn = Connection::connect_to_env().context("Run Violet in a Wayland session")?;
    let (globals, mut queue) = registry_queue_init::<Dock>(&conn)?;
    let q = &queue.handle();
    let compositor: wl_compositor::WlCompositor = globals.bind(q, 4..=6, ())?;
    let shell: shell::ZwlrLayerShellV1 = globals
        .bind(q, 1..=4, ())
        .context("compositor needs wlr-layer-shell")?;
    let _seat: wl_seat::WlSeat = globals.bind(q, 1..=8, ())?;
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
    let mut dock = Dock {
        zoom: vec![0.; pins.len()],
        pins,
        scale: 1,
        cursors: globals.bind(q, 1..=1, ()).ok(),
        ..Default::default()
    };
    let renderer = Renderer::new(&conn, &surface, &dock.pins)?;
    let mut geometry = None;
    loop {
        queue.blocking_dispatch(&mut dock)?;
        if dock.closed {
            break;
        }
        if dock.width <= 0 || dock.waiting || !dock.dirty {
            continue;
        }
        if geometry != Some((dock.width, dock.scale)) {
            let l = Layout::new(dock.width, dock.pins.len());
            let region = compositor.create_region(q, ());
            let h = (101. * l.scale).ceil() as i32;
            region.add(l.left as i32, HEIGHT - h, l.width.ceil() as i32, h);
            surface.set_input_region(Some(&region));
            region.destroy();
            surface.set_buffer_scale(dock.scale);
            layer.set_exclusive_zone(h);
            geometry = Some((dock.width, dock.scale));
        }
        dock.animate();
        if dock.dirty {
            surface.frame(q, ());
            dock.waiting = true
        }
        let running: Vec<_> = (0..dock.pins.len())
            .map(|i| dock.window(i).is_some())
            .collect();
        renderer.draw(dock.width, dock.scale, &dock.pins, &dock.zoom, &running)?;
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
                d.point(None);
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
        if let Enter { serial, .. } = e
            && let Some(c) = &d.cursor
        {
            c.set_shape(serial, Shape::Pointer);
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
            } => d.point(Layout::new(d.width, d.pins.len()).hit(x, y)),
            Leave { .. } => {
                d.point(None);
                d.pressed = None
            }
            Button {
                button,
                state: WEnum::Value(Pressed),
                ..
            } if matches!(button, 0x110 | 0x112) => d.pressed = d.hover.map(|i| (i, button)),
            Button {
                button,
                state: WEnum::Value(Released),
                ..
            } => {
                if let Some(i) = d.hover
                    && d.pressed.take() == Some((i, button))
                {
                    d.click(i, button)
                } else {
                    d.pressed = None
                }
            }
            _ => {}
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
                handle: m.get_window_by_uuid(uuid, q, ()),
                id: String::new(),
                flags: 0,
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
            win::Event::AppIdChanged { app_id } => d.windows[i].id = app_id,
            win::Event::StateChanged { flags } => d.windows[i].flags = flags,
            win::Event::Unmapped => {
                d.windows.swap_remove(i);
                h.destroy()
            }
            _ => return,
        }
        d.dirty = true;
    }
}
