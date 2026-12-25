//! A placeholder line on the caller's terminal while the camera scans, so
//! `sudo` on a VT or in a terminal emulator doesn't sit silent for a couple of
//! seconds. It is erased when the scan ends, leaving the password prompt (or
//! the command's output) on a clean line.
//!
//! With no terminal (a lock screen, a polkit agent), the line goes to stdout
//! instead, but only when `pam_exec.so stdout` relays it: the caller then shows
//! it as a PAM info message. It can't be erased there; the greeter replaces it
//! with its own prompt when the scan falls through.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt};
use std::path::Path;

const MESSAGE: &str = "Looking for your face...";
/// Carriage return, then erase the whole line.
const CLEAR: &str = "\r\x1b[2K";

/// Held for the length of a scan; erases the placeholder on drop.
pub struct ScanPrompt {
    tty: Option<File>,
}

/// Is stdout the pipe `pam_exec.so stdout` relays to the caller? Without that
/// option `pam_exec` points stdout (and stderr) at /dev/null.
pub fn relayed() -> bool {
    std::fs::metadata("/proc/self/fd/1").is_ok_and(|m| m.file_type().is_fifo())
}

impl ScanPrompt {
    /// Show the placeholder on the caller's terminal (see [`caller_tty`]). With no terminal, one line goes to
    /// `relay` (stdout when `relayed()`); with neither, this is a no-op. A
    /// terminal wins over the relay so `sudo` doesn't print the line twice.
    pub fn show(pam_tty: Option<&str>, uid: u32, relay: Option<&mut dyn Write>) -> Self {
        let tty = caller_tty(pam_tty, uid);
        if tty.is_none() {
            if let Some(out) = relay {
                // Flushed: each line is a PAM message, and a pipe is
                // block-buffered until exit.
                let _ = writeln!(out, "{MESSAGE}");
                let _ = out.flush();
            }
        }
        Self::on(tty)
    }

    fn on(mut tty: Option<File>) -> Self {
        if let Some(t) = tty.as_mut() {
            let _ = write!(t, "{MESSAGE}");
            let _ = t.flush();
        }
        Self { tty }
    }
}

/// The caller's terminal, for reading and writing. `pam_exec` calls `setsid`
/// before running us, so `/dev/tty` normally fails and `PAM_TTY` is what
/// finds it (pinned by `tests::pam_tty_owned_by_the_account_is_opened_blocking`).
pub fn caller_tty(pam_tty: Option<&str>, uid: u32) -> Option<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .ok()
        .or_else(|| pam_tty.and_then(|p| open_pam_tty(p, uid)))
}

fn is_dev_tty_path(p: &Path) -> bool {
    if p.components().any(|c| c.as_os_str() == "..") {
        return false;
    }
    p.parent() == Some(Path::new("/dev/pts"))
        || (p.parent() == Some(Path::new("/dev"))
            && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("tty")))
}

/// `PAM_TTY` is caller supplied, so it is only opened when it names a terminal
/// device, is not a symlink, and belongs to `uid`: the worst a caller can do
/// is have fixed lines printed, and a key read, on their own terminal.
fn open_pam_tty(path: &str, uid: u32) -> Option<File> {
    let p = Path::new(path);
    if !is_dev_tty_path(p) {
        return None;
    }
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOCTTY | libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(p)
        .ok()?;
    let meta = file.metadata().ok()?;
    if !meta.file_type().is_char_device() || meta.uid() != uid {
        return None;
    }
    set_blocking(&file).ok()?;
    Some(file)
}

/// `O_NONBLOCK` is only for the open: with it, waiting for a key returns at once.
fn set_blocking(file: &File) -> std::io::Result<()> {
    let fd = file.as_raw_fd();
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags & !libc::O_NONBLOCK) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

impl Drop for ScanPrompt {
    fn drop(&mut self) {
        if let Some(t) = self.tty.as_mut() {
            let _ = write!(t, "{CLEAR}");
            let _ = t.flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_pty::pty;
    use std::io::Read;

    #[test]
    fn shows_then_erases() {
        let (mut master, slave) = pty();
        drop(ScanPrompt::on(Some(slave)));
        // The message and the clear are two writes, and can arrive in two
        // reads. Read until the clear shows up, with a deadline in case it
        // never does.
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut text = Vec::new();
            let mut buf = [0u8; 128];
            while !text.ends_with(CLEAR.as_bytes()) {
                match master.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => text.extend_from_slice(&buf[..n]),
                }
            }
            let _ = tx.send(text);
        });
        let text = rx.recv_timeout(std::time::Duration::from_secs(5)).expect("clear never arrived");
        let text = String::from_utf8_lossy(&text);
        assert!(text.starts_with(MESSAGE), "{text:?}");
        assert!(text.ends_with(CLEAR), "{text:?}");
    }

    #[test]
    fn pam_tty_outside_dev_is_refused() {
        let uid = unsafe { libc::getuid() };
        assert!(open_pam_tty("/etc/passwd", uid).is_none());
        assert!(open_pam_tty("/dev/pts/../null", uid).is_none());
        assert!(open_pam_tty("/dev/null", uid).is_none());
    }

    #[test]
    fn dev_tty_path_accepts_vts_and_ptys_only() {
        for ok in ["/dev/tty", "/dev/tty1", "/dev/tty63", "/dev/pts/0"] {
            assert!(is_dev_tty_path(Path::new(ok)), "{ok}");
        }
        for bad in [
            "/dev/null",
            "/dev/tty/../null",
            "/dev/pts/..",
            "/dev/pts/0/extra",
            "/dev/tty/foo",
            "/tmp/tty1",
            "/dev/pts",
            "/dev/pts/",
        ] {
            assert!(!is_dev_tty_path(Path::new(bad)), "{bad}");
        }
    }

    #[test]
    fn pam_tty_owned_by_the_account_is_opened_blocking() {
        let (_master, slave) = pty();
        let path = std::fs::read_link(format!("/proc/self/fd/{}", slave.as_raw_fd())).unwrap();
        let path = path.to_str().unwrap();
        let uid = slave.metadata().unwrap().uid();
        let tty = open_pam_tty(path, uid).expect("our own terminal opens");
        let flags = unsafe { libc::fcntl(tty.as_raw_fd(), libc::F_GETFL) };
        assert_eq!(flags & libc::O_NONBLOCK, 0);
        assert_eq!(flags & libc::O_ACCMODE, libc::O_RDWR);
        assert!(open_pam_tty(path, uid + 1).is_none(), "someone else's terminal");
    }

    #[test]
    fn no_terminal_is_a_no_op() {
        drop(ScanPrompt::on(None));
    }

    #[test]
    fn relay_gets_one_flushed_line() {
        // Only meaningful without a controlling terminal, as under PAM.
        if OpenOptions::new().write(true).open("/dev/tty").is_ok() {
            return;
        }
        let mut out = Vec::new();
        drop(ScanPrompt::show(None, 0, Some(&mut out)));
        assert_eq!(out, format!("{MESSAGE}\n").as_bytes());
    }
}
