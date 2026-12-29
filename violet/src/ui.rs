use crate::{Dock, HEIGHT, Layout, Pin, pins, render::Shelf};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, time::Instant};

// Motion follows the pin identity across layout changes and drag previews.
pub struct PinMotion {
    pub x: f32,
    pub lift: f32,
    arrival: f32,
}

impl PinMotion {
    pub fn scale(&self) -> f32 {
        // Grow from the contact point, then settle gently after a 5% overshoot.
        let smooth = |t: f32| t * t * (3. - 2. * t);
        if self.arrival < 0.7 {
            1.05 * smooth(self.arrival / 0.7)
        } else {
            1. + 0.05 * (1. - smooth((self.arrival - 0.7) / 0.3))
        }
    }
}

#[derive(Clone, Debug)]
pub struct Task {
    pub key: u32,
    pub id: String,
    pub title: String,
    pub active: bool,
    pub minimized: bool,
}
#[derive(Clone, Copy, Debug)]
pub enum Request {
    Activate,
    Minimize,
    Close,
}
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub color: [u8; 3],
    pub thickness: u32,
    #[serde(deserialize_with = "choices")]
    pub removal: Vec<Effect>,
    pub random_launch: bool,
    pub random_removal: bool,
    pub intensity: u32,
    #[serde(deserialize_with = "choices")]
    pub launch: Vec<Style>,
    pub reflection: u32,
    pub size: u32,
    pub zoom: u32,
    pub hide: bool,
    pub motion: bool,
    pub running: bool,
    pub minimize_to_dock: bool,
    order: Option<Vec<(String, PathBuf)>>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            color: [66, 67, 76],
            thickness: 14,
            removal: vec![Effect::Puff],
            random_launch: false,
            random_removal: false,
            intensity: 50,
            launch: vec![Style::Bounce],
            reflection: 27,
            size: 86,
            zoom: 40,
            hide: false,
            motion: true,
            running: true,
            minimize_to_dock: true,
            order: None,
        }
    }
}
// Accept preferences saved by the single-choice editor.
fn choices<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Vec<T>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Selection<T> {
        List(Vec<T>),
        One(T),
    }
    Ok(match Selection::deserialize(d)? {
        Selection::List(v) => v,
        Selection::One(v) => vec![v],
    })
}
fn config() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
        })
        .join("violet-dock/settings.json")
}
#[derive(Clone, Copy)]
pub enum Action {
    Open,
    New,
    TogglePin,
    Window(u32),
    Minimize,
    Close,
    Preferences,
    Apps(usize),
    Downloads,
    Reveal(usize),
    Browse(usize),
    Page(usize),
    Back,
    Minimized,
    Add(usize),
    Quit,
    Cancel,
}
pub struct Menu {
    pub x: i32,
    pub bottom: i32,
    pub pin: Option<usize>,
    pub rows: Vec<(String, Action)>,
}
pub const ROW: i32 = 28;
pub const MENU: i32 = 288;
impl Menu {
    fn selected(&self, x: f32, y: f32) -> Option<Action> {
        let row = (self.bottom - y as i32 - 1).div_euclid(ROW);
        if x < self.x as f32 || x >= (self.x + MENU) as f32 {
            return None;
        }
        self.rows.iter().rev().nth(row as usize).map(|r| r.1)
    }
    pub fn top(&self) -> i32 {
        self.bottom - ROW * self.rows.len() as i32
    }
}
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[repr(i32)]
pub enum Effect {
    Puff,
    Disintegrate,
    Explosion,
    Glitch,
    Fire,
    None,
}
pub struct Departure {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub start: Instant,
    pub mask: i32,
}
impl Departure {
    pub fn includes(&self, effect: Effect) -> bool {
        self.mask & (1 << effect as i32) != 0
    }
    pub fn progress(&self) -> f32 {
        let duration = if self.includes(Effect::Fire) {
            1.65
        } else if self.includes(Effect::Disintegrate) {
            1.14
        } else if self.mask == 1 << Effect::Puff as i32 {
            0.56
        } else {
            0.88
        };
        (self.start.elapsed().as_secs_f32() / duration).min(1.)
    }
}
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Style {
    Bounce,
    Backflip,
    Spin,
    Jelly,
    Tumble,
}
impl Style {
    // Each cycle lands in the original pose, even when the app maps mid-turn.
    pub fn pose(self, t: f32, amount: f32) -> [f32; 4] {
        use std::f32::consts::{PI, TAU};
        let arc = 4. * t * (1. - t);
        let turn = if amount >= 0.45 {
            let turns = if amount >= 0.95 { 2. } else { 1. };
            TAU * turns * t * t * (3. - 2. * t)
        } else {
            PI * amount * arc
        };
        // Damped elastic response to a downward impulse.
        let spring = -(t * TAU * 3.15).sin() * (-3.5 * t).exp() * (1. - t) * amount * 1.38;
        match self {
            Self::Bounce => [-0.52 * arc * amount, -0.15 * arc * amount, 0., 0.],
            Self::Backflip => [0., -turn, 0., 0.],
            Self::Spin => [turn, 0., 0., 0.],
            Self::Tumble => [turn, -turn, 0., turn * 0.5 * arc],
            Self::Jelly => [0., 0., spring, 0.],
        }
    }
}
// Evaluate each ballistic flight analytically in logical pixels. Energy
// lost on impact shortens the next flight as well as lowering its apex.
fn trajectory(mut time: f32, intensity: f32) -> f32 {
    const GRAVITY: f32 = 960.;
    const RESTITUTION: f32 = 0.52;
    let mut speed = (2. * GRAVITY * 68. * intensity).sqrt();
    while speed > 10. {
        let duration = 2. * speed / GRAVITY;
        if time < duration {
            return (speed * time - 0.5 * GRAVITY * time * time).max(0.);
        }
        time -= duration;
        speed *= RESTITUTION;
    }
    0.
}
fn launch_pose(styles: &[Style], time: f32, amount: f32) -> (f32, [f32; 4]) {
    let height = if styles.contains(&Style::Bounce) {
        trajectory(time, amount)
    } else {
        0.
    };
    let mut pose = [0.; 4];
    for style in styles {
        let phase = if *style == Style::Bounce {
            (time / 0.65).min(1.)
        } else {
            (time / 1.02).min(1.)
        };
        for (dst, value) in pose.iter_mut().zip(style.pose(phase, amount)) {
            *dst += value
        }
    }
    (height, pose)
}
// Draw once per event. Retrying the empty set gives every nonempty mix
// equal probability without favouring the first checked effect.
fn mix<T: Copy>(choices: &[T], randomize: bool) -> Vec<T> {
    if !randomize || choices.len() < 2 {
        return choices.to_vec();
    }
    loop {
        let selected: Vec<_> = choices
            .iter()
            .copied()
            .filter(|_| fastrand::bool())
            .collect();
        if !selected.is_empty() {
            return selected;
        }
    }
}

pub struct Launch {
    styles: Vec<Style>,
    pub id: String,
    pub start: Instant,
}
impl Dock {
    pub fn configure(&mut self, mut prefs: Settings, preview: &str) {
        prefs.order = self.prefs.order.take();
        self.prefs = prefs;
        self.dirty = true;
        self.save();
        if preview == "launch" {
            self.preview_launch()
        }
        if preview == "removal" {
            self.depart(0, true)
        }
    }
    pub fn init(mut pins: Vec<Pin>) -> Self {
        let mut prefs: Settings = fs::read(config())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        prefs.size = prefs.size.clamp(32, 120);
        prefs.thickness = prefs.thickness.clamp(3, 30);
        prefs.intensity = prefs.intensity.min(100);
        prefs.reflection = prefs.reflection.min(100);
        prefs.zoom = prefs.zoom.min(80);
        if std::env::args_os().len() == 1
            && let Some(order) = &prefs.order
        {
            pins.drain(..pins.len() - 1);
            for (name, path) in order {
                if path.exists()
                    && let Ok(p) = pins::pin(name, Some(path.clone()))
                {
                    pins.insert(pins.len() - 1, p);
                }
            }
        }
        Self {
            scale: 1,
            dirty: true,
            zoom: vec![0.; pins.len()],
            pins,
            prefs,
            apps: pins::catalog(),
            ..Default::default()
        }
    }
    pub fn save(&mut self) {
        if std::env::args_os().len() == 1 {
            self.prefs.order = Some(
                self.pins
                    .iter()
                    .filter(|p| !p.transient)
                    .filter_map(|p| Some((p.name.clone(), p.desktop.clone()?)))
                    .collect(),
            );
        }
        let write = || -> Result<()> {
            let path = config();
            fs::create_dir_all(path.parent().unwrap())?;
            let tmp = path.with_extension("tmp");
            fs::write(&tmp, serde_json::to_vec_pretty(&self.prefs)?)?;
            fs::rename(tmp, path)?;
            Ok(())
        };
        if let Err(e) = write() {
            eprintln!("Dock settings: {e}")
        }
    }
    pub fn tasks_for(&self, i: usize) -> impl Iterator<Item = &Task> {
        self.tasks
            .iter()
            .filter(move |t| self.pins[i].matches(&t.id))
    }
    pub fn sync(&mut self) {
        if self.pressed.is_some() || self.menu.is_some() || self.incoming.is_some() {
            return;
        }
        let before = self.pins.len();
        self.pins.retain(|p| {
            !p.transient || self.prefs.running && self.tasks.iter().any(|t| p.matches(&t.id))
        });
        if self.prefs.running {
            for task in &self.tasks {
                if self.pins.iter().any(|p| p.matches(&task.id)) {
                    continue;
                }
                if let Some(app) = self.apps.iter().find(|p| p.matches(&task.id)) {
                    let mut pin = app.clone();
                    pin.transient = true;
                    self.pins.insert(self.split(), pin);
                }
            }
        }
        if before != self.pins.len() {
            self.reset()
        }
    }
    pub fn reset(&mut self) {
        self.zoom = vec![0.; self.pins.len()];
        self.hover = None;
        self.pressed = None;
        self.dirty = true;
    }
    fn slots(&self, count: usize, split: usize) -> Layout {
        Layout::new(self.width, count, split, self.prefs.size)
    }
    pub fn layout(&self) -> Layout {
        self.slots(self.pins.len(), self.split())
    }
    // Hit testing stays on the committed slots so a moving neighbour
    // cannot push the pointer back across its own insertion threshold.
    fn preview_layout(&self) -> (Layout, Shelf) {
        let mut count = self.pins.len();
        let mut split = self.split();
        let departing = self.pressed.filter(|_| self.removing()).map(|p| p.0);
        if let Some(i) = self.incoming {
            count += 1;
            split += usize::from(i <= split);
        } else if let Some(i) = departing {
            count -= 1;
            split -= usize::from(i < split);
        }
        let mut l = self.slots(count, split);
        let shelf = Shelf {
            width: l.width,
            scale: l.scale,
            divider: l.centers[split] - 59. * l.scale,
        };
        // Keep the real pin indices while targeting the post-drop positions.
        if let Some(i) = self.incoming {
            l.centers.remove(i);
        } else if let Some(i) = departing {
            l.centers.insert(i, self.xy.0);
        }
        (l, shelf)
    }
    // Use stable slots, independent of hover magnification. Unmatched windows
    // can be restored from the dock’s Minimized windows menu.
    pub fn minimize_target(&self, layout: &Layout, task: &Task) -> Option<[u32; 4]> {
        if !self.prefs.minimize_to_dock {
            return None;
        }
        let i = self.pins.iter().position(|p| p.matches(&task.id))?;
        let size = (76. * layout.scale).round().max(1.);
        let left = (layout.centers[i] - size / 2.).round() as u32;
        let (top, height) = if self.hidden() {
            (HEIGHT - 1, 1)
        } else {
            let foot = (self.prefs.thickness as f32 + 18. - self.pins[i].margin) * layout.scale;
            (HEIGHT - foot.round() as i32 - size as i32, size as i32)
        };
        Some([left, top as u32, size as u32, height as u32])
    }
    pub fn hidden(&self) -> bool {
        self.prefs.hide
            && !self.inside
            && self.incoming.is_none()
            && self.menu.is_none()
            && self.launch.is_none()
            && self.departure.is_none()
            && self.shifts.values().all(|m| m.arrival >= 1.)
    }
    pub fn region(&self) -> (i32, i32, i32, i32, i32) {
        let l = if self.incoming.is_some() {
            self.preview_layout().0
        } else {
            self.layout()
        };
        let h = ((95. + self.prefs.thickness as f32) * l.scale).ceil() as i32;
        let reserve = if self.prefs.hide { 0 } else { h };
        if self.menu.is_some() || self.pressed.is_some() || self.resize.is_some() {
            return (0, 0, self.width, HEIGHT, reserve);
        }
        let input = if self.hidden() {
            // XFixes announces an external drag before it crosses our surface.
            // Wayland reports the offer only once it reaches the edge.
            if self.external_drag { h.min(36) } else { 5 }
        } else if self.hover.is_some() {
            h + (self.prefs.zoom as f32 * 0.76 * l.scale) as i32
        } else {
            h
        };
        (
            l.left.floor() as i32,
            HEIGHT - input,
            l.width.ceil() as i32,
            input,
            reserve,
        )
    }
    pub fn motion(&mut self, x: f32, y: f32) {
        let prev = self.hover;
        self.xy = (x, y);
        self.inside = true;
        if let Some((start, size)) = self.resize {
            self.prefs.size = (size as f32 + 0.68 * (start - y)).round().clamp(32., 120.) as u32;
            self.dirty = true;
            return;
        }
        let layout = self.layout();
        let extra = if prev.is_some() {
            self.prefs.zoom as f32 * 0.76 * layout.scale
        } else {
            0.
        };
        self.hover = layout.hit(
            x.into(),
            (y + (extra + (self.prefs.thickness as f32 - 6.) * layout.scale)
                .min(HEIGHT as f32 - y))
            .into(),
        );
        if let Some((from, 1)) = self.pressed
            && self.movable(from)
            && (self.dragged || (x - self.origin.0).hypot(y - self.origin.1) > 6.)
        {
            self.dragged = true;
            if let Some(to) = self.hover
                && from != to
                && self.movable(to)
                && self.pins[from].bookmark == self.pins[to].bookmark
            {
                let pin = self.pins.remove(from);
                self.pins.insert(to, pin);
                self.pressed = Some((to, 1));
            }
        }
        self.dirty |=
            self.prefs.hide || prev != self.hover || self.menu.is_some() || self.pressed.is_some();
    }
    pub fn leave(&mut self) {
        self.inside = false;
        self.context_held = false;
        self.hover = None;
        self.menu = None;
        self.dirty = true;
        let editing = self.resize.take().is_some();
        if self.dragged || editing {
            self.save()
        }
        self.pressed = None;
        self.dragged = false;
    }
    pub fn split(&self) -> usize {
        self.pins
            .iter()
            .position(|p| p.bookmark)
            .unwrap_or(self.pins.len() - 1)
    }
    pub fn divider(&self) -> bool {
        if self.resize.is_some() {
            return true;
        }
        if self.menu.is_some() || !self.inside || self.pressed.is_some() || self.pins.is_empty() {
            return false;
        }
        let l = self.layout();
        let x = l.centers[self.split()] - 53. * l.scale;
        (self.xy.0 - x).abs() < 12. * l.scale
            && HEIGHT as f32 - self.xy.1 <= (self.prefs.thickness as f32 + 56.) * l.scale
    }
    pub fn removing(&self) -> bool {
        let l = self.layout();
        self.dragged
            && (HEIGHT as f32 - self.xy.1 > (self.prefs.thickness as f32 + 128.) * l.scale + 16.
                || self.xy.0 < l.left - 30.
                || self.xy.0 > l.left + l.width + 30.)
    }
    fn movable(&self, i: usize) -> bool {
        i + 1 < self.pins.len() && !self.pins[i].transient
    }
    pub fn hand(&self) -> bool {
        if let Some(menu) = &self.menu {
            menu.selected(self.xy.0, self.xy.1).is_some()
        } else {
            self.hover.is_some()
        }
    }
    fn menu(&mut self, pin: Option<usize>, rows: Vec<(String, Action)>) {
        let x = (self.xy.0 as i32 - MENU / 2).clamp(0, (self.width - MENU).max(0));
        let bottom = (HEIGHT - ((94. + self.prefs.thickness as f32) * self.layout().scale) as i32)
            .max(13 * ROW);
        self.menu = Some(Menu {
            x,
            bottom,
            pin,
            rows,
        });
    }
    fn context(&mut self) {
        use Action::*;
        let mut rows = vec![];
        if let Some(i) = self.hover {
            rows.push((format!("Open {}", self.pins[i].label), Open));
            if self.pins[i].desktop.is_some() {
                if !self.pins[i].bookmark {
                    rows.push(("New window".into(), New));
                }
                for t in self.tasks_for(i).take(3) {
                    rows.push((
                        format!(
                            "{} {}",
                            if t.minimized {
                                "-"
                            } else if t.active {
                                "*"
                            } else {
                                " "
                            },
                            t.title
                        ),
                        Window(t.key),
                    ));
                }
                if self.tasks_for(i).next().is_some() {
                    rows.push(("Minimize".into(), Minimize));
                    rows.push(("Close window".into(), Close));
                }
                rows.push((
                    (if self.pins[i].transient {
                        "Keep in Dock"
                    } else {
                        "Remove from Dock"
                    })
                    .into(),
                    TogglePin,
                ));
            }
        }
        if self.tasks.iter().any(|t| t.minimized) {
            rows.push(("Minimized windows  ›".into(), Minimized));
        }
        rows.extend([
            ("Downloads  ›".into(), Downloads),
            ("Add application  ›".into(), Apps(0)),
            ("Dock settings…".into(), Preferences),
            ("Quit Violet Dock".into(), Quit),
        ]);
        self.menu(self.hover, rows)
    }
    fn depart(&mut self, i: usize, preview: bool) {
        let layout = self.layout();
        let size = 76. * layout.scale;
        let (x, y) = if preview {
            (
                layout.centers[i],
                (self.prefs.thickness as f32 + 110.) * layout.scale,
            )
        } else if self.dragged {
            (self.xy.0, HEIGHT as f32 - self.xy.1)
        } else {
            (
                layout.centers[i],
                (self.prefs.thickness as f32 + 53.) * layout.scale,
            )
        };
        let id = self.pins[i].id();
        let effects: Vec<_> = self
            .prefs
            .removal
            .iter()
            .copied()
            .filter(|e| *e != Effect::None)
            .collect();
        let mask = mix(&effects, self.prefs.random_removal)
            .iter()
            .fold(0, |bits, e| bits | (1 << (*e as i32)));
        self.departure = (mask != 0 && (preview || self.prefs.motion)).then(|| Departure {
            id: id.clone(),
            x: x.clamp(0., self.width as f32),
            y: y.clamp(size * 0.5, HEIGHT as f32 - size * 0.5),
            size,
            start: Instant::now(),
            mask,
        });
        if !preview {
            self.shifts.remove(&id);
            self.pins.remove(i);
            self.reset();
        }
    }
    fn preview_launch(&mut self) {
        let l = self.layout();
        let x = self
            .menu
            .as_ref()
            .map_or(self.xy.0, |m| (m.x + MENU / 2) as f32);
        let i = if self.pins.len() < 3 || x > self.width as f32 / 2. {
            0
        } else {
            l.centers.len() - 2
        };
        self.start_launch(i);
    }
    fn start_launch(&mut self, i: usize) {
        self.launch = Some(Launch {
            styles: mix(&self.prefs.launch, self.prefs.random_launch),
            id: self.pins[i].id(),
            start: Instant::now(),
        });
        self.dirty = true;
    }
    pub fn button(&mut self, b: u32, down: bool) {
        self.dirty = true;
        if b == 3 && !down && std::mem::take(&mut self.context_held) {
            if self
                .menu
                .as_ref()
                .is_some_and(|m| m.selected(self.xy.0, self.xy.1).is_some())
            {
                self.button(1, true);
            }
            return;
        }
        if b == 1 && down && self.divider() {
            self.resize = Some((self.xy.1, self.prefs.size));
            return;
        }
        if b == 1 && !down && self.resize.take().is_some() {
            self.save();
            return;
        }
        if down {
            if let Some(menu) = self.menu.take() {
                if matches!(b, 1 | 3)
                    && let Some(a) = menu.selected(self.xy.0, self.xy.1)
                {
                    self.action(menu.pin, a);
                    if let Some(next) = &mut self.menu {
                        next.x = menu.x;
                        next.bottom = menu.bottom;
                    }
                }
                self.pressed = None;
            } else if b == 3 {
                self.context_held = true;
                self.context()
            } else if b == 1 || b == 2 {
                self.origin = self.xy;
                self.pressed = self.hover.map(|i| (i, b));
                self.dragged = false;
            }
        } else if self.dragged {
            if self.removing()
                && let Some((i, 1)) = self.pressed
                && self.movable(i)
            {
                self.depart(i, false);
            }
            self.save();
            self.dragged = false;
            self.pressed = None;
        } else if let Some((i, button)) = self.pressed.take()
            && b == button
            && self.hover == Some(i)
        {
            self.action(Some(i), if b == 2 { Action::New } else { Action::Open })
        }
    }
    fn folder(&mut self, page: usize) {
        use Action::*;
        let (dir, current) = self.stack.last_mut().unwrap();
        let mut items: Vec<_> = fs::read_dir(&*dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
            .collect();
        items.sort_by_cached_key(|f| {
            std::cmp::Reverse(f.metadata().and_then(|m| m.modified()).ok())
        });
        let start = page.min(items.len().saturating_sub(1) / 8 * 8);
        *current = start;
        self.files = std::iter::once(dir.clone())
            .chain(items.iter().skip(start).take(8).map(|e| e.path()))
            .collect();
        let mut rows = vec![("Open in Dolphin".into(), Reveal(0))];
        if self.stack.len() > 1 {
            rows.push(("‹ Back to parent".into(), Back));
        }
        if start > 0 {
            rows.push(("‹ Previous".into(), Page(start - 8)))
        }
        for (i, p) in self.files.iter().enumerate().skip(1) {
            let name = p.file_name().unwrap().to_string_lossy();
            rows.push(if p.is_dir() {
                (format!("› {name}"), Browse(i))
            } else {
                (name.into_owned(), Reveal(i))
            });
        }
        if start + 8 < items.len() {
            rows.push(("Next  ›".into(), Page(start + 8)))
        }
        rows.push(("Done".into(), Cancel));
        self.menu(None, rows)
    }
    fn action(&mut self, pin: Option<usize>, action: Action) {
        use Action::*;
        let i = pin.unwrap_or(0);
        let target = self.tasks_for(i).max_by_key(|t| t.active).cloned();
        match action {
            Open if self.pins[i].bookmark
                && self.pins[i].desktop.as_ref().is_some_and(|p| p.is_dir()) =>
            {
                self.stack = vec![(self.pins[i].desktop.clone().unwrap(), 0)];
                self.folder(0)
            }
            Open | New | Minimize | Close => {
                if let Some(t) = target
                    && !matches!(action, New)
                {
                    let r = match action {
                        Close => Request::Close,
                        Minimize => Request::Minimize,
                        Open if t.active => Request::Minimize,
                        _ => Request::Activate,
                    };
                    self.request = Some((t.key, r));
                } else if matches!(action, Open | New) {
                    self.pins[i].launch();
                    if self.prefs.motion && self.prefs.intensity > 0 {
                        self.start_launch(i);
                    }
                }
            }
            Window(key) => self.request = Some((key, Request::Activate)),
            TogglePin => {
                if self.pins[i].transient {
                    self.pins[i].transient = false
                } else if self.movable(i) {
                    self.depart(i, false);
                }
                self.reset();
                self.save();
            }
            Add(index) => {
                let app = self.apps[index].clone();
                if let Some(old) = self.pins.iter_mut().find(|p| p.id() == app.id()) {
                    old.transient = false
                } else {
                    self.pins.insert(self.split(), app)
                }
                self.reset();
                self.save()
            }
            Minimized => {
                let mut rows: Vec<_> = self
                    .tasks
                    .iter()
                    .filter(|t| t.minimized)
                    .take(12)
                    .map(|t| (t.title.clone(), Window(t.key)))
                    .collect();
                rows.push(("Cancel".into(), Cancel));
                self.menu(None, rows)
            }
            Downloads => {
                let dir = std::process::Command::new("xdg-user-dir")
                    .arg("DOWNLOAD")
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
                    .map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()))
                    .filter(|p| p.is_absolute())
                    .unwrap_or_else(|| {
                        PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                            .join("Downloads")
                    });
                self.stack = vec![(dir, 0)];
                self.folder(0)
            }
            Page(n) => self.folder(n),
            Back => {
                self.stack.pop();
                self.folder(self.stack.last().unwrap().1)
            }
            Browse(i) => {
                self.stack.push((self.files[i].clone(), 0));
                self.folder(0)
            }
            Reveal(i) => {
                // Select downloaded files in Dolphin without executing them.
                let path = self.files[i].clone();
                std::thread::spawn(move || {
                    let mut cmd = std::process::Command::new("dolphin");
                    if i != 0 {
                        cmd.arg("--select");
                    }
                    let _ = cmd.arg(path).status();
                });
            }
            Apps(start) => {
                let mut rows = vec![];
                if start > 0 {
                    rows.push(("‹ Previous".into(), Apps(start - 10)))
                }
                for (j, app) in self.apps.iter().enumerate().skip(start).take(10) {
                    rows.push((app.label.clone(), Add(j)));
                }
                if self.apps.len() > start + 10 {
                    rows.push(("Next  ›".into(), Apps(start + 10)))
                }
                rows.push(("Cancel".into(), Cancel));
                self.menu(None, rows);
            }
            Preferences => {
                if let Err(e) = self.open_editor() {
                    eprintln!("Dock settings: {e}")
                }
            }
            Quit => self.closed = true,
            Cancel => {}
        }
    }
    pub fn animate(&mut self) {
        self.sync();
        self.dirty = self.transfer.is_some();
        if let Some(fx) = &self.departure {
            if fx.progress() < 1. {
                self.dirty = true
            } else {
                self.departure = None
            }
        }
        let now = Instant::now();
        let dt = self.last_frame.replace(now).map_or(1. / 60., |t| {
            now.duration_since(t).as_secs_f32().min(1. / 30.)
        });
        let ease = 1. - (-17. * dt).exp();
        self.bounce = None;
        self.pose = [0.; 4];
        if let Some(l) = &self.launch {
            let t = l.start.elapsed().as_secs_f32();
            let intensity = self.prefs.intensity as f32 / 100.;
            let duration = if l.styles.contains(&Style::Bounce) {
                1.56 * intensity.sqrt()
            } else {
                0.
            };
            let duration = if l.styles.iter().any(|s| *s != Style::Bounce) {
                duration.max(1.02)
            } else {
                duration.max(0.66)
            };
            if t < duration
                && intensity > 0.
                && !l.styles.is_empty()
                && let Some(i) = self.pins.iter().position(|p| p.id() == l.id)
            {
                let (height, pose) = launch_pose(&l.styles, t, intensity);
                self.bounce = Some((i, height / 34.));
                self.pose = pose;
                self.launch_phase = t / duration;
                self.dirty = true;
            } else {
                self.launch = None;
            }
        }
        let (l, target) = self.preview_layout();
        let initial = self.shelf.is_none();
        let hidden = self.hidden();
        let shelf = self.shelf.get_or_insert(target);
        let mut arriving = false;
        let mut approach = |v: &mut f32, goal: f32, tolerance: f32| {
            if !self.prefs.motion || (*v - goal).abs() < tolerance {
                *v = goal
            } else {
                *v += (goal - *v) * ease;
                self.dirty = true;
            }
        };
        approach(&mut shelf.width, target.width, 0.45);
        approach(&mut shelf.divider, target.divider, 0.45);
        approach(&mut shelf.scale, target.scale, 0.001);
        self.shifts
            .retain(|id, _| self.pins.iter().any(|p| p.id() == *id));
        for (i, p) in self.pins.iter().enumerate() {
            let x = l.centers[i];
            let motion = self.shifts.entry(p.id()).or_insert(PinMotion {
                x,
                lift: 0.,
                arrival: if initial || (p.transient && hidden) {
                    1.
                } else {
                    0.
                },
            });
            let held = self.dragged && self.pressed == Some((i, 1));
            if !self.prefs.motion || held {
                motion.arrival = 1.;
            } else if motion.arrival < 1. {
                motion.arrival = (motion.arrival + dt / 0.32).min(1.);
                arriving |= motion.arrival < 1.;
            }
            if held {
                motion.x = self.xy.0;
                motion.lift = (HEIGHT as f32 - self.xy.1 - 55. * l.scale)
                    .clamp(0., HEIGHT as f32 - 110. * l.scale);
            } else {
                approach(&mut motion.x, x, 0.45);
                approach(&mut motion.lift, 0., 0.45);
            }
        }
        self.dirty |= arriving;
        let goal = if self.hidden() { 1. } else { 0. };
        let delta: f32 = goal - self.hidden_fraction;
        if !self.prefs.motion || delta.abs() < 0.003 {
            self.hidden_fraction = goal
        } else {
            self.hidden_fraction += delta.clamp(-dt / 0.20, dt / 0.25);
            self.dirty = true;
        }
        for (i, z) in self.zoom.iter_mut().enumerate() {
            let target = if self.menu.is_none() && !self.dragged && self.incoming.is_none() {
                self.hover
                    .map(|h| match i.abs_diff(h) {
                        0 => 1.,
                        1 => 0.48,
                        2 => 0.12,
                        _ => 0.,
                    })
                    .unwrap_or_default()
            } else {
                0.
            };
            *z += (target - *z) * (1. - (-24. * dt).exp());
            if (target - *z).abs() < 0.01 {
                *z = target
            } else {
                self.dirty = true
            }
        }
    }
}

pub fn overlay(d: &Dock) -> Option<(i32, i32, image::RgbaImage)> {
    use std::sync::OnceLock;
    static FONT: OnceLock<Option<fontdue::Font>> = OnceLock::new();
    let font = FONT
        .get_or_init(|| {
            let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
            [
                home.join(".local/share/fonts/Hack-Regular.ttf"),
                "/usr/share/fonts/truetype/hack/Hack-Regular.ttf".into(),
                "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf".into(),
            ]
            .into_iter()
            .find_map(|p| fontdue::Font::from_bytes(fs::read(p).ok()?, Default::default()).ok())
        })
        .as_ref()?;
    let (x, y, w, labels, selected) = if let Some(m) = &d.menu {
        (
            m.x,
            HEIGHT - m.bottom,
            MENU,
            m.rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(),
            if m.selected(d.xy.0, d.xy.1).is_some() {
                (d.xy.1 as i32 - m.top()).div_euclid(ROW)
            } else {
                -1
            },
        )
    } else if d.removing() || d.incoming.is_some() || d.resize.is_some() {
        let label = if d.removing() {
            "Release to unpin"
        } else if d.resize.is_some() {
            "Resize dock"
        } else {
            "Add to Dock"
        };
        (
            (d.xy.0 as i32 - 93).clamp(0, (d.width - 186).max(0)),
            (HEIGHT - d.xy.1 as i32 + 82).clamp(0, HEIGHT - ROW),
            186,
            vec![label],
            -1,
        )
    } else {
        let i = d.hover?;
        if d.pressed.is_some() || d.bounce.is_some_and(|(j, _)| i == j) {
            return None;
        }
        let l = d.layout();
        let w = (d.pins[i].label.chars().count() as i32 * 10 + 24).min(MENU);
        let y =
            ((101. + d.prefs.thickness as f32 + 76. * d.prefs.zoom as f32 / 100.) * l.scale) as i32;
        (
            (l.centers[i] as i32 - w / 2).clamp(0, (d.width - w).max(0)),
            y,
            w,
            vec![d.pins[i].label.as_str()],
            -1,
        )
    };
    let h = labels.len() as i32 * ROW;
    let mut img = image::RgbaImage::from_fn(w as u32, h as u32, |x, y| {
        image::Rgba(if x == 0 || y == 0 {
            [171, 172, 186, 255]
        } else if x == w as u32 - 1 || y == h as u32 - 1 {
            [16, 16, 23, 255]
        } else if y as i32 / ROW == selected {
            [117, 50, 219, 255]
        } else {
            [66, 67, 76, 255]
        })
    });
    for (row, label) in labels.iter().enumerate() {
        let mut cursor = 11;
        for ch in label.chars() {
            let (m, b) = font.rasterize(ch, 15.);
            if cursor + m.width as i32 > w - 5 {
                break;
            }
            for (j, a) in b.iter().enumerate() {
                let x = cursor + m.xmin + (j % m.width) as i32;
                let y = row as i32 * ROW + 19 - m.ymin - m.height as i32 + (j / m.width) as i32;
                if let Some(px) = img.get_pixel_mut_checked(x as u32, y as u32) {
                    for c in &mut px.0[..3] {
                        *c += ((255 - *c) as u16 * (*a as u16) / 255) as u8;
                    }
                }
            }
            cursor += m.advance_width.round() as i32;
        }
    }
    Some((x, y, img))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dock() -> Dock {
        let pins = vec![
            pins::pin("dolphin", Some("/test/org.kde.dolphin.desktop".into())).unwrap(),
            pins::pin("kate", Some("/test/org.kde.kate.desktop".into())).unwrap(),
            pins::pin("konsole", Some("/test/org.kde.konsole.desktop".into())).unwrap(),
            pins::pin("trash", None).unwrap(),
        ];
        Dock {
            width: 1024,
            zoom: vec![0.; pins.len()],
            pins,
            ..Default::default()
        }
    }
    #[test]
    fn first_slot_is_a_regular_pin_even_after_removing_all_apps() {
        let mut d = dock();
        let l = d.layout();
        assert!(d.movable(0));
        assert!(!d.movable(3));
        assert!((l.centers[1] - l.centers[0] - 82. * l.scale).abs() < 0.01);
        d.drag_enter(l.left, 510., true);
        assert_eq!(d.incoming, Some(0));
        d.drag_end();
        for _ in 0..3 {
            d.depart(0, false);
        }
        assert_eq!(d.pins[0].name, "trash");
        assert!(!d.movable(0));
        d.drag_enter(512., 510., true);
        assert_eq!(d.incoming, Some(0));
        assert_eq!(d.preview_layout().0.centers.len(), 1);
    }
    #[test]
    fn external_drag_reveals_hidden_dock_until_exit() {
        let mut d = dock();
        d.prefs.hide = true;
        let edge = d.region().3;
        d.external_drag = true;
        assert!(d.region().3 > edge);
        d.drag_enter(510., 535., true);
        d.leave();
        assert!(!d.hidden() && d.incoming.is_some());
        d.drag_end();
        d.external_drag = false;
        assert!(d.hidden() && d.region().3 == edge);
    }
    #[test]
    fn preview_opens_a_full_slot_and_reverses_on_cancel() {
        let mut d = dock();
        d.animate();
        let l = d.layout();
        d.drag_enter(512., 510., true);
        assert_eq!(d.incoming, Some(2));
        let (expanded, _) = d.preview_layout();
        let pitch = 82. * l.scale;
        assert!((expanded.width - l.width - pitch).abs() < 0.01);
        assert!((expanded.centers[2] - expanded.centers[1] - 2. * pitch).abs() < 0.01);
        d.animate();
        let width = d.shelf.unwrap().width;
        assert!(width > l.width && width < expanded.width);
        d.drag_end();
        d.last_frame = Some(Instant::now() - std::time::Duration::from_millis(16));
        d.animate();
        assert!(d.shelf.unwrap().width < width);
        assert_eq!(d.pins.len(), 4);
    }
    #[test]
    fn pull_out_closes_slot_before_release_and_return_reopens_it() {
        let mut d = dock();
        let l = d.layout();
        let x = l.centers[1];
        d.motion(x, 500.);
        d.button(1, true);
        d.motion(x, 260.);
        let (contracted, _) = d.preview_layout();
        assert!(contracted.width < l.width);
        assert!(contracted.centers[2] < l.centers[2]);
        assert_eq!(d.pins.len(), 4);
        d.motion(x, 500.);
        assert_eq!(d.preview_layout().0.centers, l.centers);
    }
    #[test]
    fn minimize_tracks_the_icon_and_hidden_edge() {
        let mut d = dock();
        let task = Task {
            key: 1,
            id: "kate".into(),
            title: String::new(),
            active: false,
            minimized: false,
        };
        let l = d.layout();
        let unmatched = Task {
            id: "unknown".into(),
            ..task.clone()
        };
        assert!(d.minimize_target(&l, &unmatched).is_none());
        let [x, y, w, h] = d.minimize_target(&l, &task).unwrap();
        assert!((x as f32 + w as f32 / 2. - l.centers[1]).abs() < 1.);
        assert!(y + h < HEIGHT as u32);
        d.pins.swap(1, 2);
        assert!(d.minimize_target(&l, &task).unwrap()[0] > x);
        d.prefs.hide = true;
        assert_eq!(d.minimize_target(&l, &task).unwrap()[1], HEIGHT as u32 - 1);
        d.prefs.minimize_to_dock = false;
        assert!(d.minimize_target(&l, &task).is_none());
    }
    #[test]
    fn menu_and_pointer() {
        let mut d = dock();
        let x = d.layout().centers[1];
        d.motion(x, HEIGHT as f32 - 40.);
        assert!(d.hand());
        d.button(3, true);
        d.button(3, false);
        let m = d.menu.as_ref().unwrap();
        let x = m.x as f32;
        let y = m.bottom as f32 - 1.5 * ROW as f32;
        d.motion(x + 10., y);
        assert!(matches!(
            d.menu.as_ref().unwrap().selected(d.xy.0, d.xy.1),
            Some(Action::Preferences)
        ));
        d.leave();
        assert!(!d.hand());
        assert!(d.menu.is_none());
    }
    #[test]
    fn removal_preserves_preview_and_releases_texture_afterward() {
        let mut d = dock();

        for effect in [
            Effect::Fire,
            Effect::Glitch,
            Effect::Explosion,
            Effect::Puff,
            Effect::Disintegrate,
        ] {
            d.prefs.removal = vec![effect];
            d.depart(1, true);
            assert_eq!(d.pins.len(), 4);
            assert_eq!(d.departure.as_ref().unwrap().mask, 1 << effect as i32);
        }
        d.menu = None;
        d.depart(1, false);
        assert_eq!(d.pins.len(), 3);
        d.animate();
        assert!(d.dirty);
        d.departure.as_mut().unwrap().start -= std::time::Duration::from_secs(2);
        d.animate();
        assert!(d.departure.is_none());
    }
    #[test]
    fn new_icons_grow_once_and_settle_even_after_a_drop_preview() {
        let mut d = dock();
        d.animate();
        assert!(d.shifts.values().all(|m| m.scale() == 1.));
        d.drag_enter(512., 510., true);
        d.animate();
        d.drag_end();
        d.pins.insert(2, pins::pin("kcalc", None).unwrap());
        d.reset();
        let frame = |d: &mut Dock| {
            d.last_frame = Some(Instant::now() - std::time::Duration::from_millis(16));
            d.animate();
            d.shifts["kcalc"].scale()
        };
        d.prefs.hide = true;
        let first = frame(&mut d);
        assert!(!d.hidden() && d.hidden_fraction == 0.);
        assert!(first > 0. && first < 0.1 && d.dirty);
        for _ in 0..8 {
            frame(&mut d);
        }
        assert!((0.5..1.).contains(&d.shifts["kcalc"].scale()));
        for _ in 0..5 {
            frame(&mut d);
        }
        assert!(d.shifts["kcalc"].scale() > 1.);
        for _ in 0..8 {
            frame(&mut d);
        }
        assert!(d.hidden());
        d.pins.swap(1, 2);
        d.reset();
        assert_eq!(frame(&mut d), 1.);
        d.prefs.motion = false;
        d.pins.insert(2, pins::pin("elisa", None).unwrap());
        d.reset();
        d.animate();
        assert_eq!(d.shifts["elisa"].scale(), 1.);
    }
    #[test]
    fn position_interpolates_before_settling() {
        let mut d = dock();
        d.animate();
        let centers = d.layout().centers;
        d.motion(centers[1], 500.);
        d.button(1, true);
        d.motion(centers[2], 500.);
        d.last_frame = Some(Instant::now() - std::time::Duration::from_millis(16));
        d.animate();
        let x = d.shifts["org.kde.konsole"].x;
        assert!(centers[1] < x && x < centers[2]);
    }
    #[test]
    fn gravity_and_ground_contact() {
        assert!((trajectory(0.266, 0.5) - 34.).abs() < 0.1);
        assert!(trajectory(0.533, 0.5) < 0.2);
        assert!(trajectory(0.67, 0.5) < 10.);
        assert_eq!(trajectory(1.5, 0.5), 0.);
        let (height, pose) = launch_pose(&[Style::Jelly, Style::Spin], 0.16, 0.8);
        assert_eq!(height, 0.);
        assert_ne!(pose[2], 0.);
        assert_ne!(pose[0], 0.);
        assert!(launch_pose(&[Style::Jelly, Style::Bounce], 0.16, 0.8).0 > 0.);
    }
    #[test]
    fn hide_reverses_midway() {
        let mut d = dock();
        d.prefs.hide = true;
        d.animate();
        assert!(d.hidden_fraction > 0. && d.hidden_fraction < 1.);
        let start = d.hidden_fraction;
        d.inside = true;
        d.animate();
        assert!(d.hidden_fraction < start);
    }
    #[test]
    fn migrates_single_selection() {
        let s: Settings = serde_json::from_str(r#"{"launch":"Spin","removal":"Fire"}"#).unwrap();
        assert_eq!(s.launch, vec![Style::Spin]);
        assert_eq!(s.removal, vec![Effect::Fire]);
    }
    #[test]
    fn randomized_effects_respect_the_selection() {
        let choices = [Style::Spin, Style::Jelly, Style::Tumble];
        assert_eq!(mix(&choices, false), choices);
        assert!(mix::<Style>(&[], true).is_empty());
        assert_eq!(mix(&[Effect::Fire], true), [Effect::Fire]);
        for _ in 0..64 {
            let picked = mix(&choices, true);
            assert!(!picked.is_empty());
            assert!(picked.iter().all(|e| choices.contains(e)));
        }
    }
    #[test]
    fn launch_styles_land_upright() {
        for style in [
            Style::Bounce,
            Style::Backflip,
            Style::Spin,
            Style::Jelly,
            Style::Tumble,
        ] {
            assert_eq!(style.pose(0.35, 0.), [0.; 4]);
            for t in [0., 1.] {
                for a in style.pose(t, 1.) {
                    assert!(a.sin().abs() < 0.0001 && a.cos() > 0.99)
                }
            }
        }
        assert!(Style::Spin.pose(0.5, 1.)[0] > 6.);
        assert!(Style::Backflip.pose(0.5, 1.)[1] < -6.);
    }
    #[test]
    fn drag_over_neighbor() {
        let mut d = dock();
        let l = d.layout();
        d.motion(l.centers[1], 500.);
        d.button(1, true);
        d.motion(l.centers[2], 500.);
        assert!(d.dragged);
        assert_eq!(d.pins[2].name, "kate");
        d.motion(l.centers[3], 500.);
        assert_eq!(d.pins[3].name, "trash");
    }
    #[test]
    fn window_actions_and_launch_timeout() {
        let mut d = dock();
        d.tasks.push(Task {
            key: 42,
            id: "Kate".into(),
            title: "test".into(),
            active: true,
            minimized: false,
        });
        d.action(Some(1), Action::Open);
        assert!(matches!(d.request, Some((42, Request::Minimize))));
        d.tasks[0].active = false;
        d.action(Some(1), Action::Open);
        assert!(matches!(d.request, Some((42, Request::Activate))));
        d.launch = Some(Launch {
            styles: vec![Style::Bounce],
            id: d.pins[1].id(),
            start: Instant::now() - std::time::Duration::from_millis(270),
        });
        d.animate();
        assert!(d.bounce.unwrap().1 > 0.8);
        d.launch.as_mut().unwrap().start -= std::time::Duration::from_secs(1);
        d.animate();
        assert!(d.bounce.is_none() && d.launch.is_none());
    }
}
