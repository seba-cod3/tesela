//! Listen-only CGEventTap for left mouse down / dragged / up.
//!
//! The tap's run loop source is added to the *main* run loop, so the callback
//! runs on the main thread, where the rest of the app lives.

use std::ffi::c_void;
use std::sync::atomic::{AtomicPtr, Ordering};

use core_foundation::base::TCFType;
use core_foundation::runloop::{kCFRunLoopCommonModes, CFRunLoop, CFRunLoopSource};
use tesela_core::geometry::Point;

use super::ffi::*;

#[derive(Debug, Clone, Copy)]
pub enum MouseEvent {
    Down(Point),
    Dragged(Point),
    Up(Point),
}

/// The handler receives every left-button mouse event.
pub type Handler = fn(MouseEvent);

static TAP: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

extern "C" fn callback(
    _proxy: CGEventTapProxy,
    ty: CGEventType,
    event: CGEventRef,
    user: *mut c_void,
) -> CGEventRef {
    if ty == kCGEventTapDisabledByTimeout || ty == kCGEventTapDisabledByUserInput {
        // macOS disables slow taps; turn it back on.
        let tap = TAP.load(Ordering::Acquire);
        if !tap.is_null() {
            unsafe { CGEventTapEnable(tap as _, true) };
        }
        return event;
    }
    let handler: Handler = unsafe { std::mem::transmute::<*mut c_void, Handler>(user) };
    let loc = unsafe { CGEventGetLocation(event) };
    let p = Point::new(loc.x, loc.y);
    let ev = match ty {
        t if t == kCGEventLeftMouseDown => Some(MouseEvent::Down(p)),
        t if t == kCGEventLeftMouseDragged => Some(MouseEvent::Dragged(p)),
        t if t == kCGEventLeftMouseUp => Some(MouseEvent::Up(p)),
        _ => None,
    };
    if let Some(ev) = ev {
        // Never let a panic unwind into CoreGraphics.
        let _ = std::panic::catch_unwind(|| handler(ev));
    }
    event
}

/// Installs the tap. Fails when the process lacks Accessibility permission.
pub fn install(handler: Handler) -> Result<(), &'static str> {
    if !TAP.load(Ordering::Acquire).is_null() {
        return Ok(());
    }
    let mask = event_mask(kCGEventLeftMouseDown)
        | event_mask(kCGEventLeftMouseDragged)
        | event_mask(kCGEventLeftMouseUp);
    unsafe {
        let port = CGEventTapCreate(
            kCGSessionEventTap,
            kCGHeadInsertEventTap,
            kCGEventTapOptionListenOnly,
            mask,
            callback,
            handler as *mut c_void,
        );
        if port.is_null() {
            return Err("CGEventTapCreate failed (missing Accessibility permission?)");
        }
        let src = CFMachPortCreateRunLoopSource(std::ptr::null(), port, 0);
        if src.is_null() {
            return Err("CFMachPortCreateRunLoopSource failed");
        }
        let source = CFRunLoopSource::wrap_under_create_rule(src);
        CFRunLoop::get_main().add_source(&source, kCFRunLoopCommonModes);
        CGEventTapEnable(port, true);
        // The port and source live for the rest of the process.
        std::mem::forget(source);
        TAP.store(port as *mut c_void, Ordering::Release);
    }
    Ok(())
}
