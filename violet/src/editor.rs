//! The Qt editor communicates only through inherited pipes. Keep the dock's
//! window list and pin ordering private and independent from appearance edits.
use crate::{Dock, ui::Settings};
use anyhow::Result;
use rustix::event::{PollFd, PollFlags, poll};
use std::{
    io::{Read, Write},
    os::{
        fd::{AsFd, OwnedFd},
        unix::net::UnixStream,
    },
    process::{Child, Command, Stdio},
};

pub struct Editor {
    child: Child,
    socket: UnixStream,
    buffer: Vec<u8>,
}
#[derive(serde::Deserialize)]
struct Change {
    settings: Settings,
    preview: String,
}
impl Dock {
    pub fn open_editor(&mut self) -> Result<()> {
        if let Some(e) = &mut self.editor
            && e.child.try_wait()?.is_none()
            && e.child
                .stdin
                .as_mut()
                .unwrap()
                .write_all(b"raise\n")
                .is_ok()
        {
            return Ok(());
        }
        let (socket, writer) = UnixStream::pair()?;
        socket.set_nonblocking(true)?;
        let mut settings = serde_json::to_value(&self.prefs)?;
        settings.as_object_mut().unwrap().remove("order");
        let child = Command::new(std::env::current_exe()?.with_file_name("violet-settings"))
            .env("VIOLET_EDITOR_STATE", settings.to_string())
            .env(
                "VIOLET_DEFAULTS",
                serde_json::to_string(&Settings::default())?,
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::from(OwnedFd::from(writer)))
            .spawn()?;
        self.editor = Some(Editor {
            child,
            socket,
            buffer: vec![],
        });
        Ok(())
    }
    pub fn read_editor(&mut self) -> Result<()> {
        let Some(mut e) = self.editor.take() else {
            return Ok(());
        };
        let mut buf = [0; 8192];
        loop {
            match e.socket.read(&mut buf) {
                Ok(0) => {
                    let _ = e.child.wait();
                    break;
                }
                Ok(n) => {
                    e.buffer.extend_from_slice(&buf[..n]);
                    while let Some(end) = e.buffer.iter().position(|b| *b == b'\n') {
                        let line: Vec<_> = e.buffer.drain(..=end).collect();
                        if let Ok(change) = serde_json::from_slice::<Change>(&line) {
                            self.configure(change.settings, &change.preview);
                        }
                    }
                }
                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                    self.editor = Some(e);
                    break;
                }
                Err(err) => return Err(err.into()),
            }
        }
        Ok(())
    }
    pub fn wait_display(&self, display: &impl AsFd) -> Result<bool> {
        let Some(e) = &self.editor else {
            return Ok(true);
        };
        let mut fds = [
            PollFd::new(display, PollFlags::IN),
            PollFd::new(&e.socket, PollFlags::IN),
        ];
        poll(&mut fds, None)?;
        Ok(!fds[0].revents().is_empty())
    }
}
