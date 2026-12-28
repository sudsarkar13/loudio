//! The helper at work: launchd starts it when Loudio asks, it answers, and it
//! ends when nobody asked for a while.

use std::{
    io::{Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::net::{UnixListener, UnixStream},
    },
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use super::{jobs, jobs::Job, log, setup, trust, VERSION};

const LONGEST_REQUEST: u64 = 200;
const PATIENCE: Duration = Duration::from_secs(5);
const IDLE_MS: i32 = 20_000;
/// An update takes the old Loudio away before it puts the new one there.
const GONE_FOR: Duration = Duration::from_secs(120);

/// All that can be asked. There is no way to say a command or a path.
#[derive(Debug, PartialEq)]
pub enum Request {
    Hello,
    Clean(Vec<Job>),
    Remove,
}

pub fn understood(line: &str) -> Option<Request> {
    let words: Vec<&str> = line.strip_suffix('\n')?.split(' ').collect();
    match words.as_slice() {
        ["hello"] => Some(Request::Hello),
        ["remove"] => Some(Request::Remove),
        ["clean", jobs @ ..] if !jobs.is_empty() && jobs.len() <= jobs::ALL.len() => {
            jobs.iter().map(|id| Job::from_id(id)).collect::<Option<Vec<_>>>().map(Request::Clean)
        }
        _ => None,
    }
}

/// Whom the helper works for, as it was when the password was given.
#[derive(Debug, Clone, PartialEq)]
pub struct Owner {
    pub person: u32,
    /// The folder `Loudio.app`.
    pub app: String,
}

/// One line, and no more time for it than `PATIENCE`, however slowly it comes.
fn read_line(from: &UnixStream) -> Option<String> {
    let until = Instant::now() + PATIENCE;
    let mut line = String::new();
    let mut byte = [0u8; 1];
    let mut reader = from.take(LONGEST_REQUEST);
    loop {
        let left = until.checked_duration_since(Instant::now()).filter(|left| !left.is_zero())?;
        from.set_read_timeout(Some(left)).ok()?;
        if reader.read(&mut byte).ok()? != 1 {
            return None;
        }
        line.push(char::from(byte[0]));
        if byte[0] == b'\n' {
            return Some(line);
        }
    }
}

/// What the caller must say back before it is believed.
pub const SAY: &str = "say:";

/// Whether the caller is the signed program `requirement` names. A program
/// could ask, and then turn itself into Loudio (`exec`) before it is looked at.
/// So one that has the right signature must still answer, and be the same run
/// of the same program after that: Loudio's own code never sends that answer
/// for another.
fn is_itself(caller: &mut UnixStream, requirement: &str) -> bool {
    let Some(before) = trust::token_of(caller).filter(|token| trust::fits(token, requirement)) else { return false };
    let mut word = [0u8; 16];
    // SAFETY: the buffer's own length is given.
    unsafe { libc::arc4random_buf(word.as_mut_ptr().cast(), word.len()) };
    let word: String = word.iter().map(|byte| format!("{byte:02x}")).collect();
    caller.write_all(format!("{SAY}{word}\n").as_bytes()).is_ok()
        && read_line(caller).is_some_and(|said| said.trim_end() == word)
        && trust::token_of(caller) == Some(before)
}

/// A refusal is written down once for each run: many would push out of the log
/// what was deleted.
fn write_refusal(why: &str) {
    static WRITTEN: AtomicBool = AtomicBool::new(false);
    if !WRITTEN.swap(true, Ordering::Relaxed) {
        log::write(why);
    }
}

/// Does each job and says how it went, a line for each.
pub fn clean(jobs: &[Job], person: u32) -> String {
    let mut said = String::new();
    for job in jobs {
        let sum = jobs::clean(*job, person);
        log::write(&format!("cleaned {}: {} files, {} bytes, {} could not be deleted", job.id(), sum.files, sum.bytes, sum.left));
        sum.names.iter().for_each(|name| log::write(&format!("  deleted {name}")));
        if sum.files > sum.names.len() as u64 {
            log::write(&format!("  and {} more", sum.files - sum.names.len() as u64));
        }
        let how = if sum.files == 0 && sum.left > 0 { "failed" } else { "done" };
        said.push_str(&format!("{how}:{}:{}\n", job.id(), sum.bytes));
    }
    said
}

/// Answers one caller. True when it asked the helper to remove itself: that
/// only takes rights away, so any program of the person's may.
fn answer(mut caller: UnixStream, owner: &Owner) -> bool {
    let _ = caller.set_write_timeout(Some(PATIENCE));
    if trust::person_at(&caller) != Some(owner.person) {
        return false;
    }
    let Some(request) = read_line(&caller).as_deref().and_then(understood) else {
        write_refusal("refused: not on the list");
        let _ = caller.write_all(b"refused:unknown\n");
        return false;
    };
    let is_loudio = request != Request::Remove && is_itself(&mut caller, &trust::signed_by_loudio(trust::LOUDIO));
    let said = match &request {
        Request::Remove => "removed\n".to_string(),
        Request::Hello => format!("loudio-admin:{VERSION}:{}\n", if is_loudio { "known" } else { "unknown" }),
        Request::Clean(_) if !is_loudio => {
            write_refusal("refused: a program that is not Loudio asked to clean");
            "refused:caller\n".into()
        }
        Request::Clean(jobs) => clean(jobs, owner.person),
    };
    let _ = caller.write_all(said.as_bytes());
    request == Request::Remove
}

extern "C" {
    fn launch_activate_socket(name: *const libc::c_char, fds: *mut *mut libc::c_int, count: *mut usize) -> libc::c_int;
}

fn socket_from_launchd() -> Option<UnixListener> {
    let (mut fds, mut count) = (std::ptr::null_mut(), 0);
    // SAFETY: launchd hands over the numbers in memory that is ours to free.
    unsafe {
        if launch_activate_socket(c"Loudio".as_ptr(), &mut fds, &mut count) != 0 || count == 0 {
            return None;
        }
        let fd = *fds;
        libc::free(fds.cast());
        Some(UnixListener::from_raw_fd(fd))
    }
}

/// Waits for the next caller. None when nobody came.
fn next_caller(listener: &UnixListener) -> Option<UnixStream> {
    let mut wait = libc::pollfd { fd: listener.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    // SAFETY: one record, which is ours.
    (unsafe { libc::poll(&mut wait, 1, IDLE_MS) } > 0).then(|| listener.accept().ok())?.map(|(caller, _)| caller)
}

/// Until nobody asks. Then, as once a day, it looks whether Loudio is still
/// there, and removes itself when it is not.
pub fn run(owner: &Owner) {
    let Some(listener) = socket_from_launchd() else { return };
    while let Some(caller) = next_caller(&listener) {
        if answer(caller, owner) {
            log::write("Admin mode turned off");
            setup::remove();
            return;
        }
    }
    if setup::is_gone(&owner.app) {
        std::thread::sleep(GONE_FOR);
        if setup::is_gone(&owner.app) {
            log::remove();
            setup::remove();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_on_the_list_is_understood() {
        assert_eq!(understood("hello\n"), Some(Request::Hello));
        assert_eq!(understood("clean logs caches\n"), Some(Request::Clean(vec![Job::Logs, Job::Caches])));
        for other in [
            "", "\n", "hello", "clean\n", "clean /etc\n", "clean logs /etc/passwd\n", "clean logs;rm\n", "clean ../../etc\n", "run ls\n",
            "clean logs caches logs\n", "CLEAN logs\n", "clean  logs\n", "remove /\n", "clean logs\n\n",
        ] {
            assert_eq!(understood(other), None, "{other:?}");
        }
    }

    fn ask(owner: &Owner, line: &[u8]) -> (String, bool) {
        let (mut here, there) = UnixStream::pair().unwrap();
        here.write_all(line).unwrap();
        here.shutdown(std::net::Shutdown::Write).unwrap();
        let removes = answer(there, owner);
        let mut said = String::new();
        here.read_to_string(&mut said).unwrap();
        (said, removes)
    }

    #[test]
    fn another_program_and_another_person_get_nothing() {
        // SAFETY: only reads a number.
        let person = unsafe { libc::getuid() };
        // This test is not signed as Loudio.
        let owner = Owner { person, app: "/x".into() };
        assert_eq!(ask(&owner, b"clean logs\n"), ("refused:caller\n".into(), false));
        assert_eq!(ask(&owner, b"clean /etc\n"), ("refused:unknown\n".into(), false));
        assert_eq!(ask(&owner, &[b'x'; 5000]).1, false);
        assert_eq!(ask(&owner, b"hello\n"), (format!("loudio-admin:{VERSION}:unknown\n"), false));
        assert_eq!(ask(&owner, b"remove\n"), ("removed\n".into(), true));
        let anothers = Owner { person: person + 1, ..owner };
        assert_eq!(ask(&anothers, b"hello\n"), (String::new(), false));
        assert_eq!(ask(&anothers, b"remove\n"), (String::new(), false));
    }

    #[test]
    fn a_slow_caller_does_not_hold_it_up() {
        let (mut here, there) = UnixStream::pair().unwrap();
        let slow = std::thread::spawn(move || while here.write_all(b"x").is_ok() {
            std::thread::sleep(Duration::from_millis(400));
        });
        let start = Instant::now();
        assert_eq!(read_line(&there), None);
        assert!(start.elapsed() < PATIENCE + Duration::from_secs(1));
        drop(there);
        slow.join().unwrap();
    }

    /// Asks, and turns into a program with the right signature: here macOS's `sleep`.
    #[test]
    fn a_program_that_turns_into_the_right_one_is_refused() {
        const SLEEP: &str = "identifier \"com.apple.sleep\" and anchor apple";
        let path = std::env::temp_dir().join(format!("loudio-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        let mut other = std::process::Command::new("/usr/bin/perl")
            .args(["-MIO::Socket::UNIX", "-e", "$^F=255; $s=IO::Socket::UNIX->new(Peer=>$ARGV[0]); syswrite $s,\"clean logs\\n\"; exec '/bin/sleep','20'"])
            .arg(&path)
            .spawn()
            .unwrap();
        let (mut caller, _) = listener.accept().unwrap();
        assert_eq!(read_line(&caller).as_deref(), Some("clean logs\n"));
        // By its signature alone it would be believed.
        let looks_right = (0..50).any(|_| {
            std::thread::sleep(Duration::from_millis(50));
            trust::token_of(&caller).is_some_and(|token| trust::fits(&token, SLEEP))
        });
        let is_believed = is_itself(&mut caller, SLEEP);
        let _ = (other.kill(), other.wait(), std::fs::remove_file(path));
        assert!(looks_right);
        assert!(!is_believed);
    }

    #[test]
    fn the_right_one_is_believed_when_it_answers() {
        let Some(own) = trust::requirement_of(&std::env::current_exe().unwrap()) else { return };
        for honest in [true, false] {
            let (mut here, mut there) = UnixStream::pair().unwrap();
            let says = std::thread::spawn(move || {
                let asked = read_line(&here).unwrap();
                let word = if honest { asked.strip_prefix(SAY).unwrap() } else { "another\n" };
                here.write_all(word.as_bytes()).unwrap();
                here
            });
            assert_eq!(is_itself(&mut there, &own), honest);
            says.join().unwrap();
        }
    }
}
