//! What the stand-in for Hyprland decides: Omarchy's Lua config, the desktop as Hyprland would
//! describe it, and what each request means to the window manager behind it.
//!
//! It cannot call Windows, and the compiler sees to that: it has no bindings, and no unsafe
//! code to write its own with. All it wants from outside goes through the window manager, a
//! [`Backend`](backend::Backend), or the [`Machine`](machine::Machine).

#![forbid(unsafe_code)]

pub mod backend;
pub mod core;
pub mod exec;
pub mod ipc;
pub mod keys;
pub mod layouts;
pub mod log;
pub mod lua;
pub mod machine;
pub mod met;
pub mod model;
pub mod options;
pub mod origin;
pub mod paths;
pub mod press;
pub mod rules;
pub mod server;
pub mod settings;
pub mod summary;
pub mod win_keys;
