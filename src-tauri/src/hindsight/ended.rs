//! Whether Loudio was quit the last time, or just stopped.
//!
//! A file says that it runs. Quitting removes it, so one that is still there at
//! the next start was left by a crash, unless the computer was turned off, the
//! person logged out, or an update replaced the program.

use std::{fs, path::Path};

use serde::{Deserialize, Serialize};

pub const FILE: &str = "running.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Running {
    pub pid: u32,
    /// The same from logging in to logging out, at most.
    pub session: String,
    pub version: String,
}

impl Running {
    pub fn now(version: &str) -> Self {
        Self { pid: std::process::id(), session: session(), version: version.into() }
    }
}

/// Says that Loudio runs, and whether it had stopped without being quit.
pub fn begin(dir: &Path, now: &Running) -> bool {
    let path = dir.join(FILE);
    let before = fs::read(&path).ok().and_then(|text| serde_json::from_slice::<Running>(&text).ok());
    let _ = fs::write(&path, serde_json::to_vec(now).unwrap_or_default());
    end_with_a_signal(&path);
    before.is_some_and(|before| {
        let is_same_run_of_things = before.session == now.session && !now.session.is_empty() && before.version == now.version;
        is_same_run_of_things && before.pid != now.pid && !is_running(before.pid)
    })
}

pub fn end(dir: &Path) {
    let _ = fs::remove_file(dir.join(FILE));
}

/// Logging out of Linux ends programs with a signal, which is no crash. All
/// that may be done in here is what is safe at any moment: remove the file.
#[cfg(unix)]
fn end_with_a_signal(path: &Path) {
    use std::{ffi::CString, os::unix::ffi::OsStrExt, sync::OnceLock};

    static PATH: OnceLock<CString> = OnceLock::new();

    extern "C" fn ended(signal: libc::c_int) {
        // SAFETY: `unlink`, `signal` and `raise` may be called in a signal handler, and reading
        // a `OnceLock` that is set takes no lock.
        unsafe {
            if let Some(path) = PATH.get() {
                libc::unlink(path.as_ptr());
            }
            libc::signal(signal, libc::SIG_DFL);
            libc::raise(signal);
        }
    }

    let Ok(path) = CString::new(path.as_os_str().as_bytes()) else { return };
    if PATH.set(path).is_ok() {
        for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
            // SAFETY: the handler above does only what a handler may.
            unsafe {
                // `nohup` asks for a signal to be ignored, and that stays so.
                if libc::signal(signal, ended as extern "C" fn(libc::c_int) as libc::sighandler_t) == libc::SIG_IGN {
                    libc::signal(signal, libc::SIG_IGN);
                }
            }
        }
    }
}

#[cfg(not(unix))]
fn end_with_a_signal(_path: &Path) {}

#[cfg(unix)]
fn is_running(pid: u32) -> bool {
    // SAFETY: signal 0 only asks whether the process is there.
    unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
}

/// Windows lets only one Loudio run.
#[cfg(not(unix))]
fn is_running(_pid: u32) -> bool {
    false
}

#[cfg(target_os = "macos")]
fn session() -> String {
    let mut text = [0u8; 64];
    let mut length = text.len();
    // SAFETY: the name ends with a zero, and `length` is the size of `text`.
    let failed = unsafe { libc::sysctlbyname(c"kern.bootsessionuuid".as_ptr(), text.as_mut_ptr().cast(), &mut length, std::ptr::null_mut(), 0) };
    if failed != 0 {
        return String::new();
    }
    String::from_utf8_lossy(&text[..length]).trim_end_matches('\0').to_string()
}

#[cfg(target_os = "linux")]
fn session() -> String {
    let boot = fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default();
    format!("{} {}", boot.trim(), std::env::var("XDG_SESSION_ID").unwrap_or_default()).trim().to_string()
}

/// The number Windows gives each logon. Shutting down with fast startup keeps
/// Windows' own clock running, so that would not tell.
#[cfg(windows)]
fn session() -> String {
    use windows::Win32::{
        Foundation::{CloseHandle, HANDLE},
        Security::{GetTokenInformation, TokenStatistics, TOKEN_QUERY, TOKEN_STATISTICS},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };

    let mut token = HANDLE::default();
    let mut found = TOKEN_STATISTICS::default();
    let mut length = 0;
    // SAFETY: `found` has the size that is given, and the handle is closed.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return String::new();
        }
        let size = std::mem::size_of::<TOKEN_STATISTICS>() as u32;
        let read = GetTokenInformation(token, TokenStatistics, Some((&raw mut found).cast()), size, &mut length);
        let _ = CloseHandle(token);
        if read.is_err() {
            return String::new();
        }
    }
    format!("{}-{}", found.AuthenticationId.HighPart, found.AuthenticationId.LowPart)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_crash_counts_as_one() {
        let dir = std::env::temp_dir().join(format!("loudio-ended-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let now = Running::now("1.0.0");
        assert!(!now.session.is_empty());
        // No process has this number: the most a system gives is lower.
        let gone = Running { pid: 2_000_000_000, ..now.clone() };
        let left = |by: &Running| fs::write(dir.join(FILE), serde_json::to_vec(by).unwrap()).unwrap();

        assert!(!begin(&dir, &now), "the first start");
        left(&gone);
        assert!(begin(&dir, &now), "a crash");
        left(&Running { session: "another".into(), ..gone.clone() });
        assert!(!begin(&dir, &now), "the computer was turned off");
        left(&Running { version: "0.9.0".into(), ..gone.clone() });
        assert!(!begin(&dir, &now), "an update");
        #[cfg(unix)]
        {
            // SAFETY: an argument-free query.
            left(&Running { pid: unsafe { libc::getppid() } as u32, ..now.clone() });
            assert!(!begin(&dir, &now), "another copy still runs");
        }
        end(&dir);
        assert!(!begin(&dir, &now), "it was quit");
        fs::remove_dir_all(dir).unwrap();
    }
}
