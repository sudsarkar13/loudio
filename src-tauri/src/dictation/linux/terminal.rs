//! Whether a terminal is asking for a password. A terminal tells the desktop
//! nothing about its text, but a program that asks for one first stops the
//! terminal from showing what is typed, and that can be looked up.

use std::{collections::HashMap, fs, os::fd::AsRawFd, os::unix::fs::OpenOptionsExt};

/// What `/proc` says about a process.
struct Process {
    name: String,
    parent: u32,
    /// The number of the terminal it runs in; 0 without one.
    tty: i32,
    /// It is using that terminal now, alone or with the script that started it.
    in_front: bool,
}

/// Reads `/proc/<pid>/stat`. The name comes second, in brackets, and may hold
/// spaces and brackets of its own.
fn read_stat(stat: &str) -> Option<Process> {
    let (start, rest) = stat.rsplit_once(')')?;
    let name = start.split_once('(')?.1.to_string();
    let fields: Vec<i32> =
        rest.split_whitespace().skip(1).take(5).map(str::parse).collect::<Result<_, _>>().ok()?;
    let [parent, group, _session, tty, front_group] = fields[..] else {
        return None;
    };
    Some(Process { name, parent: parent as u32, tty, in_front: group == front_group })
}

fn processes() -> HashMap<u32, Process> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return HashMap::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let pid = entry.file_name().to_str()?.parse().ok()?;
            let stat = fs::read_to_string(entry.path().join("stat")).ok()?;
            Some((pid, read_stat(&stat)?))
        })
        .collect()
}

fn started_by(pid: u32, ancestor: u32, all: &HashMap<u32, Process>) -> bool {
    let mut at = pid;
    while let Some(process) = all.get(&at) {
        if process.parent == ancestor {
            return true;
        }
        at = process.parent;
    }
    false
}

/// Most programs only stop the showing. Ubuntu's `sudo` also reads key by key,
/// to draw its stars, as many programs do that ask for no password, so there
/// the name decides.
fn hides_typing(modes: &libc::termios, program: &str) -> bool {
    let shown = modes.c_lflag & libc::ECHO != 0;
    let by_line = modes.c_lflag & libc::ICANON != 0;
    // Off while `sudo` runs a program in the same terminal.
    let returns = modes.c_iflag & libc::ICRNL != 0;
    !shown && (by_line || (returns && program == "sudo"))
}

fn modes_of(tty: i32) -> Option<libc::termios> {
    // The terminals in a window are /dev/pts/<n>, with major numbers from 136.
    let (major, minor) = (libc::major(tty as u64), libc::minor(tty as u64));
    if !(136..144).contains(&major) {
        return None;
    }
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOCTTY | libc::O_NONBLOCK)
        .open(format!("/dev/pts/{}", (major - 136) * 256 + minor))
        .ok()?;
    let mut modes = std::mem::MaybeUninit::uninit();
    let read = unsafe { libc::tcgetattr(file.as_raw_fd(), modes.as_mut_ptr()) };
    (read == 0).then(|| unsafe { modes.assume_init() })
}

/// Whether a password is being asked for in any tab of the terminal `pid`:
/// which tab is in front is not told.
pub fn asks_password(pid: u32) -> bool {
    let all = processes();
    all.iter().any(|(child, process)| {
        process.tty != 0
            && process.in_front
            && started_by(*child, pid, &all)
            && modes_of(process.tty).is_some_and(|modes| hides_typing(&modes, &process.name))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modes(local: libc::tcflag_t, input: libc::tcflag_t) -> libc::termios {
        let mut modes: libc::termios = unsafe { std::mem::zeroed() };
        modes.c_lflag = local;
        modes.c_iflag = input;
        modes
    }

    #[test]
    fn a_password_prompt_is_told_from_other_programs() {
        assert!(hides_typing(&modes(libc::ICANON, libc::ICRNL), "ssh"));
        assert!(hides_typing(&modes(0, libc::ICRNL), "sudo"));
        // A shell's own line, a program reading keys, and sudo running one.
        assert!(!hides_typing(&modes(0, 0), "bash"));
        assert!(!hides_typing(&modes(0, libc::ICRNL), "less"));
        assert!(!hides_typing(&modes(0, 0), "sudo"));
        assert!(!hides_typing(&modes(libc::ECHO | libc::ICANON, libc::ICRNL), "cat"));
    }

    #[test]
    fn a_process_is_read_whatever_its_name() {
        let process = read_stat("42 (a) b (c) S 7 40 40 34817 40 4194304").unwrap();
        assert_eq!((process.name.as_str(), process.parent, process.tty), ("a) b (c", 7, 34817));
        assert!(process.in_front);
        assert!(!read_stat("42 (x) S 7 42 42 0 -1 0").unwrap().in_front);
    }
}
