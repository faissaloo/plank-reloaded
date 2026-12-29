//! Optional X11 launcher window. The renderer and hit testing are shared with Wayland.
use crate::{Dock, HEIGHT, Layout, Pin, Renderer};
use anyhow::{Context, Result};
use x11rb::{
    connection::Connection,
    protocol::{Event, xproto::*},
    wrapper::ConnectionExt as _,
};

pub fn run(pins: Vec<Pin>) -> Result<()> {
    let (c, screen) = x11rb::connect(None)?;
    let root = &c.setup().roots[screen];
    let visual = root
        .allowed_depths
        .iter()
        .filter(|d| d.depth == 32)
        .flat_map(|d| &d.visuals)
        .find(|v| v.class == VisualClass::TRUE_COLOR)
        .context("X11 needs an ARGB visual")?;
    let width = Layout::new(root.width_in_pixels.into(), pins.len())
        .width
        .ceil() as i32;
    let x = (i32::from(root.width_in_pixels) - width) / 2;
    let y = i32::from(root.height_in_pixels) - HEIGHT;
    let map = c.generate_id()?;
    c.create_colormap(ColormapAlloc::NONE, map, root.root, visual.visual_id)?;
    let id = c.generate_id()?;
    let events = EventMask::EXPOSURE
        | EventMask::POINTER_MOTION
        | EventMask::ENTER_WINDOW
        | EventMask::LEAVE_WINDOW
        | EventMask::BUTTON_PRESS
        | EventMask::BUTTON_RELEASE
        | EventMask::STRUCTURE_NOTIFY;
    c.create_window(
        32,
        id,
        root.root,
        x as i16,
        y as i16,
        width as u16,
        HEIGHT as u16,
        0,
        WindowClass::INPUT_OUTPUT,
        visual.visual_id,
        &CreateWindowAux::new()
            .background_pixel(0)
            .border_pixel(0)
            .colormap(map)
            .event_mask(events),
    )?
    .check()?;
    let atom =
        |name: &str| -> Result<Atom> { Ok(c.intern_atom(false, name.as_bytes())?.reply()?.atom) };
    let replace = PropMode::REPLACE;
    // KWin centers newly mapped windows without a position hint.
    let mut hints = [0u32; 18];
    hints[0] = 1; // ICCCM USPosition
    hints[1] = x as u32;
    hints[2] = y as u32;
    c.change_property32(
        replace,
        id,
        AtomEnum::WM_NORMAL_HINTS,
        AtomEnum::WM_SIZE_HINTS,
        &hints,
    )?;
    // Keep keyboard focus on the current application (InputHint = false).
    c.change_property32(
        replace,
        id,
        AtomEnum::WM_HINTS,
        AtomEnum::WM_HINTS,
        &[1, 0, 0, 0, 0, 0, 0, 0, 0],
    )?;
    c.change_property8(
        replace,
        id,
        AtomEnum::WM_NAME,
        AtomEnum::STRING,
        b"Violet Dock",
    )?;
    c.change_property8(
        replace,
        id,
        AtomEnum::WM_CLASS,
        AtomEnum::STRING,
        b"violet-dock\0VioletDock\0",
    )?;
    c.change_property32(
        replace,
        id,
        atom("_NET_WM_WINDOW_TYPE")?,
        AtomEnum::ATOM,
        &[atom("_NET_WM_WINDOW_TYPE_DOCK")?],
    )?;
    c.change_property32(
        replace,
        id,
        atom("_NET_WM_STATE")?,
        AtomEnum::ATOM,
        &[atom("_NET_WM_STATE_ABOVE")?, atom("_NET_WM_STATE_STICKY")?],
    )?;
    c.change_property32(
        replace,
        id,
        atom("_NET_WM_DESKTOP")?,
        AtomEnum::CARDINAL,
        &[u32::MAX],
    )?;
    let h = (101. * Layout::new(width, pins.len()).scale).ceil() as u32;
    c.change_property32(
        replace,
        id,
        atom("_NET_WM_STRUT_PARTIAL")?,
        AtomEnum::CARDINAL,
        &[
            0,
            0,
            0,
            h,
            0,
            0,
            0,
            0,
            0,
            0,
            x as u32,
            (x + width - 1) as u32,
        ],
    )?;
    let close = atom("WM_DELETE_WINDOW")?;
    c.change_property32(replace, id, atom("WM_PROTOCOLS")?, AtomEnum::ATOM, &[close])?;
    c.map_window(id)?.check()?;
    let renderer = Renderer::x11(id, &pins)?;
    let layout = Layout::new(width, pins.len());
    let running = vec![false; pins.len()];
    let mut dock = Dock {
        zoom: vec![0.; pins.len()],
        pins,
        dirty: true,
        ..Default::default()
    };
    loop {
        let event = if dock.dirty {
            c.poll_for_event()?
        } else {
            Some(c.wait_for_event()?)
        };
        match event {
            Some(Event::Expose(_)) => dock.dirty = true,
            Some(Event::EnterNotify(e)) => {
                dock.point(layout.hit(e.event_x.into(), e.event_y.into()))
            }
            Some(Event::MotionNotify(e)) => {
                dock.point(layout.hit(e.event_x.into(), e.event_y.into()))
            }
            Some(Event::LeaveNotify(_)) => {
                dock.point(None);
                dock.pressed = None;
            }
            Some(Event::ButtonPress(e)) if matches!(e.detail, 1 | 2) => {
                dock.pressed = layout
                    .hit(e.event_x.into(), e.event_y.into())
                    .map(|i| (i, e.detail.into()));
            }
            Some(Event::ButtonRelease(e)) => {
                if let Some((i, b)) = dock.pressed.take()
                    && b == u32::from(e.detail)
                    && layout.hit(e.event_x.into(), e.event_y.into()) == Some(i)
                {
                    dock.pins[i].launch();
                }
            }
            Some(Event::ClientMessage(e)) if e.data.as_data32()[0] == close => break,
            Some(Event::DestroyNotify(_)) => break,
            Some(Event::Error(e)) => anyhow::bail!("{e:?}"),
            None => {
                dock.animate();
                renderer.draw(width, 1, &dock.pins, &dock.zoom, &running)?;
            }
            _ => {}
        }
    }
    Ok(())
}
