//! An approved issue on its way to GitHub, by either way the person chose, and
//! back again. Nothing here runs by itself: each post is one press.

use std::{fs, path::Path, time::Duration};

use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use reqwest::Method;
use serde::Serialize;
use serde_json::{json, Value};

use super::{
    book::{Issue, IssueState, Kind, Note, Posted},
    change,
    github::{self, ask, Me, Place},
    now_ms,
};

/// Letters of one part of a picture; a comment may have 65,536.
const PART: usize = 64_000;
const MOST_PARTS: usize = 6;
/// How long GitHub's job may take to put a picture in its place.
const PATIENCE: Duration = Duration::from_secs(180);
/// Issues read to find one about the same failure.
const MOST_PAGES: u32 = 10;
/// Of an address. Windows opens no longer ones; GitHub refuses them over 8,000.
const MOST_ADDRESS: usize = if cfg!(windows) { 2_000 } else { 7_500 };

/// What became of it.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Done {
    /// What looks private and was not agreed to. If there is any, nothing was done.
    pub private: Vec<String>,
    /// It was there before: posted in the browser, without Loudio being told.
    pub is_there: bool,
    /// The number of the older issue it was added to, or belongs to.
    pub added_to: Option<u64>,
    /// To be put on the clipboard: the address could not hold it.
    pub copy: Option<String>,
    #[serde(skip)]
    pub address: String,
}

// --- What looks private ------------------------------------------------------------

/// Places on the disk, addresses and files, and those `names` that are in it.
/// The person decides: a name that is in no list cannot be found here.
pub fn private(text: &str, names: &[String]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        let word = word.trim_matches(|c: char| "()[]<>{},;:!?\"'`“”‘’.".contains(c));
        let is_path = word.starts_with(['~', '\\']) || word.starts_with('/') && word.len() > 1 || word.get(1..3) == Some(":\\");
        let is_file = word.rsplit_once('.').is_some_and(|(name, kind)| {
            // "alpha.11" and "1.1.0" are versions, `app.closed` is one of Loudio's codes.
            !name.is_empty() && FILES.contains(&kind.to_lowercase().as_str())
        });
        let is_mail = word.split_once('@').is_some_and(|(_, after)| !after.is_empty());
        if is_path || is_file || is_mail || word.contains("://") {
            found.push(word.into());
        }
    }
    let small = text.to_lowercase();
    for name in names {
        let wanted = name.to_lowercase();
        let is_in = small.match_indices(&wanted).any(|(at, _)| {
            let is_edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
            is_edge(small[..at].chars().next_back()) && is_edge(small[at + wanted.len()..].chars().next())
        });
        if is_in {
            found.push(name.clone());
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    found.retain(|one| seen.insert(one.to_lowercase()));
    found
}

const FILES: &[&str] = &[
    "txt", "md", "pdf", "doc", "docx", "xls", "xlsx", "csv", "ppt", "pptx", "jpg", "jpeg", "png", "heic", "gif", "svg", "mp3", "wav", "m4a", "mp4", "mov",
    "zip", "json", "rs", "ts", "tsx", "js", "py", "html", "css", "toml", "yaml", "yml", "env", "key", "pem", "log", "app", "dmg", "exe", "deb", "com", "org",
    "net", "in", "io", "dev",
];

// --- The text ----------------------------------------------------------------------

/// Unseen on the page. The code lets the next computer find the same failure.
fn mark_line(mark: &str, code: Option<&str>) -> String {
    format!("<!-- loudio-report {mark} {} -->", code.unwrap_or("-"))
}

/// Of a failure or a missing thing: the same one has the same code everywhere.
fn code_of(note: &Note, names: &[String]) -> Option<String> {
    let is_plain = note.code.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_/".contains(&b));
    (note.feedback.is_none() && is_plain && matches!(note.kind, Kind::Problem | Kind::Missing | Kind::HardToFind) && !note.code.starts_with("other.")).then(|| {
        // These are one code for every tool, model or part, which `detail` begins with.
        let is_wide = note.code.starts_with("work.") || ["models.not-downloaded", "setup.not-installed"].contains(&note.code.as_str());
        // Without one, it is the reason itself. The person cannot see this line, so
        // nothing that looks private is in it.
        let with = note.detail.split_once(": ").map_or(note.detail.as_str(), |(with, _)| with);
        let is_name = with.len() < note.detail.len() || !with.contains(char::is_whitespace);
        let with = if is_name && private(with, names).is_empty() { with } else { "" };
        let with: String = with.chars().take(60).map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
        // Two dashes would end the hidden line too early.
        let with = with.split('-').filter(|word| !word.is_empty()).collect::<Vec<_>>().join("-");
        if is_wide && !with.is_empty() { format!("{}/{with}", note.code) } else { note.code.clone() }
    })
}

fn has_mark(issue: &Value, mark: &str) -> bool {
    issue["body"].as_str().is_some_and(|body| body.contains(&format!("<!-- loudio-report {mark} ")))
}

fn has_code(issue: &Value, code: &str) -> bool {
    issue["body"].as_str().is_some_and(|body| body.contains("<!-- loudio-report ") && body.contains(&format!(" {code} -->")))
}

/// How the first text of an issue starts that Loudio opened. One made in the
/// browser holds the whole report instead.
const FIRST: &str = "Reported from Loudio by its tester. The report is in the first comment.";

fn is_from_browser(issue: &Value, mark: &str) -> bool {
    has_mark(issue, mark) && !issue["body"].as_str().unwrap_or_default().starts_with(FIRST)
}

/// The first that `is_it` accepts, the newest first.
async fn find(place: &Place, me: Option<&Me>, is_it: impl Fn(&Value) -> bool) -> Result<Option<Value>> {
    for page in 1..=MOST_PAGES {
        let some = ask(place, me, Method::GET, &format!("/issues?state=all&per_page=100&page={page}"), None).await?;
        let some = some.as_array().cloned().unwrap_or_default();
        let count = some.len();
        if let Some(found) = some.into_iter().find(|issue| issue["pull_request"].is_null() && is_it(issue)) {
            return Ok(Some(found));
        }
        if count < 100 {
            break;
        }
    }
    Ok(None)
}

fn is_open_with(issue: &Value, code: Option<&str>) -> bool {
    issue["state"] == "open" && code.is_some_and(|code| has_code(issue, code))
}

// --- The notes ---------------------------------------------------------------------

fn note_of(dir: &Path, id: &str) -> Result<(Note, Issue)> {
    let mut found = None;
    change(dir, |book| {
        found = book.notes.iter().find(|note| note.id == id).cloned();
        false
    })?;
    let note = found.context("This is not there any more.")?;
    let issue = note.issue.clone().context("Approve it first.")?;
    Ok((note, issue))
}

fn with_issue(dir: &Path, id: &str, with: impl FnOnce(&mut Issue)) -> Result<()> {
    let mut is_there = false;
    change(dir, |book| {
        let Some(issue) = book.notes.iter_mut().find(|note| note.id == id).and_then(|note| note.issue.as_mut()) else { return false };
        with(issue);
        is_there = true;
        true
    })?;
    ensure!(is_there, "This is not there any more.");
    Ok(())
}

/// The same for both ways: what was posted in the browser is found by the other.
fn mark_of(dir: &Path, id: &str, issue: &Issue) -> Result<String> {
    if let Some(mark) = &issue.mark {
        return Ok(mark.clone());
    }
    let mark = uuid::Uuid::new_v4().simple().to_string();
    with_issue(dir, id, |issue| issue.mark = Some(mark.clone()))?;
    Ok(mark)
}

/// Not agreed to yet, in an issue that may be posted.
fn check(issue: &Issue, names: &[String], agreed: &[String]) -> Result<Vec<String>> {
    ensure!(issue.state == IssueState::Approved, "Approve it first.");
    let found = private(&format!("{}\n{}", issue.title, issue.text), names);
    Ok(found.into_iter().filter(|one| !agreed.contains(one)).collect())
}

// --- Signed in ---------------------------------------------------------------------

/// Only one at a time, or two presses would make two issues.
static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The one that is being posted or taken back. It cannot be changed or deleted
/// meanwhile: what the person took out of it would still go out.
static ON_ITS_WAY: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

pub fn is_on_its_way(id: &str) -> bool {
    ON_ITS_WAY.lock().unwrap_or_else(|broken| broken.into_inner()).as_deref() == Some(id)
}

struct OnItsWay;

impl OnItsWay {
    fn start(id: &str) -> Self {
        *ON_ITS_WAY.lock().unwrap_or_else(|broken| broken.into_inner()) = Some(id.into());
        Self
    }
}

impl Drop for OnItsWay {
    fn drop(&mut self) {
        *ON_ITS_WAY.lock().unwrap_or_else(|broken| broken.into_inner()) = None;
    }
}

pub async fn post(dir: &Path, place: &Place, me: &Me, id: &str, names: &[String], agreed: &[String], version: &str) -> Result<Done> {
    let _one = ONE.lock().await;
    let _going = OnItsWay::start(id);
    let (note, issue) = note_of(dir, id)?;
    let private = check(&issue, names, agreed)?;
    if !private.is_empty() {
        return Ok(Done { private, ..Default::default() });
    }
    let code = code_of(&note, names);
    let code = code.as_deref();
    let mark = mark_of(dir, id, &issue)?;

    // Its page was opened in the browser before, and Create pressed there.
    if issue.mark.is_some() && !issue.is_out() && find(place, Some(me), |found| is_from_browser(found, &mark)).await?.is_some() {
        posted_there(dir, id)?;
        return Ok(Done { is_there: true, ..Default::default() });
    }

    // First, so that nothing stands on GitHub if a picture does not get there.
    let pictures = match place.pictures_issue {
        Some(to) if !issue.pictures.is_empty() => send_pictures(dir, place, me, id, &issue, to).await?,
        _ => Vec::new(),
    };

    let mut posted = match issue.posted.clone() {
        Some(posted) => posted,
        None => {
            // An earlier try may have got further than Loudio knows.
            let is_mine = |found: &Value| has_mark(found, &mark) && found["user"]["id"] == me.id;
            let found = match find(place, Some(me), is_mine).await? {
                Some(found) => Some((found, true)),
                None => find(place, Some(me), |found| is_open_with(found, code)).await?.map(|found| (found, false)),
            };
            let (on_github, is_new) = match found {
                Some(found) => found,
                None => {
                    // Only a title and one line: what is changed or closed on GitHub can
                    // still be read, but a deleted comment is gone.
                    let body = format!("{FIRST}\n\n{}", mark_line(&mark, code));
                    with_issue(dir, id, |issue| issue.begun = true)?;
                    let made = ask(place, Some(me), Method::POST, "/issues", Some(json!({ "title": issue.title, "body": body }))).await;
                    // A clear no: then it is not there.
                    if made.as_ref().is_err_and(|error| github::status_of(error).is_some_and(|status| status < 500)) {
                        with_issue(dir, id, |issue| issue.begun = false)?;
                    }
                    (made?, true)
                }
            };
            let number = on_github["number"].as_u64().context("GitHub did not say which issue it is")?;
            let posted = Posted { number: Some(number), comment: None, is_new, at_ms: now_ms() };
            with_issue(dir, id, |issue| issue.posted = Some(posted.clone()))?;
            posted
        }
    };
    let number = posted.number.context("It was posted in the browser.")?;

    let shown: String = pictures.iter().map(|name| format!("\n\n![Picture]({})", github::picture_address(place, name))).collect();
    let text = format!("{}{shown}\n\n_Posted from Loudio {version}._\n\n{}", issue.text, mark_line(&mark, None));
    let comment = match my_comment(place, me, number, &mark).await? {
        Some(comment) => comment,
        None => {
            let made = ask(place, Some(me), Method::POST, &format!("/issues/{number}/comments"), Some(json!({ "body": text }))).await;
            if made.as_ref().is_err_and(is_gone) {
                // Someone deleted the issue. The next press makes a new one.
                with_issue(dir, id, |issue| (issue.posted, issue.begun) = (None, false))?;
                bail!("The issue is not on GitHub any more. Press Post again to make a new one.");
            }
            made?["id"].as_u64().context("GitHub did not say which comment it is")?
        }
    };
    posted.comment = Some(comment);
    let added_to = (!posted.is_new).then_some(number);
    with_issue(dir, id, |issue| {
        issue.posted = Some(posted);
        issue.begun = false;
        issue.state = IssueState::Posted;
    })?;
    Ok(Done { added_to, ..Default::default() })
}

/// The comment of an earlier try whose answer got lost.
async fn my_comment(place: &Place, me: &Me, number: u64, mark: &str) -> Result<Option<u64>> {
    for page in 1..=MOST_PAGES {
        let some = match ask(place, Some(me), Method::GET, &format!("/issues/{number}/comments?per_page=100&page={page}"), None).await {
            // Its issue was deleted, and it with it.
            Err(error) if is_gone(&error) => return Ok(None),
            some => some?,
        };
        let some = some.as_array().cloned().unwrap_or_default();
        if let Some(found) = some.iter().find(|comment| has_mark(comment, mark) && comment["user"]["id"] == me.id) {
            return Ok(found["id"].as_u64());
        }
        if some.len() < 100 {
            break;
        }
    }
    Ok(None)
}

/// Sends them as text, in parts, to the issue whose job makes files of them.
async fn send_pictures(dir: &Path, place: &Place, me: &Me, id: &str, issue: &Issue, to: u64) -> Result<Vec<String>> {
    let mut texts = Vec::new();
    for name in &issue.pictures {
        let text = BASE64.encode(fs::read(dir.join("pictures").join(name)).context("A picture could not be read")?);
        ensure!(text.len() <= PART * MOST_PARTS, "One of the pictures is too large to send. Take it out, or use a smaller one.");
        texts.push((uuid::Uuid::new_v4().simple().to_string(), text));
    }
    // Known before they go, so that Take back removes them whatever happens.
    let new: Vec<String> = texts.iter().map(|(picture, _)| picture.clone()).collect();
    with_issue(dir, id, |issue| issue.sent.extend(new.iter().cloned()))?;
    let mut waiting = Vec::new();
    for (picture, text) in &texts {
        // Base64 is ASCII, so any place is a good one to cut.
        let parts: Vec<&str> = (0..text.len()).step_by(PART).map(|at| &text[at..text.len().min(at + PART)]).collect();
        for (at, part) in parts.iter().enumerate() {
            let body = format!("<!-- loudio-picture {picture} {}/{}\n{part}\n-->", at + 1, parts.len());
            let made = ask(place, Some(me), Method::POST, &format!("/issues/{to}/comments"), Some(json!({ "body": body }))).await?;
            waiting.push(made["id"].as_u64().context("GitHub did not take a picture")?);
        }
    }
    // The job deletes the parts once it is done with them.
    let started = std::time::Instant::now();
    while let Some(part) = waiting.last() {
        match ask(place, Some(me), Method::GET, &format!("/issues/comments/{part}"), None).await {
            Err(error) if github::status_of(&error) == Some(404) => {
                waiting.pop();
                continue;
            }
            Err(error) if github::status_of(&error).is_some_and(|status| status < 500) => return Err(error),
            _ => {}
        }
        ensure!(started.elapsed() < PATIENCE, "GitHub has not taken the pictures yet, so nothing was posted. Try again later, or take them out.");
        tokio::time::sleep(if cfg!(test) { Duration::from_millis(10) } else { Duration::from_secs(5) }).await;
    }
    let names: Vec<String> = new.iter().map(|picture| format!("{}-{picture}.jpg", me.id)).collect();
    for name in &names {
        ensure!(github::is_there(place, name).await, "GitHub did not take one of the pictures, so nothing was posted. Take it out, or try again later.");
    }
    Ok(names)
}

/// Deletes the text and the pictures. An issue that Loudio opened is closed; its
/// title stays, as only the owner of the repository can delete an issue.
pub async fn take_back(dir: &Path, place: &Place, me: Option<&Me>, id: &str) -> Result<()> {
    let _one = ONE.lock().await;
    let _going = OnItsWay::start(id);
    let (_, issue) = note_of(dir, id)?;
    let mark = issue.mark.as_deref().unwrap_or_default();
    let mut posted = issue.posted.clone();
    if posted.is_none() && issue.begun {
        // The answer got lost, so Loudio does not know its number.
        let me = me.context("Sign in to GitHub first.")?;
        let found = find(place, Some(me), |found| has_mark(found, mark) && found["user"]["id"] == me.id).await?;
        posted = found.map(|found| Posted { number: found["number"].as_u64(), comment: None, is_new: true, at_ms: 0 });
    }
    if let Some(number) = posted.as_ref().and_then(|posted| posted.number) {
        let posted = posted.as_ref().context("It is not on GitHub.")?;
        let me = me.context("Sign in to GitHub first.")?;
        let comment = match posted.comment {
            Some(comment) => Some(comment),
            None => my_comment(place, me, number, mark).await?,
        };
        if let Some(comment) = comment {
            gone(ask(place, Some(me), Method::DELETE, &format!("/issues/comments/{comment}"), None).await)?;
        }
        if posted.is_new {
            gone(ask(place, Some(me), Method::PATCH, &format!("/issues/{number}"), Some(github::closed())).await)?;
        }
    }
    if let (Some(to), Some(me)) = (place.pictures_issue, me) {
        for picture in &issue.sent {
            let body = format!("<!-- loudio-picture {picture} remove -->");
            ask(place, Some(me), Method::POST, &format!("/issues/{to}/comments"), Some(json!({ "body": body }))).await?;
        }
    }
    // In the browser only the person sees what is there. If they are wrong, the mark
    // still finds it.
    let is_known = is_out_of_reach(&issue);
    with_issue(dir, id, |issue| {
        issue.state = IssueState::Draft;
        (issue.posted, issue.sent, issue.begun) = (None, Vec::new(), false);
        if !is_known {
            issue.mark = None;
        }
    })
}

/// Whether Loudio put it on GitHub, and so has to be signed in to take it back.
pub fn is_from_here(dir: &Path, id: &str) -> Result<bool> {
    let (_, issue) = note_of(dir, id)?;
    Ok(issue.is_out() && !is_out_of_reach(&issue))
}

/// Posted in the browser.
fn is_out_of_reach(issue: &Issue) -> bool {
    issue.posted.as_ref().is_some_and(|posted| posted.number.is_none())
}

/// GitHub says that it was there once, or that it is not there.
fn is_gone(error: &anyhow::Error) -> bool {
    matches!(github::status_of(error), Some(404 | 410))
}

/// What someone deleted already is as good.
fn gone(answer: Result<Value>) -> Result<()> {
    match answer {
        Err(error) if !is_gone(&error) => Err(error),
        _ => Ok(()),
    }
}

// --- In the browser ----------------------------------------------------------------

/// The page to open: a new issue, filled in, or the older one about the same
/// failure, whose comment has to be pasted.
pub async fn page(dir: &Path, place: &Place, id: &str, names: &[String], agreed: &[String]) -> Result<Done> {
    let (note, issue) = note_of(dir, id)?;
    let private = check(&issue, names, agreed)?;
    if !private.is_empty() {
        return Ok(Done { private, ..Default::default() });
    }
    let code = code_of(&note, names);
    let code = code.as_deref();
    let mark = mark_of(dir, id, &issue)?;
    // The page was opened before, and Create pressed there.
    if issue.mark.is_some() {
        let there = find(place, None, |found| has_mark(found, &mark)).await.unwrap_or_default();
        if let Some(number) = there.and_then(|found| found["number"].as_u64()) {
            return Ok(Done { is_there: true, address: issue_address(place, number), ..Default::default() });
        }
    }
    // Read without a sign-in. If that fails, a new issue is no harm.
    let older = match code {
        Some(_) => find(place, None, |found| is_open_with(found, code)).await.unwrap_or_default(),
        None => None,
    };
    if let Some(number) = older.and_then(|found| found["number"].as_u64()) {
        return Ok(Done { added_to: Some(number), copy: Some(format!("{}\n\n{}", issue.text, mark_line(&mark, None))), address: issue_address(place, number), ..Default::default() });
    }
    let text = format!("{}\n\n{}", issue.text, mark_line(&mark, code));
    let start = format!("{}/{}/issues/new?title={}", place.web, place.repo, escaped(&issue.title));
    let whole = format!("{start}&body={}", escaped(&text));
    if whole.len() <= MOST_ADDRESS {
        return Ok(Done { address: whole, ..Default::default() });
    }
    // A long title in some scripts is too long by itself.
    let address = if start.len() <= MOST_ADDRESS { start } else { format!("{}/{}/issues/new", place.web, place.repo) };
    Ok(Done { copy: Some(text), address, ..Default::default() })
}

pub fn issue_address(place: &Place, number: u64) -> String {
    format!("{}/{}/issues/{number}", place.web, place.repo)
}

fn escaped(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, b| {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
        out
    })
}

/// The person says it is posted: Loudio does not see what happens in the browser.
pub fn posted_there(dir: &Path, id: &str) -> Result<()> {
    let (_, issue) = note_of(dir, id)?;
    ensure!(issue.state == IssueState::Approved && issue.posted.is_none(), "Approve it first.");
    with_issue(dir, id, |issue| {
        issue.posted = Some(Posted { number: None, comment: None, is_new: true, at_ms: now_ms() });
        issue.state = IssueState::Posted;
    })
}

/// The pictures in a folder of their own, to be dragged into the page.
pub fn pictures_folder(dir: &Path, id: &str) -> Result<std::path::PathBuf> {
    let (_, issue) = note_of(dir, id)?;
    ensure!(!issue.pictures.is_empty(), "It has no pictures.");
    let folder = dir.join("for-github");
    if folder.exists() {
        fs::remove_dir_all(&folder)?;
    }
    fs::create_dir_all(&folder)?;
    for (at, name) in issue.pictures.iter().enumerate() {
        fs::copy(dir.join("pictures").join(name), folder.join(format!("Picture {}.jpg", at + 1))).context("A picture could not be read")?;
    }
    Ok(folder)
}

/// The copies are only there while they are needed.
pub fn clear_folder(dir: &Path) {
    let _ = fs::remove_dir_all(dir.join("for-github"));
}

#[cfg(test)]
#[path = "post_tests.rs"]
mod tests;
