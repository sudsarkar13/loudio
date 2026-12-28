//! Puts the helper in its place, and takes it away again. Both run as administrator.

use std::{
    fs, io,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

use super::{log, serve::Owner, LABEL, SOCKET};

const FOLDER: &str = "/Library/PrivilegedHelperTools";
/// It looks once a day whether Loudio is still there.
const DAY_SECONDS: u32 = 86_400;

fn program() -> PathBuf {
    Path::new(FOLDER).join(LABEL)
}

pub fn registration() -> PathBuf {
    Path::new("/Library/LaunchDaemons").join(format!("{LABEL}.plist"))
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// What launchd is told: whom the helper works for, and a socket only that
/// person can open. Belongs to the system, so none of it can be changed later.
fn plist(owner: &Owner) -> String {
    let person = owner.person.to_string();
    let program = program();
    let program = program.to_string_lossy();
    let arguments: String = [&*program, "serve", &person, &owner.app]
        .iter()
        .map(|argument| format!("\t\t<string>{}</string>\n", escaped(argument)))
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>{LABEL}</string>
	<key>AssociatedBundleIdentifiers</key>
	<string>io.github.sudsarkar13.loudio</string>
	<key>ProgramArguments</key>
	<array>
{arguments}	</array>
	<key>RunAtLoad</key>
	<true/>
	<key>StartInterval</key>
	<integer>{DAY_SECONDS}</integer>
	<key>Sockets</key>
	<dict>
		<key>Loudio</key>
		<dict>
			<key>SockPathName</key>
			<string>{SOCKET}</string>
			<key>SockPathOwner</key>
			<integer>{person}</integer>
			<key>SockPathMode</key>
			<integer>{mode}</integer>
		</dict>
	</dict>
</dict>
</plist>
"#,
        mode = 0o600
    )
}

/// Whether the registration on this Mac is this person's.
pub fn is_registered_for(person: u32) -> bool {
    fs::read_to_string(registration()).is_ok_and(|text| text.contains(&format!("<key>SockPathOwner</key>\n\t\t\t<integer>{person}</integer>")))
}

pub fn is_gone(app: &str) -> bool {
    !Path::new(app).join("Contents/MacOS").exists()
}

/// Written beside its place first: a running program is never changed under itself.
fn put(path: &Path, what: &[u8], mode: u32) -> io::Result<()> {
    let new = path.with_extension("new");
    let _ = fs::remove_file(&new);
    fs::write(&new, what)?;
    fs::set_permissions(&new, fs::Permissions::from_mode(mode))?;
    std::os::unix::fs::chown(&new, Some(0), Some(0))?;
    fs::rename(&new, path)
}

fn launchctl(arguments: &[&str]) -> bool {
    let ended = Command::new("/bin/launchctl").args(arguments).env_clear().stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    ended.is_ok_and(|status| status.success())
}

pub fn install(owner: &Owner) -> Result<(), String> {
    if owner.person < 501 || !owner.app.starts_with('/') || is_gone(&owner.app) {
        return Err("Loudio's own details are not right".into());
    }
    let place = || -> io::Result<()> {
        fs::create_dir_all(FOLDER)?;
        let folder = fs::symlink_metadata(FOLDER)?;
        if !folder.is_dir() || folder.uid() != 0 || folder.mode() & 0o022 != 0 {
            return Err(io::Error::other(format!("others may change {FOLDER}")));
        }
        put(&program(), &fs::read(std::env::current_exe()?)?, 0o755)?;
        put(&registration(), plist(owner).as_bytes(), 0o644)
    };
    let system = format!("system/{LABEL}");
    launchctl(&["bootout", &system]);
    if let Err(error) = place() {
        // Never a new program beside an old registration.
        remove();
        return Err(error.to_string());
    }
    let registration = registration();
    // One that was turned off by hand in System Settings, or is still ending.
    launchctl(&["enable", &system]);
    let started = (0..10).any(|_| {
        let done = launchctl(&["bootstrap", "system", &registration.to_string_lossy()]);
        if !done {
            std::thread::sleep(Duration::from_millis(500));
        }
        done
    });
    if !started {
        remove();
        return Err("macOS did not start it".into());
    }
    log::write(&format!("Admin mode turned on for person {}, Loudio in {}", owner.person, owner.app));
    Ok(())
}

/// The log stays, for the person to read. Ending comes last: it ends this program too.
pub fn remove() {
    for path in [registration(), program(), PathBuf::from(SOCKET)] {
        let _ = fs::remove_file(path);
    }
    launchctl(&["bootout", &format!("system/{LABEL}")]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_registration_is_whole_whatever_loudios_folder_is_called() {
        let owner = Owner { person: 501, app: "/Applications/A & <B>.app".into() };
        let file = std::env::temp_dir().join(format!("loudio-helper-{}.plist", std::process::id()));
        fs::write(&file, plist(&owner)).unwrap();
        let read = |key: &str| {
            let ended = Command::new("/usr/bin/plutil").args(["-extract", key, "raw", "-o", "-"]).arg(&file).output().unwrap();
            String::from_utf8_lossy(&ended.stdout).trim_end().to_string()
        };
        assert_eq!(read("ProgramArguments.2"), "501");
        assert_eq!(read("ProgramArguments.3"), owner.app);
        assert_eq!((read("Sockets.Loudio.SockPathOwner"), read("Sockets.Loudio.SockPathMode")), ("501".into(), "384".into()));
        let _ = fs::remove_file(file);
        assert!(is_gone("/Applications/No such.app") && !is_gone("/System/Applications/Calculator.app"));
    }
}
