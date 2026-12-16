fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        copy_microsoft_files();
    }
    tauri_build::build()
}

/// whisper.cpp, llama.cpp and the rest need files of Microsoft's C++ compiler
/// that a new Windows does not have. Its terms allow giving them along with a
/// program, so they go into the installer, from the Visual Studio that builds it.
fn copy_microsoft_files() {
    use std::{env, fs, path::Path, process::Command};

    const FILES: [(&str, &str); 5] = [
        ("CRT", "msvcp140.dll"),
        ("CRT", "msvcp140_1.dll"),
        ("CRT", "vcruntime140.dll"),
        ("CRT", "vcruntime140_1.dll"),
        ("OpenMP", "vcomp140.dll"),
    ];
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("windows-runtime");

    let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        _ => "x64",
    };
    let programs = env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());
    let vswhere = Path::new(&programs).join(r"Microsoft Visual Studio\Installer\vswhere.exe");
    fs::create_dir_all(&folder).unwrap();
    for (part, name) in FILES {
        let found = Command::new(&vswhere)
            .args(["-products", "*", "-utf8", "-find"])
            .arg(format!(r"VC\Redist\MSVC\*\{arch}\Microsoft.VC*.{part}\{name}"))
            .output()
            .unwrap_or_else(|error| panic!("{} did not start: {error}", vswhere.display()));
        let found = String::from_utf8_lossy(&found.stdout);
        // The newest is the last one.
        let file = found.lines().last().unwrap_or_else(|| {
            panic!("{name} was not found. Add \"C++ Redistributable Update\" in the Visual Studio Installer.")
        });
        // Writing the same again would make every build start over.
        let (newest, here) = (fs::read(file).unwrap(), folder.join(name));
        if fs::read(&here).ok().as_ref() != Some(&newest) {
            fs::write(here, newest).unwrap();
        }
    }
}
