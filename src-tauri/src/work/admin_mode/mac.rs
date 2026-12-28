//! Admin mode on a Mac, from Loudio's side: whether it is on, turning it on and
//! off, and having the helper do a job. With it off, the same helper is run once
//! after the system's password window. Loudio never sees the password.

use std::{
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

use anyhow::{anyhow, Result};

use crate::admin_helper::{jobs::Job, serve::{understood, SAY}, setup, trust, PROGRAM, SOCKET, VERSION};

/// Long enough for the person to find the password.
const LONGEST: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    Off,
    On,
    /// Registered, but of another version, or stopped in System Settings: it
    /// needs the password once more.
    Again,
}

fn person() -> u32 {
    // SAFETY: only reads a number.
    unsafe { libc::getuid() }
}

/// Asks the helper, says back the word it wants to hear, and returns its answer.
fn ask(line: &str, patience: Duration) -> Result<String> {
    debug_assert!(understood(line).is_some());
    let helper = UnixStream::connect(SOCKET)?;
    helper.set_read_timeout(Some(patience))?;
    helper.set_write_timeout(Some(Duration::from_secs(5)))?;
    (&helper).write_all(line.as_bytes())?;
    let mut answer = String::new();
    for said in BufReader::new(&helper).lines() {
        let said = said?;
        match said.strip_prefix(SAY) {
            Some(word) => (&helper).write_all(format!("{word}\n").as_bytes())?,
            None => answer.push_str(&format!("{said}\n")),
        }
    }
    Ok(answer)
}

/// Looks now. Takes a moment: launchd starts the helper for it.
pub fn look() -> State {
    let said = ask("hello\n", Duration::from_secs(5)).unwrap_or_default();
    state_of(&said, is_registered())
}

pub fn is_registered() -> bool {
    setup::is_registered_for(person())
}

fn state_of(said: &str, is_registered: bool) -> State {
    match said.trim_end() == format!("{PROGRAM}:{VERSION}:known") {
        true => State::On,
        false if is_registered => State::Again,
        false => State::Off,
    }
}

/// `Loudio.app`, and the helper in it.
struct Own {
    app: PathBuf,
    helper: PathBuf,
}

fn own() -> Result<Own> {
    static IS_SIGNED: OnceLock<bool> = OnceLock::new();
    if !IS_SIGNED.get_or_init(trust::is_loudio_itself) {
        return Err(anyhow!("this copy of Loudio is not signed by its maker"));
    }
    let program = std::env::current_exe()?.canonicalize()?;
    if let Some(warning) = crate::commands::install_location_warning() {
        return Err(anyhow!(warning));
    }
    let app = program.ancestors().find(|folder| folder.extension().is_some_and(|end| end == "app")).map(Path::to_path_buf);
    let helper = program.with_file_name(PROGRAM);
    match app {
        Some(app) if helper.is_file() => Ok(Own { app, helper }),
        _ => Err(anyhow!("this copy of Loudio does not have the part that does admin work")),
    }
}

pub fn is_possible() -> bool {
    own().is_ok()
}

pub fn why_not() -> Option<String> {
    own().err().map(|error| sentence(&error.to_string()))
}

fn sentence(text: &str) -> String {
    let mut letters = text.trim_end_matches('.').chars();
    letters.next().map_or_else(String::new, |first| format!("{}{}.", first.to_uppercase(), letters.as_str()))
}

fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// Run as administrator. The helper is first copied to where only the
/// administrator writes, and run only if Loudio's maker signed that copy: the
/// one in Loudio's folder could be swapped. Nothing of the person's
/// environment comes along.
fn script(helper: &Path, signer: &str, arguments: &[String]) -> String {
    let arguments: Vec<String> = arguments.iter().map(|argument| quoted(argument)).collect();
    format!(
        "set -eu\n\
         umask 077\n\
         work=$(/usr/bin/mktemp -d /private/var/root/loudio-admin.XXXXXXXX)\n\
         trap '/bin/rm -rf \"$work\"' EXIT\n\
         copy=\"$work/{PROGRAM}\"\n\
         /bin/cp -X {} \"$copy\"\n\
         /usr/bin/codesign --verify --strict -R={} \"$copy\"\n\
         /bin/chmod 700 \"$copy\"\n\
         /usr/bin/env -i \"$copy\" {}\n",
        quoted(&helper.to_string_lossy()),
        quoted(signer),
        arguments.join(" ")
    )
}

/// Runs the helper once after the system's password window, which says `why`.
fn with_password(why: &str, arguments: &[String], own: &Own) -> Result<String> {
    // One at a time, whichever button was pressed.
    static OPEN: Mutex<()> = Mutex::new(());
    let Ok(_open) = OPEN.try_lock() else { return Err(anyhow!("your Mac is already asking for your password")) };
    let script = script(&own.helper, &trust::signed_by_loudio(PROGRAM), arguments);
    // Given as arguments, so nothing has to be quoted for AppleScript.
    const ASK: &str = "on run argv\n\
        do shell script (item 1 of argv) with prompt (item 2 of argv) with administrator privileges without altering line endings\n\
        end run";
    let mut asking = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", ASK, &script, why])
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| anyhow!("the system's password window could not be opened"))?;
    let until = Instant::now() + LONGEST;
    while asking.try_wait()?.is_none() {
        // A password given long after the question must not start anything.
        if Instant::now() > until {
            let _ = (asking.kill(), asking.wait());
            return Err(anyhow!("nobody answered the password window for 15 minutes"));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let ended = asking.wait_with_output()?;
    if ended.status.success() {
        return Ok(String::from_utf8_lossy(&ended.stdout).into_owned());
    }
    Err(anyhow!(no_password_because(&String::from_utf8_lossy(&ended.stderr))))
}

/// What AppleScript says of an error, in Loudio's words.
fn no_password_because(said: &str) -> &'static str {
    if said.contains("(-128)") {
        "the password window was closed"
    } else if said.contains("(-60005)") || said.contains("(-60007)") {
        "the system did not give its permission"
    } else {
        tracing::warn!("admin work failed: {said}");
        "the system could not do it"
    }
}

async fn in_background<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    // The work ends by itself: the helper and the password window both have their time.
    tokio::task::spawn_blocking(work).await?
}

/// Registers the helper, after the system's password window.
fn turn_on() -> Result<()> {
    let own = own()?;
    let arguments = ["install".to_string(), person().to_string(), own.app.to_string_lossy().into_owned()];
    with_password("Loudio wants to turn on Admin mode, so that it needs your password only this once.", &arguments, &own)?;
    // launchd makes the socket first and hands it to the person a moment later.
    let until = Instant::now() + Duration::from_secs(15);
    while look() != State::On {
        if Instant::now() > until {
            return Err(anyhow!("macOS keeps it from running. Look in System Settings, General, Login Items & Extensions, and allow Loudio there"));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Ok(())
}

/// The helper removes itself, without a password. One that does not answer is
/// removed after the password window.
fn turn_off() -> Result<()> {
    // It may first have to finish a cleanup.
    let _ = ask("remove\n", Duration::from_secs(30));
    for _ in 0..20 {
        if !is_registered() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    with_password("Loudio wants to turn off Admin mode. Its helper does not answer, so this needs your password.", &["remove".into()], &own()?)?;
    Ok(())
}

pub async fn turn(on: bool) -> Result<()> {
    in_background(move || if on { turn_on() } else { turn_off() })
        .await
        .map_err(|error| anyhow!(sentence(&format!("admin mode was not turned {}: {error}", if on { "on" } else { "off" }))))
}

/// What a job freed. One that did not go through has none.
pub type Done = Vec<(String, u64)>;

/// Has the helper do these jobs, without a password where Admin mode is on.
pub async fn clean(jobs: Vec<Job>) -> Result<Done> {
    in_background(move || {
        let ids: Vec<String> = jobs.iter().map(|job| job.id().to_string()).collect();
        if look() == State::On {
            let said = ask(&format!("clean {}\n", ids.join(" ")), LONGEST)?;
            return went_through(&said);
        }
        let arguments: Vec<String> = ["once".to_string(), person().to_string()].into_iter().chain(ids).collect();
        went_through(&with_password("Loudio wants to clean what you chose.", &arguments, &own()?)?)
    })
    .await
}

fn went_through(said: &str) -> Result<Done> {
    if said.starts_with("refused:") {
        return Err(anyhow!("Admin mode refused it: turn it off and on again in Settings, under Safety"));
    }
    Ok(said
        .lines()
        .filter_map(|line| {
            let (id, bytes) = line.strip_prefix("done:")?.split_once(':')?;
            Some((id.to_string(), bytes.parse().ok()?))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_on_only_for_this_version_and_signature() {
        assert_eq!(state_of(&format!("loudio-admin:{VERSION}:known\n"), true), State::On);
        assert_eq!(state_of(&format!("loudio-admin:{VERSION}:unknown\n"), true), State::Again);
        assert_eq!(state_of(&format!("loudio-admin:{}:known\n", VERSION + 1), true), State::Again);
        assert_eq!((state_of("", true), state_of("", false)), (State::Again, State::Off));
    }

    #[test]
    fn what_was_done_is_read_from_its_answer() {
        assert_eq!(went_through("done:logs:1200\nfailed:caches:0\n").unwrap(), [("logs".to_string(), 1200)]);
        assert!(went_through("refused:caller\n").is_err());
        assert_eq!(no_password_because("0:5: execution error: User canceled. (-128)"), "the password window was closed");
    }

    /// The script itself, not as administrator, in a folder of its own.
    #[test]
    fn only_a_helper_by_the_right_signer_is_run() {
        let folder = std::env::temp_dir().join(format!("loudio it's-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let helper = folder.join("loudio-admin");
        let run = |signer: &str| {
            let script = script(&helper, signer, &["it's $(id)".into()]);
            // The folder's name has a quote in it, which the template of mktemp has not.
            let script = script.replace("-d /private/var/root", &format!("-d {}", quoted(&folder.to_string_lossy())));
            assert!(!script.contains("/private/var/root"));
            let ended = std::process::Command::new("/bin/sh").args(["-c", &script]).output().unwrap();
            (ended.status.success(), String::from_utf8_lossy(&ended.stdout).into_owned())
        };
        // Not signed at all.
        std::fs::write(&helper, "#!/bin/sh\necho ran\n").unwrap();
        assert_eq!(run(&trust::signed_by_loudio(PROGRAM)), (false, String::new()));
        // macOS's own `true`, which has the signer asked for, or not.
        std::fs::write(&helper, std::fs::read("/usr/bin/true").unwrap()).unwrap();
        assert_eq!(run("identifier \"com.apple.true\" and anchor apple"), (true, String::new()));
        assert_eq!(run("identifier \"loudio-admin\" and anchor apple"), (false, String::new()));
        assert_eq!(run(&trust::signed_by_loudio(PROGRAM)), (false, String::new()));
        assert!(script(&helper, "x", &["it's $(id)".into()]).ends_with("\"$copy\" 'it'\\''s $(id)'\n"));
        // Nothing is left behind.
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(folder);
    }
}
