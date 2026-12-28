//! Who is asking: the person who turned Admin mode on, from Loudio itself.
//! macOS says which program is at the other end, and its signature is compared
//! with that of Loudio's maker.

use std::os::{fd::AsRawFd, unix::net::UnixStream};

use core_foundation::{base::TCFType, data::CFData};
use security_framework::os::macos::code_signing::{Flags, GuestAttributes, SecCode, SecRequirement};

pub fn person_at(socket: &UnixStream) -> Option<u32> {
    let (mut person, mut group) = (0, 0);
    // SAFETY: both numbers are ours.
    (unsafe { libc::getpeereid(socket.as_raw_fd(), &mut person, &mut group) } == 0).then_some(person)
}

/// What macOS calls Loudio in its signature.
pub const LOUDIO: &str = "io.github.sudsarkar13.loudio";
/// The certificate Loudio's releases are signed with, "Loudio Code Signing".
/// It is written here and never read from a file: whoever can change Loudio's
/// files could otherwise choose whom to trust. A build signed by anyone else
/// has no Admin mode.
const SIGNER: &str = "certificate leaf = H\"d56cf1451c8f2bdc0cb79eba09b64cd29fdbcaed\"";

pub fn signed_by_loudio(name: &str) -> String {
    format!("identifier \"{name}\" and {SIGNER}")
}

/// Says which run of which program is at the other end. It changes when the
/// program turns into another, and is never given out again.
pub type Token = [u8; 32];

pub fn token_of(socket: &UnixStream) -> Option<Token> {
    let mut token = Token::default();
    let mut length = token.len() as libc::socklen_t;
    // SAFETY: the buffer's own length is given.
    let got = unsafe { libc::getsockopt(socket.as_raw_fd(), libc::SOL_LOCAL, libc::LOCAL_PEERTOKEN, token.as_mut_ptr().cast(), &mut length) };
    (got == 0 && length as usize == token.len()).then_some(token)
}

/// Whether that program fits `requirement`.
pub fn fits(token: &Token, requirement: &str) -> bool {
    let Ok(requirement) = requirement.parse::<SecRequirement>() else { return false };
    let token = CFData::from_buffer(token);
    let mut asked = GuestAttributes::new();
    asked.set_audit_token(token.as_concrete_TypeRef());
    SecCode::copy_guest_with_attribues(None, &asked, Flags::NONE).is_ok_and(|code| code.check_validity(Flags::NONE, &requirement).is_ok())
}

/// Whether the program that runs this is a Loudio signed by Loudio's maker.
pub fn is_loudio_itself() -> bool {
    let Ok(requirement) = signed_by_loudio(LOUDIO).parse::<SecRequirement>() else { return false };
    SecCode::for_self(Flags::NONE).is_ok_and(|code| code.check_validity(Flags::NONE, &requirement).is_ok())
}

/// What macOS calls a program's designated requirement: its name and who signed it.
#[cfg(test)]
pub fn requirement_of(program: &std::path::Path) -> Option<String> {
    let said = std::process::Command::new("/usr/bin/codesign").args(["-d", "-r-"]).arg(program).output().ok()?;
    let said = [said.stdout, said.stderr].concat();
    String::from_utf8_lossy(&said).lines().find_map(|line| line.trim_start_matches("# ").strip_prefix("designated => ")).map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_known_by_its_signature() {
        let (here, _there) = UnixStream::pair().unwrap();
        // SAFETY: only reads a number.
        assert_eq!(person_at(&here), Some(unsafe { libc::getuid() }));
        let token = token_of(&here).unwrap();
        // Both ends are this test, which is not signed by Loudio's maker.
        assert!(signed_by_loudio(LOUDIO).parse::<SecRequirement>().is_ok());
        assert!(!fits(&token, &signed_by_loudio(LOUDIO)) && !is_loudio_itself());
        assert!(!fits(&token, "not a requirement"));
        if let Some(own) = requirement_of(&std::env::current_exe().unwrap()) {
            assert!(fits(&token, &own), "{own}");
        }
    }
}
