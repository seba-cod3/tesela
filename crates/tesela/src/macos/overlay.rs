//! The translucent preview shown while dragging a window over a snap zone.

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSFloatingWindowLevel, NSWindow, NSWindowCollectionBehavior,
    NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use tesela_core::geometry::Rect;

use super::ax::primary_height;

pub struct Overlay {
    window: Retained<NSWindow>,
    mtm: MainThreadMarker,
    visible: bool,
}

impl Overlay {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(100.0, 100.0));
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                rect,
                NSWindowStyleMask::Borderless,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setOpaque(false);
        window.setHasShadow(false);
        window.setIgnoresMouseEvents(true);
        window.setLevel(NSFloatingWindowLevel);
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Transient
                | NSWindowCollectionBehavior::IgnoresCycle
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        let color = NSColor::systemBlueColor().colorWithAlphaComponent(0.22);
        window.setBackgroundColor(Some(&color));
        Self {
            window,
            mtm,
            visible: false,
        }
    }

    /// Shows the preview at `frame` (top-left global coordinates).
    pub fn show(&mut self, frame: Rect) {
        let r = frame.flip_y(primary_height(self.mtm));
        let ns = NSRect::new(NSPoint::new(r.x, r.y), NSSize::new(r.w, r.h));
        self.window.setFrame_display(ns, true);
        if !self.visible {
            self.window.orderFrontRegardless();
            self.visible = true;
        }
    }

    pub fn hide(&mut self) {
        if self.visible {
            self.window.orderOut(None);
            self.visible = false;
        }
    }
}
