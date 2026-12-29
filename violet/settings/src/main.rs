//! The editor runs out of process so Qt owns its event loop and keyboard focus.
use qmetaobject::*;
use std::{
    cell::RefCell,
    io::BufRead,
    sync::atomic::{AtomicBool, Ordering},
};
static RAISE: AtomicBool = AtomicBool::new(false);
#[derive(QObject, Default)]
struct Bridge {
    base: qt_base_class!(trait QObject),
    send: qt_method!(
        fn send(&self, data: String) {
            println!("{data}")
        }
    ),
    raise_requested: qt_method!(
        fn raise_requested(&self) -> bool {
            RAISE.swap(false, Ordering::Relaxed)
        }
    ),
}
fn main() {
    let Ok(initial) = std::env::var("VIOLET_EDITOR_STATE") else {
        eprintln!("Open Dock settings from Violet Dock.");
        return;
    };
    std::thread::spawn(|| {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if line == "raise" {
                RAISE.store(true, Ordering::Relaxed);
            }
        }
        // The parent owns the settings and closed the control pipe.
        std::process::exit(0);
    });
    std::env::set_var("QT_QUICK_CONTROLS_STYLE", "Fusion");
    let bridge = RefCell::new(Bridge::default());
    let mut engine = QmlEngine::new();
    engine.set_property(
        "defaults".into(),
        QString::from(
            std::env::var("VIOLET_DEFAULTS")
                .unwrap_or_else(|_| initial.clone())
                .as_str(),
        )
        .into(),
    );
    engine.set_property("initial".into(), QString::from(initial.as_str()).into());
    engine.set_object_property("editor".into(), unsafe { QObjectPinned::new(&bridge) });
    engine.load_data(include_str!("Settings.qml").into());
    engine.exec();
}
