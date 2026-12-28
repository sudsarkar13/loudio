//! The jobs. Each finds for itself what it may delete, by rules that are only
//! here, so each is harmless whoever asks for it.
//!
//! Others may write in some of these folders. So nothing is ever reached by its
//! path: each folder is opened from the one above it, links are not followed,
//! and a file is deleted by its name in the open folder. A folder swapped for a
//! link meanwhile leads nowhere.

use std::{
    ffi::{CStr, CString},
    io,
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
};

pub const KEEP_DAYS: u64 = 14;
const DAY: i64 = 86_400;
const DEEPEST: usize = 12;
/// The first person's account on a Mac. Those below belong to the system.
const FIRST_PERSON: u32 = 501;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// Rotated system logs and crash reports.
    Logs,
    /// Caches in the system's Library that nothing wrote to for a while. Whether
    /// one was read, macOS does not always write down.
    Caches,
}

pub const ALL: [Job; 2] = [Job::Logs, Job::Caches];

impl Job {
    pub fn id(self) -> &'static str {
        match self {
            Job::Logs => "logs",
            Job::Caches => "caches",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        ALL.into_iter().find(|job| job.id() == id)
    }

    fn folders(self) -> &'static [&'static str] {
        match self {
            Job::Logs => &["/private/var/log", "/Library/Logs"],
            Job::Caches => &["/Library/Caches"],
        }
    }

    /// Whether what is at the top of its folders may be looked at.
    fn may_enter(self, name: &str) -> bool {
        match self {
            Job::Logs => true,
            // macOS looks after its own.
            Job::Caches => !name.starts_with("com.apple.") && !name.starts_with('.') && !["ColorSync", "Desktop Pictures"].contains(&name),
        }
    }

    fn may_delete(self, name: &str, stat: &libc::stat, now: i64) -> bool {
        let last = match self {
            // Rotating a log renames it, which would make it look new.
            Job::Logs => stat.st_mtime,
            Job::Caches => stat.st_mtime.max(stat.st_ctime).max(stat.st_atime),
        };
        now.saturating_sub(last) > KEEP_DAYS as i64 * DAY && (self == Job::Caches || is_old_log(name))
    }
}

/// "wifi.log.2.bz2", "launchd.log.1", "2026.12.14.asl", "Loudio-2026.ips": never
/// a log still written to, who signed in, or the helper's own.
pub fn is_old_log(name: &str) -> bool {
    const KEPT: [&str; 9] = ["wtmp", "btmp", "utmp", "lastlog", "faillog", "audit", "loudio-admin", "BB.", "AUX."];
    const REPORTS: [&str; 7] = ["ips", "crash", "diag", "panic", "spin", "hang", "shutdownstall"];
    if KEPT.iter().any(|start| name.starts_with(start)) {
        return false;
    }
    let Some((before, last)) = name.rsplit_once('.') else { return false };
    let is_number = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
    if last == "asl" {
        let day: Vec<&str> = before.split('.').take(3).collect();
        return day.iter().map(|part| part.len()).eq([4, 2, 2]) && day.iter().all(|part| is_number(part));
    }
    (is_number(last) && last.len() <= 3)
        || ["gz", "bz2", "xz", "old"].contains(&last)
        || REPORTS.contains(&last.to_ascii_lowercase().as_str())
}

/// What a job found, or deleted.
#[derive(Debug, Default, PartialEq)]
pub struct Sum {
    pub files: u64,
    pub bytes: u64,
    /// Files the system would not let go.
    pub left: u64,
    pub names: Vec<String>,
}

/// How many deleted files are named in the log.
const MOST_NAMES: usize = 500;

struct Walk<'a> {
    job: Job,
    person: u32,
    now: i64,
    delete: bool,
    sum: &'a mut Sum,
}

/// What the job would delete. Without rights it sees a little less.
pub fn look(job: Job, person: u32) -> Sum {
    each(job, job.folders(), person, false)
}

pub fn clean(job: Job, person: u32) -> Sum {
    each(job, job.folders(), person, true)
}

fn each(job: Job, folders: &[&str], person: u32, delete: bool) -> Sum {
    let mut sum = Sum::default();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
    for folder in folders {
        let Ok(path) = CString::new(*folder) else { continue };
        if let Ok(open) = open_folder(libc::AT_FDCWD, &path) {
            Walk { job, person, now, delete, sum: &mut sum }.folder(open, folder, 0);
        }
    }
    sum
}

fn open_folder(at: i32, name: &CStr) -> io::Result<OwnedFd> {
    let flags = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK;
    // SAFETY: a valid C string; the number returned is ours alone.
    match unsafe { libc::openat(at, name.as_ptr(), flags) } {
        -1 => Err(io::Error::last_os_error()),
        fd => Ok(unsafe { OwnedFd::from_raw_fd(fd) }),
    }
}

/// The names in an open folder.
fn names_in(folder: &OwnedFd) -> Vec<CString> {
    let Ok(own) = folder.try_clone() else { return Vec::new() };
    let mut names = Vec::new();
    // SAFETY: fdopendir takes the number over, and closedir closes it. Each
    // entry is copied before the next is read.
    unsafe {
        let list = libc::fdopendir(std::os::fd::IntoRawFd::into_raw_fd(own));
        if list.is_null() {
            return names;
        }
        loop {
            let entry = libc::readdir(list);
            if entry.is_null() {
                break;
            }
            let name = CStr::from_ptr((*entry).d_name.as_ptr());
            if name != c"." && name != c".." {
                names.push(name.to_owned());
            }
        }
        libc::closedir(list);
    }
    names
}

fn stat_in(folder: &OwnedFd, name: &CStr) -> Option<libc::stat> {
    // SAFETY: plain numbers, filled in by the call when it succeeds.
    unsafe {
        let mut stat: libc::stat = std::mem::zeroed();
        (libc::fstatat(folder.as_raw_fd(), name.as_ptr(), &mut stat, libc::AT_SYMLINK_NOFOLLOW) == 0).then_some(stat)
    }
}

fn device_of(folder: &OwnedFd) -> Option<libc::dev_t> {
    // SAFETY: as in `stat_in`.
    unsafe {
        let mut stat: libc::stat = std::mem::zeroed();
        (libc::fstat(folder.as_raw_fd(), &mut stat) == 0).then_some(stat.st_dev)
    }
}

impl Walk<'_> {
    fn folder(&mut self, folder: OwnedFd, path: &str, depth: usize) {
        let device = device_of(&folder);
        for name in names_in(&folder) {
            let said = name.to_string_lossy();
            if depth == 0 && !self.job.may_enter(&said) {
                continue;
            }
            let Some(stat) = stat_in(&folder, &name) else { continue };
            let path = format!("{path}/{said}");
            match stat.st_mode & libc::S_IFMT {
                libc::S_IFDIR if depth < DEEPEST => {
                    // Another disk may be mounted there.
                    if let Some(inner) = open_folder(folder.as_raw_fd(), &name).ok().filter(|inner| device_of(inner) == device) {
                        self.folder(inner, &path, depth + 1);
                    }
                }
                libc::S_IFREG => self.file(&folder, &name, &stat, path),
                _ => {}
            }
        }
    }

    fn file(&mut self, folder: &OwnedFd, name: &CStr, stat: &libc::stat, path: String) {
        let is_anothers = stat.st_uid >= FIRST_PERSON && stat.st_uid != self.person;
        if is_anothers || !self.job.may_delete(&name.to_string_lossy(), stat, self.now) {
            return;
        }
        // SAFETY: a name in a folder that is open; a link there would itself go, not what it leads to.
        if self.delete && unsafe { libc::unlinkat(folder.as_raw_fd(), name.as_ptr(), 0) } != 0 {
            self.sum.left += 1;
            return;
        }
        self.sum.files += 1;
        if stat.st_nlink == 1 {
            self.sum.bytes += stat.st_blocks.max(0) as u64 * 512;
        }
        if self.sum.names.len() < MOST_NAMES {
            self.sum.names.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::symlink,
        path::{Path, PathBuf},
        time::{Duration, SystemTime},
    };

    fn me() -> u32 {
        // SAFETY: only reads a number.
        unsafe { libc::getuid() }
    }

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("loudio-helper-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder.canonicalize().unwrap()
    }

    fn old(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "x").unwrap();
        let at = SystemTime::now() - Duration::from_secs(20 * 86_400);
        fs::File::options().write(true).open(path).unwrap().set_modified(at).unwrap();
    }

    fn run(job: Job, folder: &Path, delete: bool) -> Sum {
        each(job, &[folder.to_str().unwrap()], me(), delete)
    }

    #[test]
    fn logs_in_use_sign_ins_and_its_own_log_are_kept() {
        for old in ["wifi.log.2.bz2", "launchd.log.1", "install.log.0.gz", "2026.12.14.asl", "2026.12.21.G80.asl", "App-2026.ips", "x.panic", "a.shutdownStall"] {
            assert!(is_old_log(old), "{old}");
        }
        for kept in ["system.log", "wtmp.1", "audit.log.1", "BB.2027.11.30.G80.asl", "loudio-admin.log.1", "StoreData", "notes.asl", "x.2026", "Install.log", "lastlog.gz"] {
            assert!(!is_old_log(kept), "{kept}");
        }
    }

    #[test]
    fn only_old_logs_go_and_only_when_told_to() {
        let root = folder("logs");
        old(&root.join("deep/er/app.log.1"));
        old(&root.join("app.log"));
        fs::write(root.join("new.log.1"), "x").unwrap();
        assert_eq!(run(Job::Logs, &root, false).files, 1);
        assert!(root.join("deep/er/app.log.1").exists());
        let sum = run(Job::Logs, &root, true);
        assert_eq!((sum.files, sum.left), (1, 0));
        assert!(sum.names[0].ends_with("/deep/er/app.log.1"));
        assert!(!root.join("deep/er/app.log.1").exists() && root.join("app.log").exists() && root.join("new.log.1").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn links_lead_nowhere() {
        let (root, outside) = (folder("links"), folder("outside"));
        old(&outside.join("precious.log.1"));
        symlink(&outside, root.join("folder")).unwrap();
        symlink(outside.join("precious.log.1"), root.join("file.log.1")).unwrap();
        assert_eq!(run(Job::Logs, &root, true), Sum::default());
        // The folder itself swapped for a link.
        let swapped = root.join("swapped");
        symlink(&outside, &swapped).unwrap();
        assert_eq!(run(Job::Logs, &swapped, true), Sum::default());
        assert!(outside.join("precious.log.1").exists());
        let _ = (fs::remove_dir_all(root), fs::remove_dir_all(outside));
    }

    #[test]
    fn another_persons_files_stay() {
        let root = folder("others");
        old(&root.join("app.log.1"));
        let sum = each(Job::Logs, &[root.to_str().unwrap()], me() + 1, true);
        // The one running the tests may be the system itself, on a build machine.
        assert_eq!(sum.files, u64::from(me() < FIRST_PERSON));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_cache_just_put_there_stays_and_apples_are_not_entered() {
        let root = folder("caches");
        // Old by its own date, but only now put there.
        old(&root.join("maker/file"));
        assert_eq!(run(Job::Caches, &root, true), Sum::default());
        for apples in ["com.apple.iconservices.store", ".hidden", "ColorSync"] {
            assert!(!Job::Caches.may_enter(apples), "{apples}");
        }
        assert!(Job::Caches.may_enter("com.maker.app"));
        // SAFETY: plain numbers.
        let mut stat: libc::stat = unsafe { std::mem::zeroed() };
        assert!(Job::Caches.may_delete("file", &stat, 15 * DAY));
        stat.st_atime = 2 * DAY;
        assert!(!Job::Caches.may_delete("file", &stat, 15 * DAY));
        let _ = fs::remove_dir_all(root);
    }

    /// What this Mac has: `cargo test shows_what_the_helper_would_clean -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn shows_what_the_helper_would_clean() {
        for job in ALL {
            let sum = look(job, me());
            println!("{}: {} files, {:.1} MB\n{}\n", job.id(), sum.files, sum.bytes as f64 / 1e6, sum.names.join("\n"));
        }
    }
}
