//! Whether a face scan is running, seen passively in `/proc`.
//!
//! `vinoauthface-auth` never reports to the tray. The old GNOME indicator had root
//! write a status file into `/run/user/<uid>` and follow a planted symlink;
//! looking for the process instead means nothing root-owned writes anywhere
//! the user controls.

use std::path::Path;
use std::time::{Duration, Instant};

/// How often `/proc` is checked while a scan runs or may be starting.
const WHILE_SCANNING: Duration = Duration::from_millis(200);
/// How often it is checked when `vinoauthface-auth` can't be watched.
const UNWATCHED: Duration = Duration::from_secs(2);
/// How often the tray wakes with nothing to do, for its slower checks.
const WATCHED: Duration = Duration::from_secs(30);
/// The file is opened shortly before the kernel sets the new `comm`.
const STARTING: Duration = Duration::from_millis(500);

/// How long the tray can sleep before it next checks `/proc`.
#[derive(Debug, Default)]
pub struct Pace {
    /// Starts are reported, so nothing needs polling for.
    pub watching: bool,
    started: Option<Instant>,
}

impl Pace {
    /// `vinoauthface-auth` may have just been started.
    pub fn scan_started(&mut self, now: Instant) {
        self.started = Some(now);
    }

    pub fn next_check(&self, scanning: bool, now: Instant) -> Duration {
        let starting = self.started.is_some_and(|at| now.saturating_duration_since(at) < STARTING);
        if scanning || starting {
            WHILE_SCANNING
        } else if self.watching {
            WATCHED
        } else {
            UNWATCHED
        }
    }
}

/// The kernel truncates `comm` to 15 bytes, so `vinoauthface-auth` reads back
/// as this.
const COMM: &str = "vinoauthface-au";

/// Is any process under `proc_root` named `vinoauthface-auth`?
///
/// `comm` is world-readable, so this sees the root scan behind `sudo` or a
/// polkit prompt. With `/proc` mounted `hidepid=1|2` other users' processes
/// are invisible: that reads as "not scanning", never as an error.
pub fn face_auth_running(proc_root: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(proc_root) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let is_pid = entry.file_name().to_str().is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()));
        is_pid
            && std::fs::read_to_string(entry.path().join("comm"))
                .is_ok_and(|comm| comm.trim_end_matches('\n') == COMM)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fake_proc(name: &str, processes: &[(&str, Option<&str>)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("face-auth-tray-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (entry, comm) in processes {
            let dir = root.join(entry);
            std::fs::create_dir_all(&dir).unwrap();
            if let Some(comm) = comm {
                std::fs::write(dir.join("comm"), comm).unwrap();
            }
        }
        root
    }

    #[test]
    fn a_watched_idle_tray_sleeps_and_an_unwatched_one_polls() {
        let now = Instant::now();
        assert_eq!(Pace { watching: true, started: None }.next_check(false, now), WATCHED);
        assert_eq!(Pace::default().next_check(false, now), UNWATCHED);
    }

    #[test]
    fn a_running_scan_is_checked_often_until_it_ends() {
        let pace = Pace { watching: true, started: None };
        assert_eq!(pace.next_check(true, Instant::now()), WHILE_SCANNING);
    }

    #[test]
    fn a_start_is_checked_often_only_until_it_should_have_appeared() {
        let start = Instant::now();
        let mut pace = Pace { watching: true, started: None };
        pace.scan_started(start);
        assert_eq!(pace.next_check(false, start), WHILE_SCANNING);
        assert_eq!(pace.next_check(false, start + STARTING), WATCHED);
    }

    #[test]
    fn finds_a_running_scan() {
        let root = fake_proc("present", &[("1", Some("systemd\n")), ("4242", Some("vinoauthface-au\n"))]);
        assert!(face_auth_running(&root));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn nothing_running_and_no_proc_are_both_idle() {
        let root = fake_proc("absent", &[("1", Some("systemd\n")), ("77", Some("sudo\n"))]);
        assert!(!face_auth_running(&root));
        assert!(!face_auth_running(&root.join("missing")));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn skips_unreadable_entries_and_near_misses() {
        let root = fake_proc(
            "near",
            &[
                // Exited between readdir and read.
                ("10", None),
                // comm is truncated to 15 bytes.
                ("11", Some("vinoauthface-tr\n")),
                ("12", Some("vinoauthface-he\n")),
                ("13", Some("vinoauthface\n")),
                // Not a process directory.
                ("self", Some("vinoauthface-au\n")),
            ],
        );
        assert!(!face_auth_running(&root));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_comm_without_its_trailing_newline_still_matches() {
        let root = fake_proc("bare", &[("9", Some("vinoauthface-au"))]);
        assert!(face_auth_running(&root));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
