//! Chat closes a program the person names. Loudio lists the programs that use
//! the most memory or processor, numbered; the model picks numbers and the
//! card says what closes. A program is first asked to close, as when its
//! window is closed, so it can ask to save; one that stays open is offered a
//! separate Force quit card, which says unsaved work is lost. The system's
//! own programs, shells, other people's programs and Loudio are never listed.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};

pub const TOOL: &str = "stop_program";
const MOST_BY_MEMORY: usize = 8;
const MOST_BY_PROCESSOR: usize = 3;
/// How long a program is given to close after it is asked.
const WAIT: Duration = Duration::from_secs(10);

/// One process of a program, as listed: the number alone could be given to a
/// later process, the start time cannot.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Proc {
    pub pid: u32,
    pub start: String,
}

/// A process as read now.
#[derive(Debug, Clone)]
struct Running {
    pid: u32,
    parent: u32,
    name: String,
    memory: u64,
    /// Share of the whole processor, all cores together.
    cpu: f64,
    start: String,
    path: Option<PathBuf>,
    own_user: bool,
}

/// A program that may be closed: its processes together.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub name: String,
    pub procs: Vec<Proc>,
    /// Those whose parent is not of the program: asked to close, the rest follow.
    pub leaders: Vec<Proc>,
    pub memory: u64,
}

/// What the system needs to keep running, by name or the start of it.
const KEPT_NAMES: [&str; 34] = [
    "loudio", "gjs", "bash", "zsh", "fish", "sh", "dash", "tmux", "screen", "sudo", "ssh", "sshd", "ssh-agent", "gpg-agent", "login",
    "kernel_task", "launchd", "windowserver", "loginwindow", "dock", "finder", "systemuiserver", "controlcenter", "explorer",
    "dwm", "csrss", "winlogon", "lsass", "services", "smss", "wininit", "svchost", "xwayland", "xorg",
];
const KEPT_STARTS: [&str; 22] = [
    "systemd", "gnome-shell", "gnome-session", "gsd-", "gdm", "dbus", "pipewire", "wireplumber", "pulseaudio", "at-spi", "ibus",
    "xdg-", "gvfs", "polkit", "kwin", "plasma", "kded", "kglobalaccel", "mutter", "evolution-", "tracker-", "com.apple.",
];
/// Apps that come with a Mac and are the person's to close, such as TextEdit.
const MAC_APPS: [&str; 2] = ["/System/Applications/", "/System/Cryptexes/App/System/Applications/"];
const KEPT_FOLDERS: [&str; 7] = ["/usr/libexec/", "/usr/lib/systemd/", "/usr/lib/xorg/", "/usr/sbin/", "/sbin/", "/System/", "/Library/Apple/"];

fn is_kept(name: &str, path: Option<&Path>) -> bool {
    let name = name.to_lowercase();
    let name = name.trim_end_matches(".exe");
    if KEPT_NAMES.contains(&name) || KEPT_STARTS.iter().any(|start| name.starts_with(start)) {
        return true;
    }
    let Some(path) = path else { return true };
    let path = path.to_string_lossy();
    if KEPT_FOLDERS.iter().any(|folder| path.starts_with(folder)) && !MAC_APPS.iter().any(|folder| path.starts_with(folder)) {
        return true;
    }
    // Windows' own programs live in its own folder.
    std::env::var("SystemRoot").is_ok_and(|root| path.to_lowercase().starts_with(&format!("{}\\", root.to_lowercase())))
}

/// Loudio and what it started, such as its model.
fn own_tree(running: &[Running]) -> HashSet<u32> {
    let mut own = HashSet::from([std::process::id()]);
    loop {
        let before = own.len();
        let more: Vec<u32> = running.iter().filter(|process| own.contains(&process.parent)).map(|process| process.pid).collect();
        own.extend(more);
        if own.len() == before {
            return own;
        }
    }
}

/// The programs that may be closed, from processes as read, each with its share
/// of the processor: the person's own, not the system's, not Loudio's.
fn together(running: Vec<Running>) -> Vec<(Found, f64)> {
    let own = own_tree(&running);
    let mut programs: HashMap<String, Vec<Running>> = HashMap::new();
    for process in running.into_iter().filter(|process| process.own_user && !own.contains(&process.pid) && !is_kept(&process.name, process.path.as_deref())) {
        programs.entry(process.name.trim_end_matches(".exe").to_string()).or_default().push(process);
    }
    programs
        .into_iter()
        .map(|(name, processes)| {
            let pids: HashSet<u32> = processes.iter().map(|process| process.pid).collect();
            let proc = |process: &Running| Proc { pid: process.pid, start: process.start.clone() };
            let program = Found {
                name,
                procs: processes.iter().map(proc).collect(),
                leaders: processes.iter().filter(|process| !pids.contains(&process.parent)).map(proc).collect(),
                memory: processes.iter().map(|process| process.memory).sum(),
            };
            (program, processes.iter().map(|process| process.cpu).sum())
        })
        .collect()
}

/// The programs to offer: those using the most memory or processor.
fn pick(running: Vec<Running>) -> Vec<Found> {
    let mut found = together(running);
    found.sort_by_key(|(program, _)| std::cmp::Reverse(program.memory));
    let mut chosen: Vec<Found> = found.iter().take(MOST_BY_MEMORY).map(|(program, _)| program.clone()).collect();
    found.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (program, cpu) in found.into_iter().take(MOST_BY_PROCESSOR) {
        if cpu >= 5.0 && !chosen.iter().any(|was| was.name == program.name) {
            chosen.push(program);
        }
    }
    chosen.sort_by_key(|program| std::cmp::Reverse(program.memory));
    chosen
}

/// The programs that may be closed now. Takes a moment: the processor is
/// measured over 0.8 s.
pub fn find() -> Vec<Found> {
    pick(running())
}

/// Words in a program's name that say too little to know it by.
const COMMON_WORDS: [&str; 10] = ["google", "microsoft", "visual", "studio", "code", "adobe", "apple", "desktop", "helper", "the"];

/// Whether `text` names the program: in full, or by a word of its own, as
/// "chrome" does Google Chrome.
fn is_named(name: &str, text: &str) -> bool {
    let words = |text: &str| -> Vec<String> {
        text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_string).collect()
    };
    let (name, text) = (words(name), words(text));
    let in_full = !name.is_empty() && text.windows(name.len()).any(|part| part == name);
    in_full || name.iter().any(|word| word.len() >= 4 && !COMMON_WORDS.contains(&word.as_str()) && text.contains(word))
}

/// The programs a message names, however little they use: the list holds only
/// the biggest, and "close TextEdit" is as plain as "close Chrome".
pub fn find_named(text: &str) -> Vec<Found> {
    together(running()).into_iter().map(|(program, _)| program).filter(|program| is_named(&program.name, text)).collect()
}

/// The processes of a listed program still running as listed, still the
/// person's own and not the system's.
pub fn alive(procs: &[Proc]) -> Vec<Proc> {
    procs
        .iter()
        .filter(|proc| read_one(proc.pid).is_some_and(|now| now.start == proc.start && now.own_user && !is_kept(&now.name, now.path.as_deref())))
        .cloned()
        .collect()
}

fn wait_for_end(procs: &[Proc], most: Duration) -> Vec<Proc> {
    let until = Instant::now() + most;
    loop {
        let left = alive(procs);
        if left.is_empty() || Instant::now() >= until {
            return left;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// Said where a listed program is gone: opened again, it is another one, which
/// the person has not allowed.
const HAD_ENDED: &str = "the one listed had already ended, so nothing was closed";

/// Asks a program to close and waits for it. Returns what is still open.
pub fn close(program: &Found) -> anyhow::Result<Vec<Proc>> {
    close_within(program, WAIT)
}

fn close_within(program: &Found, wait: Duration) -> anyhow::Result<Vec<Proc>> {
    let leaders = alive(&program.leaders);
    if leaders.is_empty() {
        return Err(anyhow::anyhow!(HAD_ENDED));
    }
    ask_to_close(&leaders, &alive(&program.procs))?;
    Ok(wait_for_end(&leaders, wait))
}

/// Ends every process of a program at once. Returns what is still running.
pub fn force(procs: &[Proc]) -> anyhow::Result<Vec<Proc>> {
    let left = alive(procs);
    if left.is_empty() {
        return Err(anyhow::anyhow!(HAD_ENDED));
    }
    for proc in &left {
        end_now(proc.pid);
    }
    Ok(wait_for_end(&left, Duration::from_secs(3)))
}

// --- Each system ---------------------------------------------------------------------

/// One process read again at Allow.
struct One {
    start: String,
    name: String,
    path: Option<PathBuf>,
    own_user: bool,
}

#[cfg(target_os = "linux")]
fn running() -> Vec<Running> {
    use super::computer::linux_processes;
    use std::os::unix::fs::MetadataExt;
    let first: HashMap<u32, u64> = linux_processes().map(|(pid, stat, _)| (pid, stat.ticks)).collect();
    let started = Instant::now();
    std::thread::sleep(Duration::from_millis(800));
    // SAFETY: plain queries of the system's constants and of this process's user.
    let (page, tick, user) = unsafe { (libc::sysconf(libc::_SC_PAGESIZE) as u64, libc::sysconf(libc::_SC_CLK_TCK) as f64, libc::getuid()) };
    let cores = std::thread::available_parallelism().map_or(1, |cores| cores.get()) as f64;
    let spent = started.elapsed().as_secs_f64() * tick * cores;
    linux_processes()
        .filter_map(|(pid, stat, name)| {
            let meta = std::fs::metadata(format!("/proc/{pid}")).ok()?;
            Some(Running {
                pid,
                parent: stat.parent,
                name,
                memory: stat.pages * page,
                cpu: first.get(&pid).map_or(0.0, |&then| stat.ticks.saturating_sub(then) as f64 / spent * 100.0),
                start: stat.start.to_string(),
                path: std::fs::read_link(format!("/proc/{pid}/exe")).ok(),
                own_user: meta.uid() == user,
            })
        })
        .collect()
}

#[cfg(target_os = "linux")]
fn read_one(pid: u32) -> Option<One> {
    use std::os::unix::fs::MetadataExt;
    let stat = super::computer::parse_stat(&std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)?;
    let meta = std::fs::metadata(format!("/proc/{pid}")).ok()?;
    // SAFETY: a plain query of this process's user.
    let user = unsafe { libc::getuid() };
    Some(One {
        start: stat.start.to_string(),
        name: std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?.trim().to_string(),
        path: std::fs::read_link(format!("/proc/{pid}/exe")).ok(),
        own_user: meta.uid() == user,
    })
}

#[cfg(target_os = "macos")]
fn running() -> Vec<Running> {
    // SAFETY: a plain query of this process's user.
    let user = unsafe { libc::getuid() };
    let cores = std::thread::available_parallelism().map_or(1, |cores| cores.get()) as f64;
    super::computer::output("ps", &["-axo", "pid=,ppid=,uid=,rss=,%cpu=,lstart=,comm="])
        .unwrap_or_default()
        .lines()
        .filter_map(|line| parse_ps_line(line, user, cores))
        .map(|program| Running { memory: super::computer::mac_memory(program.pid).unwrap_or(program.memory), ..program })
        .collect()
}

/// A line of `ps -axo pid=,ppid=,uid=,rss=,%cpu=,lstart=,comm=`: the start is
/// five words, such as "Sun Dec 21 10:04:12 2026", and the path may hold spaces.
#[cfg(any(target_os = "macos", test))]
fn parse_ps_line(line: &str, user: u32, cores: f64) -> Option<Running> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    if fields.len() < 11 {
        return None;
    }
    let path = fields[10..].join(" ");
    Some(Running {
        pid: fields[0].parse().ok()?,
        parent: fields[1].parse().ok()?,
        own_user: fields[2].parse::<u32>().ok()? == user,
        memory: fields[3].parse::<u64>().ok()? * 1024,
        cpu: fields[4].parse::<f64>().ok()? / cores,
        start: fields[5..10].join(" "),
        name: super::computer::program_of(&path)?,
        path: Some(PathBuf::from(path)),
    })
}

#[cfg(target_os = "macos")]
fn read_one(pid: u32) -> Option<One> {
    // SAFETY: a plain query of this process's user.
    let user = unsafe { libc::getuid() };
    let line = super::computer::output("ps", &["-o", "pid=,ppid=,uid=,rss=,%cpu=,lstart=,comm=", "-p", &pid.to_string()])?;
    let found = parse_ps_line(line.lines().next()?, user, 1.0)?;
    Some(One { start: found.start, name: found.name, path: found.path, own_user: found.own_user })
}

#[cfg(target_os = "windows")]
fn running() -> Vec<Running> {
    use super::computer::{windows_processes, windows_usage};
    let listed = windows_processes();
    let first: HashMap<u32, u64> = listed.iter().filter_map(|(pid, _, _)| Some((*pid, windows_usage(*pid)?.0))).collect();
    let started = Instant::now();
    std::thread::sleep(Duration::from_millis(800));
    let cores = std::thread::available_parallelism().map_or(1, |cores| cores.get()) as f64;
    let spent = started.elapsed().as_secs_f64() * 10_000_000.0 * cores;
    listed
        .into_iter()
        .filter_map(|(pid, parent, name)| {
            let (start, path) = windows_info(pid)?;
            let (time, memory) = windows_usage(pid).unwrap_or((0, 0));
            Some(Running {
                pid,
                parent,
                name,
                memory,
                cpu: first.get(&pid).map_or(0.0, |&then| time.saturating_sub(then) as f64 / spent * 100.0),
                start,
                path,
                // Windows does not let a program of this user close another person's.
                own_user: true,
            })
        })
        .collect()
}

#[cfg(target_os = "windows")]
fn read_one(pid: u32) -> Option<One> {
    let (start, path) = windows_info(pid)?;
    let name = path.as_ref()?.file_name()?.to_string_lossy().into_owned();
    Some(One { start, name, path, own_user: true })
}

/// When a process started, and its file, where Windows lets this user look.
#[cfg(target_os = "windows")]
fn windows_info(pid: u32) -> Option<(String, Option<PathBuf>)> {
    use windows::{
        core::PWSTR,
        Win32::{
            Foundation::{CloseHandle, FILETIME},
            System::Threading::{GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION},
        },
    };
    // SAFETY: the handle is closed after use; the buffer's length is passed with it.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut created, mut ended, mut kernel, mut user) =
            (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let timed = GetProcessTimes(process, &mut created, &mut ended, &mut kernel, &mut user).is_ok();
        let mut buffer = [0u16; 1024];
        let mut length = buffer.len() as u32;
        let named = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut length).is_ok();
        let _ = CloseHandle(process);
        let path = named.then(|| PathBuf::from(String::from_utf16_lossy(&buffer[..length as usize])));
        timed.then(|| ((u64::from(created.dwHighDateTime) << 32 | u64::from(created.dwLowDateTime)).to_string(), path))
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn ask_to_close(leaders: &[Proc], _all: &[Proc]) -> anyhow::Result<()> {
    for proc in leaders {
        #[cfg(target_os = "macos")]
        if quit_app(proc.pid) {
            continue;
        }
        // SAFETY: a signal to a process checked a moment ago to be the one listed.
        unsafe { libc::kill(proc.pid as i32, libc::SIGTERM) };
    }
    Ok(())
}

/// Whether each of these can ask to save before it closes: a Mac app, or a
/// Windows program, which is asked through its windows. Linux ends a program
/// with a signal, which few answer with a question.
pub fn can_ask_to_save(leaders: &[Proc]) -> bool {
    #[cfg(target_os = "macos")]
    return !leaders.is_empty() && leaders.iter().all(|proc| mac_app(proc.pid).is_some());
    #[cfg(not(target_os = "macos"))]
    return cfg!(windows) && !leaders.is_empty();
}

#[cfg(target_os = "macos")]
#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const std::ffi::c_char) -> *const std::ffi::c_void;
    fn sel_registerName(name: *const std::ffi::c_char) -> *const std::ffi::c_void;
    fn objc_msgSend();
}

/// The running Mac app of a process, or `None` for one that is not an app.
#[cfg(target_os = "macos")]
fn mac_app(pid: u32) -> Option<*const std::ffi::c_void> {
    // SAFETY: `+[NSRunningApplication runningApplicationWithProcessIdentifier:]`
    // takes a pid_t and gives an object or nil.
    unsafe {
        let class = objc_getClass(c"NSRunningApplication".as_ptr());
        if class.is_null() {
            return None;
        }
        let find: extern "C" fn(*const std::ffi::c_void, *const std::ffi::c_void, i32) -> *const std::ffi::c_void =
            std::mem::transmute(objc_msgSend as *const ());
        let app = find(class, sel_registerName(c"runningApplicationWithProcessIdentifier:".as_ptr()), pid as i32);
        (!app.is_null()).then_some(app)
    }
}

/// Asks a Mac app to quit as the Dock's Quit does, so it can ask to save.
/// False for a process that is not an app.
#[cfg(target_os = "macos")]
fn quit_app(pid: u32) -> bool {
    let Some(app) = mac_app(pid) else { return false };
    // SAFETY: `-[NSRunningApplication terminate]` takes nothing and gives a BOOL.
    unsafe {
        let terminate: extern "C" fn(*const std::ffi::c_void, *const std::ffi::c_void) -> bool =
            std::mem::transmute(objc_msgSend as *const ());
        terminate(app, sel_registerName(c"terminate".as_ptr()))
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn end_now(pid: u32) {
    // SAFETY: a signal to a process checked a moment ago to be the one listed.
    unsafe { libc::kill(pid as i32, libc::SIGKILL) };
}

/// Windows: each window of the program is asked to close, as its close button does.
#[cfg(target_os = "windows")]
fn ask_to_close(_leaders: &[Proc], all: &[Proc]) -> anyhow::Result<()> {
    use windows::{
        core::BOOL,
        Win32::{
            Foundation::{HWND, LPARAM, WPARAM},
            UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE},
        },
    };
    struct Search {
        pids: Vec<u32>,
        windows: Vec<isize>,
    }
    unsafe extern "system" fn each(window: HWND, search: LPARAM) -> BOOL {
        // SAFETY: the search passed below, alive until EnumWindows returns.
        let search = &mut *(search.0 as *mut Search);
        let mut pid = 0;
        GetWindowThreadProcessId(window, Some(&mut pid));
        if search.pids.contains(&pid) && IsWindowVisible(window).as_bool() {
            search.windows.push(window.0 as isize);
        }
        BOOL(1)
    }
    let mut search = Search { pids: all.iter().map(|proc| proc.pid).collect(), windows: Vec::new() };
    // SAFETY: the callback only reads windows and writes to the search it is given.
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut search as *mut Search as isize));
        if search.windows.is_empty() {
            return Err(anyhow::anyhow!("it has no window to close; it can only be forced"));
        }
        for window in search.windows {
            let _ = PostMessageW(Some(HWND(window as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn end_now(pid: u32) {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE},
    };
    // SAFETY: the handle is closed after use.
    unsafe {
        if let Ok(process) = OpenProcess(PROCESS_TERMINATE, false, pid) {
            let _ = TerminateProcess(process, 1);
            let _ = CloseHandle(process);
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn running() -> Vec<Running> {
    Vec::new()
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn read_one(_: u32) -> Option<One> {
    None
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn ask_to_close(_: &[Proc], _: &[Proc]) -> anyhow::Result<()> {
    Err(anyhow::anyhow!("programs cannot be closed on this system"))
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn end_now(_: u32) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(pid: u32, parent: u32, name: &str, memory: u64, cpu: f64) -> Running {
        Running {
            pid,
            parent,
            name: name.into(),
            memory,
            cpu,
            start: format!("{pid}0"),
            path: Some(PathBuf::from(format!("/opt/{name}/{name}"))),
            own_user: true,
        }
    }

    /// What this computer would offer to close: `cargo test shows_what_can_be_closed -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn shows_what_can_be_closed() {
        for program in find() {
            println!("{}: {} processes, {} MB, asked: {:?}", program.name, program.procs.len(), program.memory / 1_000_000, program.leaders.iter().map(|proc| proc.pid).collect::<Vec<_>>());
        }
    }

    #[test]
    fn the_systems_programs_and_loudio_are_never_offered() {
        let own = std::process::id();
        let mut running = vec![
            process(10, 1, "firefox", 900, 1.0),
            process(11, 10, "firefox", 400, 0.0),
            process(20, 1, "gnome-shell", 2_000, 3.0),
            process(30, 1, "bash", 10, 0.0),
            process(40, own, "llama-server", 3_000, 50.0),
            process(50, 1, "spinner", 5, 90.0),
            process(55, 1, "gjs", 600, 0.0),
            process(60, 1, "other", 800, 0.0),
        ];
        running[7].own_user = false;
        let mut daemon = process(70, 1, "helper", 700, 0.0);
        daemon.path = Some(PathBuf::from("/usr/libexec/helper"));
        running.push(daemon);
        let found = pick(running);
        let names: Vec<&str> = found.iter().map(|program| program.name.as_str()).collect();
        assert_eq!(names, ["firefox", "spinner"]);
        // The browser's processes go together; only the first is asked to close.
        assert_eq!((found[0].procs.len(), found[0].memory), (2, 1_300));
        assert_eq!(found[0].leaders, [Proc { pid: 10, start: "100".into() }]);
    }

    #[test]
    fn a_mac_process_line_is_read_with_its_start() {
        let line = "  412     1   501  204800  12.0 Sun Dec 21 10:04:12 2026     /Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
        let read = parse_ps_line(line, 501, 8.0).unwrap();
        assert_eq!((read.pid, read.parent, read.own_user, read.memory), (412, 1, true, 204_800 * 1024));
        assert_eq!(read.start, "Sun Dec 21 10:04:12 2026");
        assert_eq!(read.name, "Google Chrome");
        assert!((read.cpu - 1.5).abs() < 1e-9);
        assert!(!parse_ps_line(line, 0, 8.0).unwrap().own_user);
    }

    #[test]
    fn a_mac_app_and_its_helpers_are_one_program() {
        let program = crate::work::computer::program_of;
        let helper = "/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Framework.framework/Helpers/Google Chrome Helper (Renderer).app/Contents/MacOS/Google Chrome Helper (Renderer)";
        assert_eq!(program(helper).as_deref(), Some("Google Chrome"));
        assert_eq!(program("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome").as_deref(), Some("Google Chrome"));
        assert_eq!(program("/opt/homebrew/bin/node").as_deref(), Some("node"));
    }

    #[test]
    fn a_program_is_known_by_its_name_or_a_word_of_its_own() {
        for (name, text) in [("TextEdit", "Close TextEdit"), ("Google Chrome", "please quit chrome"), ("Visual Studio Code", "close visual studio code"), ("zoom.us", "quit Zoom")] {
            assert!(is_named(name, text), "{name}: {text}");
        }
        for (name, text) in [("Visual Studio Code", "close the code block"), ("Google Chrome", "close my google account"), ("Preview", "close the door")] {
            assert!(!is_named(name, text), "{name}: {text}");
        }
    }

    #[test]
    fn apples_own_apps_may_be_closed_but_not_the_system() {
        let kept = |name: &str, path: &str| is_kept(name, Some(Path::new(path)));
        assert!(!kept("TextEdit", "/System/Applications/TextEdit.app/Contents/MacOS/TextEdit"));
        assert!(kept("Finder", "/System/Library/CoreServices/Finder.app/Contents/MacOS/Finder"));
        assert!(kept("Dock", "/System/Library/CoreServices/Dock.app/Contents/MacOS/Dock"));
        assert!(kept("Loudio", "/Applications/Loudio.app/Contents/MacOS/loudio"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_program_asked_to_close_closes_and_a_stubborn_one_is_forced() {
        // Each is waited for at once, so an ended one does not linger.
        let start = |command: &str| {
            let mut child = std::process::Command::new("sh").args(["-c", command]).spawn().unwrap();
            let pid = child.id();
            std::thread::spawn(move || child.wait());
            pid
        };
        let polite = start("exec sleep 30");
        // An ignored signal stays ignored after exec.
        let stubborn = start("trap '' TERM; exec sleep 30");
        std::thread::sleep(Duration::from_millis(300));
        let listed = |pid: u32| {
            let proc = Proc { pid, start: read_one(pid).unwrap().start };
            Found { name: "sleep".into(), procs: vec![proc.clone()], leaders: vec![proc], memory: 1 }
        };
        let (polite, stubborn) = (listed(polite), listed(stubborn));
        assert!(close_within(&polite, Duration::from_secs(2)).unwrap().is_empty());
        assert_eq!(close_within(&stubborn, Duration::from_secs(1)).unwrap(), stubborn.procs);
        assert!(force(&stubborn.procs).unwrap().is_empty());
        // Gone, it is never closed again, whatever comes to have its number,
        // and never told as closed.
        assert!(alive(&polite.procs).is_empty());
        assert!(close(&polite).is_err() && force(&stubborn.procs).is_err());
    }
}
