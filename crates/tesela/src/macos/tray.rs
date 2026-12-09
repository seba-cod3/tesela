//! Menu bar icon and menu.

use tesela_core::{Action, Config};
use tray_icon::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub const ID_DRAG: &str = "drag";
pub const ID_COLS3: &str = "cols:3";
pub const ID_COLS4: &str = "cols:4";
pub const ID_OPEN_CONFIG: &str = "open_config";
pub const ID_RELOAD: &str = "reload";
pub const ID_ACCESSIBILITY: &str = "accessibility";
pub const ID_QUIT: &str = "quit";
pub const ACTION_PREFIX: &str = "action:";

/// 18x18 template image: a rounded frame split in three columns.
fn icon() -> Icon {
    const N: u32 = 18;
    let mut px = vec![0u8; (N * N * 4) as usize];
    let mut set = |x: u32, y: u32| {
        let i = ((y * N + x) * 4) as usize;
        px[i..i + 4].copy_from_slice(&[0, 0, 0, 255]);
    };
    for i in 2..16 {
        // Outer frame (corners left empty for a rounded look).
        if i > 2 && i < 15 {
            set(i, 2);
            set(i, 15);
            set(2, i);
            set(15, i);
        }
    }
    for y in 3..15 {
        // Two dividers: three columns.
        set(6, y);
        set(11, y);
    }
    // Fill the left column to hint "snapped".
    for y in 4..14 {
        for x in 3..6 {
            set(x, y);
        }
    }
    Icon::from_rgba(px, N, N).expect("valid icon")
}

pub struct Tray {
    icon: TrayIcon,
}

fn menu(cfg: &Config, trusted: bool, drag_enabled: bool) -> Menu {
    let menu = Menu::new();
    if !trusted {
        let _ = menu.append(&MenuItem::with_id(
            ID_ACCESSIBILITY,
            "⚠ Dar permiso de Accesibilidad…",
            true,
            None,
        ));
        let _ = menu.append(&PredefinedMenuItem::separator());
    }
    let groups: [&[Action]; 4] = [
        &[
            Action::LeftHalf,
            Action::RightHalf,
            Action::TopHalf,
            Action::BottomHalf,
        ],
        &[
            Action::TopLeft,
            Action::TopRight,
            Action::BottomLeft,
            Action::BottomRight,
        ],
        &[
            Action::Column(0),
            Action::Column(1),
            Action::Column(2),
            Action::Column(3),
            Action::ColumnsLeft,
            Action::ColumnsRight,
        ],
        &[
            Action::Maximize,
            Action::Center,
            Action::Restore,
            Action::NextDisplay,
            Action::PreviousDisplay,
        ],
    ];
    for group in groups {
        for &a in group {
            if !a.available(cfg.columns) {
                continue;
            }
            let label = match cfg.hotkey_for(a) {
                Some(h) => format!("{}\t{}", a.label(cfg.columns), h.symbols()),
                None => a.label(cfg.columns),
            };
            let _ = menu.append(&MenuItem::with_id(
                format!("{ACTION_PREFIX}{a}"),
                label,
                trusted,
                None,
            ));
        }
        let _ = menu.append(&PredefinedMenuItem::separator());
    }
    let _ = menu.append(&CheckMenuItem::with_id(
        ID_DRAG,
        "Ajustar al arrastrar a los bordes",
        true,
        drag_enabled,
        None,
    ));
    let cols = Submenu::new("Columnas", true);
    let _ = cols.append(&CheckMenuItem::with_id(
        ID_COLS3,
        "Tercios (3)",
        true,
        cfg.columns == 3,
        None,
    ));
    let _ = cols.append(&CheckMenuItem::with_id(
        ID_COLS4,
        "Cuartos (4)",
        true,
        cfg.columns == 4,
        None,
    ));
    let _ = menu.append(&cols);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&MenuItem::with_id(
        ID_OPEN_CONFIG,
        "Abrir configuración…",
        true,
        None,
    ));
    let _ = menu.append(&MenuItem::with_id(
        ID_RELOAD,
        "Recargar configuración",
        true,
        None,
    ));
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&MenuItem::with_id(ID_QUIT, "Salir de Tesela", true, None));
    menu
}

impl Tray {
    pub fn new(cfg: &Config, trusted: bool, drag_enabled: bool) -> Result<Self, String> {
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu(cfg, trusted, drag_enabled)))
            .with_icon_templated(icon())
            .with_tooltip("Tesela")
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self { icon })
    }

    pub fn rebuild(&self, cfg: &Config, trusted: bool, drag_enabled: bool) {
        self.icon
            .set_menu(Some(Box::new(menu(cfg, trusted, drag_enabled))));
    }
}
