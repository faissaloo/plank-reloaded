use crate::{Dock, HEIGHT, Layout, Pin, pins};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, time::Instant};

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
    pub removal: Effect,
    pub intensity: u32,
    pub launch: Style,
    pub reflection: u32,
    pub size: u32,
    pub zoom: u32,
    pub hide: bool,
    pub motion: bool,
    pub running: bool,
    order: Option<Vec<(String, PathBuf)>>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            color: [66, 67, 76],
            thickness: 14,
            removal: Effect::Puff,
            intensity: 50,
            launch: Style::Bounce,
            reflection: 27,
            size: 86,
            zoom: 40,
            hide: false,
            motion: true,
            running: true,
            order: None,
        }
    }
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
    Slide(Slider),
    ResetAppearance,
    AutoHide,
    Motion,
    Running,
    Apps(usize),
    Downloads,
    Reveal(usize),
    Browse(usize),
    Page(usize),
    Back,
    Effects,
    LaunchMenu,
    SetStyle(Style),
    Replay,
    Choose(Effect),
    Minimized,
    Add(usize),
    Quit,
    Cancel,
}
#[derive(Clone, Copy)]
pub enum Slider {
    Intensity,
    Size,
    Zoom,
    Thickness,
    Reflection,
    Red,
    Green,
    Blue,
}
const TRACK: i32 = 131;
const END: i32 = MENU - 17;
impl Slider {
    fn range(self) -> (u32, u32) {
        match self {
            Self::Size => (32, 120),
            Self::Zoom => (0, 80),
            Self::Thickness => (3, 30),
            Self::Reflection | Self::Intensity => (0, 100),
            _ => (0, 255),
        }
    }
    fn value(self, p: &Settings) -> u32 {
        match self {
            Self::Intensity => p.intensity,
            Self::Size => p.size,
            Self::Zoom => p.zoom,
            Self::Thickness => p.thickness,
            Self::Reflection => p.reflection,
            Self::Red => p.color[0].into(),
            Self::Green => p.color[1].into(),
            Self::Blue => p.color[2].into(),
        }
    }
    fn set(self, p: &mut Settings, x: i32) {
        let (lo, hi) = self.range();
        let t = ((x - TRACK) as f32 / (END - TRACK) as f32).clamp(0., 1.);
        let v = lo + (t * (hi - lo) as f32).round() as u32;
        match self {
            Self::Intensity => p.intensity = v,
            Self::Size => p.size = v,
            Self::Zoom => p.zoom = v,
            Self::Thickness => p.thickness = v,
            Self::Reflection => p.reflection = v,
            Self::Red => p.color[0] = v as u8,
            Self::Green => p.color[1] = v as u8,
            Self::Blue => p.color[2] = v as u8,
        }
    }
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
    pub effect: Effect,
}
impl Departure {
    pub fn progress(&self) -> f32 {
        let duration = match self.effect {
            Effect::Puff => 0.56,
            Effect::Glitch => 0.62,
            Effect::Explosion => 0.78,
            _ => 0.88,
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
        let spring = (t * TAU * 2.5).sin() * arc * amount;
        match self {
            Self::Bounce => [-0.52 * arc * amount, -0.15 * arc * amount, 0., 0.],
            Self::Backflip => [0., -turn, 0., 0.],
            Self::Spin => [turn, 0., 0., 0.],
            Self::Tumble => [turn, -turn, 0., turn * 0.5 * arc],
            Self::Jelly => [spring * 0.2, 0., spring, 0.],
        }
    }
}
pub struct Launch {
    pub id: String,
    pub start: Instant,
    pub count: usize,
}
impl Dock {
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
            pins.drain(1..pins.len() - 1);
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
        if self.pressed.is_some() || self.menu.is_some() {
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
    pub fn layout(&self) -> Layout {
        let mut l = Layout::new(self.width, self.pins.len(), self.prefs.size);
        let last = l.centers.len() - 1;
        for x in &mut l.centers[self.split()..last] {
            *x += 24. * l.scale;
        }
        l
    }
    pub fn hidden(&self) -> bool {
        self.prefs.hide
            && !self.inside
            && self.menu.is_none()
            && self.launch.is_none()
            && self.departure.is_none()
    }
    pub fn region(&self) -> (i32, i32, i32, i32, i32) {
        let l = self.layout();
        let h = ((95. + self.prefs.thickness as f32) * l.scale).ceil() as i32;
        let reserve = if self.prefs.hide { 0 } else { h };
        if self.menu.is_some() || self.pressed.is_some() || self.resize.is_some() {
            return (0, 0, self.width, HEIGHT, reserve);
        }
        let input = if self.hidden() {
            3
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
        if self.slider.is_some() {
            self.slide();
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
        let editing = self.slider.take().is_some() | self.resize.take().is_some();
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
        i > 0 && i + 1 < self.pins.len() && !self.pins[i].transient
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
            ("Dock settings  ›".into(), Preferences),
            ("Quit Violet Dock".into(), Quit),
        ]);
        self.menu(self.hover, rows)
    }
    fn depart(&mut self, i: usize, preview: bool) {
        let layout = self.layout();
        let size = 76. * layout.scale;
        let (x, y) = if preview {
            let m = self.menu.as_ref().unwrap();
            let x = if m.x + MENU + 150 < self.width {
                m.x + MENU + 76
            } else {
                m.x - 76
            };
            (x as f32, HEIGHT as f32 - (m.top() + m.bottom) as f32 / 2.)
        } else if self.dragged {
            (self.xy.0, HEIGHT as f32 - self.xy.1)
        } else {
            (
                layout.centers[i],
                (self.prefs.thickness as f32 + 53.) * layout.scale,
            )
        };
        let id = self.pins[i].id();
        self.departure = (self.prefs.removal != Effect::None && (preview || self.prefs.motion))
            .then(|| Departure {
                id: id.clone(),
                x: x.clamp(0., self.width as f32),
                y: y.clamp(size * 0.5, HEIGHT as f32 - size * 0.5),
                size,
                start: Instant::now(),
                effect: self.prefs.removal,
            });
        if !preview {
            self.shifts.remove(&id);
            self.pins.remove(i);
            self.reset();
        }
    }
    fn effects(&mut self) {
        let mut rows = vec![];
        for e in [
            Effect::Puff,
            Effect::Disintegrate,
            Effect::Explosion,
            Effect::Glitch,
            Effect::Fire,
            Effect::None,
        ] {
            rows.push((
                format!(
                    "{} {e:?}",
                    if e == self.prefs.removal {
                        "[x]"
                    } else {
                        "[ ]"
                    }
                ),
                Action::Choose(e),
            ));
        }
        rows.push(("‹ Dock settings".into(), Action::Preferences));
        rows.push(("Done".into(), Action::Cancel));
        self.menu(None, rows);
    }
    fn launch_menu(&mut self) {
        use Action::*;
        let mut rows = vec![(
            format!("Intensity{:3}%", self.prefs.intensity),
            Slide(Slider::Intensity),
        )];
        for style in [
            Style::Bounce,
            Style::Backflip,
            Style::Spin,
            Style::Jelly,
            Style::Tumble,
        ] {
            rows.push((
                format!(
                    "{} {style:?}",
                    if self.prefs.launch == style {
                        "[x]"
                    } else {
                        "[ ]"
                    }
                ),
                SetStyle(style),
            ));
        }
        rows.extend([
            ("Replay preview".into(), Replay),
            (
                format!(
                    "{} Animate icons",
                    if self.prefs.motion { "[x]" } else { "[ ]" }
                ),
                Motion,
            ),
            ("‹ Dock settings".into(), Preferences),
            ("Done".into(), Cancel),
        ]);
        self.menu(None, rows);
    }
    fn preview_launch(&mut self) {
        let l = self.layout();
        let x = self
            .menu
            .as_ref()
            .map_or(self.xy.0, |m| (m.x + MENU / 2) as f32);
        let i = if self.pins.len() < 3 {
            0
        } else if x > self.width as f32 / 2. {
            1
        } else {
            l.centers.len() - 2
        };
        self.launch = Some(Launch {
            id: self.pins[i].id(),
            start: Instant::now(),
            count: usize::MAX,
        });
        self.dirty = true;
    }
    fn slide(&mut self) {
        if let Some(slider) = self.slider
            && let Some(menu) = &self.menu
        {
            let (x, bottom) = (menu.x, menu.bottom);
            slider.set(&mut self.prefs, self.xy.0 as i32 - x);
            if matches!(slider, Slider::Intensity) {
                self.launch_menu()
            } else {
                self.settings()
            }
            if let Some(m) = &mut self.menu {
                m.x = x;
                m.bottom = bottom;
            }
            self.dirty = true;
        }
    }
    fn settings(&mut self) {
        use Action::*;
        let mark = |v| if v { "[x]" } else { "[ ]" };
        let p = &self.prefs;
        let [r, g, b] = p.color;
        self.menu(
            None,
            vec![
                (format!("Size     {:3}", p.size), Slide(Slider::Size)),
                (format!("Zoom    {:3}%", p.zoom), Slide(Slider::Zoom)),
                (
                    format!("Thickness{:3}", p.thickness),
                    Slide(Slider::Thickness),
                ),
                (
                    format!("Mirror  {:3}%", p.reflection),
                    Slide(Slider::Reflection),
                ),
                (format!("Red      {r:3}"), Slide(Slider::Red)),
                (format!("Green    {g:3}"), Slide(Slider::Green)),
                (format!("Blue     {b:3}"), Slide(Slider::Blue)),
                (
                    format!("#{r:02X}{g:02X}{b:02X}   Reset appearance"),
                    ResetAppearance,
                ),
                ("Removal animation  ›".into(), Action::Effects),
                (format!("{} Automatically hide", mark(p.hide)), AutoHide),
                ("Launch animation  ›".into(), LaunchMenu),
                (format!("{} Show running apps", mark(p.running)), Running),
                ("Done".into(), Cancel),
            ],
        )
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
        if b == 1
            && !down
            && let Some(slider) = self.slider.take()
        {
            if matches!(slider, Slider::Intensity) {
                self.preview_launch()
            }
            self.save();
            return;
        }
        if down {
            if b == 1
                && let Some(menu) = &self.menu
                && let Some(Action::Slide(slider)) = menu.selected(self.xy.0, self.xy.1)
            {
                if self.xy.0 as i32 - menu.x >= TRACK - 6 {
                    self.slider = Some(slider);
                    self.slide();
                }
                return;
            }
            if let Some(menu) = self.menu.take() {
                if matches!(b, 1 | 3)
                    && let Some(a) = menu.selected(self.xy.0, self.xy.1)
                {
                    self.action(menu.pin, a);
                    if let Some(next) = &mut self.menu {
                        next.x = menu.x;
                        next.bottom = menu.bottom;
                    }
                    if matches!(a, Action::Choose(_)) {
                        let preview = usize::from(self.pins.len() > 2);
                        self.depart(preview, true);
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
                        let count = self.tasks_for(i).count();
                        self.launch = Some(Launch {
                            id: self.pins[i].id(),
                            start: Instant::now(),
                            count,
                        });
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
            Preferences => self.settings(),
            Effects => self.effects(),
            LaunchMenu => self.launch_menu(),
            Replay => {
                self.launch_menu();
                self.preview_launch()
            }
            SetStyle(style) => {
                self.prefs.launch = style;
                self.save();
                self.launch_menu();
                self.preview_launch()
            }
            Motion => {
                self.prefs.motion = !self.prefs.motion;
                self.save();
                self.launch_menu()
            }
            Choose(e) => {
                self.prefs.removal = e;
                self.save();
                self.effects();
            }
            Slide(_) => {}
            ResetAppearance | AutoHide | Running => {
                let p = &mut self.prefs;
                match action {
                    ResetAppearance => {
                        let default = Settings::default();
                        p.color = default.color;
                        p.reflection = default.reflection;
                        p.thickness = default.thickness;
                        p.zoom = default.zoom;
                        p.size = default.size;
                    }

                    AutoHide => p.hide = !p.hide,
                    Running => p.running = !p.running,
                    _ => {}
                }
                self.save();
                self.action(None, Preferences);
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
            let cycle = if matches!(self.prefs.launch, Style::Bounce) {
                0.6
            } else {
                0.92
            };
            let phase = t / cycle;
            let i = self.pins.iter().position(|p| p.id() == l.id);
            if let Some(i) = i
                && intensity > 0.
                && phase < 4.
                && (phase < 1. || (l.count != usize::MAX && self.tasks_for(i).count() <= l.count))
            {
                let f = phase.fract();
                let amount = intensity * 2. * 0.77_f32.powf(phase.floor());
                self.bounce = Some((i, 4. * f * (1. - f) * amount));
                self.pose = self.prefs.launch.pose(f, intensity);
                self.dirty = true;
            } else {
                self.launch = None;
            }
        }
        let l = self.layout();
        self.shifts
            .retain(|id, _| self.pins.iter().any(|p| p.id() == *id));
        for (i, p) in self.pins.iter().enumerate() {
            let x = l.centers[i];
            let (px, py) = self.shifts.entry(p.id()).or_insert((x, 0.));
            if self.dragged && self.pressed == Some((i, 1)) {
                *px = self.xy.0;
                *py = (HEIGHT as f32 - self.xy.1 - 55. * l.scale)
                    .clamp(0., HEIGHT as f32 - 110. * l.scale);
            } else {
                let target = if let Some(slot) = self.incoming {
                    x + if i < slot {
                        -28. * l.scale
                    } else {
                        28. * l.scale
                    }
                } else {
                    x
                };
                for (v, goal) in [(px, target), (py, 0.)] {
                    if !self.prefs.motion || (*v - goal).abs() < 0.45 {
                        *v = goal
                    } else {
                        *v += (goal - *v) * ease;
                        self.dirty = true
                    }
                }
            }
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
        if let Some(m) = &d.menu {
            let cy = row as i32 * ROW + ROW / 2;
            let mut fill = |left: i32, right: i32, dy: i32, color: [u8; 3]| {
                for y in cy - dy..=cy + dy {
                    for x in left..=right {
                        img.put_pixel(
                            x as u32,
                            y as u32,
                            image::Rgba([color[0], color[1], color[2], 255]),
                        );
                    }
                }
            };
            match m.rows[row].1 {
                Action::Slide(slider) => {
                    let (lo, hi) = slider.range();
                    let center = TRACK
                        + ((END - TRACK) as f32 * (slider.value(&d.prefs) - lo) as f32
                            / (hi - lo) as f32)
                            .round() as i32;
                    let color = match slider {
                        Slider::Red => [248, 125, 125],
                        Slider::Green => [127, 229, 161],
                        Slider::Blue => [132, 173, 255],
                        _ => [193, 160, 255],
                    };
                    fill(TRACK, END, 3, [29, 30, 37]);
                    fill(TRACK, center, 2, color);
                    fill(center - 4, center + 4, 8, [29, 30, 37]);
                    fill(center - 3, center + 3, 7, [240, 239, 251]);
                }
                Action::ResetAppearance => {
                    fill(79, 95, 8, [225, 225, 232]);
                    fill(80, 94, 7, d.prefs.color);
                }
                _ => {}
            }
        }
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
            pins::pin("start-here", None).unwrap(),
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
        d.button(1, true);
        assert!(
            d.menu
                .as_ref()
                .unwrap()
                .rows
                .iter()
                .any(|r| matches!(r.1, Action::Slide(Slider::Zoom)))
        );
        d.leave();
        assert!(!d.hand());
        assert!(d.menu.is_none());
    }
    #[test]
    fn removal_preserves_preview_and_releases_texture_afterward() {
        let mut d = dock();
        d.effects();
        for effect in [
            Effect::Fire,
            Effect::Glitch,
            Effect::Explosion,
            Effect::Puff,
            Effect::Disintegrate,
        ] {
            d.prefs.removal = effect;
            d.depart(1, true);
            assert_eq!(d.pins.len(), 4);
            assert_eq!(d.departure.as_ref().unwrap().effect, effect);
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
    fn position_interpolates_before_settling() {
        let mut d = dock();
        d.animate();
        let centers = d.layout().centers;
        d.motion(centers[1], 500.);
        d.button(1, true);
        d.motion(centers[2], 500.);
        d.last_frame = Some(Instant::now() - std::time::Duration::from_millis(16));
        d.animate();
        let x = d.shifts["org.kde.konsole"].0;
        assert!(centers[1] < x && x < centers[2]);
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
            id: d.pins[1].id(),
            start: Instant::now() - std::time::Duration::from_millis(270),
            count: 0,
        });
        d.animate();
        assert!(d.bounce.unwrap().1 > 0.8);
        d.launch.as_mut().unwrap().start -= std::time::Duration::from_secs(1);
        d.animate();
        assert!(d.bounce.is_none() && d.launch.is_none());
    }
}
