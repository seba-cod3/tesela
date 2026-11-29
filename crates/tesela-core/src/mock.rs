//! In-memory [`WindowSystem`] used by the tests (and usable by downstream
//! crates for their own tests).

use std::collections::HashMap;

use crate::engine::{WindowId, WindowSystem};
use crate::geometry::Rect;
use crate::layout::Screen;

#[derive(Debug, Clone)]
struct MockWindow {
    frame: Rect,
    min_w: f64,
    min_h: f64,
}

#[derive(Debug, Clone, Default)]
pub struct MockWindows {
    screens: Vec<Screen>,
    windows: HashMap<u64, MockWindow>,
    focused: Option<u64>,
    fail_writes: bool,
    /// Every frame requested through `set_frame`/`set_origin`, in order.
    pub writes: Vec<(u64, Rect)>,
    /// Number of `frame()` reads (to check how chatty callers are).
    pub reads: usize,
}

impl MockWindows {
    pub fn new(screens: Vec<Screen>) -> Self {
        Self {
            screens,
            ..Default::default()
        }
    }

    pub fn add_window(&mut self, id: u64, frame: Rect) {
        self.windows.insert(
            id,
            MockWindow {
                frame,
                min_w: 0.0,
                min_h: 0.0,
            },
        );
    }

    pub fn remove_window(&mut self, id: u64) {
        self.windows.remove(&id);
        if self.focused == Some(id) {
            self.focused = None;
        }
    }

    pub fn focus(&mut self, id: u64) {
        self.focused = Some(id);
    }

    pub fn unfocus(&mut self) {
        self.focused = None;
    }

    /// Simulates an application enforcing a minimum size.
    pub fn set_min_size(&mut self, id: u64, w: f64, h: f64) {
        let win = self.windows.get_mut(&id).expect("unknown window");
        win.min_w = w;
        win.min_h = h;
    }

    /// Simulates the user moving/resizing the window by hand.
    pub fn user_moves(&mut self, id: u64, frame: Rect) {
        self.windows.get_mut(&id).expect("unknown window").frame = frame;
    }

    pub fn fail_writes(&mut self, fail: bool) {
        self.fail_writes = fail;
    }

    pub fn set_screens(&mut self, screens: Vec<Screen>) {
        self.screens = screens;
    }

    pub fn frame_of(&self, id: u64) -> Rect {
        self.windows[&id].frame
    }
}

impl WindowSystem for MockWindows {
    type Window = u64;

    fn focused_window(&mut self) -> Option<u64> {
        self.focused.filter(|id| self.windows.contains_key(id))
    }

    fn window_id(&mut self, w: &u64) -> WindowId {
        WindowId(*w)
    }

    fn frame(&mut self, w: &u64) -> Option<Rect> {
        self.reads += 1;
        self.windows.get(w).map(|x| x.frame)
    }

    fn set_frame(&mut self, w: &u64, frame: Rect) -> Result<(), String> {
        if self.fail_writes {
            return Err("write refused".into());
        }
        let win = self.windows.get_mut(w).ok_or("window gone")?;
        win.frame = Rect::new(
            frame.x,
            frame.y,
            frame.w.max(win.min_w),
            frame.h.max(win.min_h),
        );
        self.writes.push((*w, frame));
        Ok(())
    }

    fn set_origin(&mut self, w: &u64, frame: Rect) -> Result<(), String> {
        if self.fail_writes {
            return Err("write refused".into());
        }
        let win = self.windows.get_mut(w).ok_or("window gone")?;
        win.frame.x = frame.x;
        win.frame.y = frame.y;
        self.writes.push((*w, frame));
        Ok(())
    }

    fn screens(&mut self) -> Vec<Screen> {
        self.screens.clone()
    }
}
