//! Basic geometry in the *top-left* global coordinate space used by the
//! macOS Accessibility API and Quartz (origin at the top-left corner of the
//! primary display, y grows downwards).

/// A point in global top-left coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// An axis-aligned rectangle in global top-left coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Tolerance (in points) used when comparing frames reported by the OS.
pub const EPSILON: f64 = 1.0;

impl Rect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    pub fn max_x(&self) -> f64 {
        self.x + self.w
    }

    pub fn max_y(&self) -> f64 {
        self.y + self.h
    }

    pub fn center(&self) -> Point {
        Point::new(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    /// Half-open containment: the left/top edges are inside, the right/bottom
    /// edges belong to the neighbouring rectangle. This makes adjacent
    /// displays partition the plane without overlap.
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x < self.max_x() && p.y >= self.y && p.y < self.max_y()
    }

    pub fn intersection(&self, other: &Rect) -> Option<Rect> {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = self.max_x().min(other.max_x());
        let y1 = self.max_y().min(other.max_y());
        if x1 > x0 && y1 > y0 {
            Some(Rect::new(x0, y0, x1 - x0, y1 - y0))
        } else {
            None
        }
    }

    pub fn intersection_area(&self, other: &Rect) -> f64 {
        self.intersection(other).map_or(0.0, |r| r.w * r.h)
    }

    /// Frames are "the same" if every component is within [`EPSILON`].
    pub fn approx_eq(&self, other: &Rect) -> bool {
        (self.x - other.x).abs() <= EPSILON
            && (self.y - other.y).abs() <= EPSILON
            && (self.w - other.w).abs() <= EPSILON
            && (self.h - other.h).abs() <= EPSILON
    }

    pub fn same_size(&self, other: &Rect) -> bool {
        (self.w - other.w).abs() <= EPSILON && (self.h - other.h).abs() <= EPSILON
    }

    pub fn same_origin(&self, other: &Rect) -> bool {
        (self.x - other.x).abs() <= EPSILON && (self.y - other.y).abs() <= EPSILON
    }

    /// Rounds the edges (not the size) to whole points so that rectangles
    /// sharing an edge stay exactly adjacent after rounding.
    pub fn round_edges(&self) -> Rect {
        let x0 = self.x.round();
        let y0 = self.y.round();
        let x1 = self.max_x().round();
        let y1 = self.max_y().round();
        Rect::new(x0, y0, x1 - x0, y1 - y0)
    }

    /// Shrinks the rectangle by the given amounts on each side.
    pub fn inset(&self, left: f64, top: f64, right: f64, bottom: f64) -> Rect {
        Rect::new(
            self.x + left,
            self.y + top,
            (self.w - left - right).max(0.0),
            (self.h - top - bottom).max(0.0),
        )
    }

    /// Converts between AppKit coordinates (origin bottom-left of the primary
    /// display, y up) and Quartz/AX coordinates (origin top-left, y down).
    /// The transform is its own inverse.
    pub fn flip_y(&self, primary_height: f64) -> Rect {
        Rect::new(self.x, primary_height - self.y - self.h, self.w, self.h)
    }
}

impl Point {
    /// See [`Rect::flip_y`].
    pub fn flip_y(&self, primary_height: f64) -> Point {
        Point::new(self.x, primary_height - self.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_is_half_open() {
        let r = Rect::new(0.0, 0.0, 100.0, 50.0);
        assert!(r.contains(Point::new(0.0, 0.0)));
        assert!(r.contains(Point::new(99.9, 49.9)));
        assert!(!r.contains(Point::new(100.0, 10.0)));
        assert!(!r.contains(Point::new(10.0, 50.0)));
        assert!(!r.contains(Point::new(-0.1, 10.0)));
    }

    #[test]
    fn intersection_and_area() {
        let a = Rect::new(0.0, 0.0, 100.0, 100.0);
        let b = Rect::new(50.0, 50.0, 100.0, 100.0);
        assert_eq!(a.intersection(&b), Some(Rect::new(50.0, 50.0, 50.0, 50.0)));
        assert_eq!(a.intersection_area(&b), 2500.0);
        let c = Rect::new(100.0, 0.0, 10.0, 10.0);
        assert_eq!(a.intersection(&c), None, "touching edges do not intersect");
        assert_eq!(a.intersection_area(&c), 0.0);
    }

    #[test]
    fn round_edges_keeps_adjacency() {
        let left = Rect::new(0.0, 0.0, 1000.0 / 3.0, 10.0).round_edges();
        let mid = Rect::new(1000.0 / 3.0, 0.0, 1000.0 / 3.0, 10.0).round_edges();
        assert_eq!(left.max_x(), mid.x);
        assert_eq!(left.w + mid.w, (2000.0f64 / 3.0).round());
    }

    #[test]
    fn flip_is_involution() {
        let r = Rect::new(10.0, 20.0, 300.0, 200.0);
        assert_eq!(r.flip_y(900.0).flip_y(900.0), r);
        // A window at the very top of a 900pt-high primary display in AX
        // coordinates sits at y = 900 - h in AppKit coordinates.
        assert_eq!(Rect::new(0.0, 0.0, 100.0, 100.0).flip_y(900.0).y, 800.0);
        assert_eq!(Point::new(5.0, 0.0).flip_y(900.0), Point::new(5.0, 900.0));
    }

    #[test]
    fn flip_display_above_primary() {
        // A secondary display placed above the primary has negative y in AX.
        let appkit = Rect::new(0.0, 900.0, 1920.0, 1080.0);
        assert_eq!(
            appkit.flip_y(900.0),
            Rect::new(0.0, -1080.0, 1920.0, 1080.0)
        );
    }

    #[test]
    fn inset_never_negative() {
        let r = Rect::new(0.0, 0.0, 10.0, 10.0).inset(8.0, 8.0, 8.0, 8.0);
        assert_eq!(r.w, 0.0);
        assert_eq!(r.h, 0.0);
    }

    #[test]
    fn approx_eq_tolerance() {
        let a = Rect::new(0.0, 0.0, 100.0, 100.0);
        assert!(a.approx_eq(&Rect::new(0.5, -0.5, 100.9, 99.1)));
        assert!(!a.approx_eq(&Rect::new(2.0, 0.0, 100.0, 100.0)));
    }
}
