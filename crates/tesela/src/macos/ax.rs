//! `WindowSystem` implementation on top of the macOS Accessibility API.

use std::ffi::c_void;
use std::ptr;

use core_foundation::base::{CFType, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionary;
use core_foundation::string::CFString;
use core_foundation_sys::base::{CFHash, CFTypeRef};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSScreen, NSWorkspace};

use tesela_core::engine::{WindowId, WindowSystem};
use tesela_core::geometry::{Point, Rect};
use tesela_core::layout::Screen;

use super::ffi::*;

/// A window plus the application that owns it (both retained).
#[derive(Clone)]
pub struct AxWindow {
    element: CFType,
    app: CFType,
    pid: Pid,
}

/// Seconds before an unresponsive app's AX call gives up.
const AX_TIMEOUT: f32 = 0.5;

pub fn is_trusted() -> bool {
    unsafe { AXIsProcessTrusted() }
}

/// Checks the Accessibility permission, showing the system prompt if missing.
pub fn request_trust() -> bool {
    unsafe {
        let key = CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt);
        let opts = CFDictionary::from_CFType_pairs(&[(
            key.as_CFType(),
            CFBoolean::true_value().as_CFType(),
        )]);
        AXIsProcessTrustedWithOptions(opts.as_concrete_TypeRef())
    }
}

fn attr(name: &'static str) -> CFString {
    CFString::from_static_string(name)
}

fn copy_attr(el: &CFType, name: &'static str) -> Option<CFType> {
    let mut out: CFTypeRef = ptr::null();
    let err = unsafe {
        AXUIElementCopyAttributeValue(
            el.as_CFTypeRef(),
            attr(name).as_concrete_TypeRef(),
            &mut out,
        )
    };
    if err == kAXErrorSuccess && !out.is_null() {
        Some(unsafe { CFType::wrap_under_create_rule(out) })
    } else {
        None
    }
}

fn set_attr(el: &CFType, name: &'static str, value: &CFType) -> Result<(), String> {
    let err = unsafe {
        AXUIElementSetAttributeValue(
            el.as_CFTypeRef(),
            attr(name).as_concrete_TypeRef(),
            value.as_CFTypeRef(),
        )
    };
    if err == kAXErrorSuccess {
        Ok(())
    } else {
        Err(format!("AX set {name} failed ({err})"))
    }
}

fn point_value(x: f64, y: f64) -> CFType {
    let p = CGPoint { x, y };
    unsafe {
        CFType::wrap_under_create_rule(AXValueCreate(
            kAXValueTypeCGPoint,
            &p as *const _ as *const c_void,
        ))
    }
}

fn size_value(w: f64, h: f64) -> CFType {
    let s = CGSize {
        width: w,
        height: h,
    };
    unsafe {
        CFType::wrap_under_create_rule(AXValueCreate(
            kAXValueTypeCGSize,
            &s as *const _ as *const c_void,
        ))
    }
}

fn read_point(v: &CFType) -> Option<CGPoint> {
    let mut p = CGPoint::default();
    unsafe {
        AXValueGetValue(
            v.as_CFTypeRef(),
            kAXValueTypeCGPoint,
            &mut p as *mut _ as *mut c_void,
        )
    }
    .then_some(p)
}

fn read_size(v: &CFType) -> Option<CGSize> {
    let mut s = CGSize::default();
    unsafe {
        AXValueGetValue(
            v.as_CFTypeRef(),
            kAXValueTypeCGSize,
            &mut s as *mut _ as *mut c_void,
        )
    }
    .then_some(s)
}

fn read_bool(v: &CFType) -> Option<bool> {
    v.downcast::<CFBoolean>().map(bool::from)
}

pub struct AxSystem {
    mtm: MainThreadMarker,
}

impl AxSystem {
    pub fn new(mtm: MainThreadMarker) -> Self {
        Self { mtm }
    }

    /// Runs `f` with the app's `AXEnhancedUserInterface` turned off.
    /// Chromium/Electron apps (and others when VoiceOver-like tools are on)
    /// animate AX frame changes while it is enabled, which breaks resizing.
    fn without_enhanced_ui<T>(&self, w: &AxWindow, f: impl FnOnce() -> T) -> T {
        const ENHANCED: &str = "AXEnhancedUserInterface";
        let was_on = copy_attr(&w.app, ENHANCED)
            .and_then(|v| read_bool(&v))
            .unwrap_or(false);
        if was_on {
            let _ = set_attr(&w.app, ENHANCED, &CFBoolean::false_value().as_CFType());
        }
        let out = f();
        if was_on {
            let _ = set_attr(&w.app, ENHANCED, &CFBoolean::true_value().as_CFType());
        }
        out
    }
}

impl WindowSystem for AxSystem {
    type Window = AxWindow;

    fn focused_window(&mut self) -> Option<AxWindow> {
        let ws = NSWorkspace::sharedWorkspace();
        let front = ws.frontmostApplication()?;
        let pid = front.processIdentifier();
        if pid == std::process::id() as Pid {
            return None;
        }
        let app_ref = unsafe { AXUIElementCreateApplication(pid) };
        if app_ref.is_null() {
            return None;
        }
        let app = unsafe { CFType::wrap_under_create_rule(app_ref) };
        unsafe { AXUIElementSetMessagingTimeout(app.as_CFTypeRef(), AX_TIMEOUT) };
        let element = copy_attr(&app, "AXFocusedWindow")?;
        Some(AxWindow { element, app, pid })
    }

    fn window_at(&mut self, p: Point) -> Option<AxWindow> {
        let window = unsafe {
            let system = CFType::wrap_under_create_rule(AXUIElementCreateSystemWide());
            AXUIElementSetMessagingTimeout(system.as_CFTypeRef(), AX_TIMEOUT);
            let mut el: AXUIElementRef = ptr::null();
            let err = AXUIElementCopyElementAtPosition(
                system.as_CFTypeRef(),
                p.x as f32,
                p.y as f32,
                &mut el,
            );
            if err != kAXErrorSuccess || el.is_null() {
                return self.focused_window();
            }
            let el = CFType::wrap_under_create_rule(el);
            let is_window = copy_attr(&el, "AXRole")
                .and_then(|r| r.downcast::<CFString>())
                .is_some_and(|r| r == "AXWindow");
            if is_window {
                Some(el)
            } else {
                copy_attr(&el, "AXWindow")
            }
        };
        let Some(element) = window else {
            return self.focused_window();
        };
        let mut pid: Pid = 0;
        if unsafe { AXUIElementGetPid(element.as_CFTypeRef(), &mut pid) } != kAXErrorSuccess
            || pid == std::process::id() as Pid
        {
            return None;
        }
        let app = unsafe { CFType::wrap_under_create_rule(AXUIElementCreateApplication(pid)) };
        unsafe { AXUIElementSetMessagingTimeout(app.as_CFTypeRef(), AX_TIMEOUT) };
        Some(AxWindow { element, app, pid })
    }

    fn window_id(&mut self, w: &AxWindow) -> WindowId {
        // CFHash is consistent with CFEqual for AXUIElements, so the same
        // window yields the same hash every time we look it up.
        let h = unsafe { CFHash(w.element.as_CFTypeRef()) } as u64;
        WindowId(((w.pid as u64) << 32) ^ h)
    }

    fn frame(&mut self, w: &AxWindow) -> Option<Rect> {
        let p = read_point(&copy_attr(&w.element, "AXPosition")?)?;
        let s = read_size(&copy_attr(&w.element, "AXSize")?)?;
        Some(Rect::new(p.x, p.y, s.width, s.height))
    }

    fn set_frame(&mut self, w: &AxWindow, f: Rect) -> Result<(), String> {
        self.without_enhanced_ui(w, || {
            // size -> position -> size: the first resize makes sure the window
            // fits on the destination display before moving (macOS refuses
            // to move a window partially off-screen), the second one applies
            // the final size in case the app clamped it on the old display.
            let size = size_value(f.w, f.h);
            let _ = set_attr(&w.element, "AXSize", &size);
            set_attr(&w.element, "AXPosition", &point_value(f.x, f.y))?;
            set_attr(&w.element, "AXSize", &size)
        })
    }

    fn set_origin(&mut self, w: &AxWindow, f: Rect) -> Result<(), String> {
        self.without_enhanced_ui(w, || {
            set_attr(&w.element, "AXPosition", &point_value(f.x, f.y))
        })
    }

    fn screens(&mut self) -> Vec<Screen> {
        screens(self.mtm)
    }
}

/// All displays in top-left global coordinates. `NSScreen.screens[0]` is the
/// primary display (the one whose AppKit origin is 0,0).
pub fn screens(mtm: MainThreadMarker) -> Vec<Screen> {
    let list = NSScreen::screens(mtm);
    let Some(primary) = list.iter().next() else {
        return Vec::new();
    };
    let ph = primary.frame().size.height;
    list.iter()
        .map(|s| {
            let fr = s.frame();
            let vf = s.visibleFrame();
            let to_rect = |r: objc2_foundation::NSRect| {
                Rect::new(r.origin.x, r.origin.y, r.size.width, r.size.height).flip_y(ph)
            };
            Screen::new(to_rect(fr), to_rect(vf))
        })
        .collect()
}

/// Height of the primary display (for AppKit <-> top-left conversion).
pub fn primary_height(mtm: MainThreadMarker) -> f64 {
    NSScreen::screens(mtm)
        .iter()
        .next()
        .map_or(0.0, |s| s.frame().size.height)
}
