//! Drag-to-edge snap zones: which layout the cursor is pointing at.

use crate::geometry::{Point, Rect};
use crate::layout::{Layout, Screen};

/// Parameters of the snap zones.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapZones {
    /// Distance from a display edge (points) at which a zone activates.
    pub edge_threshold: f64,
    /// Length of the corner zones along each edge (points).
    pub corner_size: f64,
    /// Number of columns for the bottom edge (3 = thirds, 4 = fourths).
    pub columns: u8,
    /// Also snap on edges shared with another display. Off by default so
    /// that dragging a window across monitors does not trigger a snap.
    pub snap_on_shared_edges: bool,
}

impl Default for SnapZones {
    fn default() -> Self {
        Self {
            edge_threshold: 5.0,
            corner_size: 40.0,
            columns: 3,
            snap_on_shared_edges: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

/// A layout chosen by a drag, on a given display.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zone {
    pub screen: usize,
    pub layout: Layout,
}

impl SnapZones {
    /// Returns the zone under the cursor, if any.
    pub fn zone_at(&self, p: Point, screens: &[Screen]) -> Option<Zone> {
        let screen = screens.iter().position(|s| s.frame.contains(p))?;
        let fr = screens[screen].frame;
        let t = self.edge_threshold.max(1.0);
        let c = self.corner_size.max(t);

        let near_left = p.x < fr.x + t;
        let near_right = p.x >= fr.max_x() - t;
        let near_top = p.y < fr.y + t;
        let near_bottom = p.y >= fr.max_y() - t;
        let in_left_band = p.x < fr.x + c;
        let in_right_band = p.x >= fr.max_x() - c;
        let in_top_band = p.y < fr.y + c;
        let in_bottom_band = p.y >= fr.max_y() - c;

        let usable = |e: Edge| self.snap_on_shared_edges || !edge_is_shared(screens, screen, e, p);

        // Corners first: touching an edge while inside the corner band of the
        // perpendicular edge.
        let corner = if (near_top && in_left_band) || (near_left && in_top_band) {
            Some((Layout::TopLeft, [Edge::Top, Edge::Left]))
        } else if (near_top && in_right_band) || (near_right && in_top_band) {
            Some((Layout::TopRight, [Edge::Top, Edge::Right]))
        } else if (near_bottom && in_left_band) || (near_left && in_bottom_band) {
            Some((Layout::BottomLeft, [Edge::Bottom, Edge::Left]))
        } else if (near_bottom && in_right_band) || (near_right && in_bottom_band) {
            Some((Layout::BottomRight, [Edge::Bottom, Edge::Right]))
        } else {
            None
        };
        if let Some((layout, edges)) = corner {
            // A corner is usable if the edge actually being touched is usable.
            let touching: Vec<Edge> = edges
                .into_iter()
                .filter(|e| match e {
                    Edge::Left => near_left,
                    Edge::Right => near_right,
                    Edge::Top => near_top,
                    Edge::Bottom => near_bottom,
                })
                .collect();
            if touching.iter().any(|&e| usable(e)) {
                return Some(Zone { screen, layout });
            }
            return None;
        }

        let layout = if near_left && usable(Edge::Left) {
            Layout::LeftHalf
        } else if near_right && usable(Edge::Right) {
            Layout::RightHalf
        } else if near_top && usable(Edge::Top) {
            Layout::Maximize
        } else if near_bottom && usable(Edge::Bottom) {
            let n = self.columns.clamp(1, 12);
            let rel = ((p.x - fr.x) / fr.w).clamp(0.0, 0.999_999);
            let col = (rel * f64::from(n)).floor() as u8;
            Layout::Columns {
                start: col.min(n - 1),
                span: 1,
                of: n,
            }
        } else {
            return None;
        };
        Some(Zone { screen, layout })
    }
}

/// True when another display touches `screen`'s `edge` at the cursor's
/// position, i.e. the cursor can keep moving into that display.
fn edge_is_shared(screens: &[Screen], screen: usize, edge: Edge, p: Point) -> bool {
    let fr = screens[screen].frame;
    let probe = match edge {
        Edge::Left => Point::new(fr.x - 1.0, p.y),
        Edge::Right => Point::new(fr.max_x(), p.y),
        Edge::Top => Point::new(p.x, fr.y - 1.0),
        Edge::Bottom => Point::new(p.x, fr.max_y()),
    };
    screens
        .iter()
        .enumerate()
        .any(|(i, s)| i != screen && s.frame.contains(probe))
}

/// Convenience: the preview frame for a zone.
pub fn preview_frame(zone: Zone, screens: &[Screen], gap: f64, current: Rect) -> Option<Rect> {
    let s = screens.get(zone.screen)?;
    Some(zone.layout.frame(s.visible, gap, current))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: Rect = Rect::new(0.0, 0.0, 1440.0, 900.0);

    fn one() -> Vec<Screen> {
        vec![Screen::new(MAIN, Rect::new(0.0, 25.0, 1440.0, 875.0))]
    }

    fn z(p: (f64, f64)) -> Option<Layout> {
        SnapZones::default()
            .zone_at(Point::new(p.0, p.1), &one())
            .map(|z| z.layout)
    }

    #[test]
    fn middle_of_screen_is_no_zone() {
        assert_eq!(z((720.0, 450.0)), None);
        assert_eq!(z((6.0, 450.0)), None, "just outside the threshold");
    }

    #[test]
    fn edges() {
        assert_eq!(z((0.0, 450.0)), Some(Layout::LeftHalf));
        assert_eq!(z((4.0, 450.0)), Some(Layout::LeftHalf));
        assert_eq!(z((1439.0, 450.0)), Some(Layout::RightHalf));
        assert_eq!(z((720.0, 0.0)), Some(Layout::Maximize));
    }

    #[test]
    fn corners() {
        assert_eq!(z((0.0, 0.0)), Some(Layout::TopLeft));
        assert_eq!(z((30.0, 0.0)), Some(Layout::TopLeft), "along the top edge");
        assert_eq!(z((0.0, 30.0)), Some(Layout::TopLeft), "along the left edge");
        assert_eq!(z((1439.0, 0.0)), Some(Layout::TopRight));
        assert_eq!(z((0.0, 899.0)), Some(Layout::BottomLeft));
        assert_eq!(z((1439.0, 899.0)), Some(Layout::BottomRight));
        assert_eq!(z((1439.0, 870.0)), Some(Layout::BottomRight));
    }

    #[test]
    fn bottom_edge_thirds() {
        let col = |x| z((x, 899.0));
        assert_eq!(
            col(100.0),
            Some(Layout::Columns {
                start: 0,
                span: 1,
                of: 3
            })
        );
        assert_eq!(
            col(720.0),
            Some(Layout::Columns {
                start: 1,
                span: 1,
                of: 3
            })
        );
        assert_eq!(
            col(1300.0),
            Some(Layout::Columns {
                start: 2,
                span: 1,
                of: 3
            })
        );
    }

    #[test]
    fn bottom_edge_fourths() {
        let zones = SnapZones {
            columns: 4,
            ..Default::default()
        };
        let col = |x| {
            zones
                .zone_at(Point::new(x, 899.0), &one())
                .map(|z| z.layout)
        };
        assert_eq!(
            col(1100.0),
            Some(Layout::Columns {
                start: 3,
                span: 1,
                of: 4
            })
        );
        assert_eq!(
            col(400.0),
            Some(Layout::Columns {
                start: 1,
                span: 1,
                of: 4
            })
        );
    }

    #[test]
    fn outside_all_screens() {
        assert_eq!(z((-10.0, 450.0)), None);
        assert_eq!(z((1440.0, 450.0)), None);
    }

    fn two_side_by_side() -> Vec<Screen> {
        vec![
            Screen::full(MAIN),
            Screen::full(Rect::new(1440.0, 0.0, 1920.0, 1080.0)),
        ]
    }

    #[test]
    fn shared_edge_does_not_snap_by_default() {
        let s = two_side_by_side();
        let zones = SnapZones::default();
        assert_eq!(zones.zone_at(Point::new(1439.0, 450.0), &s), None);
        assert_eq!(zones.zone_at(Point::new(1440.0, 450.0), &s), None);
        // Outer edges still work and report the right display.
        assert_eq!(
            zones.zone_at(Point::new(3359.0, 500.0), &s),
            Some(Zone {
                screen: 1,
                layout: Layout::RightHalf
            })
        );
        assert_eq!(
            zones.zone_at(Point::new(0.0, 450.0), &s),
            Some(Zone {
                screen: 0,
                layout: Layout::LeftHalf
            })
        );
    }

    #[test]
    fn shared_edge_only_where_displays_overlap() {
        // Second display is shorter: below y=1000 the left edge of display 1
        // is NOT shared (nothing to the left there). Display 0 is 900 high, so
        // at y=950 the left edge of display 1 is free.
        let s = two_side_by_side();
        let zones = SnapZones::default();
        assert_eq!(
            zones.zone_at(Point::new(1440.0, 950.0), &s),
            Some(Zone {
                screen: 1,
                layout: Layout::LeftHalf
            })
        );
    }

    #[test]
    fn shared_edge_can_be_enabled() {
        let s = two_side_by_side();
        let zones = SnapZones {
            snap_on_shared_edges: true,
            ..Default::default()
        };
        assert_eq!(
            zones.zone_at(Point::new(1439.0, 450.0), &s),
            Some(Zone {
                screen: 0,
                layout: Layout::RightHalf
            })
        );
    }

    #[test]
    fn corner_on_shared_edge_uses_the_free_edge() {
        // Top-right corner of display 0: top edge free, right edge shared.
        let s = two_side_by_side();
        let zones = SnapZones::default();
        assert_eq!(
            zones.zone_at(Point::new(1420.0, 0.0), &s).map(|z| z.layout),
            Some(Layout::TopRight)
        );
        // Touching only the shared right edge inside the corner band: nothing.
        assert_eq!(zones.zone_at(Point::new(1439.0, 20.0), &s), None);
    }

    #[test]
    fn display_above() {
        let s = vec![
            Screen::full(MAIN),
            Screen::full(Rect::new(0.0, -1080.0, 1920.0, 1080.0)),
        ];
        let zones = SnapZones::default();
        // Top of primary is shared with the display above in [0, 1440).
        assert_eq!(zones.zone_at(Point::new(720.0, 0.0), &s), None);
        assert_eq!(
            zones.zone_at(Point::new(960.0, -1080.0), &s),
            Some(Zone {
                screen: 1,
                layout: Layout::Maximize
            })
        );
    }

    #[test]
    fn preview_uses_visible_frame() {
        let s = one();
        let zone = Zone {
            screen: 0,
            layout: Layout::Maximize,
        };
        assert_eq!(
            preview_frame(zone, &s, 0.0, Rect::default()),
            Some(s[0].visible)
        );
        assert_eq!(
            preview_frame(Zone { screen: 9, ..zone }, &s, 0.0, Rect::default()),
            None
        );
    }
}
