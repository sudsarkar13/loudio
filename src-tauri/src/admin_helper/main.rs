//! `loudio-admin`: Admin mode's helper on a Mac. Built only with the feature
//! `admin-helper`, which `tauri.macos.conf.json` turns on.

#[cfg(target_os = "macos")]
#[path = "mod.rs"]
mod admin_helper;

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    use admin_helper::{jobs::Job, serve, serve::Owner, setup, VERSION};
    use std::process::ExitCode;

    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let owner = |person: &str, app: &str| person.parse().ok().map(|person| Owner { person, app: app.into() });
    // SAFETY: only reads a number.
    if words != ["version"] && unsafe { libc::geteuid() } != 0 {
        eprintln!("loudio-admin is started by Loudio, as administrator.");
        return ExitCode::FAILURE;
    }
    match words.as_slice() {
        ["version"] => println!("{VERSION}"),
        ["serve", person, app] => {
            let Some(owner) = owner(person, app) else { return ExitCode::FAILURE };
            serve::run(&owner);
        }
        ["install", person, app] => {
            let Some(owner) = owner(person, app) else { return ExitCode::FAILURE };
            if let Err(error) = setup::install(&owner) {
                eprintln!("{error}");
                return ExitCode::FAILURE;
            }
        }
        // After one password, with Admin mode off.
        ["once", person, jobs @ ..] => {
            let jobs: Option<Vec<Job>> = jobs.iter().map(|id| Job::from_id(id)).collect();
            let (Some(jobs), Ok(person)) = (jobs, person.parse()) else { return ExitCode::FAILURE };
            print!("{}", serve::clean(&jobs, person));
        }
        ["remove"] => setup::remove(),
        _ => return ExitCode::FAILURE,
    }
    ExitCode::SUCCESS
}

#[cfg(not(target_os = "macos"))]
fn main() {}
