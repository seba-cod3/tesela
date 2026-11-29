//! Executes actions against a [`WindowSystem`]. All OS access goes through
//! the trait so the logic is testable with [`crate::mock::MockWindows`].

use std::collections::HashMap;

use crate::action::Action;
use crate::geometry::{Point, Rect};
use crate::layout::{anchor_clamped, map_between, screen_for_frame, spatial_order, Layout, Screen};

/// Stable identity of a window for the lifetime of the process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowId(pub u64);

/// The operations the engine needs from the OS.
pub trait WindowSystem {
    type Window;

    /// The window that has keyboard focus.
    fn focused_window(&mut self) -> Option<Self::Window>;
    fn window_id(&mut self, w: &Self::Window) -> WindowId;
    /// Current frame in top-left global coordinates.
    fn frame(&mut self, w: &Self::Window) -> Option<Rect>;
    /// Requests a new frame. Applications may clamp it; the engine reads the
    /// frame back afterwards.
    fn set_frame(&mut self, w: &Self::Window, frame: Rect) -> Result<(), String>;
    /// Only moves the window (used to fix the position after clamping).
    fn set_origin(&mut self, w: &Self::Window, frame: Rect) -> Result<(), String> {
        self.set_frame(w, frame)
    }
    fn screens(&mut self) -> Vec<Screen>;
    /// The window under a screen point (used to find the window being
    /// dragged). Defaults to the focused window.
    fn window_at(&mut self, _p: Point) -> Option<Self::Window> {
        self.focused_window()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// The window ended at this frame.
    Moved(Rect),
    /// Nothing to do (no focused window, single display, nothing to restore...).
    NoOp(&'static str),
    Failed(String),
}

#[derive(Debug, Clone, Copy)]
struct Snapped {
    /// Frame before Tesela touched the window (target of "restore").
    original: Rect,
    /// Frame the window had right after the last snap.
    applied: Rect,
    layout: Layout,
}

/// Maximum number of remembered windows (avoid unbounded growth).
const HISTORY_LIMIT: usize = 512;

#[derive(Debug, Default)]
pub struct Engine {
    pub columns: u8,
    pub gap: f64,
    history: HashMap<WindowId, Snapped>,
}

impl Engine {
    pub fn new(columns: u8, gap: f64) -> Self {
        Self {
            columns,
            gap,
            history: HashMap::new(),
        }
    }

    /// Runs `action` on the focused window.
    pub fn perform<W: WindowSystem>(&mut self, ws: &mut W, action: Action) -> Outcome {
        let Some(win) = ws.focused_window() else {
            return Outcome::NoOp("no focused window");
        };
        let Some(frame) = ws.frame(&win) else {
            return Outcome::Failed("cannot read window frame".into());
        };
        let screens = ws.screens();
        let Some(cur) = screen_for_frame(&screens, frame) else {
            return Outcome::NoOp("no displays");
        };
        match action {
            Action::Restore => self.restore(ws, &win),
            Action::NextDisplay | Action::PreviousDisplay => self.move_to_display(
                ws,
                &win,
                frame,
                &screens,
                cur,
                action == Action::NextDisplay,
            ),
            other => match other.layout(self.columns) {
                Some(layout) => self.apply(ws, &win, layout, &screens[cur], frame),
                None => Outcome::NoOp("action not available with this column setting"),
            },
        }
    }

    /// Places `win` (whose current frame is `frame`) at `layout` on `screen`.
    /// Used by both shortcuts and drag-to-snap.
    pub fn apply<W: WindowSystem>(
        &mut self,
        ws: &mut W,
        win: &W::Window,
        layout: Layout,
        screen: &Screen,
        frame: Rect,
    ) -> Outcome {
        let target = layout.frame(screen.visible, self.gap, frame);
        let id = ws.window_id(win);
        let outcome = place(ws, win, target, screen.visible);
        if let Outcome::Moved(actual) = outcome {
            let original = match self.history.get(&id) {
                // Still where we left it: keep the pre-snap frame.
                Some(s) if s.applied.approx_eq(&frame) => s.original,
                // New window, or the user moved it manually since.
                _ => frame,
            };
            if self.history.len() >= HISTORY_LIMIT && !self.history.contains_key(&id) {
                self.history.clear();
            }
            self.history.insert(
                id,
                Snapped {
                    original,
                    applied: actual,
                    layout,
                },
            );
        }
        outcome
    }

    fn restore<W: WindowSystem>(&mut self, ws: &mut W, win: &W::Window) -> Outcome {
        let id = ws.window_id(win);
        let Some(s) = self.history.remove(&id) else {
            return Outcome::NoOp("nothing to restore");
        };
        match ws.set_frame(win, s.original) {
            Ok(()) => Outcome::Moved(ws.frame(win).unwrap_or(s.original)),
            Err(e) => Outcome::Failed(e),
        }
    }

    fn move_to_display<W: WindowSystem>(
        &mut self,
        ws: &mut W,
        win: &W::Window,
        frame: Rect,
        screens: &[Screen],
        cur: usize,
        forward: bool,
    ) -> Outcome {
        if screens.len() < 2 {
            return Outcome::NoOp("only one display");
        }
        let order = spatial_order(screens);
        let pos = order.iter().position(|&i| i == cur).unwrap_or(0);
        let n = order.len();
        let next = order[if forward {
            (pos + 1) % n
        } else {
            (pos + n - 1) % n
        }];
        let id = ws.window_id(win);
        // A snapped window keeps its layout on the new display.
        if let Some(s) = self.history.get(&id).copied() {
            if s.applied.approx_eq(&frame) {
                return self.apply(ws, win, s.layout, &screens[next], frame);
            }
        }
        let target = map_between(frame, screens[cur].visible, screens[next].visible);
        place(ws, win, target, screens[next].visible)
    }

    /// Forgets a window (e.g. when it closes).
    pub fn forget(&mut self, id: WindowId) {
        self.history.remove(&id);
    }

    pub fn remembered(&self) -> usize {
        self.history.len()
    }
}

/// Sets the frame, reads it back and re-anchors if the app clamped it.
fn place<W: WindowSystem>(ws: &mut W, win: &W::Window, target: Rect, visible: Rect) -> Outcome {
    if let Err(e) = ws.set_frame(win, target) {
        return Outcome::Failed(e);
    }
    let Some(actual) = ws.frame(win) else {
        return Outcome::Moved(target);
    };
    if actual.approx_eq(&target) {
        return Outcome::Moved(actual);
    }
    let fixed = anchor_clamped(target, actual, visible);
    if fixed.same_origin(&actual) {
        return Outcome::Moved(actual);
    }
    if let Err(e) = ws.set_origin(win, fixed) {
        return Outcome::Failed(e);
    }
    Outcome::Moved(ws.frame(win).unwrap_or(fixed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockWindows;

    const MAIN: Rect = Rect::new(0.0, 0.0, 1440.0, 900.0);
    const MAIN_VIS: Rect = Rect::new(0.0, 25.0, 1440.0, 875.0);
    const EXT: Rect = Rect::new(1440.0, 0.0, 1920.0, 1080.0);
    const START: Rect = Rect::new(100.0, 100.0, 600.0, 400.0);

    fn one_screen() -> MockWindows {
        let mut m = MockWindows::new(vec![Screen::new(MAIN, MAIN_VIS)]);
        m.add_window(1, START);
        m.focus(1);
        m
    }

    fn two_screens() -> MockWindows {
        let mut m = MockWindows::new(vec![Screen::new(MAIN, MAIN_VIS), Screen::full(EXT)]);
        m.add_window(1, START);
        m.focus(1);
        m
    }

    #[test]
    fn snaps_left_half() {
        let mut ws = one_screen();
        let mut e = Engine::new(3, 0.0);
        let out = e.perform(&mut ws, Action::LeftHalf);
        assert_eq!(out, Outcome::Moved(Rect::new(0.0, 25.0, 720.0, 875.0)));
        assert_eq!(ws.frame_of(1), Rect::new(0.0, 25.0, 720.0, 875.0));
    }

    #[test]
    fn thirds_with_shortcut_keys() {
        let mut ws = one_screen();
        let mut e = Engine::new(3, 0.0);
        e.perform(&mut ws, Action::Column(1));
        assert_eq!(ws.frame_of(1), Rect::new(480.0, 25.0, 480.0, 875.0));
        e.perform(&mut ws, Action::ColumnsRight);
        assert_eq!(ws.frame_of(1), Rect::new(480.0, 25.0, 960.0, 875.0));
    }

    #[test]
    fn fourth_column_noop_in_thirds_mode() {
        let mut ws = one_screen();
        let mut e = Engine::new(3, 0.0);
        assert!(matches!(
            e.perform(&mut ws, Action::Column(3)),
            Outcome::NoOp(_)
        ));
        assert_eq!(ws.frame_of(1), START);
        e.columns = 4;
        e.perform(&mut ws, Action::Column(3));
        assert_eq!(ws.frame_of(1), Rect::new(1080.0, 25.0, 360.0, 875.0));
    }

    #[test]
    fn no_focused_window() {
        let mut ws = MockWindows::new(vec![Screen::full(MAIN)]);
        let mut e = Engine::new(3, 0.0);
        assert!(matches!(
            e.perform(&mut ws, Action::Maximize),
            Outcome::NoOp(_)
        ));
    }

    #[test]
    fn restore_returns_to_pre_snap_frame_after_several_snaps() {
        let mut ws = one_screen();
        let mut e = Engine::new(3, 0.0);
        e.perform(&mut ws, Action::LeftHalf);
        e.perform(&mut ws, Action::Maximize);
        e.perform(&mut ws, Action::Column(2));
        e.perform(&mut ws, Action::Restore);
        assert_eq!(ws.frame_of(1), START);
        // Second restore: nothing left.
        assert!(matches!(
            e.perform(&mut ws, Action::Restore),
            Outcome::NoOp(_)
        ));
    }

    #[test]
    fn restore_uses_manual_position_if_user_moved_window() {
        let mut ws = one_screen();
        let mut e = Engine::new(3, 0.0);
        e.perform(&mut ws, Action::LeftHalf);
        let manual = Rect::new(300.0, 300.0, 500.0, 300.0);
        ws.user_moves(1, manual);
        e.perform(&mut ws, Action::RightHalf);
        e.perform(&mut ws, Action::Restore);
        assert_eq!(ws.frame_of(1), manual);
    }

    #[test]
    fn clamped_window_is_reanchored_to_right_edge() {
        let mut ws = one_screen();
        ws.set_min_size(1, 900.0, 0.0);
        let mut e = Engine::new(3, 0.0);
        let out = e.perform(&mut ws, Action::RightHalf);
        assert_eq!(out, Outcome::Moved(Rect::new(540.0, 25.0, 900.0, 875.0)));
        assert_eq!(ws.frame_of(1).max_x(), 1440.0);
    }

    #[test]
    fn clamped_window_in_middle_third_stays_visible() {
        let mut ws = one_screen();
        ws.set_min_size(1, 700.0, 0.0);
        let mut e = Engine::new(3, 0.0);
        e.perform(&mut ws, Action::Column(1));
        let f = ws.frame_of(1);
        assert_eq!(f.w, 700.0);
        assert_eq!(f.x, 480.0, "middle third keeps its left edge");
        assert!(f.max_x() <= 1440.0 && f.x >= 0.0, "{f:?}");
    }

    #[test]
    fn set_frame_failure_is_reported() {
        let mut ws = one_screen();
        ws.fail_writes(true);
        let mut e = Engine::new(3, 0.0);
        assert!(matches!(
            e.perform(&mut ws, Action::Maximize),
            Outcome::Failed(_)
        ));
        assert_eq!(e.remembered(), 0, "failed snaps are not recorded");
    }

    #[test]
    fn next_display_keeps_layout() {
        let mut ws = two_screens();
        let mut e = Engine::new(3, 0.0);
        e.perform(&mut ws, Action::LeftHalf);
        e.perform(&mut ws, Action::NextDisplay);
        assert_eq!(ws.frame_of(1), Rect::new(1440.0, 0.0, 960.0, 1080.0));
        // Wraps around.
        e.perform(&mut ws, Action::NextDisplay);
        assert_eq!(ws.frame_of(1), Rect::new(0.0, 25.0, 720.0, 875.0));
        // Restore after moving between displays returns to the very first frame.
        e.perform(&mut ws, Action::Restore);
        assert_eq!(ws.frame_of(1), START);
    }

    #[test]
    fn previous_display_maps_unsnapped_window() {
        let mut ws = two_screens();
        let mut e = Engine::new(3, 0.0);
        e.perform(&mut ws, Action::PreviousDisplay);
        let f = ws.frame_of(1);
        assert!(EXT.contains(f.center()), "{f:?}");
        // Proportional mapping: 600/1440 of width.
        assert_eq!(f.w, (600.0f64 * 1920.0 / 1440.0).round());
    }

    #[test]
    fn single_display_noop() {
        let mut ws = one_screen();
        let mut e = Engine::new(3, 0.0);
        assert!(matches!(
            e.perform(&mut ws, Action::NextDisplay),
            Outcome::NoOp(_)
        ));
    }

    #[test]
    fn snaps_on_the_display_containing_the_window() {
        let mut ws = two_screens();
        ws.user_moves(1, Rect::new(2000.0, 200.0, 400.0, 300.0));
        let mut e = Engine::new(3, 0.0);
        e.perform(&mut ws, Action::Maximize);
        assert_eq!(ws.frame_of(1), EXT);
    }

    #[test]
    fn gap_applies() {
        let mut ws = one_screen();
        let mut e = Engine::new(3, 10.0);
        e.perform(&mut ws, Action::Maximize);
        assert_eq!(ws.frame_of(1), Rect::new(10.0, 35.0, 1420.0, 855.0));
    }

    #[test]
    fn center_keeps_size() {
        let mut ws = one_screen();
        let mut e = Engine::new(3, 0.0);
        e.perform(&mut ws, Action::Center);
        let f = ws.frame_of(1);
        assert_eq!((f.w, f.h), (600.0, 400.0));
        assert!((f.center().y - MAIN_VIS.center().y).abs() <= 0.5);
        assert_eq!(f.center().x, MAIN_VIS.center().x);
    }

    #[test]
    fn forget_drops_history() {
        let mut ws = one_screen();
        let mut e = Engine::new(3, 0.0);
        e.perform(&mut ws, Action::Maximize);
        assert_eq!(e.remembered(), 1);
        e.forget(WindowId(1));
        assert!(matches!(
            e.perform(&mut ws, Action::Restore),
            Outcome::NoOp(_)
        ));
    }

    #[test]
    fn history_is_bounded() {
        let mut ws = MockWindows::new(vec![Screen::full(MAIN)]);
        let mut e = Engine::new(3, 0.0);
        for id in 0..(HISTORY_LIMIT as u64 + 10) {
            ws.add_window(id, START);
            ws.focus(id);
            e.perform(&mut ws, Action::Maximize);
        }
        assert!(e.remembered() <= HISTORY_LIMIT);
    }
}
