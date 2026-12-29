use anyhow::{Context, Result, ensure};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone)]
pub struct Pin {
    pub bookmark: bool,
    pub icon: String,
    pub label: String,
    pub class: String,
    pub transient: bool,
    pub name: String,
    pub png: &'static [u8],
    pub margin: f32,
    pub desktop: Option<PathBuf>,
}

macro_rules! artwork {
 ($($name:literal => $margin:expr),*) => {
 fn art(name:&str)->Option<(&'static [u8],f32)> {
 match name { $($name => Some((include_bytes!(concat!("../assets/",$name,".png")),$margin)),)* _=>None }
 }
 };
}
artwork!("start-here"=>6., "dolphin"=>10.5,"konsole"=>4.6,"kate"=>6.2,"kmail"=>11.7,
"spectacle"=>10.,"elisa"=>9.6,"kmix"=>8.9,"kclock"=>15.2,"kcalc"=>3.2,"partitionmanager"=>8.2,"trash"=>5.7);

fn desktop(id: &str) -> Option<PathBuf> {
    let home = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/share")
        });
    let dirs = env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    std::iter::once(home)
        .chain(env::split_paths(&dirs))
        .map(|p| p.join("applications").join(format!("{id}.desktop")))
        .find(|p| p.is_file())
}

fn launcher(text: &str) -> Option<&str> {
    let mut prefs = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            prefs = line == "[PlankDockItemPreferences]";
        }
        if prefs && let Some(value) = line.strip_prefix("Launcher=") {
            return Some(value.strip_prefix("file://").unwrap_or(value));
        }
    }
    None
}

pub fn pin(name: &str, desktop: Option<PathBuf>) -> Result<Pin> {
    let (png, margin) = art(name).unwrap_or_else(|| art("start-here").unwrap());
    let bookmark = desktop
        .as_ref()
        .is_some_and(|p| p.extension().is_none_or(|e| e != "desktop") || p.is_dir());
    let data = desktop
        .as_ref()
        .filter(|_| !bookmark)
        .and_then(|p| fs::read_to_string(p).ok())
        .unwrap_or_default();
    let field = |prefix: &str| data.lines().find_map(|s| s.strip_prefix(prefix));
    let icon = field("Icon=").unwrap_or(name).to_string();
    let label = field("Name=")
        .unwrap_or(match name {
            "trash" => "Trash",
            _ => name,
        })
        .to_string();
    let class = field("StartupWMClass=").unwrap_or_default().to_string();
    let label = if bookmark {
        desktop
            .as_ref()
            .unwrap()
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string()
    } else {
        label
    };
    Ok(Pin {
        bookmark,
        icon,
        label,
        class,
        transient: false,
        name: name.into(),
        png,
        margin,
        desktop,
    })
}

pub fn load() -> Result<Vec<Pin>> {
    load_items(env::args_os().skip(1).collect())
}

fn load_items(args: Vec<std::ffi::OsString>) -> Result<Vec<Pin>> {
    let mut pins = Vec::new();
    if args.is_empty() {
        for (name, ids) in [
            ("dolphin", "org.kde.dolphin"),
            ("konsole", "org.kde.konsole"),
            ("kate", "org.kde.kate"),
            ("kmail", "org.kde.kmail2 org.kde.kmail thunderbird"),
            ("spectacle", "org.kde.spectacle"),
            ("elisa", "org.kde.elisa vlc"),
            ("kmix", "org.kde.kmix pavucontrol"),
            ("kclock", "org.kde.kclock org.gnome.clocks"),
            ("kcalc", "org.kde.kcalc org.gnome.Calculator"),
            ("partitionmanager", "org.kde.partitionmanager"),
        ] {
            if let Some(path) = ids.split_whitespace().find_map(desktop) {
                pins.push(pin(name, Some(path))?)
            }
        }
    } else {
        for arg in args {
            let path = Path::new(&arg);
            let data = fs::read_to_string(path).with_context(|| path.display().to_string())?;
            let file = PathBuf::from(launcher(&data).context("missing Plank Launcher")?);
            ensure!(
                file.is_absolute()
                    && file.is_file()
                    && file.extension().is_some_and(|e| e == "desktop"),
                "expected an absolute .desktop path, got {}",
                file.display()
            );
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            ensure!(!matches!(name, "start-here" | "trash"), "reserved icon");
            pins.push(pin(name, Some(file)).with_context(|| path.display().to_string())?);
        }
    }
    pins.push(pin("trash", None)?);
    Ok(pins)
}

impl Pin {
    pub fn id(&self) -> String {
        if self.bookmark {
            return self.desktop.as_ref().unwrap().to_string_lossy().to_string();
        }
        self.desktop
            .as_ref()
            .and_then(|p| p.file_stem()?.to_str())
            .unwrap_or(&self.name)
            .to_owned()
    }
    pub fn fallback(&self) -> Result<image::RgbaImage> {
        if art(&self.name).is_none() {
            for dir in live_icons::data_dirs() {
                for sub in [
                    "icons/Violet/256x256/apps",
                    "icons/hicolor/256x256/apps",
                    "icons/hicolor/128x128/apps",
                    "icons/hicolor/64x64/apps",
                    "icons/hicolor/48x48/apps",
                    "pixmaps",
                ] {
                    let p = if self.icon.starts_with('/') {
                        PathBuf::from(&self.icon)
                    } else {
                        dir.join(sub).join(format!("{}.png", self.icon))
                    };
                    if let Ok(icon) = image::open(p) {
                        return Ok(icon.into_rgba8());
                    }
                }
            }
        }
        Ok(image::load_from_memory(self.png)?.into_rgba8())
    }
    pub fn matches(&self, id: &str) -> bool {
        if self.bookmark || id.is_empty() {
            return false;
        }
        self.class.eq_ignore_ascii_case(id)
            || self
                .desktop
                .as_ref()
                .and_then(|p| p.file_stem()?.to_str())
                .is_some_and(|stem| {
                    stem.eq_ignore_ascii_case(id)
                        || stem.rsplit('.').next().unwrap().eq_ignore_ascii_case(id)
                })
    }
    pub fn launch(&self) {
        let mut cmd = match &self.desktop {
            Some(path) => {
                let mut c = Command::new("gio");
                c.arg(if self.bookmark { "open" } else { "launch" })
                    .arg(path);
                c
            }
            None if self.name == "trash" => {
                let mut c = Command::new("dolphin");
                c.arg("trash:/");
                c
            }
            None => return,
        };
        std::thread::spawn(move || {
            if let Err(err) = cmd.status().and_then(|s| {
                if s.success() {
                    Ok(())
                } else {
                    Err(std::io::Error::other(s.to_string()))
                }
            }) {
                eprintln!("{cmd:?}: {err}")
            }
        });
    }
}

#[test]
fn only_trash_is_built_in() {
    let mut pins = load_items(Vec::new()).unwrap();
    assert_eq!(pins.pop().unwrap().name, "trash");
    assert!(pins.iter().all(|p| p.desktop.is_some()));
}

#[test]
fn read_plank() {
    assert_eq!(
        launcher(include_str!("../../tests/data/test-app.dockitem")),
        Some("%TEST_DATA_DIR%/test.desktop")
    );
    assert_eq!(
        launcher("[PlankDockItemPreferences]\nLauncher=file:///opt/kate.desktop"),
        Some("/opt/kate.desktop")
    );
    assert_eq!(launcher("[Other]\nLauncher=/foo"), None);
}

pub fn catalog() -> Vec<Pin> {
    let mut seen = std::collections::HashSet::new();
    let mut apps = vec![];
    for dir in live_icons::data_dirs() {
        for file in fs::read_dir(dir.join("applications"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = file.path();
            if path.extension().is_none_or(|e| e != "desktop") {
                continue;
            }
            let Some(id) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if !seen.insert(id.to_owned()) || id == "violet-dock" {
                continue;
            }
            let Ok(data) = fs::read_to_string(&path) else {
                continue;
            };
            if !data.contains("Type=Application")
                || data
                    .lines()
                    .any(|s| matches!(s, "Hidden=true" | "NoDisplay=true"))
            {
                continue;
            }
            let name = id.strip_prefix("org.kde.").unwrap_or(id);
            if let Ok(pin) = pin(name, Some(path.clone())) {
                apps.push(pin)
            }
        }
    }
    apps.sort_by_cached_key(|p| p.label.to_lowercase());
    apps
}
