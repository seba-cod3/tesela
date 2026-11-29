//! macOS front-end: wires the OS (Accessibility, event tap, hotkeys, menu
//! bar, overlay) to the platform-independent core.
//!
//! Everything runs on the main thread: the event tap source, the Carbon
//! hotkey handler and the menu callbacks are all dispatched by the main run
//! loop. State lives in a thread-local and is borrowed per event.

mod ax;
mod event_tap;
mod ffi;
mod hotkeys;
mod overlay;
mod tray;

use std::cell::RefCell;
use std::ffi::c_void;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

use core_foundation::runloop::{kCFRunLoopCommonModes, CFRunLoop, CFRunLoopTimer};
use core_foundation_sys::date::CFAbsoluteTimeGetCurrent;
use core_foundation_sys::runloop::CFRunLoopTimerRef;
use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use tray_icon::menu::MenuEvent;

use tesela_core::config::set_toml_value;
use tesela_core::{Action, Config, DragEffect, DragTracker, Engine, Outcome};

use crate::cli;
use ax::{AxSystem, AxWindow};
use event_tap::MouseEvent;
use hotkeys::Hotkeys;
use overlay::Overlay;
use tray::Tray;

macro_rules! log {
    ($($t:tt)*) => { eprintln!("[tesela] {}", format!($($t)*)) };
}

struct App {
    config_path: PathBuf,
    config: Config,
    engine: Engine,
    ws: AxSystem,
    drag: DragTracker<AxWindow>,
    overlay: Overlay,
    hotkeys: Option<Hotkeys>,
    tray: Option<Tray>,
    trusted: bool,
    tap_installed: bool,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Runs `f` with the app state. Re-entrant calls (should not happen, but a
/// callback could fire while another one is running) are dropped.
fn with_app(f: impl FnOnce(&mut App)) {
    APP.with(|cell| {
        if let Ok(mut guard) = cell.try_borrow_mut() {
            if let Some(app) = guard.as_mut() {
                f(app);
            }
        }
    });
}

impl App {
    fn apply_config(&mut self, config: Config) {
        self.engine.columns = config.columns;
        self.engine.gap = config.gap;
        if !config.drag.enabled {
            if let Some(DragEffect::HidePreview) = self.drag.cancel() {
                self.overlay.hide();
            }
        }
        self.config = config;
        if let Some(h) = self.hotkeys.as_mut() {
            match self.config.bindings() {
                Ok(b) => {
                    for f in h.set(&b) {
                        log!("no se pudo registrar el atajo {f}");
                    }
                }
                Err(e) => log!("{e}"),
            }
        }
        self.refresh_menu();
    }

    fn refresh_menu(&self) {
        if let Some(t) = &self.tray {
            t.rebuild(&self.config, self.trusted, self.config.drag.enabled);
        }
    }

    fn reload(&mut self) {
        let (cfg, warn) = cli::load_or_create(&self.config_path);
        if let Some(w) = warn {
            log!("{w}");
            notify(
                "Tesela: configuración inválida",
                "Se mantienen los valores anteriores. Revisá el archivo.",
            );
            return;
        }
        self.apply_config(cfg);
    }

    /// Persists a single value in the user's file (keeping comments).
    fn persist(&mut self, table: Option<&str>, key: &str, value: &str) {
        let text = std::fs::read_to_string(&self.config_path).unwrap_or_default();
        let new = set_toml_value(&text, table, key, value);
        if let Err(e) = std::fs::write(&self.config_path, new) {
            log!("no se pudo guardar {}: {e}", self.config_path.display());
        }
        self.reload();
    }

    fn perform(&mut self, action: Action) {
        if !self.trusted {
            self.check_trust(true);
            return;
        }
        match self.engine.perform(&mut self.ws, action) {
            Outcome::Failed(e) => log!("{action}: {e}"),
            Outcome::NoOp(_) | Outcome::Moved(_) => {}
        }
    }

    fn on_mouse(&mut self, ev: MouseEvent) {
        if !self.config.drag.enabled || !self.trusted {
            return;
        }
        let zones = self.config.snap_zones();
        match ev {
            MouseEvent::Down(p) => self.drag.mouse_down(p),
            MouseEvent::Dragged(p) => {
                match self
                    .drag
                    .mouse_dragged(&mut self.ws, p, &zones, self.engine.gap)
                {
                    Some(DragEffect::ShowPreview(r)) => self.overlay.show(r),
                    Some(DragEffect::HidePreview) => self.overlay.hide(),
                    None => {}
                }
            }
            MouseEvent::Up(p) => {
                let (fx, outcome) = self
                    .drag
                    .mouse_up(&mut self.ws, &mut self.engine, p, &zones);
                if fx.is_some() {
                    self.overlay.hide();
                }
                if let Some(Outcome::Failed(e)) = outcome {
                    log!("snap: {e}");
                }
            }
        }
    }

    /// Updates the permission state; installs the tap once granted.
    fn check_trust(&mut self, prompt: bool) {
        let trusted = if prompt {
            ax::request_trust()
        } else {
            ax::is_trusted()
        };
        if trusted && !self.tap_installed {
            match event_tap::install(on_mouse_event) {
                Ok(()) => self.tap_installed = true,
                Err(e) => log!("{e}"),
            }
        }
        if trusted != self.trusted {
            self.trusted = trusted;
            self.refresh_menu();
        }
    }

    fn on_menu(&mut self, id: &str) {
        if let Some(name) = id.strip_prefix(tray::ACTION_PREFIX) {
            if let Ok(a) = name.parse::<Action>() {
                self.perform(a);
            }
            return;
        }
        match id {
            tray::ID_DRAG => {
                let v = if self.config.drag.enabled {
                    "false"
                } else {
                    "true"
                };
                self.persist(Some("drag"), "enabled", v);
            }
            tray::ID_COLS3 => self.persist(None, "columns", "3"),
            tray::ID_COLS4 => self.persist(None, "columns", "4"),
            tray::ID_OPEN_CONFIG => {
                let _ = Command::new("open")
                    .arg("-t")
                    .arg(&self.config_path)
                    .spawn();
            }
            tray::ID_RELOAD => self.reload(),
            tray::ID_ACCESSIBILITY => {
                self.check_trust(true);
                let _ = Command::new("open")
                    .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
                    .spawn();
            }
            tray::ID_QUIT => {
                if let Some(mtm) = MainThreadMarker::new() {
                    NSApplication::sharedApplication(mtm).terminate(None);
                }
            }
            _ => {}
        }
    }
}

fn on_mouse_event(ev: MouseEvent) {
    with_app(|a| a.on_mouse(ev));
}

/// Shows a notification banner (best effort, through osascript).
fn notify(title: &str, body: &str) {
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!(
        "display notification \"{}\" with title \"{}\"",
        esc(body),
        esc(title)
    );
    let _ = Command::new("osascript").arg("-e").arg(script).spawn();
}

extern "C" fn startup(_timer: CFRunLoopTimerRef, _info: *mut c_void) {
    with_app(|a| {
        match Tray::new(&a.config, a.trusted, a.config.drag.enabled) {
            Ok(t) => a.tray = Some(t),
            Err(e) => log!("no se pudo crear el icono de la barra de menú: {e}"),
        }
        let cfg = a.config.clone();
        a.apply_config(cfg);
    });
}

extern "C" fn poll_trust(_timer: CFRunLoopTimerRef, _info: *mut c_void) {
    with_app(|a| a.check_trust(false));
}

fn add_timer(delay: f64, interval: f64, f: extern "C" fn(CFRunLoopTimerRef, *mut c_void)) {
    let now = unsafe { CFAbsoluteTimeGetCurrent() };
    let timer = CFRunLoopTimer::new(now + delay, interval, 0, 0, f, std::ptr::null_mut());
    unsafe { CFRunLoop::get_main().add_timer(&timer, kCFRunLoopCommonModes) };
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("Tesela must start on the main thread");
    let nsapp = NSApplication::sharedApplication(mtm);
    // Menu bar only: no Dock icon, no app menu.
    nsapp.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let Some(config_path) = cli::default_config_path() else {
        log!("no se pudo determinar HOME");
        std::process::exit(1);
    };
    let (config, warn) = cli::load_or_create(&config_path);
    if let Some(w) = warn {
        log!("{w}");
        notify(
            "Tesela: configuración inválida",
            "Se usan los valores por defecto.",
        );
    }
    log!("configuración: {}", config_path.display());

    GlobalHotKeyEvent::set_event_handler(Some(|e: GlobalHotKeyEvent| {
        if e.state == HotKeyState::Pressed {
            with_app(|a| {
                if let Some(action) = a.hotkeys.as_ref().and_then(|h| h.action_for(e.id)) {
                    a.perform(action);
                }
            });
        }
    }));
    MenuEvent::set_event_handler(Some(Arc::new(|e: MenuEvent| {
        let id = e.id.0.clone();
        with_app(|a| a.on_menu(&id));
    })));

    let hotkeys = match Hotkeys::new() {
        Ok(h) => Some(h),
        Err(e) => {
            log!("atajos globales no disponibles: {e}");
            None
        }
    };

    let engine = Engine::new(config.columns, config.gap);
    let app = App {
        config_path,
        config,
        engine,
        ws: AxSystem::new(mtm),
        drag: DragTracker::new(),
        overlay: Overlay::new(mtm),
        hotkeys,
        tray: None,
        trusted: false,
        tap_installed: false,
    };
    APP.with(|cell| *cell.borrow_mut() = Some(app));

    // Prompts for Accessibility on first launch.
    with_app(|a| a.check_trust(true));
    // The status item is created once the run loop is running.
    add_timer(0.0, 0.0, startup);
    // Picks up the permission as soon as the user grants it.
    add_timer(2.0, 2.0, poll_trust);

    nsapp.run();
}
