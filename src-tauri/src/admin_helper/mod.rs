//! Admin mode on a Mac: the small program that belongs to the administrator,
//! and what Loudio needs to talk to it. `main.rs` is that program; it is built
//! from these files alone, without the rest of Loudio.
//!
//! It knows a fixed list of jobs and takes no command, no path and no size
//! from anyone. See docs/ADMIN_MODE_PLAN.md.
#![allow(dead_code)]

pub mod jobs;
pub mod log;
pub mod serve;
pub mod setup;
pub mod trust;

/// Goes up with every change to the helper: one that is older is replaced, and
/// that asks for the password again.
pub const VERSION: u32 = 1;
/// The helper's name with launchd, and the start of its file names.
pub const LABEL: &str = "io.github.sudsarkar13.loudio.admin";
pub const SOCKET: &str = "/private/var/run/io.github.sudsarkar13.loudio.admin.sock";
/// Its file name in Loudio's own folder, which is also its signed name.
pub const PROGRAM: &str = "loudio-admin";
