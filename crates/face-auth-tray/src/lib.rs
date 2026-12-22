//! Pieces of the tray that are pure enough to test, and the root helper's
//! argument checks, shared by the `vinoauthface-tray` and `vinoauthface-helper`
//! binaries.

pub mod exec_watch;
pub mod helper;
pub mod icon;
pub mod idle;
pub mod progress;
mod raster;
pub mod scanning;
pub mod single_instance;
pub mod status;
