//! A browser inside Loudio's window, for the person and, with their OK, for
//! the model.
//!
//! The page is in a web view of its own, made directly and not as one of
//! Tauri's. A page in one of those could call every command Loudio has, such
//! as writing files: Tauri limits only its plugins' commands unless told
//! otherwise. This one has no way to Loudio at all. Loudio only asks it
//! questions ([`page.js`]), and its cookies are kept apart.

mod rules;

#[cfg(target_os = "linux")]
mod linux;

use std::{
    cell::RefCell,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};
use wry::{
    dpi::{LogicalPosition, LogicalSize},
    NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder,
};

pub use rules::{covers, site, Verdict};
use rules::{address, is_web, Facts};

/// The address, title and loading of the page, after each change.
const STATE_EVENT: &str = "browser://state";
/// The model opened a page: the window shows the browser.
const SHOW_EVENT: &str = "browser://show";

const PAGE_SCRIPT: &str = include_str!("page.js");
/// The bar to draw and write on a page with.
const NOTES_SCRIPT: &str = include_str!("annotate.js");
static HAS_TOOLS: AtomicBool = AtomicBool::new(true);
/// A page is given this long to come, and then read as it is.
const LOAD_WITHIN: Duration = Duration::from_secs(20);
/// How long Loudio's cursor takes to reach a thing, and to be noticed there.
const GLIDE: Duration = Duration::from_millis(520);
/// Nothing new for this long: the page is ready to read.
const QUIET_FOR: Duration = Duration::from_millis(700);

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    is_open: bool,
    url: String,
    title: String,
    is_loading: bool,
    /// Something to tell the person, such as a file that was saved.
    notice: String,
}

static STATE: Mutex<(State, Option<Instant>)> = Mutex::new((
    State { is_open: false, url: String::new(), title: String::new(), is_loading: false, notice: String::new() },
    None,
));

fn change_state(app: &AppHandle, change: impl FnOnce(&mut State)) {
    let state = {
        let mut now = STATE.lock().unwrap_or_else(|broken| broken.into_inner());
        change(&mut now.0);
        now.1 = Some(Instant::now());
        now.0.clone()
    };
    let _ = app.emit_to("main", STATE_EVENT, state);
}

fn state() -> State {
    STATE.lock().map(|now| now.0.clone()).unwrap_or_default()
}

struct Open {
    view: WebView,
    /// Where it is in the window, on Linux.
    #[cfg(target_os = "linux")]
    place: linux::Place,
    /// Its cookies and cache; it has to outlive the view.
    _context: WebContext,
}

thread_local! {
    /// On the main thread only: a web view cannot be used from another.
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

/// Where the browser goes, in the window's own measure.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Bounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Bounds {
    fn rect(self) -> Rect {
        Rect {
            position: LogicalPosition::new(self.x, self.y).into(),
            size: LogicalSize::new(self.width.max(1.0), self.height.max(1.0)).into(),
        }
    }
}

/// Does something on the main thread and waits for it.
async fn on_main<T: Send + 'static>(app: &AppHandle, doing: impl FnOnce(&AppHandle) -> T + Send + 'static) -> Result<T> {
    let (tell, told) = tokio::sync::oneshot::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = tell.send(doing(&handle));
    })?;
    told.await.map_err(|_| anyhow!("The browser did not answer"))
}

async fn with_view<T: Send + 'static>(app: &AppHandle, doing: impl FnOnce(&Open) -> Result<T> + Send + 'static) -> Result<T> {
    on_main(app, |_| OPEN.with_borrow(|open| doing(open.as_ref().ok_or_else(|| anyhow!("The browser is not open."))?))).await?
}

fn data_dir(app: &AppHandle) -> Result<PathBuf> {
    let dir = crate::paths::app_data_dir(app)?.join("browser");
    std::fs::create_dir_all(&dir)?;
    // The cookies in it are the person's sign-ins.
    #[cfg(unix)]
    std::fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    Ok(dir)
}

/// A name in the person's Downloads that is free. What a site calls its file
/// is only a suggestion: no folders, no hidden files.
fn download_path(app: &AppHandle, suggested: &std::path::Path) -> Option<PathBuf> {
    let folder = app.path().download_dir().ok()?;
    let name = suggested.file_name()?.to_string_lossy().trim_start_matches('.').to_string();
    let name = if name.is_empty() { "download".to_string() } else { name };
    let (stem, extension) = match name.rfind('.') {
        Some(at) if at > 0 => name.split_at(at),
        _ => (name.as_str(), ""),
    };
    (1..1000)
        .map(|n| folder.join(if n == 1 { name.clone() } else { format!("{stem} {n}{extension}") }))
        .find(|path| !path.exists())
}

/// Websites, and what they make themselves for a part of a page. No files of
/// this computer and no links into other apps, whoever asks.
fn may_load(url: &str) -> bool {
    tauri::Url::parse(url).is_ok_and(|url| is_web(&url) || matches!(url.scheme(), "about" | "blob" | "data"))
}

/// Makes the view, hidden until the window says where it goes. Main thread.
fn make(app: &AppHandle) -> Result<Open> {
    let mut context = WebContext::new(Some(data_dir(app)?));
    let on_state = app.clone();
    let on_title = app.clone();
    let on_download = app.clone();
    let on_saved = app.clone();
    let in_same = app.clone();
    let builder = WebViewBuilder::new_with_web_context(&mut context)
        .with_visible(false)
        .with_focused(false)
        .with_bounds(Bounds { x: 0.0, y: 0.0, width: 900.0, height: 700.0 }.rect())
        .with_background_color((255, 255, 255, 255))
        .with_back_forward_navigation_gestures(true)
        .with_navigation_handler(|url| may_load(&url))
        // One page at a time: what wants a window of its own comes here.
        .with_new_window_req_handler(move |url, _| {
            if tauri::Url::parse(&url).is_ok_and(|url| is_web(&url)) {
                let _ = in_same.run_on_main_thread(move || {
                    OPEN.with_borrow(|open| open.as_ref().map(|open| open.view.load_url(&url)));
                });
            }
            NewWindowResponse::Deny
        })
        .with_on_page_load_handler(move |event, url| {
            if matches!(event, PageLoadEvent::Finished) && HAS_TOOLS.load(Ordering::SeqCst) {
                let _ = on_state.run_on_main_thread(|| {
                    OPEN.with_borrow(|open| open.as_ref().map(|open| open.view.evaluate_script(NOTES_SCRIPT)));
                });
            }
            change_state(&on_state, |state| {
                state.is_loading = matches!(event, PageLoadEvent::Started);
                state.notice.clear();
                state.url = url;
            });
        })
        .with_document_title_changed_handler(move |title| {
            change_state(&on_title, |state| state.title = title.chars().take(200).collect());
        })
        .with_download_started_handler(move |_, path| match download_path(&on_download, path) {
            Some(free) => {
                *path = free;
                true
            }
            None => false,
        })
        .with_download_completed_handler(move |_, path, saved| {
            let name = path.as_deref().and_then(|path| path.file_name()).map(|name| name.to_string_lossy().to_string());
            change_state(&on_saved, |state| {
                state.notice = match (saved, name) {
                    (true, Some(name)) => format!("Saved {name} in Downloads."),
                    (true, None) => "Saved in Downloads.".into(),
                    _ => "The file could not be saved.".into(),
                };
            });
        });
    let window = app.get_webview_window("main").ok_or_else(|| anyhow!("Loudio's window is not open."))?;

    #[cfg(target_os = "linux")]
    {
        use wry::WebViewBuilderExtUnix;
        let place = linux::Place::make(&window)?;
        let view = builder.build_gtk(place.holder()).context("The browser could not start")?;
        Ok(Open { view, place, _context: context })
    }
    #[cfg(not(target_os = "linux"))]
    {
        // From macOS 14 its cookies are its own; before, the system shares
        // them between the web views of one app.
        #[cfg(target_os = "macos")]
        let builder = {
            use wry::WebViewBuilderExtDarwin;
            builder.with_data_store_identifier(*b"loudio-browser-1")
        };
        let view = builder.build_as_child(&window).context("The browser could not start")?;
        Ok(Open { view, _context: context })
    }
}

async fn ensure_open(app: &AppHandle) -> Result<()> {
    on_main(app, |app| {
        OPEN.with_borrow_mut(|open| -> Result<()> {
            if open.is_none() {
                *open = Some(make(app)?);
                change_state(app, |state| state.is_open = true);
            }
            Ok(())
        })
    })
    .await?
}

async fn load(app: &AppHandle, url: tauri::Url) -> Result<()> {
    ensure_open(app).await?;
    let address = url.to_string();
    change_state(app, |state| {
        state.url = address.clone();
        state.title.clear();
        state.notice.clear();
        state.is_loading = true;
    });
    with_view(app, move |open| Ok(open.view.load_url(&address)?)).await
}

/// Asks the page something and gives its answer, which is never trusted.
async fn ask(app: &AppHandle, question: Value) -> Result<Value> {
    let script = PAGE_SCRIPT.replace("__ASK__", &question.to_string());
    let (tell, told) = tokio::sync::oneshot::channel();
    let tell = Mutex::new(Some(tell));
    with_view(app, move |open| {
        open.view.evaluate_script_with_callback(&script, move |answer| {
            if let Some(tell) = tell.lock().ok().and_then(|mut tell| tell.take()) {
                let _ = tell.send(answer);
            }
        })?;
        Ok(())
    })
    .await?;
    let answer = tokio::time::timeout(Duration::from_secs(10), told)
        .await
        .map_err(|_| anyhow!("The page does not answer."))?
        .map_err(|_| anyhow!("The page was closed."))?;
    // The script gives JSON as a text, and the view gives that text as JSON.
    let text: String = serde_json::from_str(&answer).unwrap_or(answer);
    let answer: Value = serde_json::from_str(&text).map_err(|_| anyhow!("The page cannot be read."))?;
    match answer["error"].as_str() {
        Some(_) => Err(anyhow!("The page cannot be read.")),
        None => Ok(answer),
    }
}

/// Waits until the page has come and is quiet.
async fn settle(app: &AppHandle) {
    let started = Instant::now();
    tokio::time::sleep(Duration::from_millis(350)).await;
    while started.elapsed() < LOAD_WITHIN {
        let is_quiet = STATE
            .lock()
            .is_ok_and(|now| !now.0.is_loading && now.1.is_none_or(|at| at.elapsed() >= QUIET_FOR));
        if is_quiet && ask(app, json!({ "do": "state" })).await.is_ok_and(|page| page["ready"] == true) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

// --- For the model ------------------------------------------------------------------

/// The site of the page that is open now.
pub fn current_site() -> Option<String> {
    site(&state().url)
}

/// Where `typed` leads: the whole address, and its site.
pub fn destination(typed: &str) -> Result<(String, String)> {
    let url = address(typed).ok_or_else(|| anyhow!("That is not the address of a website."))?;
    let site = site(url.as_str()).ok_or_else(|| anyhow!("That is not the address of a website."))?;
    Ok((url.to_string(), site))
}

pub async fn open(app: &AppHandle, address: &str) -> Result<()> {
    let url = tauri::Url::parse(address)?;
    if !is_web(&url) {
        return Err(anyhow!("That is not the address of a website."));
    }
    load(app, url).await?;
    let _ = app.emit_to("main", SHOW_EVENT, ());
    settle(app).await;
    Ok(())
}

/// What is on a page, as text with a number before each thing that can be used.
pub struct Page {
    pub text: String,
    /// It asks for a card.
    pub pays: bool,
}

/// Reads the page. `part` counts from 1; a part is `most` characters.
pub async fn look(app: &AppHandle, part: usize, most: usize) -> Result<Page> {
    let page = ask(app, json!({ "do": "look" })).await?;
    let text = page["text"].as_str().unwrap_or_default();
    let (shown, parts) = part_of(text, part, most);
    let mut told = format!("Page: {}\nAddress: {}\n", page["title"].as_str().unwrap_or_default(), page["url"].as_str().unwrap_or_default());
    if page["dialog"] == true {
        told.push_str("A window is open over the page; only that is shown.\n");
    }
    if page["robot"] == true {
        told.push_str("The page wants proof of not being a robot. Only the person can do that: use your_turn.\n");
    }
    if page["pays"] == true {
        told.push_str("The page takes the payment. Only the person does that, in the page: never ask them for a card.\n");
    }
    told.push_str(&shown);
    if part < parts {
        told.push_str(&format!("\n[Part {part} of {parts}. read_page with part {} shows more.]", part + 1));
    }
    Ok(Page { text: told, pays: page["pays"] == true })
}

/// The `part`th piece, cut between lines, and how many there are.
fn part_of(text: &str, part: usize, most: usize) -> (String, usize) {
    let mut parts = vec![String::new()];
    for line in text.lines() {
        let line: String = line.chars().take(most).collect();
        if let Some(last) = parts.last_mut() {
            if !last.is_empty() && last.chars().count() + line.chars().count() > most {
                parts.push(line + "\n");
            } else {
                last.push_str(&line);
                last.push('\n');
            }
        }
    }
    let count = parts.len();
    let at = part.clamp(1, count) - 1;
    (parts.swap_remove(at).trim_end().to_string(), count)
}

/// What is to be done to one thing on the page.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Click,
    Fill(String),
    Choose(String),
}

/// A thing on the page, its name there, what will be done to it, and what the
/// rules say of that.
pub struct Thing {
    pub label: String,
    pub act: Act,
    pub verdict: Verdict,
}

const GONE: &str = "That is not on the page any more. Use read_page and take a number from it.";

/// `None` if there is no such number on the page now.
pub async fn consider(app: &AppHandle, number: u64, act: Act) -> Result<Option<Thing>> {
    let facts = ask(app, json!({ "do": "facts", "number": number })).await?;
    if facts["gone"] == true {
        return Ok(None);
    }
    let facts: Facts = serde_json::from_value(facts).map_err(|_| anyhow!("The page cannot be read."))?;
    // Models also "choose" a link or a button, and mean a press.
    let act = if matches!(act, Act::Choose(_)) && facts.kind != "list" { Act::Click } else { act };
    let verdict = match &act {
        Act::Click => rules::click(&facts),
        Act::Fill(text) => rules::fill(&facts, text),
        Act::Choose(_) => Verdict::Free,
    };
    Ok(Some(Thing { label: facts.label, act, verdict }))
}

/// Does it, if the thing still has the name it was considered by.
pub async fn act(app: &AppHandle, number: u64, label: &str, act: &Act) -> Result<()> {
    let (what, text) = match act {
        Act::Click => ("click", ""),
        Act::Fill(text) => ("fill", text.as_str()),
        Act::Choose(text) => ("choose", text.as_str()),
    };
    // Loudio's cursor goes there first, for the person to see what is next.
    let aimed = ask(app, json!({ "do": "aim", "number": number, "label": label })).await?;
    if aimed["gone"] == true {
        return Err(anyhow!(GONE));
    }
    tokio::time::sleep(GLIDE).await;
    let done = ask(app, json!({ "do": what, "number": number, "label": label, "text": text })).await?;
    if done["gone"] == true {
        return Err(anyhow!(GONE));
    }
    if done["missing"] == true {
        return Err(anyhow!("There is no such choice in that list."));
    }
    settle(app).await;
    Ok(())
}

/// The page is the person's now: Loudio's cursor leaves it.
pub async fn rest(app: &AppHandle) {
    let _ = ask(app, json!({ "do": "rest" })).await;
}

// --- For the window -----------------------------------------------------------------

fn text_error(error: anyhow::Error) -> String {
    format!("{error:#}")
}

#[tauri::command]
pub fn browser_state() -> State {
    state()
}

/// Goes to an address, or searches for the words. Nothing opens the browser
/// as it was left.
#[tauri::command]
pub async fn browser_open(app: AppHandle, typed: Option<String>) -> Result<State, String> {
    match typed {
        Some(typed) => {
            let url = address(&typed).ok_or("That is not the address of a website.")?;
            load(&app, url).await.map_err(text_error)?;
        }
        None => ensure_open(&app).await.map_err(text_error)?,
    }
    Ok(state())
}

/// Puts the browser in its place in the window; without one it is hidden, and
/// goes on.
#[tauri::command]
pub async fn browser_place(app: AppHandle, bounds: Option<Bounds>) -> Result<(), String> {
    let placed = with_view(&app, move |open| {
        if let Some(bounds) = bounds {
            #[cfg(target_os = "linux")]
            open.place.put(bounds.x, bounds.y, bounds.width, bounds.height);
            #[cfg(not(target_os = "linux"))]
            open.view.set_bounds(bounds.rect())?;
        }
        #[cfg(target_os = "linux")]
        open.place.show(bounds.is_some());
        open.view.set_visible(bounds.is_some())?;
        Ok(())
    });
    // Not open is as good as hidden.
    match placed.await {
        Err(error) if bounds.is_some() => Err(text_error(error)),
        _ => Ok(()),
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    Back,
    Forward,
    Reload,
    Stop,
}

#[tauri::command]
pub async fn browser_go(app: AppHandle, step: Step) -> Result<(), String> {
    with_view(&app, move |open| {
        match step {
            Step::Back => open.view.evaluate_script("history.back()")?,
            Step::Forward => open.view.evaluate_script("history.forward()")?,
            Step::Reload => open.view.reload()?,
            Step::Stop => open.view.evaluate_script("window.stop()")?,
        }
        Ok(())
    })
    .await
    .map_err(text_error)
}

/// How large the page is shown: 1 is its own size.
#[tauri::command]
pub async fn browser_zoom(app: AppHandle, scale: f64) -> Result<(), String> {
    with_view(&app, move |open| Ok(open.view.zoom(scale.clamp(0.3, 3.0))?)).await.map_err(text_error)
}

/// Shows or hides the bar to draw and write with, on this page and the next.
#[tauri::command]
pub async fn browser_tools(app: AppHandle, is_shown: bool) -> Result<(), String> {
    HAS_TOOLS.store(is_shown, Ordering::SeqCst);
    let shown = with_view(&app, move |open| {
        if is_shown {
            open.view.evaluate_script(NOTES_SCRIPT)?;
        }
        Ok(open.view.evaluate_script(&format!("window.__loudioNotes?.show({is_shown})"))?)
    });
    // Not open is fine: the next page has them, or not.
    let _ = shown.await;
    Ok(())
}

/// The notes the person made on the page, once they pressed Add; else `None`.
/// They are asked for: the page has no way to send them.
#[tauri::command]
pub async fn browser_notes(app: AppHandle) -> Result<Option<String>, String> {
    let answer = ask(&app, json!({ "do": "notes" })).await.map_err(text_error)?;
    if answer["sent"] != true {
        return Ok(None);
    }
    let notes: Vec<String> = answer["notes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .take(30)
        .map(|note| note.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(500).collect())
        .collect();
    let address: String = state().url.chars().take(300).collect();
    Ok((!notes.is_empty()).then(|| format!("My notes on the page {address}:\n{}", notes.join("\n"))))
}

/// Closes the browser; with `forget`, also deletes its cookies and cache.
#[tauri::command]
pub async fn browser_close(app: AppHandle, forget: bool) -> Result<(), String> {
    if forget {
        ensure_open(&app).await.map_err(text_error)?;
        with_view(&app, |open| Ok(open.view.clear_all_browsing_data()?)).await.map_err(text_error)?;
    }
    on_main(&app, |app| {
        OPEN.with_borrow_mut(|open| {
            #[cfg(target_os = "linux")]
            if let Some(open) = open.as_ref() {
                open.place.leave();
            }
            *open = None;
        });
        change_state(app, |state| *state = State::default());
    })
    .await
    .map_err(text_error)
}

/// The page that is open, in the person's own browser.
#[tauri::command]
pub fn browser_open_outside() -> Result<(), String> {
    let url = tauri::Url::parse(&state().url).ok().filter(is_web).ok_or("No page is open.")?;
    crate::commands::open_outside(url.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_page_is_read_in_parts() {
        let text = "one\ntwo\nthree\nfour";
        assert_eq!(part_of(text, 1, 100), ("one\ntwo\nthree\nfour".into(), 1));
        assert_eq!(part_of(text, 1, 9), ("one\ntwo".into(), 3));
        assert_eq!(part_of(text, 2, 9), ("three".into(), 3));
        // Past the end is the end.
        assert_eq!(part_of(text, 9, 9), ("four".into(), 3));
        assert_eq!(part_of("", 1, 9), (String::new(), 1));
    }

    #[test]
    fn a_page_cannot_open_files_or_apps() {
        for url in ["https://example.com/", "about:blank", "blob:https://example.com/1", "data:text/html,x"] {
            assert!(may_load(url), "{url}");
        }
        for url in ["file:///etc/passwd", "tauri://localhost", "ipc://localhost", "asset://localhost/x", "tel:100", "zoommtg://x", "x"] {
            assert!(!may_load(url), "{url}");
        }
    }

    #[test]
    fn a_destination_names_its_site() {
        assert_eq!(destination("www.example.com/a").unwrap(), ("https://www.example.com/a".into(), "example.com".into()));
        assert!(destination("file:///etc/hosts").is_err());
    }
}
