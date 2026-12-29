//! X11 dock window and EWMH task controls. The renderer and hit testing are shared with Wayland.
use crate::{Dock, HEIGHT, Renderer, Request, Task};
use anyhow::{Context, Result};
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xfixes::{ConnectionExt as _, SelectionEventMask};
use x11rb::{
    connection::Connection,
    protocol::{Event, xproto::*},
    wrapper::ConnectionExt as _,
};

pub fn run(mut dock: Dock) -> Result<()> {
    let (c, screen) = x11rb::connect(None)?;
    let root = &c.setup().roots[screen];
    let visual = root
        .allowed_depths
        .iter()
        .filter(|d| d.depth == 32)
        .flat_map(|d| &d.visuals)
        .find(|v| v.class == VisualClass::TRUE_COLOR)
        .context("X11 needs an ARGB visual")?;
    let width = i32::from(root.width_in_pixels);
    dock.width = width;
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
    let close = atom("WM_DELETE_WINDOW")?;
    c.change_property32(replace, id, atom("WM_PROTOCOLS")?, AtomEnum::ATOM, &[close])?;
    let strut = atom("_NET_WM_STRUT_PARTIAL")?;
    let clients = atom("_NET_CLIENT_LIST")?;
    let active = atom("_NET_ACTIVE_WINDOW")?;
    let state = atom("_NET_WM_STATE")?;
    let skip = atom("_NET_WM_STATE_SKIP_TASKBAR")?;
    let hidden = atom("_NET_WM_STATE_HIDDEN")?;
    let title = atom("_NET_WM_NAME")?;
    let desktop = atom("_KDE_NET_WM_DESKTOP_FILE")?;
    let minimize = atom("WM_CHANGE_STATE")?;
    let geometry = atom("_NET_WM_ICON_GEOMETRY")?;
    // X11 has a single target per client. Remember the panel's latest
    // rectangle so disabling the setting or quitting can give it back.
    let mut targets = std::collections::HashMap::<u32, ([u32; 4], Vec<u32>)>::new();
    let quit = atom("_NET_CLOSE_WINDOW")?;
    let enter = atom("XdndEnter")?;
    let position = atom("XdndPosition")?;
    let leave = atom("XdndLeave")?;
    let drop_msg = atom("XdndDrop")?;
    let finished = atom("XdndFinished")?;
    let status = atom("XdndStatus")?;
    let types = atom("XdndTypeList")?;
    let selection = atom("XdndSelection")?;
    let payload = atom("_VIOLET_DROP")?;
    let copy = atom("XdndActionCopy")?;
    let [task_url, uri] = crate::drop::FORMATS.map(atom);
    let formats = [task_url?, uri?];
    if let Ok(cookie) = c.xfixes_query_version(1, 0)
        && cookie.reply().is_ok()
    {
        c.xfixes_select_selection_input(
            id,
            selection,
            SelectionEventMask::SET_SELECTION_OWNER
                | SelectionEventMask::SELECTION_WINDOW_DESTROY
                | SelectionEventMask::SELECTION_CLIENT_CLOSE,
        )?;
    }
    c.change_property32(replace, id, atom("XdndAware")?, AtomEnum::ATOM, &[5])?;
    let mut source = 0;
    let mut format = None;
    let respond = |w, kind, data: [u32; 5]| -> Result<()> {
        c.send_event(
            false,
            w,
            EventMask::NO_EVENT,
            ClientMessageEvent::new(32, w, kind, data),
        )?;
        c.flush()?;
        Ok(())
    };
    let font = c.generate_id()?;
    c.open_font(font, b"cursor")?;
    let cursor = |glyph| -> Result<u32> {
        let ptr = c.generate_id()?;
        c.create_glyph_cursor(
            ptr,
            font,
            font,
            glyph,
            glyph + 1,
            0,
            0,
            0,
            65535,
            65535,
            65535,
        )?;
        Ok(ptr)
    };
    let hand = cursor(60)?;
    let drag = cursor(52)?;
    let resize = cursor(116)?;
    let mut current = 0;
    let watch = ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE);
    c.change_window_attributes(root.root, &watch)?;
    // Constrain input before mapping the transparent surface.
    c.shape_rectangles(SO::SET, SK::INPUT, ClipOrdering::UNSORTED, id, 0, 0, &[])?;
    c.map_window(id)?.check()?;
    let mut renderer = Renderer::x11(id)?;
    let mut previous = None;
    let mut refresh = true;
    let prop = |w: u32, a: u32| {
        c.get_property(false, w, a, AtomEnum::ANY, 0, 4096)
            .ok()?
            .reply()
            .ok()
    };
    let words = |w, a| -> Vec<u32> {
        prop(w, a)
            .and_then(|r| Some(r.value32()?.collect()))
            .unwrap_or_default()
    };
    let text = |w, a| {
        prop(w, a)
            .map(|p| {
                String::from_utf8_lossy(&p.value)
                    .trim_end_matches('\0')
                    .to_string()
            })
            .unwrap_or_default()
    };
    let restore = |key, old: &[u32]| -> Result<()> {
        if old.is_empty() {
            c.delete_property(key, geometry)?;
        } else {
            c.change_property32(replace, key, geometry, AtomEnum::CARDINAL, old)?;
        }
        Ok(())
    };
    while !dock.closed {
        if refresh {
            refresh = false;
            let focus = words(root.root, active).first().copied();
            dock.tasks.clear();
            for key in words(root.root, clients) {
                if key == id {
                    continue;
                }
                let flags = words(key, state);
                if flags.contains(&skip) {
                    continue;
                }
                let mut app = text(key, desktop);
                app = app
                    .rsplit('/')
                    .next()
                    .unwrap_or_default()
                    .trim_end_matches(".desktop")
                    .to_owned();
                if app.is_empty() {
                    app = text(key, AtomEnum::WM_CLASS.into())
                        .rsplit('\0')
                        .next()
                        .unwrap_or_default()
                        .into();
                }
                if app.is_empty() {
                    continue;
                }
                let _ = c.change_window_attributes(key, &watch)?.check();
                dock.tasks.push(Task {
                    key,
                    id: app,
                    title: text(key, title),
                    active: focus == Some(key),
                    minimized: flags.contains(&hidden),
                });
            }
            dock.dirty = true;
        }
        dock.read_editor()?;
        let event = if dock.dirty {
            c.poll_for_event()?
        } else {
            if let Some(e) = c.poll_for_event()? {
                Some(e)
            } else if dock.wait_display(c.stream())? {
                Some(c.wait_for_event()?)
            } else {
                continue;
            }
        };
        match event {
            Some(Event::PropertyNotify(e)) if e.atom == geometry => {
                if let Some((ours, old)) = targets.get_mut(&e.window) {
                    let current = words(e.window, geometry);
                    if current != *ours {
                        *old = current;
                        c.change_property32(replace, e.window, geometry, AtomEnum::CARDINAL, ours)?;
                        c.flush()?;
                    }
                }
            }
            Some(Event::PropertyNotify(e))
                if [clients, active, state, title, desktop].contains(&e.atom) =>
            {
                refresh = true
            }
            Some(Event::Expose(_)) => dock.dirty = true,
            Some(Event::EnterNotify(e)) => dock.motion(e.event_x.into(), e.event_y.into()),
            Some(Event::MotionNotify(e)) => dock.motion(e.event_x.into(), e.event_y.into()),
            // KWin's passive click grab generates a synthetic leave/enter
            // pair. Only a physical exit can dismiss a popup.
            Some(Event::LeaveNotify(e))
                if e.mode == NotifyMode::NORMAL
                    && !(dock.menu.is_some()
                        && (0..width).contains(&i32::from(e.event_x))
                        && (0..HEIGHT).contains(&i32::from(e.event_y)))
                    && dock.pressed.is_none()
                    && dock.resize.is_none()
                    && dock.incoming.is_none() =>
            {
                dock.leave()
            }
            Some(Event::ButtonPress(e)) => {
                dock.motion(e.event_x.into(), e.event_y.into());
                dock.button(e.detail.into(), true)
            }
            Some(Event::ButtonRelease(e)) => {
                dock.motion(e.event_x.into(), e.event_y.into());
                dock.button(e.detail.into(), false)
            }
            Some(Event::XfixesSelectionNotify(e)) if e.selection == selection => {
                dock.external_drag = e.owner != 0;
                dock.dirty = true;
            }
            Some(Event::ClientMessage(e)) if e.type_ == enter => {
                let data = e.data.as_data32();
                source = data[0];
                let offered = if data[1] & 1 != 0 {
                    words(source, types)
                } else {
                    data[2..].to_vec()
                };
                format = formats.into_iter().find(|f| offered.contains(f));
            }
            Some(Event::ClientMessage(e))
                if e.type_ == position && e.data.as_data32()[0] == source =>
            {
                let packed = e.data.as_data32()[2];
                let accepts = format.is_some();
                if accepts {
                    dock.drag_enter(
                        (packed >> 16) as i16 as f32,
                        (packed as i16 as i32 - y) as f32,
                        format == Some(formats[0]),
                    )
                }
                respond(
                    source,
                    status,
                    [
                        id,
                        2 | u32::from(accepts),
                        0,
                        0,
                        if accepts { copy } else { 0 },
                    ],
                )?;
            }
            Some(Event::ClientMessage(e)) if e.type_ == leave => {
                source = 0;
                dock.drag_end();
            }
            Some(Event::ClientMessage(e))
                if e.type_ == drop_msg && e.data.as_data32()[0] == source =>
            {
                if let Some(target) = format {
                    c.convert_selection(id, selection, target, payload, e.data.as_data32()[2])?;
                    c.flush()?;
                } else {
                    respond(source, finished, [id, 0, 0, 0, 0])?;
                }
            }
            Some(Event::SelectionNotify(e)) if e.selection == selection && source != 0 => {
                let ok = e.property == payload
                    && Some(e.target) == format
                    && c.get_property(true, id, payload, AtomEnum::ANY, 0, 262144)?
                        .reply()
                        .is_ok_and(|reply| {
                            reply.format == 8
                                && reply.bytes_after == 0
                                && dock.drop_bytes(&reply.value)
                        });
                respond(
                    source,
                    finished,
                    [id, u32::from(ok), if ok { copy } else { 0 }, 0, 0],
                )?;
                source = 0;
                dock.drag_end();
            }
            Some(Event::ClientMessage(e)) if e.data.as_data32()[0] == close => break,
            Some(Event::DestroyNotify(e)) if e.window == id => break,
            Some(Event::Error(e)) => eprintln!("X11: {e:?}"),
            None => {
                dock.animate();
                let layout = dock.layout();
                let mut next = std::collections::HashMap::new();
                for task in &dock.tasks {
                    if let Some(mut target) = dock.minimize_target(&layout, task) {
                        target[1] = (y + target[1] as i32) as u32;
                        let (last, old) = targets
                            .remove(&task.key)
                            .unwrap_or_else(|| ([0; 4], words(task.key, geometry)));
                        if target != last {
                            c.change_property32(
                                replace,
                                task.key,
                                geometry,
                                AtomEnum::CARDINAL,
                                &target,
                            )?;
                        }
                        next.insert(task.key, (target, old));
                    }
                }
                for (key, (ours, old)) in targets.drain() {
                    if words(key, geometry) == ours {
                        restore(key, &old)?;
                    }
                }
                targets = next;
                c.flush()?;
                let rect = dock.region();
                if previous != Some(rect) {
                    let (left, top, w, h, reserve) = rect;
                    c.shape_rectangles(
                        SO::SET,
                        SK::INPUT,
                        ClipOrdering::UNSORTED,
                        id,
                        0,
                        0,
                        &[Rectangle {
                            x: left as i16,
                            y: top as i16,
                            width: w as u16,
                            height: h as u16,
                        }],
                    )?;
                    c.change_property32(
                        replace,
                        id,
                        strut,
                        AtomEnum::CARDINAL,
                        &[
                            0,
                            0,
                            0,
                            reserve as u32,
                            0,
                            0,
                            0,
                            0,
                            0,
                            0,
                            0,
                            width as u32 - 1,
                        ],
                    )?;
                    previous = Some(rect);
                    c.flush()?;
                }
                renderer.draw(&dock)?;
            }
            _ => {}
        }
        let next = if dock.divider() {
            resize
        } else if dock.dragged {
            drag
        } else if dock.hand() {
            hand
        } else {
            0
        };
        if next != current {
            c.change_window_attributes(id, &ChangeWindowAttributesAux::new().cursor(next))?;
            current = next;
            c.flush()?;
        }
        if let Some((key, request)) = dock.request.take() {
            let (kind, data) = match request {
                Request::Activate => (active, [2, 0, 0, 0, 0]),
                Request::Minimize => (minimize, [3, 0, 0, 0, 0]),
                Request::Close => (quit, [0, 2, 0, 0, 0]),
            };
            c.send_event(
                false,
                root.root,
                EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT,
                ClientMessageEvent::new(32, key, kind, data),
            )?;
            c.flush()?;
        }
    }
    for (key, (ours, old)) in targets {
        if words(key, geometry) == ours {
            restore(key, &old)?;
        }
    }
    c.flush()?;
    Ok(())
}
