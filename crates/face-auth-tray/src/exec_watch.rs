//! Waits for a program to be started, with inotify on its file.
//!
//! Running a program opens its file, so a watch on `vinoauthface-auth` wakes
//! the tray when a scan starts, and `/proc` is only read then. The auth binary
//! needs no part in it: nothing root-owned reports to the tray (see
//! `scanning.rs`).

use std::ffi::CString;
use std::fs::File;
use std::io::{self, Read};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::time::Duration;

/// How often the watch is renewed, in case the program was replaced unnoticed.
const RENEW: Duration = Duration::from_secs(30);
/// How soon a program that can't be watched, for example mid-upgrade, is tried again.
const RETRY: Duration = Duration::from_secs(2);

/// The kernel's `struct inotify_event` without its trailing name.
const EVENT_HEADER: usize = 16;
const _: () = assert!(std::mem::size_of::<libc::inotify_event>() == EVENT_HEADER);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Whether starts are being seen. Sent when it changes; false until then.
    Watching(bool),
    /// The program's file was opened, by an exec or by anything reading it.
    Opened,
}

/// Report on `program` until `report` returns false or inotify fails.
pub fn watch(program: &Path, mut report: impl FnMut(Event) -> bool) -> io::Result<()> {
    let mut watch = ExecWatch::new(program)?;
    let mut watching = false;
    loop {
        let armed = watch.arm();
        if armed != watching {
            watching = armed;
            if !report(Event::Watching(armed)) {
                return Ok(());
            }
        }
        match watch.opened_within(if armed { RENEW } else { RETRY }) {
            Ok(true) => {
                if !report(Event::Opened) {
                    return Ok(());
                }
            }
            Ok(false) => {}
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => {
                report(Event::Watching(false));
                return Err(e);
            }
        }
    }
}

struct ExecWatch {
    inotify: File,
    program: CString,
}

impl ExecWatch {
    fn new(program: &Path) -> io::Result<ExecWatch> {
        let program = CString::new(program.as_os_str().as_bytes())?;
        // SAFETY: takes no pointers.
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: a fresh fd that nothing else owns.
        Ok(ExecWatch { inotify: unsafe { File::from_raw_fd(fd) }, program })
    }

    /// Watch whichever file is at the path now. A watch follows the inode, so
    /// an upgrade that replaces the file needs a new one (pinned by
    /// `tests::sees_a_replaced_program_once_rearmed`). Repeating it on the same
    /// file changes nothing.
    fn arm(&self) -> bool {
        let events = libc::IN_OPEN | libc::IN_ATTRIB | libc::IN_DELETE_SELF | libc::IN_MOVE_SELF;
        // SAFETY: `program` is NUL-terminated and outlives the call.
        unsafe { libc::inotify_add_watch(self.inotify.as_raw_fd(), self.program.as_ptr(), events) >= 0 }
    }

    /// Whether the program was opened before `timeout`. False comes early when
    /// the file was replaced or removed, so the caller can `arm` again.
    fn opened_within(&mut self, timeout: Duration) -> io::Result<bool> {
        let mut poll = libc::pollfd { fd: self.inotify.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        // SAFETY: `poll` is one valid pollfd for the whole call.
        match unsafe { libc::poll(&mut poll, 1, timeout.as_millis() as libc::c_int) } {
            -1 => return Err(io::Error::last_os_error()),
            0 => return Ok(false),
            _ => {}
        }
        let mut buf = [0u8; 4096];
        let read = self.inotify.read(&mut buf)?;
        Ok(any_open(&buf[..read]))
    }
}

/// Whether a buffer of `struct inotify_event`s holds an open.
fn any_open(mut buf: &[u8]) -> bool {
    let field = |buf: &[u8], at: usize| u32::from_ne_bytes([buf[at], buf[at + 1], buf[at + 2], buf[at + 3]]);
    while buf.len() >= EVENT_HEADER {
        let mask = field(buf, std::mem::offset_of!(libc::inotify_event, mask));
        let name_len = field(buf, std::mem::offset_of!(libc::inotify_event, len)) as usize;
        if mask & libc::IN_OPEN != 0 {
            return true;
        }
        buf = buf.get(EVENT_HEADER + name_len..).unwrap_or_default();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::process::Command;

    const SOON: Duration = Duration::from_secs(5);
    const BRIEFLY: Duration = Duration::from_millis(50);

    fn program(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("face-auth-exec-watch-{name}-{}", std::process::id()));
        std::fs::write(&path, "old").unwrap();
        path
    }

    #[test]
    fn sees_a_program_run() {
        let program = Path::new("/bin/true");
        let mut watch = ExecWatch::new(program).unwrap();
        assert!(watch.arm());
        assert!(Command::new(program).status().unwrap().success());
        assert!(watch.opened_within(SOON).unwrap());
    }

    #[test]
    fn stays_quiet_while_nothing_runs() {
        let path = program("quiet");
        let mut watch = ExecWatch::new(&path).unwrap();
        assert!(watch.arm());
        assert!(!watch.opened_within(BRIEFLY).unwrap());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn sees_a_replaced_program_once_rearmed() {
        let path = program("replaced");
        let mut watch = ExecWatch::new(&path).unwrap();
        assert!(watch.arm());
        let new = program("replacement");
        std::fs::rename(&new, &path).unwrap();
        assert!(!watch.opened_within(SOON).unwrap());

        assert!(watch.arm());
        while !watch.opened_within(BRIEFLY).unwrap() {
            File::open(&path).unwrap();
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_missing_program_is_not_watched() {
        let path = program("missing");
        std::fs::remove_file(&path).unwrap();
        assert!(!ExecWatch::new(&path).unwrap().arm());
    }

    #[test]
    fn reports_watching_and_then_the_open() {
        let path = program("reports");
        let mut events = Vec::new();
        watch(&path, |event| {
            events.push(event);
            if event == Event::Watching(true) {
                File::open(&path).unwrap();
            }
            event != Event::Opened
        })
        .unwrap();
        assert_eq!(events, [Event::Watching(true), Event::Opened]);
        std::fs::remove_file(path).unwrap();
    }
}
