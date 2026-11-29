//! User-facing commands (what a shortcut triggers).

use std::fmt;
use std::str::FromStr;

use crate::layout::Layout;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Action {
    LeftHalf,
    RightHalf,
    TopHalf,
    BottomHalf,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    /// Single column `n` (0-based) of the configured grid: a third when
    /// `columns = 3`, a fourth when `columns = 4`.
    Column(u8),
    /// All columns but the last one (two thirds / three fourths, left side).
    ColumnsLeft,
    /// All columns but the first one (two thirds / three fourths, right side).
    ColumnsRight,
    Maximize,
    Center,
    Restore,
    NextDisplay,
    PreviousDisplay,
}

/// Highest column count supported by the configuration.
pub const MAX_COLUMNS: u8 = 4;

impl Action {
    /// Every action, in menu order.
    pub fn all() -> Vec<Action> {
        let mut v = vec![
            Action::LeftHalf,
            Action::RightHalf,
            Action::TopHalf,
            Action::BottomHalf,
            Action::TopLeft,
            Action::TopRight,
            Action::BottomLeft,
            Action::BottomRight,
        ];
        v.extend((0..MAX_COLUMNS).map(Action::Column));
        v.extend([
            Action::ColumnsLeft,
            Action::ColumnsRight,
            Action::Maximize,
            Action::Center,
            Action::Restore,
            Action::NextDisplay,
            Action::PreviousDisplay,
        ]);
        v
    }

    /// The layout this action produces with a grid of `columns` columns, or
    /// `None` for actions that are not a plain layout (restore, displays) or
    /// columns outside the grid.
    pub fn layout(self, columns: u8) -> Option<Layout> {
        let n = columns;
        let l = match self {
            Action::LeftHalf => Layout::LeftHalf,
            Action::RightHalf => Layout::RightHalf,
            Action::TopHalf => Layout::TopHalf,
            Action::BottomHalf => Layout::BottomHalf,
            Action::TopLeft => Layout::TopLeft,
            Action::TopRight => Layout::TopRight,
            Action::BottomLeft => Layout::BottomLeft,
            Action::BottomRight => Layout::BottomRight,
            Action::Maximize => Layout::Maximize,
            Action::Center => Layout::Center,
            Action::Column(i) => Layout::Columns {
                start: i,
                span: 1,
                of: n,
            },
            Action::ColumnsLeft => Layout::Columns {
                start: 0,
                span: n.saturating_sub(1),
                of: n,
            },
            Action::ColumnsRight => Layout::Columns {
                start: 1,
                span: n.saturating_sub(1),
                of: n,
            },
            Action::Restore | Action::NextDisplay | Action::PreviousDisplay => return None,
        };
        l.is_valid().then_some(l)
    }

    /// Whether the action does anything with the given column count.
    pub fn available(self, columns: u8) -> bool {
        matches!(
            self,
            Action::Restore | Action::NextDisplay | Action::PreviousDisplay
        ) || self.layout(columns).is_some()
    }

    /// Menu label in Spanish, adapted to the column mode.
    pub fn label(self, columns: u8) -> String {
        let unit = if columns == 4 { "cuarto" } else { "tercio" };
        match self {
            Action::LeftHalf => "Mitad izquierda".into(),
            Action::RightHalf => "Mitad derecha".into(),
            Action::TopHalf => "Mitad superior".into(),
            Action::BottomHalf => "Mitad inferior".into(),
            Action::TopLeft => "Cuarto superior izquierdo".into(),
            Action::TopRight => "Cuarto superior derecho".into(),
            Action::BottomLeft => "Cuarto inferior izquierdo".into(),
            Action::BottomRight => "Cuarto inferior derecho".into(),
            Action::Column(i) => format!("{}º {unit}", i + 1),
            Action::ColumnsLeft if columns == 4 => "Tres cuartos izquierda".into(),
            Action::ColumnsRight if columns == 4 => "Tres cuartos derecha".into(),
            Action::ColumnsLeft => "Dos tercios izquierda".into(),
            Action::ColumnsRight => "Dos tercios derecha".into(),
            Action::Maximize => "Maximizar".into(),
            Action::Center => "Centrar".into(),
            Action::Restore => "Restaurar".into(),
            Action::NextDisplay => "Pantalla siguiente".into(),
            Action::PreviousDisplay => "Pantalla anterior".into(),
        }
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Action::LeftHalf => "left_half",
            Action::RightHalf => "right_half",
            Action::TopHalf => "top_half",
            Action::BottomHalf => "bottom_half",
            Action::TopLeft => "top_left",
            Action::TopRight => "top_right",
            Action::BottomLeft => "bottom_left",
            Action::BottomRight => "bottom_right",
            Action::Column(i) => return write!(f, "column_{}", i + 1),
            Action::ColumnsLeft => "columns_left",
            Action::ColumnsRight => "columns_right",
            Action::Maximize => "maximize",
            Action::Center => "center",
            Action::Restore => "restore",
            Action::NextDisplay => "next_display",
            Action::PreviousDisplay => "previous_display",
        };
        f.write_str(s)
    }
}

impl FromStr for Action {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Action::all()
            .into_iter()
            .find(|a| a.to_string() == s)
            .ok_or_else(|| format!("unknown action '{s}'"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for a in Action::all() {
            assert_eq!(a.to_string().parse::<Action>(), Ok(a));
        }
        assert!("column_5".parse::<Action>().is_err());
        assert!("nope".parse::<Action>().is_err());
    }

    #[test]
    fn thirds_mode() {
        assert_eq!(
            Action::Column(0).layout(3),
            Some(Layout::Columns {
                start: 0,
                span: 1,
                of: 3
            })
        );
        assert_eq!(
            Action::Column(3).layout(3),
            None,
            "no fourth column in thirds mode"
        );
        assert_eq!(
            Action::ColumnsLeft.layout(3),
            Some(Layout::Columns {
                start: 0,
                span: 2,
                of: 3
            })
        );
        assert_eq!(
            Action::ColumnsRight.layout(3),
            Some(Layout::Columns {
                start: 1,
                span: 2,
                of: 3
            })
        );
        assert!(!Action::Column(3).available(3));
        assert!(Action::Restore.available(3));
    }

    #[test]
    fn fourths_mode() {
        assert_eq!(
            Action::Column(3).layout(4),
            Some(Layout::Columns {
                start: 3,
                span: 1,
                of: 4
            })
        );
        assert_eq!(
            Action::ColumnsLeft.layout(4),
            Some(Layout::Columns {
                start: 0,
                span: 3,
                of: 4
            })
        );
        assert_eq!(
            Action::ColumnsRight.layout(4),
            Some(Layout::Columns {
                start: 1,
                span: 3,
                of: 4
            })
        );
        assert_eq!(Action::ColumnsLeft.label(4), "Tres cuartos izquierda");
        assert_eq!(Action::Column(1).label(4), "2º cuarto");
        assert_eq!(Action::Column(1).label(3), "2º tercio");
    }

    #[test]
    fn non_layout_actions() {
        for a in [
            Action::Restore,
            Action::NextDisplay,
            Action::PreviousDisplay,
        ] {
            assert_eq!(a.layout(3), None);
        }
    }
}
