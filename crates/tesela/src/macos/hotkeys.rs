//! Global shortcuts through the `global-hotkey` crate (Carbon
//! `RegisterEventHotKey` on macOS, which does not need Accessibility).

use std::collections::HashMap;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::GlobalHotKeyManager;
use tesela_core::config::Binding;
use tesela_core::hotkey::{Hotkey, Key};
use tesela_core::Action;

pub fn to_code(key: Key) -> Option<Code> {
    use Code::*;
    Some(match key {
        Key::Letter(c) => match c {
            'A' => KeyA,
            'B' => KeyB,
            'C' => KeyC,
            'D' => KeyD,
            'E' => KeyE,
            'F' => KeyF,
            'G' => KeyG,
            'H' => KeyH,
            'I' => KeyI,
            'J' => KeyJ,
            'K' => KeyK,
            'L' => KeyL,
            'M' => KeyM,
            'N' => KeyN,
            'O' => KeyO,
            'P' => KeyP,
            'Q' => KeyQ,
            'R' => KeyR,
            'S' => KeyS,
            'T' => KeyT,
            'U' => KeyU,
            'V' => KeyV,
            'W' => KeyW,
            'X' => KeyX,
            'Y' => KeyY,
            'Z' => KeyZ,
            _ => return None,
        },
        Key::Digit(d) => match d {
            0 => Digit0,
            1 => Digit1,
            2 => Digit2,
            3 => Digit3,
            4 => Digit4,
            5 => Digit5,
            6 => Digit6,
            7 => Digit7,
            8 => Digit8,
            9 => Digit9,
            _ => return None,
        },
        Key::F(n) => match n {
            1 => F1,
            2 => F2,
            3 => F3,
            4 => F4,
            5 => F5,
            6 => F6,
            7 => F7,
            8 => F8,
            9 => F9,
            10 => F10,
            11 => F11,
            12 => F12,
            13 => F13,
            14 => F14,
            15 => F15,
            16 => F16,
            17 => F17,
            18 => F18,
            19 => F19,
            20 => F20,
            _ => return None,
        },
        Key::Left => ArrowLeft,
        Key::Right => ArrowRight,
        Key::Up => ArrowUp,
        Key::Down => ArrowDown,
        Key::Return => Enter,
        Key::Backspace => Backspace,
        Key::ForwardDelete => Delete,
        Key::Space => Space,
        Key::Tab => Tab,
        Key::Escape => Escape,
        Key::Home => Home,
        Key::End => End,
        Key::PageUp => PageUp,
        Key::PageDown => PageDown,
        Key::Minus => Minus,
        Key::Equal => Equal,
        Key::BracketLeft => BracketLeft,
        Key::BracketRight => BracketRight,
        Key::Semicolon => Semicolon,
        Key::Quote => Quote,
        Key::Comma => Comma,
        Key::Period => Period,
        Key::Slash => Slash,
        Key::Backslash => Backslash,
        Key::Backquote => Backquote,
    })
}

pub fn to_hotkey(h: Hotkey) -> Option<HotKey> {
    let mut mods = Modifiers::empty();
    if h.mods.ctrl {
        mods |= Modifiers::CONTROL;
    }
    if h.mods.alt {
        mods |= Modifiers::ALT;
    }
    if h.mods.shift {
        mods |= Modifiers::SHIFT;
    }
    if h.mods.cmd {
        mods |= Modifiers::META;
    }
    Some(HotKey::new(Some(mods), to_code(h.key)?))
}

pub struct Hotkeys {
    manager: GlobalHotKeyManager,
    registered: Vec<HotKey>,
    actions: HashMap<u32, Action>,
}

impl Hotkeys {
    pub fn new() -> Result<Self, String> {
        let manager = GlobalHotKeyManager::new().map_err(|e| e.to_string())?;
        Ok(Self {
            manager,
            registered: Vec::new(),
            actions: HashMap::new(),
        })
    }

    /// Replaces all registered shortcuts. Returns the ones that failed
    /// (typically already taken by another app).
    pub fn set(&mut self, bindings: &[Binding]) -> Vec<String> {
        let _ = self.manager.unregister_all(&self.registered);
        self.registered.clear();
        self.actions.clear();
        let mut failed = Vec::new();
        for b in bindings {
            let Some(hk) = to_hotkey(b.hotkey) else {
                failed.push(format!("{} ({}): tecla no soportada", b.hotkey, b.action));
                continue;
            };
            match self.manager.register(hk) {
                Ok(()) => {
                    self.actions.insert(hk.id(), b.action);
                    self.registered.push(hk);
                }
                Err(e) => failed.push(format!("{} ({}): {e}", b.hotkey, b.action)),
            }
        }
        failed
    }

    pub fn action_for(&self, id: u32) -> Option<Action> {
        self.actions.get(&id).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tesela_core::Config;

    #[test]
    fn every_default_binding_maps_to_a_code() {
        for columns in [3, 4] {
            let cfg = Config {
                columns,
                ..Default::default()
            };
            for b in cfg.bindings().unwrap() {
                assert!(to_hotkey(b.hotkey).is_some(), "{}", b.hotkey);
            }
        }
    }

    #[test]
    fn modifiers_map() {
        let h: Hotkey = "ctrl+alt+cmd+right".parse().unwrap();
        let g = to_hotkey(h).unwrap();
        assert_eq!(
            g,
            HotKey::new(
                Some(Modifiers::CONTROL | Modifiers::ALT | Modifiers::META),
                Code::ArrowRight
            )
        );
    }

    #[test]
    fn distinct_ids() {
        let a = to_hotkey("ctrl+alt+d".parse().unwrap()).unwrap();
        let b = to_hotkey("ctrl+alt+f".parse().unwrap()).unwrap();
        assert_ne!(a.id(), b.id());
    }
}
