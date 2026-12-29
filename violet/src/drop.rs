//! Accept copies of local URIs. Dragging off the shelf only removes a reference.
use crate::{Dock, pins};
use std::{
    io::Read,
    os::{fd::AsFd, unix::net::UnixStream},
    path::PathBuf,
    sync::atomic::{AtomicU8, Ordering},
    time::Instant,
};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, delegate_noop, event_created_child,
    protocol::{
        wl_data_device as device, wl_data_device_manager as manager, wl_data_offer as offer,
    },
};
pub const FORMATS: [&str; 2] = ["text/x-orgkdeplasmataskmanager_taskurl", "text/uri-list"];

fn offered(o: &offer::WlDataOffer) -> Option<&'static str> {
    let flags = o.data::<AtomicU8>()?.load(Ordering::Relaxed);
    FORMATS.get(flags.trailing_zeros() as usize).copied()
}
const LIMIT: usize = 1 << 20;
fn local(uri: &str) -> Option<PathBuf> {
    let path = uri.split(['?', '#']).next()?.strip_prefix("file://")?;
    let path = path
        .strip_prefix("localhost/")
        .or_else(|| path.strip_prefix('/'))?;
    let mut decoded = vec![b'/'];
    let mut bytes = path.bytes();
    while let Some(ch) = bytes.next() {
        decoded.push(if ch == b'%' {
            let a = (bytes.next()? as char).to_digit(16)?;
            let b = (bytes.next()? as char).to_digit(16)?;
            (a * 16 + b) as u8
        } else {
            ch
        });
    }
    Some(String::from_utf8(decoded).ok()?.into())
}
impl Dock {
    pub fn drag_enter(&mut self, x: f32, y: f32, task: bool) {
        self.xy = (x, y);
        self.inside = true;
        self.menu = None;
        self.hover = None;
        let l = self.layout();
        let end = if task {
            self.split()
        } else {
            self.pins.len() - 1
        };
        self.incoming = Some(l.centers.partition_point(|&cx| cx < x).clamp(1, end));
        self.dirty = true;
    }
    pub fn drag_end(&mut self) {
        self.incoming = None;
        self.inside = false;
        self.dirty = true;
    }
    pub fn drop_bytes(&mut self, bytes: &[u8]) -> bool {
        let Some(mut slot) = self.incoming else {
            return false;
        };
        self.drag_end();
        if bytes.len() > LIMIT {
            return false;
        }
        let mut added = false;
        for line in String::from_utf8_lossy(bytes).lines().take(64) {
            let uri = line.trim_end_matches('\0').trim();
            let path = if let Some(p) = local(uri) {
                p
            } else if let Some(id) = uri
                .strip_prefix("applications:")
                .and_then(|s| s.split(['?', '#']).next())
                .map(|s| s.trim_start_matches('/').trim_end_matches(".desktop"))
                && let Some(path) = self
                    .apps
                    .iter()
                    .find(|a| a.id() == id)
                    .and_then(|p| p.desktop.clone())
            {
                path
            } else {
                continue;
            };
            if !path.is_file() && !path.is_dir() {
                continue;
            }
            let name = if path.is_dir() {
                "folder"
            } else if path.extension().is_some_and(|s| s == "desktop") {
                path.file_stem().and_then(|s| s.to_str()).unwrap_or("apps")
            } else {
                "docs"
            };
            let Ok(pin) = pins::pin(name, Some(path.clone())) else {
                continue;
            };
            if let Some(old) = self
                .pins
                .iter()
                .position(|p| p.id() == pin.id() && p.desktop.is_some())
            {
                self.pins.remove(old);
                if old < slot {
                    slot -= 1
                }
            }
            let split = self.split();
            slot = if pin.bookmark {
                slot.clamp(split, self.pins.len() - 1)
            } else {
                slot.clamp(1, split)
            };
            self.pins.insert(slot, pin);
            slot += 1;
            added = true;
        }
        if added {
            self.reset();
            self.save();
        }
        added
    }
    pub fn receive(&mut self) {
        let Some(mut t) = self.transfer.take() else {
            return;
        };
        let mut buf = [0; 8192];
        let ok = loop {
            match t.stream.read(&mut buf) {
                Ok(0) => break self.drop_bytes(&t.data),
                Ok(n) if t.data.len() + n <= LIMIT => t.data.extend_from_slice(&buf[..n]),
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        && t.start.elapsed().as_secs() < 3 =>
                {
                    self.transfer = Some(t);
                    self.dirty = true;
                    return;
                }
                _ => break false,
            }
        };
        if ok {
            t.offer.finish()
        } else {
            self.drag_end()
        }
        t.offer.destroy();
    }
}
pub struct Transfer {
    offer: offer::WlDataOffer,
    stream: UnixStream,
    data: Vec<u8>,
    start: Instant,
}
delegate_noop!(Dock:ignore manager::WlDataDeviceManager);
impl Dispatch<offer::WlDataOffer, AtomicU8> for Dock {
    fn event(
        _: &mut Self,
        _: &offer::WlDataOffer,
        e: offer::Event,
        data: &AtomicU8,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let offer::Event::Offer { mime_type } = e
            && let Some(index) = FORMATS.iter().position(|f| *f == mime_type)
        {
            data.fetch_or(1 << index, Ordering::Relaxed);
        }
    }
}
impl Dispatch<device::WlDataDevice, ()> for Dock {
    event_created_child!(Dock,device::WlDataDevice,[device::EVT_DATA_OFFER_OPCODE=>(offer::WlDataOffer,AtomicU8::new(0))]);
    fn event(
        d: &mut Self,
        _: &device::WlDataDevice,
        e: device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match e {
            device::Event::Enter {
                serial,
                x,
                y,
                id: Some(o),
                ..
            } => {
                if let Some(format) = offered(&o) {
                    let copy = manager::DndAction::Copy;
                    o.set_actions(copy, copy);
                    o.accept(serial, Some(format.into()));
                    d.offer = Some((o, format));
                    d.drag_enter(x as f32, y as f32, format == FORMATS[0])
                } else {
                    o.accept(serial, None);
                    o.destroy()
                }
            }
            device::Event::Motion { x, y, .. } => {
                if let Some((_, format)) = d.offer {
                    d.drag_enter(x as f32, y as f32, format == FORMATS[0]);
                }
            }
            device::Event::Drop => {
                if let Some((o, format)) = d.offer.take() {
                    if let Ok((rx, tx)) = UnixStream::pair()
                        && rx.set_nonblocking(true).is_ok()
                    {
                        o.receive(format.into(), tx.as_fd());
                        d.transfer = Some(Transfer {
                            offer: o,
                            stream: rx,
                            data: vec![],
                            start: Instant::now(),
                        });
                        d.dirty = true;
                    } else {
                        o.destroy();
                        d.drag_end()
                    }
                }
            }
            device::Event::Leave => {
                if let Some((o, _)) = d.offer.take() {
                    o.destroy()
                }
                if d.transfer.is_none() {
                    d.drag_end()
                }
            }
            device::Event::Selection { id: Some(o) } => o.destroy(),
            _ => {}
        }
    }
}
#[test]
fn urls() {
    assert_eq!(local("file:///tmp/a%20b"), Some("/tmp/a b".into()));
    assert_eq!(local("file://localhost/tmp/%23"), Some("/tmp/#".into()));
    assert_eq!(
        local("file:///tmp/app.desktop?icon=test#ref"),
        Some("/tmp/app.desktop".into())
    );
    assert_eq!(local("file://somehost/etc"), None);
    assert_eq!(local("https://example.org"), None);
}
