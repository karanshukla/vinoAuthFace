//! The loop behind the icon: menu messages, the scan check, the daily update check, idling.

use super::actions::perform;
use super::notifier::Notifier;
use super::tray::{After, Msg, Tray};
use super::TRAY;
use face_auth_core::installed::{enrolled, FACE_AUTH};
use face_auth_core::update::{InstalledFrom, CURRENT};
use face_auth_core::FaceAuthConfig;
use face_auth_tray::exec_watch::{self, Event};
use face_auth_tray::idle::{self, Idle};
use face_auth_tray::scanning::{self, Pace};
use face_auth_tray::status::Status;
use ksni::blocking::Handle;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};
use vino_ui::update::Daily;

/// How often enrolment is re-read, to catch a `sudo vinoauthface enroll` run by hand.
const STATUS_POLL: Duration = Duration::from_secs(30);
/// First update check, after login's own network and tray startup settle.
const UPDATE_FIRST_CHECK: Duration = Duration::from_secs(60);
/// `Daily` asks GitHub once a day; hourly catches a laptop that slept.
const UPDATE_CHECK_EVERY: Duration = Duration::from_secs(60 * 60);

/// Without inotify the thread ends and the loop goes on polling.
fn watch_for_scans(tx: Sender<Msg>) {
    std::thread::spawn(move || {
        let watched = exec_watch::watch(Path::new(FACE_AUTH), |event| {
            tx.send(match event {
                Event::Watching(watching) => Msg::Watching(watching),
                Event::Opened => Msg::ScanStarted,
            })
            .is_ok()
        });
        if let Err(e) = watched {
            eprintln!("vinoauthface-tray: cannot watch {FACE_AUTH}, polling instead: {e}");
        }
    });
}

/// Shared with the settings window: one check a day between them, and one
/// notification per release across restarts.
fn daily() -> Daily {
    Daily::new(vino_ui::App::AuthFace)
}

pub fn event_loop(handle: Handle<Tray>, rx: Receiver<Msg>, tx: Sender<Msg>, user: String) {
    let proc_root = Path::new("/proc");
    let mut last_status = Instant::now();
    let mut scanning = false;
    let mut pace = Pace::default();
    watch_for_scans(tx.clone());
    let mut next_update_check = Instant::now() + UPDATE_FIRST_CHECK;
    let minutes = handle.update(|t| t.idle_minutes).unwrap_or(30);
    let mut idle = Idle::new(minutes, idle::boottime());
    let mut hidden = false;
    let mut state = handle.update(|t| t.state());
    loop {
        match rx.recv_timeout(pace.next_check(scanning, Instant::now())) {
            Ok(Msg::Quit) => return,
            Ok(Msg::Restart) => {
                let err = Command::new(TRAY).exec();
                eprintln!("vinoauthface-tray: cannot restart {TRAY}: {err}");
                return;
            }
            Ok(Msg::Watching(watching)) => pace.watching = watching,
            Ok(Msg::ScanStarted) => pace.scan_started(Instant::now()),
            Ok(Msg::Touch) => idle.touch(idle::boottime()),
            Ok(Msg::IdleMinutes(minutes)) => {
                let saved = idle::user_config()
                    .ok_or_else(|| std::io::Error::other("no home directory"))
                    .and_then(|path| idle::save(&path, minutes));
                match saved {
                    Ok(()) => {
                        idle = Idle::new(minutes, idle::boottime());
                        handle.update(|t| t.idle_minutes = minutes);
                    }
                    Err(e) => {
                        Notifier::new().send(
                            0,
                            "Could not save idle timeout",
                            &format!("~/.config/face-auth.toml: {e}"),
                        );
                    }
                }
            }
            Ok(Msg::Update(latest)) => {
                if let Some(tag) = latest.as_ref().filter(|tag| daily().first_notice(tag)) {
                    idle.touch(idle::boottime());
                    Notifier::new().send(
                        0,
                        "vinoAuthFace update available",
                        &format!("Version {tag} is available (installed: {CURRENT})."),
                    );
                }
                handle.update(|t| t.update = latest);
            }
            Ok(Msg::Run(action)) => {
                idle.touch(idle::boottime());
                let (handle, tx, user) = (handle.clone(), tx.clone(), user.clone());
                handle.clone().update(|t| t.busy = Some("Starting…".into()));
                std::thread::spawn(move || {
                    let _ = tx.send(match perform(action, &handle, &Notifier::new(), &user) {
                        After::Stay => Msg::Done,
                        After::Restart => Msg::Restart,
                    });
                });
            }
            Ok(Msg::Done) => {
                idle.touch(idle::boottime());
                let status = Status::read();
                handle.update(|t| t.status = status);
                last_status = Instant::now();
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }

        // Off the event loop: curl can take its full timeout, and the loop
        // also paces the scan icon.
        if Instant::now() >= next_update_check {
            next_update_check = Instant::now() + UPDATE_CHECK_EVERY;
            let remind = FaceAuthConfig::load().is_ok_and(|c| c.update_check());
            let tx = tx.clone();
            std::thread::spawn(move || {
                let current = InstalledFrom::read().version(CURRENT);
                let latest = remind.then(|| daily().look(vino_ui::App::AuthFace, current));
                let _ = tx.send(Msg::Update(latest.flatten()));
            });
        }

        let now = scanning::face_auth_running(proc_root);
        if now != scanning {
            scanning = now;
            handle.update(|t| t.scanning = now);
        }
        // `vinoauthface-auth --enrolled` is itself a scan process, so it only
        // runs from here, between two /proc checks, never alongside one.
        if !scanning && last_status.elapsed() >= STATUS_POLL {
            let enrolled = enrolled();
            handle.update(|t| t.status.enrolled = enrolled);
            last_status = Instant::now();
        }

        // A scan, an action or a status change shows the icon again; so does
        // a busy action that outlasts the delay, until it finishes.
        let (now_state, busy) = handle.update(|t| (t.state(), t.busy.is_some())).unzip();
        if now_state != state || busy == Some(true) {
            state = now_state;
            idle.touch(idle::boottime());
        }
        let hide = idle.hidden(idle::boottime());
        if hide != hidden {
            hidden = hide;
            handle.update(|t| t.hidden = hide);
        }
    }
}
