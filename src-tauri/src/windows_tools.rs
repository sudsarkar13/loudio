//! The tools Loudio needs, on Windows: downloaded into a folder of its own, so
//! that a computer with nothing installed is enough, and nothing of the
//! person's is changed.

use std::{
    env,
    ffi::OsString,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    sync::OnceLock,
};

use anyhow::Result;
use tauri::{AppHandle, Manager};

use crate::{
    download::archive::{self, Archive},
    paths::runtime_dir,
};

/// The tools are looked for in many places that know nothing of the app.
static RUNTIME: OnceLock<PathBuf> = OnceLock::new();

/// Where the files are that Microsoft's compiler expects of every Windows, and
/// that a new one does not have. `build.rs` puts them in the installer.
fn microsoft_files(app: &AppHandle) -> Option<PathBuf> {
    Some(app.path().resource_dir().ok()?.join("windows-runtime"))
}

/// Loudio's own copy of a tool, whether or not it is there yet.
pub fn own(tool: &str) -> Option<PathBuf> {
    let runtime = RUNTIME.get()?;
    match tool {
        "ffmpeg" => Some(runtime.join("ffmpeg").join("ffmpeg.exe")),
        "whisper-cli" => Some(runtime.join("whisper-cpp").join("Release").join("whisper-cli.exe")),
        "python" => Some(runtime.join("python").join("python.exe")),
        _ => None,
    }
}

// Sizes and digests below are the ones GitHub publishes for these files.

/// whisper.cpp 1.9.6.
fn whisper_cpp() -> Archive {
    if cfg!(target_arch = "aarch64") {
        Archive {
            url: "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-win-cpu-arm64.zip",
            bytes: 4_379_517,
            sha256: "4e522946827dcbc517d3cd7ee8d6cfe760e8143076924ac8513622694aa3ccfd",
        }
    } else {
        Archive {
            url: "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip",
            bytes: 9_168_428,
            sha256: "ecca07b277d943e9b9f4712856a144b857271a6b333104e511e1988e80db582b",
        }
    }
}

/// FFmpeg 9.1, the build that ffmpeg.org points to. There is none for ARM;
/// Windows there runs this one.
fn ffmpeg() -> Archive {
    if tar_reads_7z() {
        Archive {
            url: "https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-essentials_build.7z",
            bytes: 36_671_021,
            sha256: "835b9a733445ba7a56a37a26cf7bde84e2f3ce7da2a8ec984276bb2abb1b922c",
        }
    } else {
        Archive {
            url: "https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-essentials_build.zip",
            bytes: 119_467_219,
            sha256: "b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd",
        }
    }
}

/// Python 3.12.16 that needs no installing, for OpenAI Whisper only.
fn python() -> Archive {
    if cfg!(target_arch = "aarch64") {
        Archive {
            url: "https://github.com/astral-sh/python-build-standalone/releases/download/20261215/cpython-3.12.16%2B20261215-aarch64-pc-windows-msvc-install_only_stripped.tar.gz",
            bytes: 21_431_264,
            sha256: "64477f2573a4acc1c61310ea50e5d02320da04c0529a61e1f93bc52325b53fcc",
        }
    } else {
        Archive {
            url: "https://github.com/astral-sh/python-build-standalone/releases/download/20261215/cpython-3.12.16%2B20261215-x86_64-pc-windows-msvc-install_only_stripped.tar.gz",
            bytes: 22_404_750,
            sha256: "51ce1061f62891598a63d3adefd55d4e6381ac82f2d2dbc7fe352511789831da",
        }
    }
}

/// What installing the required tools downloads, by readiness check.
pub fn download_bytes(id: &str) -> Option<u64> {
    match id {
        "whisper-cpp" => Some(whisper_cpp().bytes),
        "ffmpeg" => Some(ffmpeg().bytes),
        _ => None,
    }
}

/// Downloads whisper.cpp into Loudio's own folder, replacing any earlier copy.
pub async fn install_whisper_cpp(app: &AppHandle, report: impl FnMut(String, Option<u8>)) -> Result<()> {
    let folder = runtime_dir(app)?.join("whisper-cpp");
    archive::install(&whisper_cpp(), "whisper.cpp", &folder, &[], report).await
}

/// Downloads FFmpeg into Loudio's own folder, replacing any earlier copy.
pub async fn install_ffmpeg(app: &AppHandle, report: impl FnMut(String, Option<u8>)) -> Result<()> {
    let folder = runtime_dir(app)?.join("ffmpeg");
    // Only the program itself, out of `ffmpeg-…/bin`.
    let pick = ["--strip-components", "2", "*/bin/ffmpeg.exe"];
    archive::install(&ffmpeg(), "FFmpeg", &folder, &pick, report).await
}

/// Loudio's own Python, downloaded where it is missing. The person's own one is
/// never used: it may be of any version, and it is theirs to change or remove.
pub async fn ensure_python(app: &AppHandle, report: impl FnMut(String, Option<u8>)) -> Result<PathBuf> {
    let folder = runtime_dir(app)?.join("python");
    let program = folder.join("python.exe");
    if !program.is_file() {
        archive::install(&python(), "Python", &folder, &["--strip-components", "1"], report).await?;
        // Python does not look for these on the PATH, as other programs do.
        for file in microsoft_files(app).into_iter().flat_map(std::fs::read_dir).flatten().flatten() {
            let target = folder.join(file.file_name());
            if !target.exists() {
                let _ = std::fs::copy(file.path(), target);
            }
        }
    }
    Ok(program)
}

/// Whether Windows can unpack the smaller FFmpeg. The tar of an older
/// Windows 10 reads only zip files.
fn tar_reads_7z() -> bool {
    use std::os::windows::process::CommandExt;
    static READS: OnceLock<bool> = OnceLock::new();
    *READS.get_or_init(|| {
        std::process::Command::new(system_tar())
            .arg("--version")
            .creation_flags(crate::process::NO_WINDOW)
            .output()
            .is_ok_and(|said| String::from_utf8_lossy(&said.stdout).contains("liblzma"))
    })
}

/// Windows' own tar, by its full path: the one Git brings may come first on the
/// PATH, and it reads neither a zip nor a path that starts with `C:`.
pub fn system_tar() -> PathBuf {
    env::var_os("SystemRoot")
        .map(|root| Path::new(&root).join("System32").join("tar.exe"))
        .filter(|tar| tar.is_file())
        .unwrap_or_else(|| PathBuf::from("tar"))
}

/// Adds what was installed since Loudio started to its PATH: an install changes
/// the PATH of programs started later, not of one that is running. After it
/// come Loudio's own FFmpeg, which OpenAI Whisper looks for there, and
/// Microsoft's files, where every tool then finds them.
pub fn refresh_path(app: &AppHandle) {
    const CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    const LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;

    let now: Vec<PathBuf> = env::var_os("PATH")
        .map(|path| env::split_paths(&path).collect())
        .unwrap_or_default();
    let mut found = Vec::new();
    for (root, key) in [
        (LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment"),
        (CURRENT_USER, "Environment"),
    ] {
        if let Some(path) = registry_text(root, key, "Path") {
            found.extend(env::split_paths(&path).collect::<Vec<_>>());
        }
    }
    if let Ok(runtime) = runtime_dir(app) {
        found.push(RUNTIME.get_or_init(|| runtime).join("ffmpeg"));
    }
    found.extend(microsoft_files(app));

    let count = now.len();
    let merged = with_missing(now, found);
    if merged.len() > count {
        if let Ok(path) = env::join_paths(merged) {
            env::set_var("PATH", path);
        }
    }
}

/// `now`, then those of `found` it does not have. Windows does not tell `C:\Bin`
/// from `c:\bin\`.
fn with_missing(mut now: Vec<PathBuf>, found: Vec<PathBuf>) -> Vec<PathBuf> {
    let plain = |path: &Path| path.to_string_lossy().trim_end_matches('\\').to_lowercase();
    for path in found {
        if !path.as_os_str().is_empty() && !now.iter().any(|have| plain(have) == plain(&path)) {
            now.push(path);
        }
    }
    now
}

/// A text in the registry, with its `%NAMES%` filled in.
fn registry_text(root: isize, key: &str, value: &str) -> Option<OsString> {
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(
            key: isize,
            sub_key: *const u16,
            value: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut u16,
            bytes: *mut u32,
        ) -> i32;
    }
    /// Text only; one with `%NAMES%` comes back filled in.
    const RRF_RT_REG_SZ: u32 = 0x2;

    let wide = |text: &str| -> Vec<u16> { OsString::from(text).encode_wide().chain(Some(0)).collect() };
    let (key, value) = (wide(key), wide(value));
    // The longest an environment variable can be.
    let mut data = vec![0_u16; 32_768];
    let mut bytes = (data.len() * 2) as u32;
    // SAFETY: the names end in a NUL, and `bytes` is the size of `data`.
    let failed = unsafe {
        RegGetValueW(
            root,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            data.as_mut_ptr(),
            &mut bytes,
        )
    };
    if failed != 0 {
        return None;
    }
    let end = data.iter().position(|&unit| unit == 0).unwrap_or(data.len());
    Some(OsString::from_wide(&data[..end]))
}

/// Moves a file or folder into the Recycle Bin. Where there is none, as on some
/// USB sticks, Windows itself asks before it deletes.
pub fn recycle(path: &Path) -> windows::core::Result<bool> {
    use windows::{
        core::HSTRING,
        Win32::{
            System::Com::{
                CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
            },
            UI::Shell::{
                FileOperation, IFileOperation, IShellItem, SHCreateItemFromParsingName, FOFX_RECYCLEONDELETE,
                FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING,
            },
        },
    };
    let path = path.to_string_lossy().replace('/', r"\");
    let path = HSTRING::from(path.strip_prefix(r"\\?\").unwrap_or(&path));
    // The Bin belongs to the desktop, which wants a thread of its own kind.
    std::thread::spawn(move || {
        // SAFETY: COM is started on this thread, used, and ended after the last
        // of its objects is gone.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let moved = (|| {
                let item: IShellItem = SHCreateItemFromParsingName(&path, None)?;
                let operation: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
                operation.SetOperationFlags(
                    FOF_ALLOWUNDO
                        | FOF_NOCONFIRMATION
                        | FOF_NOERRORUI
                        | FOF_SILENT
                        | FOF_WANTNUKEWARNING
                        | FOFX_RECYCLEONDELETE,
                )?;
                operation.DeleteItem(&item, None)?;
                operation.PerformOperations()?;
                Ok(!operation.GetAnyOperationsAborted()?.as_bool())
            })();
            CoUninitialize();
            moved
        }
    })
    .join()
    .unwrap_or(Ok(false))
}

/// Windows ends all programs in a job like this when its last handle closes.
fn job_that_ends_its_programs() -> windows::core::Result<windows::Win32::Foundation::HANDLE> {
    use windows::Win32::System::JobObjects::{
        CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: `limits` is of the kind and size that is named.
    unsafe {
        let job = CreateJobObjectW(None, None)?;
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            std::ptr::from_ref(&limits).cast(),
            std::mem::size_of_val(&limits) as u32,
        )?;
        Ok(job)
    }
}

fn put_in_job(job: windows::Win32::Foundation::HANDLE, child: &tokio::process::Child) -> windows::core::Result<()> {
    let Some(process) = child.raw_handle() else { return Ok(()) };
    // SAFETY: `child` keeps its handle open during the call.
    unsafe {
        windows::Win32::System::JobObjects::AssignProcessToJobObject(job, windows::Win32::Foundation::HANDLE(process))
    }
}

/// Ends `child`, and what it starts, when Loudio ends in any way: a crash and
/// an installer that closes Loudio leave no time to stop it, and it would keep
/// a model in memory and its files locked.
///
/// Not for all that Loudio starts: an update's installer has to outlive it.
pub fn end_with_loudio(child: &tokio::process::Child) {
    // The handle is never closed here: Windows does it when Loudio is gone.
    static JOB: std::sync::OnceLock<Option<isize>> = std::sync::OnceLock::new();
    let job = JOB.get_or_init(|| match job_that_ends_its_programs() {
        Ok(job) => Some(job.0 as isize),
        Err(error) => {
            tracing::warn!("helpers may outlive Loudio: {error}");
            None
        }
    });
    if let Some(job) = job {
        if let Err(error) = put_in_job(windows::Win32::Foundation::HANDLE(*job as *mut _), child) {
            tracing::warn!("a helper may outlive Loudio: {error}");
        }
    }
}

/// The program that started this one, such as "explorer.exe".
pub fn parent_program() -> Option<String> {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
        },
    };
    let mut programs = Vec::new();
    // SAFETY: the entry says its own size, and the list is closed after use.
    unsafe {
        let list = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut entry =
            PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut found = Process32FirstW(list, &mut entry);
        while found.is_ok() {
            let end = entry.szExeFile.iter().position(|&unit| unit == 0).unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
            programs.push((entry.th32ProcessID, entry.th32ParentProcessID, name));
            found = Process32NextW(list, &mut entry);
        }
        let _ = CloseHandle(list);
    }
    let own = std::process::id();
    let parent = programs.iter().find(|(id, ..)| *id == own)?.1;
    programs.into_iter().find(|(id, ..)| *id == parent).map(|(.., name)| name)
}

#[cfg(test)]
mod tests {
    use std::process::Stdio;

    use super::*;
    use crate::process::quiet_command;

    #[test]
    fn a_file_goes_to_the_recycle_bin() {
        let file = env::temp_dir().join(format!("loudio-test-{}.txt", std::process::id()));
        std::fs::write(&file, "test").unwrap();
        assert!(recycle(&file).unwrap());
        assert!(!file.exists());
        assert!(recycle(&file).is_err());
    }

    #[tokio::test]
    async fn a_helper_ends_with_the_job_it_is_in() {
        let mut child = quiet_command("ping")
            .args(["-n", "60", "127.0.0.1"])
            .stdout(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let job = job_that_ends_its_programs().unwrap();
        put_in_job(job, &child).unwrap();
        assert!(child.try_wait().unwrap().is_none());
        // SAFETY: the job is of this test, and not used again.
        unsafe { windows::Win32::Foundation::CloseHandle(job).unwrap() };
        let ended = tokio::time::timeout(std::time::Duration::from_secs(10), child.wait()).await;
        assert!(ended.is_ok(), "still running");
    }

    #[test]
    fn the_program_that_started_this_one_is_known() {
        assert!(parent_program().is_some());
    }

    #[test]
    fn only_folders_not_on_the_path_are_added() {
        let paths = |list: &[&str]| list.iter().map(PathBuf::from).collect::<Vec<_>>();
        assert_eq!(
            with_missing(paths(&[r"C:\Windows", r"C:\Git\cmd\"]), paths(&[r"c:\git\CMD", "", r"C:\ffmpeg\bin"])),
            paths(&[r"C:\Windows", r"C:\Git\cmd\", r"C:\ffmpeg\bin"])
        );
    }

    #[test]
    fn the_path_is_read_from_the_registry_with_its_names_filled_in() {
        let path = registry_text(
            0x8000_0002_u32 as i32 as isize,
            r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
            "Path",
        )
        .expect("every Windows has a PATH");
        let path = path.to_string_lossy().to_lowercase();
        assert!(path.contains("system32"));
        assert!(!path.contains("%systemroot%"));
    }

    #[test]
    fn windows_brings_a_tar() {
        assert!(system_tar().is_absolute());
    }
}
