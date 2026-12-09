//! Parsing and formatting of keyboard shortcuts such as `"ctrl+alt+d"`.

use std::fmt;
use std::str::FromStr;

/// Modifier keys. On macOS: `ctrl` = ⌃, `alt` = ⌥ Option, `cmd` = ⌘, `shift` = ⇧.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub cmd: bool,
}

impl Modifiers {
    pub fn is_empty(&self) -> bool {
        !(self.ctrl || self.alt || self.shift || self.cmd)
    }
}

/// Non-modifier keys supported in shortcuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Key {
    /// `A`..`Z`, stored uppercase.
    Letter(char),
    /// `0`..`9`.
    Digit(u8),
    Left,
    Right,
    Up,
    Down,
    Return,
    /// The key labelled "delete" on Mac keyboards (backspace).
    Backspace,
    /// Forward delete (fn+delete).
    ForwardDelete,
    Space,
    Tab,
    Escape,
    Home,
    End,
    PageUp,
    PageDown,
    Minus,
    Equal,
    BracketLeft,
    BracketRight,
    Semicolon,
    Quote,
    Comma,
    Period,
    Slash,
    Backslash,
    Backquote,
    /// `F1`..`F20`.
    F(u8),
}

/// A modifier combination plus a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Hotkey {
    pub mods: Modifiers,
    pub key: Key,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotkeyError {
    Empty,
    UnknownToken(String),
    MissingKey,
    MultipleKeys,
    NoModifier,
}

impl fmt::Display for HotkeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HotkeyError::Empty => write!(f, "empty shortcut"),
            HotkeyError::UnknownToken(t) => write!(f, "unknown key or modifier '{t}'"),
            HotkeyError::MissingKey => write!(f, "shortcut has modifiers but no key"),
            HotkeyError::MultipleKeys => write!(f, "shortcut has more than one non-modifier key"),
            HotkeyError::NoModifier => {
                write!(
                    f,
                    "global shortcuts need at least one modifier (ctrl, alt, cmd, shift)"
                )
            }
        }
    }
}

impl std::error::Error for HotkeyError {}

fn parse_key(t: &str) -> Option<Key> {
    let lower = t.to_ascii_lowercase();
    let k = match lower.as_str() {
        "left" | "←" | "arrowleft" => Key::Left,
        "right" | "→" | "arrowright" => Key::Right,
        "up" | "↑" | "arrowup" => Key::Up,
        "down" | "↓" | "arrowdown" => Key::Down,
        "return" | "enter" | "↩" => Key::Return,
        "backspace" | "delete" | "⌫" => Key::Backspace,
        "forwarddelete" | "del" | "⌦" => Key::ForwardDelete,
        "space" => Key::Space,
        "tab" => Key::Tab,
        "escape" | "esc" => Key::Escape,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "-" | "minus" => Key::Minus,
        "=" | "equal" => Key::Equal,
        "[" => Key::BracketLeft,
        "]" => Key::BracketRight,
        ";" => Key::Semicolon,
        "'" => Key::Quote,
        "," => Key::Comma,
        "." => Key::Period,
        "/" => Key::Slash,
        "\\" => Key::Backslash,
        "`" => Key::Backquote,
        _ => {
            let mut chars = lower.chars();
            let first = chars.next()?;
            let rest: String = chars.collect();
            if rest.is_empty() && first.is_ascii_lowercase() {
                Key::Letter(first.to_ascii_uppercase())
            } else if rest.is_empty() && first.is_ascii_digit() {
                Key::Digit(first as u8 - b'0')
            } else if first == 'f' {
                let n: u8 = rest.parse().ok()?;
                if (1..=20).contains(&n) {
                    Key::F(n)
                } else {
                    return None;
                }
            } else {
                return None;
            }
        }
    };
    Some(k)
}

impl FromStr for Hotkey {
    type Err = HotkeyError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.trim();
        if s.is_empty() {
            return Err(HotkeyError::Empty);
        }
        // Allow "+" itself as a key only via "plus" is not supported; "+" is
        // always the separator. Spaces around separators are tolerated.
        let mut mods = Modifiers::default();
        let mut key = None;
        for raw in s.split('+') {
            let t = raw.trim();
            if t.is_empty() {
                return Err(HotkeyError::UnknownToken(raw.to_string()));
            }
            match t.to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "⌃" => mods.ctrl = true,
                "alt" | "opt" | "option" | "⌥" => mods.alt = true,
                "shift" | "⇧" => mods.shift = true,
                "cmd" | "command" | "super" | "meta" | "⌘" => mods.cmd = true,
                _ => {
                    let k = parse_key(t).ok_or_else(|| HotkeyError::UnknownToken(t.to_string()))?;
                    if key.replace(k).is_some() {
                        return Err(HotkeyError::MultipleKeys);
                    }
                }
            }
        }
        let key = key.ok_or(HotkeyError::MissingKey)?;
        if mods.is_empty() {
            return Err(HotkeyError::NoModifier);
        }
        Ok(Hotkey { mods, key })
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s: String = match self {
            Key::Letter(c) => c.to_ascii_lowercase().to_string(),
            Key::Digit(d) => d.to_string(),
            Key::F(n) => format!("f{n}"),
            Key::Left => "left".into(),
            Key::Right => "right".into(),
            Key::Up => "up".into(),
            Key::Down => "down".into(),
            Key::Return => "return".into(),
            Key::Backspace => "backspace".into(),
            Key::ForwardDelete => "forwarddelete".into(),
            Key::Space => "space".into(),
            Key::Tab => "tab".into(),
            Key::Escape => "escape".into(),
            Key::Home => "home".into(),
            Key::End => "end".into(),
            Key::PageUp => "pageup".into(),
            Key::PageDown => "pagedown".into(),
            Key::Minus => "-".into(),
            Key::Equal => "=".into(),
            Key::BracketLeft => "[".into(),
            Key::BracketRight => "]".into(),
            Key::Semicolon => ";".into(),
            Key::Quote => "'".into(),
            Key::Comma => ",".into(),
            Key::Period => ".".into(),
            Key::Slash => "/".into(),
            Key::Backslash => "\\".into(),
            Key::Backquote => "`".into(),
        };
        f.write_str(&s)
    }
}

/// Canonical, re-parseable form: `ctrl+alt+shift+cmd+<key>`.
impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let m = &self.mods;
        for (on, name) in [
            (m.ctrl, "ctrl"),
            (m.alt, "alt"),
            (m.shift, "shift"),
            (m.cmd, "cmd"),
        ] {
            if on {
                write!(f, "{name}+")?;
            }
        }
        write!(f, "{}", self.key)
    }
}

impl Hotkey {
    /// Human-readable macOS form, e.g. `⌃⌥D`.
    pub fn symbols(&self) -> String {
        let m = &self.mods;
        let mut s = String::new();
        if m.ctrl {
            s.push('⌃');
        }
        if m.alt {
            s.push('⌥');
        }
        if m.shift {
            s.push('⇧');
        }
        if m.cmd {
            s.push('⌘');
        }
        let key = match self.key {
            Key::Left => "←".to_string(),
            Key::Right => "→".to_string(),
            Key::Up => "↑".to_string(),
            Key::Down => "↓".to_string(),
            Key::Return => "↩".to_string(),
            Key::Backspace => "⌫".to_string(),
            Key::ForwardDelete => "⌦".to_string(),
            Key::Letter(c) => c.to_string(),
            other => other.to_string().to_uppercase(),
        };
        s.push_str(&key);
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hk(s: &str) -> Hotkey {
        s.parse().unwrap()
    }

    #[test]
    fn parses_basic() {
        let h = hk("ctrl+alt+d");
        assert!(h.mods.ctrl && h.mods.alt && !h.mods.cmd && !h.mods.shift);
        assert_eq!(h.key, Key::Letter('D'));
    }

    #[test]
    fn aliases_and_case() {
        assert_eq!(hk("Control + Option + D"), hk("ctrl+alt+d"));
        assert_eq!(hk("⌃+⌥+⌘+→"), hk("ctrl+alt+cmd+right"));
        assert_eq!(hk("ctrl+alt+enter").key, Key::Return);
        assert_eq!(hk("ctrl+alt+delete").key, Key::Backspace);
        assert_eq!(hk("cmd+F12").key, Key::F(12));
        assert_eq!(hk("shift+cmd+7").key, Key::Digit(7));
    }

    #[test]
    fn modifier_order_does_not_matter() {
        assert_eq!(hk("alt+ctrl+d"), hk("ctrl+alt+d"));
    }

    #[test]
    fn errors() {
        assert_eq!("".parse::<Hotkey>(), Err(HotkeyError::Empty));
        assert_eq!("ctrl+alt".parse::<Hotkey>(), Err(HotkeyError::MissingKey));
        assert_eq!("d".parse::<Hotkey>(), Err(HotkeyError::NoModifier));
        assert_eq!("ctrl+d+f".parse::<Hotkey>(), Err(HotkeyError::MultipleKeys));
        assert!(matches!(
            "ctrl+hyper+d".parse::<Hotkey>(),
            Err(HotkeyError::UnknownToken(_))
        ));
        assert!(matches!(
            "ctrl++d".parse::<Hotkey>(),
            Err(HotkeyError::UnknownToken(_))
        ));
        assert!(matches!(
            "ctrl+f0".parse::<Hotkey>(),
            Err(HotkeyError::UnknownToken(_))
        ));
        assert!(matches!(
            "ctrl+f21".parse::<Hotkey>(),
            Err(HotkeyError::UnknownToken(_))
        ));
    }

    #[test]
    fn display_round_trips() {
        for s in [
            "ctrl+alt+d",
            "ctrl+alt+cmd+left",
            "shift+cmd+f5",
            "ctrl+alt+backspace",
            "alt+/",
        ] {
            let h = hk(s);
            assert_eq!(h.to_string(), s);
            assert_eq!(hk(&h.to_string()), h);
        }
    }

    #[test]
    fn symbols() {
        assert_eq!(hk("ctrl+alt+d").symbols(), "⌃⌥D");
        assert_eq!(hk("ctrl+alt+cmd+right").symbols(), "⌃⌥⌘→");
        assert_eq!(hk("ctrl+alt+return").symbols(), "⌃⌥↩");
    }
}
