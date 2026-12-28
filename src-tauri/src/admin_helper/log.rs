//! What the helper did, for the person to read. It is in a folder only the
//! system writes in, so nobody can put a link in its place.

use std::{
    fs,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
};

pub const PATH: &str = "/private/var/log/loudio-admin.log";
const BEFORE: &str = "/private/var/log/loudio-admin.log.1";
const LONGEST: u64 = 1_000_000;

pub fn write(line: &str) {
    if fs::metadata(PATH).is_ok_and(|meta| meta.len() > LONGEST) {
        let _ = fs::rename(PATH, BEFORE);
    }
    let file = fs::File::options().append(true).create(true).mode(0o644).custom_flags(libc::O_NOFOLLOW).open(PATH);
    if let Ok(mut file) = file {
        let _ = file.set_permissions(fs::Permissions::from_mode(0o644));
        // One line for one thing, whatever a file is called.
        let _ = writeln!(file, "{} {}", now(), line.replace(char::is_control, "?"));
    }
}

/// When Loudio itself is gone.
pub fn remove() {
    let _ = (fs::remove_file(PATH), fs::remove_file(BEFORE));
}

fn now() -> String {
    let mut text = [0u8; 32];
    // SAFETY: the buffer's own length is given, and the format ends in a zero.
    let length = unsafe {
        let at = libc::time(std::ptr::null_mut());
        let mut parts: libc::tm = std::mem::zeroed();
        libc::localtime_r(&at, &mut parts);
        libc::strftime(text.as_mut_ptr().cast(), text.len(), c"%Y-%m-%d %H:%M:%S".as_ptr(), &parts)
    };
    String::from_utf8_lossy(&text[..length]).into_owned()
}
