//! A project's pages on this computer: its own development server, started by
//! the person from the scripts in its package.json, or for plain pages a small
//! one of Loudio's. The model cannot start either.

use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    process::Stdio,
    sync::Mutex,
};

use anyhow::{anyhow, Context, Result};
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
    sync::oneshot,
};

use super::files;

/// Sent with the project's id.
pub const CHANGED_EVENT: &str = "servers://changed";
const MOST_LINES: usize = 400;
/// The name of Loudio's own, which is not a script.
const PLAIN: &str = "plain pages";
/// Scripts that show something; the rest of a package.json does other work.
const SHOWING: &[&str] = &["dev", "start", "serve", "preview", "develop", "storybook"];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Running {
    name: String,
    is_running: bool,
    /// Where it can be seen, once it has said so.
    url: Option<String>,
    /// The last lines it wrote.
    log: VecDeque<String>,
}

struct Server {
    shown: Running,
    stop: Option<oneshot::Sender<()>>,
    #[cfg(unix)]
    group: Option<i32>,
    /// The `cmd` it was started with, which starts the rest.
    #[cfg(windows)]
    first: Option<u32>,
}

static SERVERS: Mutex<Option<HashMap<String, Server>>> = Mutex::new(None);

fn with_servers<T>(doing: impl FnOnce(&mut HashMap<String, Server>) -> T) -> T {
    let mut all = SERVERS.lock().unwrap_or_else(|broken| broken.into_inner());
    doing(all.get_or_insert_with(HashMap::new))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Servers {
    /// What can be started: a script's name, and the command it stands for.
    choices: Vec<(String, String)>,
    now: Option<Running>,
}

/// The scripts worth starting, and Loudio's own for a folder of plain pages.
fn choices(root: &Path) -> Vec<(String, String)> {
    let package = std::fs::read(root.join("package.json")).ok();
    let package: Option<serde_json::Value> = package.and_then(|bytes| serde_json::from_slice(&bytes).ok());
    let scripts = package.as_ref().and_then(|package| package["scripts"].as_object());
    let mut found: Vec<(String, String)> = scripts
        .into_iter()
        .flatten()
        .filter(|(name, _)| SHOWING.contains(&name.split(':').next().unwrap_or_default()) && is_plain_name(name))
        .filter_map(|(name, command)| Some((name.clone(), command.as_str()?.chars().take(120).collect())))
        .collect();
    found.sort_by_key(|(name, _)| SHOWING.iter().position(|one| name.starts_with(one)));
    if root.join("index.html").is_file() {
        found.push((PLAIN.into(), "Loudio shows the pages in this folder".into()));
    }
    found
}

/// It becomes part of a command line.
fn is_plain_name(name: &str) -> bool {
    !name.is_empty() && name.len() < 60 && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_:.".contains(c)) && !name.starts_with('-')
}

/// No black window beside Loudio's (`CREATE_NO_WINDOW`).
#[cfg(windows)]
const NO_WINDOW: u32 = 0x0800_0000;

/// A folder as `cmd` takes it. `canonicalize` gives `\\?\C:\…` on Windows;
/// `cmd` refuses that and works in the Windows folder instead.
fn for_cmd(root: &Path) -> PathBuf {
    match root.to_str().and_then(|path| path.strip_prefix(r"\\?\")) {
        Some(plain) if plain.as_bytes().get(1) == Some(&b':') => PathBuf::from(plain),
        _ => root.to_path_buf(),
    }
}

fn runner(root: &Path) -> &'static str {
    [("pnpm-lock.yaml", "pnpm"), ("yarn.lock", "yarn"), ("bun.lock", "bun"), ("bun.lockb", "bun")]
        .into_iter()
        .find(|(lock, _)| root.join(lock).exists())
        .map_or("npm", |(_, name)| name)
}

pub fn list(project: &str, root: &Path) -> Servers {
    Servers { choices: choices(root), now: with_servers(|all| all.get(project).map(|server| server.shown.clone())) }
}

/// The address a server wrote, as this computer reaches it.
fn address_in(line: &str) -> Option<String> {
    let start = ["http://", "https://"].iter().filter_map(|scheme| line.find(scheme)).min()?;
    let url: String = line[start..].chars().take_while(|c| !c.is_whitespace() && !"\"'<>),|".contains(*c)).collect();
    let mut url = tauri::Url::parse(&url).ok()?;
    match url.host_str()? {
        "localhost" | "127.0.0.1" => {}
        "0.0.0.0" | "[::]" | "[::1]" => url.set_host(Some("localhost")).ok()?,
        _ => return None,
    }
    url.port()?;
    Some(url.to_string())
}

/// Without the codes that colour it in a terminal.
fn plain(line: &str) -> String {
    let mut text = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.next() == Some('[') {
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else if !c.is_control() || c == '\t' {
            text.push(c);
        }
    }
    text.chars().take(400).collect()
}

fn heard(app: &AppHandle, project: &str, line: &str) {
    let line = plain(line);
    let is_news = with_servers(|all| {
        let Some(server) = all.get_mut(project) else { return false };
        let found = server.shown.url.is_none().then(|| address_in(&line)).flatten();
        let is_news = found.is_some();
        if is_news {
            server.shown.url = found;
        }
        server.shown.log.push_back(line);
        while server.shown.log.len() > MOST_LINES {
            server.shown.log.pop_front();
        }
        is_news
    });
    if is_news {
        let _ = app.emit(CHANGED_EVENT, project);
    }
}

fn ended(app: &AppHandle, project: &str, how: &str) {
    with_servers(|all| {
        if let Some(server) = all.get_mut(project) {
            server.shown.is_running = false;
            server.shown.url = None;
            server.shown.log.push_back(how.to_string());
        }
    });
    let _ = app.emit(CHANGED_EVENT, project);
}

pub async fn start(app: &AppHandle, project: &str, root: &Path, name: &str) -> Result<()> {
    if !choices(root).iter().any(|(one, _)| one == name) {
        return Err(anyhow!("There is no {name} in this project's package.json."));
    }
    if with_servers(|all| all.get(project).is_some_and(|server| server.shown.is_running)) {
        return Err(anyhow!("One is running already. Stop it first."));
    }
    let shown = Running { name: name.into(), is_running: true, url: None, log: VecDeque::new() };
    let (stop, stopped) = oneshot::channel();
    if name == PLAIN {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let url = format!("http://localhost:{}/", listener.local_addr()?.port());
        let server = Server {
            shown: Running { url: Some(url), ..shown },
            stop: Some(stop),
            #[cfg(unix)]
            group: None,
            #[cfg(windows)]
            first: None,
        };
        with_servers(|all| all.insert(project.to_string(), server));
        let (app, project, root) = (app.clone(), project.to_string(), root.to_path_buf());
        let _ = app.emit(CHANGED_EVENT, &project);
        tauri::async_runtime::spawn(async move {
            tokio::select! {
                _ = show_pages(listener, root) => {}
                _ = stopped => {}
            }
            ended(&app, &project, "Stopped.");
        });
        return Ok(());
    }

    let line = format!("{} run {name}", runner(root));
    // The person's own shell: it knows where node is, an app's start does not.
    let mut command = if cfg!(windows) {
        let mut command = tokio::process::Command::new("cmd");
        command.args(["/C", &line]);
        command
    } else {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
        let mut command = tokio::process::Command::new(shell);
        command.args(["-lc", &line]);
        command
    };
    command
        .current_dir(for_cmd(root))
        // Loudio's browser shows it, not a new window of another.
        .env("BROWSER", "none")
        .env("FORCE_COLOR", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    // A group of its own: a script starts others, and all are stopped.
    #[cfg(unix)]
    command.process_group(0);
    #[cfg(windows)]
    command.creation_flags(NO_WINDOW);
    let mut child = command.spawn().with_context(|| format!("Could not start {line}"))?;
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let server = Server {
        shown: Running { log: VecDeque::from([format!("$ {line}")]), ..shown },
        stop: Some(stop),
        #[cfg(unix)]
        group: child.id().map(|id| id as i32),
        #[cfg(windows)]
        first: child.id(),
    };
    with_servers(|all| all.insert(project.to_string(), server));
    let _ = app.emit(CHANGED_EVENT, project);

    if let Some(out) = out {
        listen(app, project, out);
    }
    if let Some(err) = err {
        listen(app, project, err);
    }
    let (app, project) = (app.clone(), project.to_string());
    tauri::async_runtime::spawn(async move {
        let how = tokio::select! {
            status = child.wait() => match status {
                // It can end before `stopped` is heard.
                _ if with_servers(|all| all.get(&project).is_some_and(|server| server.stop.is_none())) => "Stopped.".to_string(),
                Ok(status) if !status.success() => format!("It ended with an error ({status})."),
                _ => "It ended.".into(),
            },
            _ = stopped => {
                let _ = child.kill().await;
                "Stopped.".into()
            }
        };
        ended(&app, &project, &how);
    });
    Ok(())
}

fn listen(app: &AppHandle, project: &str, from: impl tokio::io::AsyncRead + Unpin + Send + 'static) {
    let (app, project) = (app.clone(), project.to_string());
    tauri::async_runtime::spawn(async move {
        let mut lines = BufReader::new(from).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            heard(&app, &project, &line);
        }
    });
}

fn end(server: &mut Server) {
    #[cfg(unix)]
    if let Some(group) = server.group.take().filter(|_| server.shown.is_running) {
        // SAFETY: a plain signal to the group this started.
        unsafe { libc::killpg(group, libc::SIGTERM) };
    }
    // With all it started: ending `cmd` alone leaves node running, and its port taken.
    #[cfg(windows)]
    if let Some(first) = server.first.take().filter(|_| server.shown.is_running) {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", &first.to_string(), "/T", "/F"])
            .creation_flags(NO_WINDOW)
            .output();
    }
    if let Some(stop) = server.stop.take() {
        let _ = stop.send(());
    }
}

pub fn stop(project: &str) {
    with_servers(|all| {
        if let Some(server) = all.get_mut(project) {
            end(server);
        }
    });
}

/// For the app's exit: nothing is left running behind it.
pub fn stop_all() {
    with_servers(|all| all.values_mut().for_each(end));
}

// --- Plain pages ---------------------------------------------------------------------

async fn show_pages(listener: TcpListener, root: PathBuf) {
    while let Ok((stream, _)) = listener.accept().await {
        let root = root.clone();
        tauri::async_runtime::spawn(async move {
            let _ = tokio::time::timeout(std::time::Duration::from_secs(15), answer(stream, &root)).await;
        });
    }
}

async fn answer(mut stream: TcpStream, root: &Path) -> Result<()> {
    let mut request = Vec::new();
    let mut piece = [0u8; 2048];
    while !request.windows(4).any(|end| end == b"\r\n\r\n") && request.len() < 32_768 {
        let count = stream.read(&mut piece).await?;
        if count == 0 {
            break;
        }
        request.extend_from_slice(&piece[..count]);
    }
    let (status, kind, body) = page_for(root, &String::from_utf8_lossy(&request));
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(&body).await?;
    Ok(())
}

/// What a request gets. Only this computer may ask, and only by its own name:
/// another website cannot borrow the address to read the folder.
fn page_for(root: &Path, request: &str) -> (&'static str, &'static str, Vec<u8>) {
    const TEXT: &str = "text/plain; charset=utf-8";
    let mut lines = request.lines();
    let mut first = lines.next().unwrap_or_default().split_whitespace();
    let host = lines.find_map(|line| line.to_ascii_lowercase().strip_prefix("host:").map(|host| host.trim().to_string()));
    let is_here = host.is_some_and(|host| matches!(host.split(':').next(), Some("localhost" | "127.0.0.1")));
    if first.next() != Some("GET") || !is_here {
        return ("403 Forbidden", TEXT, b"Not for you.".to_vec());
    }
    let asked = first.next().and_then(|path| tauri::Url::parse("http://localhost/").ok()?.join(path).ok());
    let Some(path) = asked.map(|url| unescape(url.path())) else {
        return ("400 Bad Request", TEXT, Vec::new());
    };
    let path = path.trim_start_matches('/');
    let path = if path.is_empty() || path.ends_with('/') { format!("{path}index.html") } else { path.to_string() };
    // Settings and keys are kept in files with a dot in front.
    let is_hidden = path.split('/').any(|part| part.starts_with('.'));
    let found = files::resolve(root, &path).ok().filter(|full| !is_hidden && full.is_file()).and_then(|full| std::fs::read(full).ok());
    match found {
        Some(body) => ("200 OK", kind_of(&path), body),
        None => ("404 Not Found", TEXT, format!("There is no {path} in this folder.").into_bytes()),
    }
}

fn unescape(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut plain = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let code = (bytes[at] == b'%').then(|| path.get(at + 1..at + 3)).flatten().and_then(|hex| u8::from_str_radix(hex, 16).ok());
        plain.push(code.unwrap_or(bytes[at]));
        at += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&plain).to_string()
}

fn kind_of(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or_default().to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "pdf" => "application/pdf",
        "txt" | "md" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder() -> PathBuf {
        let path = std::env::temp_dir().join(format!("loudio-servers-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(path.join("my pages")).unwrap();
        std::fs::write(path.join("index.html"), "<h1>Hi</h1>").unwrap();
        std::fs::write(path.join("my pages/a.css"), "b{}").unwrap();
        std::fs::write(path.join(".env"), "KEY=1").unwrap();
        path.canonicalize().unwrap()
    }

    #[test]
    fn only_scripts_that_show_something_are_offered() {
        let root = folder();
        let package = r#"{"scripts":{"build":"vite build","dev":"vite","start:api":"node api.js","start;rm":"x","test":"x"}}"#;
        std::fs::write(root.join("package.json"), package).unwrap();
        let names: Vec<String> = choices(&root).into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["dev", "start:api", PLAIN]);
        assert_eq!(runner(&root), "npm");
        std::fs::write(root.join("yarn.lock"), "").unwrap();
        assert_eq!(runner(&root), "yarn");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cmd_gets_a_folder_it_can_work_in() {
        assert_eq!(for_cmd(Path::new(r"\\?\C:\Users\asha\shop")), Path::new(r"C:\Users\asha\shop"));
        for same in [r"C:\shop", r"\\?\UNC\office\shop", "/home/asha/shop"] {
            assert_eq!(for_cmd(Path::new(same)), Path::new(same));
        }
    }

    #[test]
    fn the_address_is_found_in_what_a_server_writes() {
        let found = |line: &str| address_in(&plain(line));
        assert_eq!(found("  \u{1b}[32m➜\u{1b}[39m  Local:   \u{1b}[36mhttp://localhost:5173/\u{1b}[39m"), Some("http://localhost:5173/".into()));
        assert_eq!(found("Listening on http://0.0.0.0:3000"), Some("http://localhost:3000/".into()));
        assert_eq!(found("See https://vite.dev/config for help"), None);
        assert_eq!(found("  Network: http://192.168.1.5:5173/"), None);
        assert_eq!(found("ready in 300 ms"), None);
    }

    #[test]
    fn pages_are_shown_and_nothing_else() {
        let root = folder();
        let get = |path: &str, host: &str| page_for(&root, &format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n"));
        assert_eq!(get("/", "localhost:4000").2, b"<h1>Hi</h1>");
        assert_eq!(get("/my%20pages/a.css?v=1", "127.0.0.1:4000").1, "text/css; charset=utf-8");
        for path in ["/.env", "/../x", "/%2e%2e/x", "/%2e%2e%2fx", "//etc/hosts", "/%2Fetc%2Fhosts", "/none.html", "/my%20pages"] {
            assert_eq!(get(path, "localhost").0, "404 Not Found", "{path}");
        }
        // A website that points its own name at this computer.
        assert_eq!(get("/", "evil.example:4000").0, "403 Forbidden");
        assert_eq!(page_for(&root, "POST / HTTP/1.1\r\nHost: localhost\r\n\r\n").0, "403 Forbidden");
        std::fs::remove_dir_all(root).unwrap();
    }
}
