//! Target layouts and how they map onto a display's visible area.

use crate::geometry::Rect;

/// A display as seen by the layout engine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    /// Full bounds of the display (top-left global coordinates).
    pub frame: Rect,
    /// Usable area: the frame minus the menu bar and the Dock.
    pub visible: Rect,
}

impl Screen {
    pub const fn new(frame: Rect, visible: Rect) -> Self {
        Self { frame, visible }
    }

    /// A display without menu bar or Dock (useful in tests).
    pub const fn full(frame: Rect) -> Self {
        Self {
            frame,
            visible: frame,
        }
    }
}

/// Where a window should be placed inside a display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Layout {
    LeftHalf,
    RightHalf,
    TopHalf,
    BottomHalf,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Maximize,
    /// Keep the current size (shrunk to fit if needed) and center it.
    Center,
    /// `span` vertical columns starting at column `start` (0-based) of a grid
    /// with `of` columns. `{start: 0, span: 1, of: 3}` is the left third,
    /// `{start: 1, span: 3, of: 4}` the right three fourths.
    Columns {
        start: u8,
        span: u8,
        of: u8,
    },
}

/// A cell of an implicit `cols x rows` grid.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cell {
    col: u8,
    col_span: u8,
    cols: u8,
    row: u8,
    row_span: u8,
    rows: u8,
}

impl Layout {
    fn cell(self) -> Option<Cell> {
        let c = |col, col_span, cols, row, row_span, rows| {
            Some(Cell {
                col,
                col_span,
                cols,
                row,
                row_span,
                rows,
            })
        };
        match self {
            Layout::LeftHalf => c(0, 1, 2, 0, 1, 1),
            Layout::RightHalf => c(1, 1, 2, 0, 1, 1),
            Layout::TopHalf => c(0, 1, 1, 0, 1, 2),
            Layout::BottomHalf => c(0, 1, 1, 1, 1, 2),
            Layout::TopLeft => c(0, 1, 2, 0, 1, 2),
            Layout::TopRight => c(1, 1, 2, 0, 1, 2),
            Layout::BottomLeft => c(0, 1, 2, 1, 1, 2),
            Layout::BottomRight => c(1, 1, 2, 1, 1, 2),
            Layout::Maximize => c(0, 1, 1, 0, 1, 1),
            Layout::Center => None,
            Layout::Columns { start, span, of } => {
                if of == 0 || span == 0 || start.saturating_add(span) > of {
                    None
                } else {
                    c(start, span, of, 0, 1, 1)
                }
            }
        }
    }

    /// Whether the layout is meaningful (e.g. a column range inside its grid).
    pub fn is_valid(self) -> bool {
        self == Layout::Center || self.cell().is_some()
    }

    /// Computes the target frame inside `visible`.
    ///
    /// * `gap` is the space in points between windows and around the edges.
    /// * `current` is the window's current frame, only used by [`Layout::Center`].
    ///
    /// Edges are rounded so adjacent layouts tile with no overlap or hole.
    pub fn frame(self, visible: Rect, gap: f64, current: Rect) -> Rect {
        let gap = gap.max(0.0);
        let Some(cell) = self.cell() else {
            return center(visible, gap, current);
        };
        let span = |origin: f64, len: f64, start: u8, count: u8, total: u8| {
            let a = origin + len * f64::from(start) / f64::from(total);
            let b = origin + len * f64::from(start + count) / f64::from(total);
            let lead = if start == 0 { gap } else { gap / 2.0 };
            let trail = if start + count == total {
                gap
            } else {
                gap / 2.0
            };
            (a + lead, b - trail)
        };
        let (x0, x1) = span(visible.x, visible.w, cell.col, cell.col_span, cell.cols);
        let (y0, y1) = span(visible.y, visible.h, cell.row, cell.row_span, cell.rows);
        Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0)).round_edges()
    }
}

fn center(visible: Rect, gap: f64, current: Rect) -> Rect {
    let area = visible.inset(gap, gap, gap, gap);
    let w = current.w.min(area.w);
    let h = current.h.min(area.h);
    Rect::new(
        area.x + (area.w - w) / 2.0,
        area.y + (area.h - h) / 2.0,
        w,
        h,
    )
    .round_edges()
}

/// Repositions `actual` (the frame the application really accepted, which
/// may be larger than requested because of minimum sizes or size
/// increments) so it stays anchored to the edges `target` was touching and
/// inside `visible` whenever it fits.
pub fn anchor_clamped(target: Rect, actual: Rect, visible: Rect) -> Rect {
    fn axis(t0: f64, t1: f64, len: f64, v0: f64, v1: f64) -> f64 {
        let touches_start = (t0 - v0).abs() <= 1.0;
        let touches_end = (t1 - v1).abs() <= 1.0;
        let mut p = if touches_end && !touches_start {
            t1 - len
        } else {
            t0
        };
        // Stay inside the visible area when possible; prefer the start edge
        // when the window is larger than the area.
        if p + len > v1 {
            p = v1 - len;
        }
        if p < v0 {
            p = v0;
        }
        p
    }
    let x = axis(
        target.x,
        target.max_x(),
        actual.w,
        visible.x,
        visible.max_x(),
    );
    let y = axis(
        target.y,
        target.max_y(),
        actual.h,
        visible.y,
        visible.max_y(),
    );
    Rect::new(x, y, actual.w, actual.h)
}

/// Index of the display that contains most of `frame` (falls back to the
/// display whose center is closest when the window is off-screen).
pub fn screen_for_frame(screens: &[Screen], frame: Rect) -> Option<usize> {
    let best = screens
        .iter()
        .enumerate()
        .map(|(i, s)| (i, s.frame.intersection_area(&frame)))
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    if best.1 > 0.0 {
        return Some(best.0);
    }
    let c = frame.center();
    screens
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let sc = s.frame.center();
            (i, (sc.x - c.x).powi(2) + (sc.y - c.y).powi(2))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// Display indices ordered left-to-right, then top-to-bottom. This is the
/// order used by "next display" / "previous display".
pub fn spatial_order(screens: &[Screen]) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..screens.len()).collect();
    idx.sort_by(|&a, &b| {
        let (fa, fb) = (screens[a].frame, screens[b].frame);
        fa.x.total_cmp(&fb.x).then(fa.y.total_cmp(&fb.y))
    });
    idx
}

/// Maps `frame` from one visible area to another keeping its relative
/// position and size (used when moving an un-snapped window between displays).
pub fn map_between(frame: Rect, from: Rect, to: Rect) -> Rect {
    let sx = if from.w > 0.0 { to.w / from.w } else { 1.0 };
    let sy = if from.h > 0.0 { to.h / from.h } else { 1.0 };
    let w = (frame.w * sx).min(to.w);
    let h = (frame.h * sy).min(to.h);
    let x = to.x + (frame.x - from.x) * sx;
    let y = to.y + (frame.y - from.y) * sy;
    let x = x.clamp(to.x, to.max_x() - w);
    let y = y.clamp(to.y, to.max_y() - h);
    Rect::new(x, y, w, h).round_edges()
}

#[cfg(test)]
mod tests {
    use super::*;

    // 1440x900 display with a 25pt menu bar on top.
    const VIS: Rect = Rect::new(0.0, 25.0, 1440.0, 875.0);
    const ANY: Rect = Rect::new(100.0, 100.0, 400.0, 300.0);

    fn f(l: Layout) -> Rect {
        l.frame(VIS, 0.0, ANY)
    }

    #[test]
    fn halves() {
        assert_eq!(f(Layout::LeftHalf), Rect::new(0.0, 25.0, 720.0, 875.0));
        assert_eq!(f(Layout::RightHalf), Rect::new(720.0, 25.0, 720.0, 875.0));
        assert_eq!(f(Layout::TopHalf), Rect::new(0.0, 25.0, 1440.0, 438.0));
        assert_eq!(f(Layout::BottomHalf), Rect::new(0.0, 463.0, 1440.0, 437.0));
    }

    #[test]
    fn quarters() {
        assert_eq!(f(Layout::TopLeft), Rect::new(0.0, 25.0, 720.0, 438.0));
        assert_eq!(f(Layout::TopRight), Rect::new(720.0, 25.0, 720.0, 438.0));
        assert_eq!(f(Layout::BottomLeft), Rect::new(0.0, 463.0, 720.0, 437.0));
        assert_eq!(
            f(Layout::BottomRight),
            Rect::new(720.0, 463.0, 720.0, 437.0)
        );
    }

    #[test]
    fn maximize_fills_visible() {
        assert_eq!(f(Layout::Maximize), VIS);
    }

    #[test]
    fn thirds_tile_exactly() {
        let vis = Rect::new(0.0, 0.0, 1000.0, 800.0);
        let t: Vec<Rect> = (0..3)
            .map(|i| {
                Layout::Columns {
                    start: i,
                    span: 1,
                    of: 3,
                }
                .frame(vis, 0.0, ANY)
            })
            .collect();
        assert_eq!(t[0].x, 0.0);
        assert_eq!(t[0].max_x(), t[1].x);
        assert_eq!(t[1].max_x(), t[2].x);
        assert_eq!(t[2].max_x(), 1000.0);
        assert_eq!(t[0], Rect::new(0.0, 0.0, 333.0, 800.0));
        assert_eq!(t[1], Rect::new(333.0, 0.0, 334.0, 800.0));
    }

    #[test]
    fn two_thirds_and_three_fourths() {
        let vis = Rect::new(0.0, 0.0, 1200.0, 800.0);
        let l = Layout::Columns {
            start: 0,
            span: 2,
            of: 3,
        }
        .frame(vis, 0.0, ANY);
        assert_eq!(l, Rect::new(0.0, 0.0, 800.0, 800.0));
        let r = Layout::Columns {
            start: 1,
            span: 3,
            of: 4,
        }
        .frame(vis, 0.0, ANY);
        assert_eq!(r, Rect::new(300.0, 0.0, 900.0, 800.0));
    }

    #[test]
    fn fourths() {
        let vis = Rect::new(0.0, 0.0, 1600.0, 800.0);
        for i in 0..4 {
            let r = Layout::Columns {
                start: i,
                span: 1,
                of: 4,
            }
            .frame(vis, 0.0, ANY);
            assert_eq!(r, Rect::new(400.0 * f64::from(i), 0.0, 400.0, 800.0));
        }
    }

    #[test]
    fn invalid_columns() {
        assert!(!Layout::Columns {
            start: 3,
            span: 1,
            of: 3
        }
        .is_valid());
        assert!(!Layout::Columns {
            start: 0,
            span: 0,
            of: 3
        }
        .is_valid());
        assert!(!Layout::Columns {
            start: 0,
            span: 1,
            of: 0
        }
        .is_valid());
        assert!(!Layout::Columns {
            start: 250,
            span: 10,
            of: 3
        }
        .is_valid());
        assert!(Layout::Columns {
            start: 2,
            span: 1,
            of: 3
        }
        .is_valid());
        assert!(Layout::Center.is_valid());
    }

    #[test]
    fn gaps_are_uniform() {
        let vis = Rect::new(0.0, 0.0, 1000.0, 600.0);
        let g = 10.0;
        let l = Layout::LeftHalf.frame(vis, g, ANY);
        let r = Layout::RightHalf.frame(vis, g, ANY);
        assert_eq!(l, Rect::new(10.0, 10.0, 485.0, 580.0));
        assert_eq!(r, Rect::new(505.0, 10.0, 485.0, 580.0));
        assert_eq!(r.x - l.max_x(), g, "inner gap equals outer gap");
    }

    #[test]
    fn negative_gap_is_ignored() {
        assert_eq!(Layout::Maximize.frame(VIS, -5.0, ANY), VIS);
    }

    #[test]
    fn center_keeps_size() {
        let c = Layout::Center.frame(VIS, 0.0, ANY);
        assert_eq!((c.w, c.h), (400.0, 300.0));
        assert!((c.center().x - VIS.center().x).abs() <= 0.5);
        assert!(
            (c.center().y - VIS.center().y).abs() <= 0.5,
            "rounded to whole points"
        );
    }

    #[test]
    fn center_shrinks_oversized_window() {
        let huge = Rect::new(0.0, 0.0, 5000.0, 5000.0);
        assert_eq!(Layout::Center.frame(VIS, 0.0, huge), VIS);
    }

    #[test]
    fn works_on_negative_coordinates() {
        // Display left of the primary one.
        let vis = Rect::new(-1920.0, 0.0, 1920.0, 1080.0);
        assert_eq!(
            Layout::RightHalf.frame(vis, 0.0, ANY),
            Rect::new(-960.0, 0.0, 960.0, 1080.0)
        );
    }

    #[test]
    fn anchor_right_edge_when_app_refuses_to_shrink() {
        let target = f(Layout::RightHalf);
        // The app enforces a minimum width of 900 and kept x where we put it.
        let actual = Rect::new(720.0, 25.0, 900.0, 875.0);
        let fixed = anchor_clamped(target, actual, VIS);
        assert_eq!(fixed, Rect::new(540.0, 25.0, 900.0, 875.0));
        assert_eq!(fixed.max_x(), VIS.max_x());
    }

    #[test]
    fn anchor_left_edge_stays() {
        let target = f(Layout::LeftHalf);
        let actual = Rect::new(0.0, 25.0, 900.0, 875.0);
        assert_eq!(anchor_clamped(target, actual, VIS), actual);
    }

    #[test]
    fn anchor_bottom_when_height_is_quantized() {
        // Terminal-like app rounding its height up to a whole row.
        let target = f(Layout::BottomRight);
        let actual = Rect::new(target.x, target.y, target.w, target.h + 7.0);
        let fixed = anchor_clamped(target, actual, VIS);
        assert_eq!(fixed.max_y(), VIS.max_y());
    }

    #[test]
    fn anchor_window_larger_than_screen() {
        let target = f(Layout::RightHalf);
        let actual = Rect::new(720.0, 25.0, 2000.0, 875.0);
        assert_eq!(anchor_clamped(target, actual, VIS).x, VIS.x);
    }

    #[test]
    fn screen_for_frame_picks_largest_overlap() {
        let a = Screen::full(Rect::new(0.0, 0.0, 1000.0, 1000.0));
        let b = Screen::full(Rect::new(1000.0, 0.0, 1000.0, 1000.0));
        let s = [a, b];
        assert_eq!(
            screen_for_frame(&s, Rect::new(900.0, 0.0, 300.0, 100.0)),
            Some(1)
        );
        assert_eq!(
            screen_for_frame(&s, Rect::new(800.0, 0.0, 300.0, 100.0)),
            Some(0)
        );
        // Off-screen: nearest center.
        assert_eq!(
            screen_for_frame(&s, Rect::new(5000.0, 0.0, 10.0, 10.0)),
            Some(1)
        );
        assert_eq!(screen_for_frame(&[], Rect::default()), None);
    }

    #[test]
    fn spatial_order_left_to_right() {
        let s = [
            Screen::full(Rect::new(0.0, 0.0, 100.0, 100.0)),
            Screen::full(Rect::new(-100.0, 0.0, 100.0, 100.0)),
            Screen::full(Rect::new(100.0, 0.0, 100.0, 100.0)),
        ];
        assert_eq!(spatial_order(&s), vec![1, 0, 2]);
    }

    #[test]
    fn map_between_scales_and_clamps() {
        let from = Rect::new(0.0, 0.0, 1000.0, 1000.0);
        let to = Rect::new(1000.0, 0.0, 2000.0, 500.0);
        let r = map_between(Rect::new(100.0, 100.0, 500.0, 500.0), from, to);
        assert_eq!(r, Rect::new(1200.0, 50.0, 1000.0, 250.0));
        // Bigger than target -> clamped to target.
        let r = map_between(Rect::new(0.0, 0.0, 1000.0, 1000.0), from, to);
        assert_eq!(r, to);
    }
}
