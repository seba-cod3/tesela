//! Platform-independent core of Tesela: geometry, layouts, snap zones,
//! drag detection, shortcuts, configuration and the action engine.
//!
//! Nothing in this crate talks to the OS. The macOS binary implements
//! [`engine::WindowSystem`] and feeds events into [`drag::DragTracker`].

pub mod action;
pub mod config;
pub mod drag;
pub mod engine;
pub mod geometry;
pub mod hotkey;
pub mod layout;
pub mod mock;
pub mod snap;

pub use action::Action;
pub use config::{Binding, Config, ConfigError};
pub use drag::{DragEffect, DragTracker};
pub use engine::{Engine, Outcome, WindowId, WindowSystem};
pub use geometry::{Point, Rect};
pub use hotkey::{Hotkey, Key, Modifiers};
pub use layout::{Layout, Screen};
pub use snap::{SnapZones, Zone};
