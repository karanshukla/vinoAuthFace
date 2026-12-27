//! vinoAuthFace's tray icon: status, enrol, retrain, test, the login screen,
//! settings and upgrade.
//!
//! A per-user session app, never in the authentication path. It runs
//! unprivileged and elevates each action that touches the template store
//! through pkexec and `vinoauthface-helper`. It learns about scans only by
//! watching for `vinoauthface-auth` being run (`exec_watch.rs`) and then looking for
//! the process in `/proc` (`scanning.rs`): it does not know the tray exists.

mod app {
    pub mod actions;
    pub mod event_loop;
    pub mod menu;
    pub mod notifier;
    pub mod tray;

    pub use face_auth_core::paths::TRAY;
    pub const DOCS: &str = "https://vinoauthface.vinopilot.ca/";
}

use app::tray::Tray;
use face_auth_core::{update, user, FaceAuthConfig};
use face_auth_tray::single_instance;
use face_auth_tray::status::{Status, SETTINGS_WINDOW};
use ksni::blocking::TrayMethods;
use std::path::Path;
use std::sync::mpsc;

/// Leaves the launching terminal: a tray started from a shell would otherwise
/// die with it (SIGHUP on close). Autostart and launchers have no tty and skip
/// this. Must run before any thread exists, since it forks.
fn detach_from_terminal() {
    // SAFETY: single-threaded here; the child only calls async-signal-safe libc.
    unsafe {
        if libc::isatty(libc::STDIN_FILENO) != 1 && libc::isatty(libc::STDERR_FILENO) != 1 {
            return;
        }
        match libc::fork() {
            -1 => return,
            0 => {}
            _ => libc::_exit(0),
        }
        libc::setsid();
        let null = libc::open(c"/dev/null".as_ptr(), libc::O_RDWR);
        if null >= 0 {
            for fd in [libc::STDIN_FILENO, libc::STDOUT_FILENO, libc::STDERR_FILENO] {
                libc::dup2(null, fd);
            }
            if null > libc::STDERR_FILENO {
                libc::close(null);
            }
        }
    }
}

fn main() -> anyhow::Result<()> {
    detach_from_terminal();
    // The app menu's entry. Before the lock, so it opens with a tray already running. A tray
    // installed without the window just starts.
    if std::env::args().nth(1).as_deref() == Some("--settings") && Path::new(SETTINGS_WINDOW).exists() {
        app::menu::open_settings_window();
    }
    let _instance = match single_instance::lock_path().map(|p| single_instance::acquire(&p)) {
        Some(Ok(Some(held))) => Some(held),
        Some(Ok(None)) => return Ok(()),
        // No runtime dir or lock error: a second tray beats no tray.
        _ => None,
    };
    let me = user::current()?;
    let (tx, rx) = mpsc::channel();
    let tray = Tray {
        tx: tx.clone(),
        status: Status::read(),
        scanning: false,
        busy: None,
        update: None,
        packaged: update::InstalledFrom::read() == update::InstalledFrom::Package,
        hidden: false,
        idle_minutes: FaceAuthConfig::load().map_or(30, |c| c.tray_idle_minutes()),
    };
    // Assumed, not checked: at login this can start before Plasma's tray does.
    let handle = tray.assume_sni_available(true).spawn()?;
    app::event_loop::event_loop(handle.clone(), rx, tx, me.name);
    handle.shutdown().wait();
    Ok(())
}
