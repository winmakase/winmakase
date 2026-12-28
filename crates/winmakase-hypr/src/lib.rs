//! Plays Hyprland's part for Omarchy on Windows.
//!
//! Omarchy is a Hyprland config, a shell that talks to Hyprland, and scripts that
//! call hyprctl. The stand-in runs that config, answers that shell and those
//! scripts, and has a Windows window manager do what they ask.
//!
//! What it decides is in `winmakase-hypr-core`, which cannot call Windows. This crate is what
//! can: the keyboard, the sockets, the programs it starts, and Noren.

pub use winmakase_hypr_core::{
    backend, core, ipc, keys, log, lua, machine, met, model, origin, paths, press, rules, settings,
    summary, win_keys,
};

pub mod consoles;
pub mod exec;
pub mod hook;
pub mod keeper;
pub mod layouts;
pub mod native;
pub mod noren;
pub mod pipes;
pub mod server;
pub mod windows;
