//! State machine for drag-to-snap.
//!
//! The OS layer feeds it raw mouse events (from a listen-only event tap).
//! It figures out whether the user is *moving* a window (as opposed to
//! resizing it, selecting text, dragging a file...), which snap zone the
//! cursor is in, and when to show/hide the preview and snap.
//!
//! Detection: on the first drag event we take the window that was under the
//! cursor at mouse-down (see [`WindowSystem::window_at`]) and its frame. On the following events
//! we compare: if the origin changes while the size stays the same the window
//! is being moved; if the size changes it is a resize and we ignore the
//! gesture. If nothing changes after a few events (text selection, drawing)
//! we stop probing to avoid querying the Accessibility API on every event.

use crate::engine::{Engine, Outcome, WindowSystem};
use crate::geometry::{Point, Rect};
use crate::layout::Screen;
use crate::snap::{preview_frame, SnapZones, Zone};

/// How many drag events we wait for the window to start moving.
pub const PROBE_EVENTS: u32 = 12;

enum State<W> {
    Idle,
    Pressed {
        at: Point,
    },
    Probing {
        win: W,
        initial: Rect,
        events: u32,
    },
    Moving {
        win: W,
        initial: Rect,
        screens: Vec<Screen>,
        zone: Option<Zone>,
    },
    Ignored,
}

/// What the OS layer must do after an event.
#[derive(Debug, Clone, PartialEq)]
pub enum DragEffect {
    ShowPreview(Rect),
    HidePreview,
}

pub struct DragTracker<W> {
    state: State<W>,
}

impl<W> Default for DragTracker<W> {
    fn default() -> Self {
        Self { state: State::Idle }
    }
}

impl<W: Clone> DragTracker<W> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_moving(&self) -> bool {
        matches!(self.state, State::Moving { .. })
    }

    pub fn current_zone(&self) -> Option<Zone> {
        match &self.state {
            State::Moving { zone, .. } => *zone,
            _ => None,
        }
    }

    pub fn mouse_down(&mut self, p: Point) {
        self.state = State::Pressed { at: p };
    }

    /// Aborts the gesture (e.g. drag snapping was disabled mid-drag).
    pub fn cancel(&mut self) -> Option<DragEffect> {
        let had_preview = self.current_zone().is_some();
        self.state = State::Idle;
        had_preview.then_some(DragEffect::HidePreview)
    }

    pub fn mouse_dragged<S: WindowSystem<Window = W>>(
        &mut self,
        ws: &mut S,
        p: Point,
        zones: &SnapZones,
        gap: f64,
    ) -> Option<DragEffect> {
        match std::mem::replace(&mut self.state, State::Idle) {
            State::Idle | State::Ignored => {
                // Mouse down happened before we started, or gesture rejected.
                self.state = State::Ignored;
                None
            }
            State::Pressed { at } => {
                self.state = match ws.window_at(at) {
                    Some(win) => match ws.frame(&win) {
                        Some(initial) => State::Probing {
                            win,
                            initial,
                            events: 0,
                        },
                        None => State::Ignored,
                    },
                    None => State::Ignored,
                };
                None
            }
            State::Probing {
                win,
                initial,
                events,
            } => {
                let Some(now) = ws.frame(&win) else {
                    self.state = State::Ignored;
                    return None;
                };
                if !now.same_size(&initial) {
                    self.state = State::Ignored; // resizing
                    return None;
                }
                if now.same_origin(&initial) {
                    self.state = if events + 1 >= PROBE_EVENTS {
                        State::Ignored
                    } else {
                        State::Probing {
                            win,
                            initial,
                            events: events + 1,
                        }
                    };
                    return None;
                }
                let screens = ws.screens();
                self.state = State::Moving {
                    win,
                    initial,
                    screens,
                    zone: None,
                };
                self.update_zone(p, zones, gap)
            }
            moving @ State::Moving { .. } => {
                self.state = moving;
                self.update_zone(p, zones, gap)
            }
        }
    }

    fn update_zone(&mut self, p: Point, zones: &SnapZones, gap: f64) -> Option<DragEffect> {
        let State::Moving {
            initial,
            screens,
            zone,
            ..
        } = &mut self.state
        else {
            return None;
        };
        let new = zones.zone_at(p, screens);
        if new == *zone {
            return None;
        }
        *zone = new;
        match new {
            Some(z) => preview_frame(z, screens, gap, *initial).map(DragEffect::ShowPreview),
            None => Some(DragEffect::HidePreview),
        }
    }

    /// Ends the gesture. Snaps the window if the cursor is in a zone.
    /// Returns whether the preview must be hidden and the snap outcome.
    pub fn mouse_up<S: WindowSystem<Window = W>>(
        &mut self,
        ws: &mut S,
        engine: &mut Engine,
        p: Point,
        zones: &SnapZones,
    ) -> (Option<DragEffect>, Option<Outcome>) {
        let state = std::mem::replace(&mut self.state, State::Idle);
        let State::Moving {
            win,
            initial,
            screens,
            zone,
        } = state
        else {
            return (None, None);
        };
        let hide = zone.is_some().then_some(DragEffect::HidePreview);
        // Use the release position: the last drag event may be stale.
        let Some(zone) = zones.zone_at(p, &screens).or(zone) else {
            return (hide, None);
        };
        let frame = ws.frame(&win).unwrap_or(initial);
        let outcome = engine.apply(ws, &win, zone.layout, &screens[zone.screen], frame);
        (Some(DragEffect::HidePreview), Some(outcome))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::layout::Layout;
    use crate::mock::MockWindows;

    const MAIN: Rect = Rect::new(0.0, 0.0, 1440.0, 900.0);
    const VIS: Rect = Rect::new(0.0, 25.0, 1440.0, 875.0);
    const START: Rect = Rect::new(400.0, 300.0, 600.0, 400.0);

    fn setup() -> (MockWindows, Engine, SnapZones, DragTracker<u64>) {
        let mut ws = MockWindows::new(vec![Screen::new(MAIN, VIS)]);
        ws.add_window(1, START);
        ws.focus(1);
        (
            ws,
            Engine::new(3, 0.0),
            SnapZones::default(),
            DragTracker::new(),
        )
    }

    fn shift(r: Rect, dx: f64, dy: f64) -> Rect {
        Rect::new(r.x + dx, r.y + dy, r.w, r.h)
    }

    /// Simulates a drag where the window follows the cursor.
    fn drag_to(
        ws: &mut MockWindows,
        z: &SnapZones,
        t: &mut DragTracker<u64>,
        path: &[(f64, f64)],
    ) -> Vec<DragEffect> {
        let mut fx = Vec::new();
        let origin = path[0];
        t.mouse_down(Point::new(origin.0, origin.1));
        for &(x, y) in path {
            ws.user_moves(
                1,
                shift(START, x - origin.0, (y - origin.1).max(25.0 - START.y)),
            );
            fx.extend(t.mouse_dragged(ws, Point::new(x, y), z, 0.0));
        }
        fx
    }

    #[test]
    fn drag_to_left_edge_snaps_left_half() {
        let (mut ws, mut e, z, mut t) = setup();
        let fx = drag_to(
            &mut ws,
            &z,
            &mut t,
            &[(500.0, 310.0), (400.0, 310.0), (200.0, 310.0), (0.0, 310.0)],
        );
        assert_eq!(
            fx,
            vec![DragEffect::ShowPreview(Rect::new(0.0, 25.0, 720.0, 875.0))]
        );
        assert!(t.is_moving());
        let (hide, out) = t.mouse_up(&mut ws, &mut e, Point::new(0.0, 310.0), &z);
        assert_eq!(hide, Some(DragEffect::HidePreview));
        assert_eq!(
            out,
            Some(Outcome::Moved(Rect::new(0.0, 25.0, 720.0, 875.0)))
        );
        assert_eq!(ws.frame_of(1), Rect::new(0.0, 25.0, 720.0, 875.0));
    }

    #[test]
    fn leaving_the_zone_hides_preview_and_does_not_snap() {
        let (mut ws, mut e, z, mut t) = setup();
        let fx = drag_to(
            &mut ws,
            &z,
            &mut t,
            &[(500.0, 310.0), (300.0, 310.0), (0.0, 310.0), (300.0, 310.0)],
        );
        assert_eq!(fx.last(), Some(&DragEffect::HidePreview));
        let before = ws.frame_of(1);
        let (hide, out) = t.mouse_up(&mut ws, &mut e, Point::new(300.0, 310.0), &z);
        assert_eq!((hide, out), (None, None));
        assert_eq!(ws.frame_of(1), before);
    }

    #[test]
    fn moving_between_zones_updates_preview() {
        let (mut ws, _e, z, mut t) = setup();
        let fx = drag_to(
            &mut ws,
            &z,
            &mut t,
            &[(500.0, 310.0), (600.0, 310.0), (700.0, 0.0), (1439.0, 0.0)],
        );
        assert_eq!(
            fx,
            vec![
                DragEffect::ShowPreview(VIS),
                DragEffect::ShowPreview(Layout::TopRight.frame(VIS, 0.0, START)),
            ]
        );
    }

    #[test]
    fn bottom_edge_snaps_to_thirds() {
        let (mut ws, mut e, z, mut t) = setup();
        drag_to(
            &mut ws,
            &z,
            &mut t,
            &[(500.0, 310.0), (700.0, 600.0), (720.0, 899.0)],
        );
        t.mouse_up(&mut ws, &mut e, Point::new(720.0, 899.0), &z);
        assert_eq!(ws.frame_of(1), Rect::new(480.0, 25.0, 480.0, 875.0));
    }

    #[test]
    fn resize_gesture_is_ignored() {
        let (mut ws, mut e, z, mut t) = setup();
        t.mouse_down(Point::new(500.0, 400.0));
        t.mouse_dragged(&mut ws, Point::new(1000.0, 700.0), &z, 0.0);
        ws.user_moves(1, Rect::new(400.0, 300.0, 700.0, 450.0));
        t.mouse_dragged(&mut ws, Point::new(1100.0, 750.0), &z, 0.0);
        ws.user_moves(1, Rect::new(400.0, 300.0, 1040.0, 600.0));
        assert_eq!(
            t.mouse_dragged(&mut ws, Point::new(1439.0, 450.0), &z, 0.0),
            None
        );
        assert!(!t.is_moving());
        assert_eq!(
            t.mouse_up(&mut ws, &mut e, Point::new(1439.0, 450.0), &z),
            (None, None)
        );
    }

    #[test]
    fn text_selection_stops_probing() {
        let (mut ws, _e, z, mut t) = setup();
        t.mouse_down(Point::new(500.0, 400.0));
        for i in 0..100 {
            t.mouse_dragged(&mut ws, Point::new(500.0 + f64::from(i), 400.0), &z, 0.0);
        }
        assert!(!t.is_moving());
        // One focused_window probe + at most PROBE_EVENTS frame reads.
        assert!(
            ws.reads <= 1 + PROBE_EVENTS as usize,
            "reads = {}",
            ws.reads
        );
    }

    #[test]
    fn drag_without_focused_window_is_ignored() {
        let (mut ws, _e, z, mut t) = setup();
        ws.unfocus();
        t.mouse_down(Point::new(500.0, 400.0));
        assert_eq!(
            t.mouse_dragged(&mut ws, Point::new(0.0, 400.0), &z, 0.0),
            None
        );
        assert_eq!(
            t.mouse_dragged(&mut ws, Point::new(0.0, 400.0), &z, 0.0),
            None
        );
        assert!(!t.is_moving());
    }

    #[test]
    fn drag_events_without_mouse_down_are_ignored() {
        let (mut ws, _e, z, mut t) = setup();
        assert_eq!(
            t.mouse_dragged(&mut ws, Point::new(0.0, 400.0), &z, 0.0),
            None
        );
        assert_eq!(ws.reads, 0);
    }

    #[test]
    fn window_closed_mid_drag() {
        let (mut ws, mut e, z, mut t) = setup();
        drag_to(
            &mut ws,
            &z,
            &mut t,
            &[(500.0, 310.0), (400.0, 310.0), (0.0, 310.0)],
        );
        ws.remove_window(1);
        let (_, out) = t.mouse_up(&mut ws, &mut e, Point::new(0.0, 310.0), &z);
        assert!(matches!(out, Some(Outcome::Failed(_))));
    }

    #[test]
    fn cancel_hides_preview() {
        let (mut ws, _e, z, mut t) = setup();
        drag_to(
            &mut ws,
            &z,
            &mut t,
            &[(500.0, 310.0), (400.0, 310.0), (0.0, 310.0)],
        );
        assert_eq!(t.cancel(), Some(DragEffect::HidePreview));
        assert_eq!(t.cancel(), None);
    }

    #[test]
    fn restore_after_drag_snap() {
        let (mut ws, mut e, z, mut t) = setup();
        drag_to(
            &mut ws,
            &z,
            &mut t,
            &[(500.0, 310.0), (400.0, 310.0), (0.0, 310.0)],
        );
        let dropped = ws.frame_of(1);
        t.mouse_up(&mut ws, &mut e, Point::new(0.0, 310.0), &z);
        e.perform(&mut ws, Action::Restore);
        assert_eq!(ws.frame_of(1), dropped);
        assert_eq!(ws.frame_of(1).w, START.w);
    }

    #[test]
    fn release_position_wins_over_last_drag_event() {
        let (mut ws, mut e, z, mut t) = setup();
        drag_to(
            &mut ws,
            &z,
            &mut t,
            &[(500.0, 310.0), (400.0, 310.0), (100.0, 310.0)],
        );
        // No zone during the drag, but the release happens on the edge.
        let (_, out) = t.mouse_up(&mut ws, &mut e, Point::new(0.0, 310.0), &z);
        assert!(matches!(out, Some(Outcome::Moved(_))));
        assert_eq!(ws.frame_of(1).x, 0.0);
    }
}
