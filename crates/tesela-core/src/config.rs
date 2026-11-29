//! TOML configuration with defaults, validation and shortcut resolution.

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::action::{Action, MAX_COLUMNS};
use crate::hotkey::Hotkey;
use crate::snap::SnapZones;

/// Default shortcuts. They mirror the de-facto standard layout used by
/// popular macOS window managers: ⌃⌥ + arrows / U I J K / D F G (H) / E T.
pub const DEFAULT_SHORTCUTS: &[(&str, &str)] = &[
    ("left_half", "ctrl+alt+left"),
    ("right_half", "ctrl+alt+right"),
    ("top_half", "ctrl+alt+up"),
    ("bottom_half", "ctrl+alt+down"),
    ("top_left", "ctrl+alt+u"),
    ("top_right", "ctrl+alt+i"),
    ("bottom_left", "ctrl+alt+j"),
    ("bottom_right", "ctrl+alt+k"),
    ("column_1", "ctrl+alt+d"),
    ("column_2", "ctrl+alt+f"),
    ("column_3", "ctrl+alt+g"),
    ("column_4", "ctrl+alt+h"),
    ("columns_left", "ctrl+alt+e"),
    ("columns_right", "ctrl+alt+t"),
    ("maximize", "ctrl+alt+return"),
    ("center", "ctrl+alt+c"),
    ("restore", "ctrl+alt+backspace"),
    ("next_display", "ctrl+alt+cmd+right"),
    ("previous_display", "ctrl+alt+cmd+left"),
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DragConfig {
    /// Enable drag-to-edge snapping.
    pub enabled: bool,
    pub edge_threshold: f64,
    pub corner_size: f64,
    pub snap_on_shared_edges: bool,
}

impl Default for DragConfig {
    fn default() -> Self {
        let z = SnapZones::default();
        Self {
            enabled: true,
            edge_threshold: z.edge_threshold,
            corner_size: z.corner_size,
            snap_on_shared_edges: z.snap_on_shared_edges,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// 3 = thirds (default), 4 = fourths.
    pub columns: u8,
    /// Space between windows and around the screen edges, in points.
    pub gap: f64,
    pub drag: DragConfig,
    /// Overrides of [`DEFAULT_SHORTCUTS`]: action name -> shortcut.
    /// Use `""` or `"none"` to disable a shortcut.
    pub shortcuts: BTreeMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            columns: 3,
            gap: 0.0,
            drag: DragConfig::default(),
            shortcuts: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConfigError {
    Parse(String),
    Invalid(Vec<String>),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Parse(e) => write!(f, "invalid TOML: {e}"),
            ConfigError::Invalid(errs) => {
                writeln!(f, "invalid configuration:")?;
                for e in errs {
                    writeln!(f, "  - {e}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for ConfigError {}

/// A shortcut bound to an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    pub hotkey: Hotkey,
    pub action: Action,
}

impl Config {
    /// Parses and validates a configuration file.
    pub fn from_toml(s: &str) -> Result<Config, ConfigError> {
        let cfg: Config = toml::from_str(s).map_err(|e| ConfigError::Parse(e.to_string()))?;
        cfg.bindings()?;
        Ok(cfg)
    }

    pub fn snap_zones(&self) -> SnapZones {
        SnapZones {
            edge_threshold: self.drag.edge_threshold,
            corner_size: self.drag.corner_size,
            columns: self.columns,
            snap_on_shared_edges: self.drag.snap_on_shared_edges,
        }
    }

    fn validate_values(&self) -> Vec<String> {
        let mut errs = Vec::new();
        if !(3..=MAX_COLUMNS).contains(&self.columns) {
            errs.push(format!(
                "columns must be 3 (thirds) or 4 (fourths), got {}",
                self.columns
            ));
        }
        if !(0.0..=200.0).contains(&self.gap) {
            errs.push(format!("gap must be between 0 and 200, got {}", self.gap));
        }
        if !(1.0..=100.0).contains(&self.drag.edge_threshold) {
            errs.push(format!(
                "drag.edge_threshold must be between 1 and 100, got {}",
                self.drag.edge_threshold
            ));
        }
        if !(self.drag.corner_size >= self.drag.edge_threshold && self.drag.corner_size <= 1000.0) {
            errs.push(format!(
                "drag.corner_size must be between drag.edge_threshold and 1000, got {}",
                self.drag.corner_size
            ));
        }
        errs
    }

    /// Resolves defaults + overrides into the active shortcut list (only
    /// actions available in the current column mode). Reports every problem
    /// at once.
    pub fn bindings(&self) -> Result<Vec<Binding>, ConfigError> {
        let mut errs = self.validate_values();
        let mut merged: BTreeMap<String, String> = DEFAULT_SHORTCUTS
            .iter()
            .map(|(a, k)| (a.to_string(), k.to_string()))
            .collect();
        for (a, k) in &self.shortcuts {
            merged.insert(a.clone(), k.clone());
        }

        let mut out = Vec::new();
        let mut seen: HashMap<Hotkey, Action> = HashMap::new();
        for action in Action::all() {
            let name = action.to_string();
            let Some(spec) = merged.remove(&name) else {
                continue;
            };
            let spec = spec.trim();
            if spec.is_empty() || spec.eq_ignore_ascii_case("none") {
                continue;
            }
            let hotkey = match spec.parse::<Hotkey>() {
                Ok(h) => h,
                Err(e) => {
                    errs.push(format!("shortcuts.{name} = \"{spec}\": {e}"));
                    continue;
                }
            };
            if !action.available(self.columns) {
                continue;
            }
            if let Some(prev) = seen.insert(hotkey, action) {
                errs.push(format!(
                    "shortcut {hotkey} is assigned to both {prev} and {name}"
                ));
                continue;
            }
            out.push(Binding { hotkey, action });
        }
        // Whatever is left in `merged` was not a known action.
        for name in merged.keys() {
            errs.push(format!("shortcuts.{name}: unknown action"));
        }
        if errs.is_empty() {
            Ok(out)
        } else {
            Err(ConfigError::Invalid(errs))
        }
    }

    /// The shortcut bound to `action`, if any (for menu display).
    pub fn hotkey_for(&self, action: Action) -> Option<Hotkey> {
        self.bindings()
            .ok()?
            .into_iter()
            .find(|b| b.action == action)
            .map(|b| b.hotkey)
    }
}

/// A fully commented default configuration file.
pub fn default_config_toml() -> String {
    let d = Config::default();
    let mut s = String::new();
    s.push_str("# Tesela configuration. Changes apply with \"Recargar configuración\" in the menu bar.\n\n");
    s.push_str("# 3 = thirds (⌃⌥D/F/G, ⌃⌥E/T = two thirds)\n");
    s.push_str("# 4 = fourths (⌃⌥D/F/G/H, ⌃⌥E/T = three fourths)\n");
    s.push_str(&format!("columns = {}\n\n", d.columns));
    s.push_str("# Space in points between windows and around the screen edges.\n");
    s.push_str(&format!("gap = {:.1}\n\n", d.gap));
    s.push_str("[drag]\n");
    s.push_str("# Snap windows by dragging them to the screen edges.\n");
    s.push_str(&format!("enabled = {}\n", d.drag.enabled));
    s.push_str("# How close to the edge (points) the cursor has to be.\n");
    s.push_str(&format!("edge_threshold = {:.1}\n", d.drag.edge_threshold));
    s.push_str("# Length of the corner zones (points) that snap to quarters.\n");
    s.push_str(&format!("corner_size = {:.1}\n", d.drag.corner_size));
    s.push_str("# Also snap on edges shared between two displays.\n");
    s.push_str(&format!(
        "snap_on_shared_edges = {}\n\n",
        d.drag.snap_on_shared_edges
    ));
    s.push_str("[shortcuts]\n");
    s.push_str("# Modifiers: ctrl, alt (option), shift, cmd. \"none\" disables a shortcut.\n");
    for (a, k) in DEFAULT_SHORTCUTS {
        s.push_str(&format!("{a} = \"{k}\"\n"));
    }
    s
}

/// Sets `key = value` inside `[table]` (or at the top level when `table` is
/// `None`) in a TOML document, preserving comments and everything else.
/// `value` must already be a TOML literal (`4`, `true`, `"x"`). Used by the
/// menu bar toggles so the user's file keeps its formatting.
pub fn set_toml_value(doc: &str, table: Option<&str>, key: &str, value: &str) -> String {
    let mut lines: Vec<String> = doc.lines().map(str::to_string).collect();
    let header = |l: &str| {
        let t = l.trim();
        (t.starts_with('[') && !t.starts_with("[["))
            .then(|| t.trim_matches(|c| c == '[' || c == ']').trim().to_string())
    };
    let is_key = |l: &str| {
        let t = l.trim_start();
        t.strip_prefix(key)
            .is_some_and(|rest| rest.trim_start().starts_with('='))
    };
    // Section boundaries: [start, end) of the target table body.
    let (start, end) = match table {
        None => (
            0,
            lines
                .iter()
                .position(|l| header(l).is_some())
                .unwrap_or(lines.len()),
        ),
        Some(name) => match lines
            .iter()
            .position(|l| header(l).as_deref() == Some(name))
        {
            Some(h) => {
                let end = lines[h + 1..]
                    .iter()
                    .position(|l| header(l).is_some())
                    .map_or(lines.len(), |i| h + 1 + i);
                (h + 1, end)
            }
            None => {
                if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                    lines.push(String::new());
                }
                lines.push(format!("[{name}]"));
                (lines.len(), lines.len())
            }
        },
    };
    let new_line = format!("{key} = {value}");
    match (start..end).find(|&i| is_key(&lines[i])) {
        Some(i) => lines[i] = new_line,
        None => {
            // Insert after the last non-empty line of the section.
            let mut at = end;
            while at > start && lines[at - 1].trim().is_empty() {
                at -= 1;
            }
            lines.insert(at, new_line);
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(b: &[Binding], a: Action) -> Option<String> {
        b.iter()
            .find(|x| x.action == a)
            .map(|x| x.hotkey.to_string())
    }

    #[test]
    fn empty_file_is_default() {
        let c = Config::from_toml("").unwrap();
        assert_eq!(c, Config::default());
    }

    #[test]
    fn default_template_parses_to_default() {
        let c = Config::from_toml(&default_config_toml()).unwrap();
        assert_eq!(c.columns, 3);
        assert_eq!(c.gap, 0.0);
        assert_eq!(c.drag, DragConfig::default());
        assert_eq!(c.bindings().unwrap(), Config::default().bindings().unwrap());
    }

    #[test]
    fn default_bindings_thirds() {
        let b = Config::default().bindings().unwrap();
        assert_eq!(find(&b, Action::Column(0)).as_deref(), Some("ctrl+alt+d"));
        assert_eq!(find(&b, Action::Column(1)).as_deref(), Some("ctrl+alt+f"));
        assert_eq!(find(&b, Action::Column(2)).as_deref(), Some("ctrl+alt+g"));
        assert_eq!(
            find(&b, Action::Column(3)),
            None,
            "H inactive in thirds mode"
        );
        assert_eq!(find(&b, Action::ColumnsLeft).as_deref(), Some("ctrl+alt+e"));
        assert_eq!(
            find(&b, Action::NextDisplay).as_deref(),
            Some("ctrl+alt+cmd+right")
        );
        assert_eq!(b.len(), Action::all().len() - 1);
    }

    #[test]
    fn fourths_activates_h() {
        let c = Config::from_toml("columns = 4").unwrap();
        let b = c.bindings().unwrap();
        assert_eq!(find(&b, Action::Column(3)).as_deref(), Some("ctrl+alt+h"));
        assert_eq!(b.len(), Action::all().len());
    }

    #[test]
    fn override_and_disable() {
        let c = Config::from_toml(
            r#"
            [shortcuts]
            column_1 = "cmd+alt+1"
            center = "none"
            maximize = ""
            "#,
        )
        .unwrap();
        let b = c.bindings().unwrap();
        assert_eq!(find(&b, Action::Column(0)).as_deref(), Some("alt+cmd+1"));
        assert_eq!(find(&b, Action::Center), None);
        assert_eq!(find(&b, Action::Maximize), None);
        // Others keep their defaults.
        assert_eq!(find(&b, Action::Column(1)).as_deref(), Some("ctrl+alt+f"));
    }

    #[test]
    fn duplicate_shortcut_is_error() {
        let err = Config::from_toml("[shortcuts]\ncenter = \"ctrl+alt+d\"").unwrap_err();
        let ConfigError::Invalid(errs) = err else {
            panic!()
        };
        assert_eq!(errs.len(), 1);
        assert!(
            errs[0].contains("column_1") && errs[0].contains("center"),
            "{errs:?}"
        );
    }

    #[test]
    fn duplicate_with_inactive_column_is_fine() {
        // column_4 is inactive with 3 columns, so reusing H elsewhere is ok.
        let c = Config::from_toml("[shortcuts]\ncenter = \"ctrl+alt+h\"").unwrap();
        assert_eq!(
            find(&c.bindings().unwrap(), Action::Center).as_deref(),
            Some("ctrl+alt+h")
        );
        // ...but conflicts once fourths are enabled.
        assert!(Config::from_toml("columns = 4\n[shortcuts]\ncenter = \"ctrl+alt+h\"").is_err());
    }

    #[test]
    fn reports_all_errors() {
        let err = Config::from_toml(
            r#"
            columns = 5
            gap = -1
            [drag]
            edge_threshold = 0
            [shortcuts]
            bogus = "ctrl+alt+x"
            center = "ctrl+nope"
            "#,
        )
        .unwrap_err();
        let ConfigError::Invalid(errs) = err else {
            panic!()
        };
        assert_eq!(errs.len(), 5, "{errs:#?}");
        let text = ConfigError::Invalid(errs).to_string();
        assert!(text.contains("columns") && text.contains("bogus") && text.contains("nope"));
    }

    #[test]
    fn unknown_field_and_bad_toml() {
        assert!(matches!(
            Config::from_toml("colums = 3"),
            Err(ConfigError::Parse(_))
        ));
        assert!(matches!(
            Config::from_toml("columns = "),
            Err(ConfigError::Parse(_))
        ));
        assert!(matches!(
            Config::from_toml("columns = \"3\""),
            Err(ConfigError::Parse(_))
        ));
    }

    #[test]
    fn snap_zones_follow_config() {
        let c =
            Config::from_toml("columns = 4\n[drag]\nedge_threshold = 8\ncorner_size = 60").unwrap();
        let z = c.snap_zones();
        assert_eq!((z.columns, z.edge_threshold, z.corner_size), (4, 8.0, 60.0));
    }

    #[test]
    fn hotkey_for_menu() {
        let c = Config::default();
        assert_eq!(c.hotkey_for(Action::Column(0)).unwrap().symbols(), "⌃⌥D");
        assert_eq!(c.hotkey_for(Action::Column(3)), None);
    }

    #[test]
    fn serializes() {
        let mut c = Config {
            columns: 4,
            gap: 8.0,
            ..Default::default()
        };
        c.shortcuts.insert("center".into(), "ctrl+alt+x".into());
        let s = toml::to_string(&c).unwrap();
        assert_eq!(Config::from_toml(&s).unwrap(), c);
    }

    #[test]
    fn set_value_top_level() {
        let doc = "# hi\ncolumns = 3 # comment\ngap = 0\n\n[drag]\nenabled = true\n";
        let out = set_toml_value(doc, None, "columns", "4");
        assert_eq!(
            out,
            "# hi\ncolumns = 4\ngap = 0\n\n[drag]\nenabled = true\n"
        );
        assert_eq!(Config::from_toml(&out).unwrap().columns, 4);
    }

    #[test]
    fn set_value_inserts_missing_key() {
        let out = set_toml_value("gap = 2\n\n[drag]\nenabled = true\n", None, "columns", "4");
        assert_eq!(out, "gap = 2\ncolumns = 4\n\n[drag]\nenabled = true\n");
        let out = set_toml_value("", None, "columns", "4");
        assert_eq!(Config::from_toml(&out).unwrap().columns, 4);
    }

    #[test]
    fn set_value_in_table() {
        let doc = default_config_toml();
        let out = set_toml_value(&doc, Some("drag"), "enabled", "false");
        let c = Config::from_toml(&out).unwrap();
        assert!(!c.drag.enabled);
        assert_eq!(c.drag.edge_threshold, DragConfig::default().edge_threshold);
        // Does not touch keys with the same name in other tables.
        assert_eq!(
            out.matches("enabled").count(),
            doc.matches("enabled").count()
        );
    }

    #[test]
    fn set_value_creates_table() {
        let out = set_toml_value("columns = 3\n", Some("drag"), "enabled", "false");
        assert_eq!(out, "columns = 3\n\n[drag]\nenabled = false\n");
        assert!(!Config::from_toml(&out).unwrap().drag.enabled);
    }

    #[test]
    fn set_value_does_not_match_key_prefix() {
        let out = set_toml_value("columns_extra = 1\n", None, "columns", "4");
        assert!(out.contains("columns_extra = 1") && out.contains("columns = 4"));
    }
}
