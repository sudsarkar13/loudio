use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::{Arc, Mutex},
};

use super::*;
use crate::hindsight::{
    book::{Feedback, Matter, Sight},
    features,
};

/// A GitHub of its own: issues and comments in memory, over plain HTTP.
#[derive(Default)]
struct Hub {
    issues: Vec<Value>,
    comments: Vec<(u64, Value)>,
    /// Pictures the job has put in their place.
    files: Vec<String>,
    /// Does what is asked, and then loses the answer: "POST /issues".
    loses: Option<String>,
    /// Answers a new issue with 422.
    refuses: bool,
    /// Answers with 401.
    is_over: bool,
    seen: Vec<String>,
}

const ME: u64 = 11;

fn issue_body(hub: &Hub, number: usize) -> String {
    hub.issues[number - 1]["body"].as_str().unwrap().to_string()
}

fn reply(hub: &mut Hub, method: &str, path: &str, body: &Value) -> (u16, Value) {
    if let Some(name) = path.strip_prefix("/o/r/pictures/") {
        return (if hub.files.iter().any(|file| file == name) { 200 } else { 404 }, Value::Null);
    }
    if hub.is_over {
        return (401, json!({ "message": "Bad credentials" }));
    }
    let path = path.strip_prefix("/repos/o/r").unwrap();
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let page = if query.ends_with("page=1") { 0 } else { 1 };
    match (method, parts.as_slice()) {
        ("GET", ["issues"]) => (200, json!(hub.issues.iter().rev().skip(page * 100).take(100).collect::<Vec<_>>())),
        ("POST", ["issues"]) if hub.refuses => (422, json!({ "message": "No" })),
        ("POST", ["issues"]) => {
            let number = hub.issues.len() + 1;
            let mut made = body.clone();
            (made["number"], made["state"], made["user"]) = (json!(number), json!("open"), json!({ "id": ME }));
            hub.issues.push(made.clone());
            (201, made)
        }
        ("PATCH", ["issues", number]) => {
            hub.issues[number.parse::<usize>().unwrap() - 1]["state"] = body["state"].clone();
            (200, json!({}))
        }
        ("GET", ["issues", "comments", id]) => (if hub.comments.iter().any(|(_, one)| one["id"].to_string() == *id) { 200 } else { 404 }, json!({})),
        ("DELETE", ["issues", "comments", id]) => {
            let before = hub.comments.len();
            hub.comments.retain(|(_, one)| one["id"].to_string() != *id);
            (if hub.comments.len() < before { 204 } else { 404 }, Value::Null)
        }
        (_, ["issues", number, "comments"]) if hub.issues.get(number.parse::<usize>().unwrap() - 1).is_some_and(|issue| issue["state"] == "deleted") => (410, json!({})),
        ("GET", ["issues", number, "comments"]) => {
            let number: u64 = number.parse().unwrap();
            (200, json!(hub.comments.iter().filter(|(of, _)| *of == number).skip(page * 100).map(|(_, one)| one).collect::<Vec<_>>()))
        }
        ("POST", ["issues", number, "comments"]) => {
            let text = body["body"].as_str().unwrap();
            // The job of `docs/hindsight/`, in short.
            if let Some(rest) = text.strip_prefix("<!-- loudio-picture ") {
                let (picture, rest) = rest.split_once(' ').unwrap();
                if rest.starts_with("remove") {
                    hub.files.retain(|file| !file.contains(picture));
                } else {
                    let file = format!("{ME}-{picture}.jpg");
                    if !hub.files.contains(&file) {
                        hub.files.push(file);
                    }
                }
                return (201, json!({ "id": 999_999 }));
            }
            let id = 100 + hub.seen.len();
            let made = json!({ "id": id, "body": text, "user": { "id": ME } });
            hub.comments.push((number.parse().unwrap(), made.clone()));
            (201, made)
        }
        other => panic!("{other:?}"),
    }
}

fn github() -> (Place, Arc<Mutex<Hub>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    let hub = Arc::new(Mutex::new(Hub::default()));
    let shared = hub.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut text = Vec::new();
            let mut some = [0; 65_536];
            let (head, length) = loop {
                let count = stream.read(&mut some).unwrap_or(0);
                if count == 0 {
                    break (0, 0);
                }
                text.extend_from_slice(&some[..count]);
                if let Some(end) = text.windows(4).position(|four| four == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&text[..end]).to_lowercase();
                    let length = head.lines().find_map(|line| line.strip_prefix("content-length: ")).map_or(0, |length| length.parse().unwrap());
                    break (end + 4, length);
                }
            };
            if head == 0 {
                continue;
            }
            while text.len() < head + length {
                let count = stream.read(&mut some).unwrap();
                text.extend_from_slice(&some[..count]);
            }
            let first = String::from_utf8_lossy(&text[..head]).lines().next().unwrap().to_string();
            let mut words = first.split(' ');
            let (method, path) = (words.next().unwrap(), words.next().unwrap());
            let body = serde_json::from_slice(&text[head..]).unwrap_or(Value::Null);
            let mut hub = shared.lock().unwrap();
            let line = format!("{method} {}", path.split('?').next().unwrap().trim_start_matches("/repos/o/r"));
            hub.seen.push(line.clone());
            let (status, answer) = reply(&mut hub, method, path, &body);
            if hub.loses.as_deref() == Some(line.as_str()) {
                hub.loses = None;
                continue;
            }
            let answer = if answer.is_null() { String::new() } else { answer.to_string() };
            let _ = write!(stream, "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}", answer.len());
        }
    });
    let place =
        Place { web: at.clone(), api: at.clone(), files: at, repo: "o/r".into(), repo_id: 1, client_id: "test".into(), pictures_issue: None };
    (place, hub)
}

struct Folder(std::path::PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Notes with one failure, approved, and one picture of `size` bytes if any.
fn approved(size: usize) -> (Folder, String) {
    let dir = std::env::temp_dir().join(format!("loudio-hindsight-post-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(dir.join("pictures")).unwrap();
    let mut id = String::new();
    change(&dir, |book| {
        book.take(Sight::Seen(Matter::new(features::get("dictation"), "voice.not-typed", "Not typed")), "1", 5);
        true
    })
    .unwrap();
    change(&dir, |book| {
        let note = &mut book.notes[0];
        id = note.id.clone();
        let mut issue = super::super::issue::draft(note);
        issue.state = IssueState::Approved;
        if size > 0 {
            issue.pictures = vec!["a.jpg".into()];
            fs::write(dir.join("pictures/a.jpg"), vec![7; size]).unwrap();
        }
        note.issue = Some(issue);
        true
    })
    .unwrap();
    (Folder(dir), id)
}

fn kept(dir: &Folder, id: &str) -> Issue {
    note_of(&dir.0, id).unwrap().1
}

async fn go(dir: &Folder, place: &Place, id: &str) -> Result<Done> {
    post(&dir.0, place, &github::test_me(ME), id, &[], &[], "1").await
}

#[tokio::test]
async fn an_issue_is_posted_once_and_can_be_taken_back() {
    let (place, hub) = github();
    let (dir, id) = approved(0);
    assert_eq!(go(&dir, &place, &id).await.unwrap().added_to, None);
    let issue = kept(&dir, &id);
    assert_eq!((issue.state, issue.posted.as_ref().unwrap().number), (IssueState::Posted, Some(1)));
    {
        let hub = hub.lock().unwrap();
        // What may have to be taken back is only in the comment.
        assert!(issue_body(&hub, 1).ends_with(" voice.not-typed -->") && !issue_body(&hub, 1).contains("How often"));
        assert!(hub.comments[0].1["body"].as_str().unwrap().contains("How often: once"));
    }
    // It is there already.
    assert!(go(&dir, &place, &id).await.is_err());
    assert_eq!(hub.lock().unwrap().issues.len(), 1);

    take_back(&dir.0, &place, Some(&github::test_me(ME)), &id).await.unwrap();
    let issue = kept(&dir, &id);
    assert_eq!((issue.state, issue.posted, issue.mark), (IssueState::Draft, None, None));
    let hub = hub.lock().unwrap();
    assert!(hub.comments.is_empty() && hub.issues[0]["state"] == "closed");
}

#[tokio::test]
async fn an_answer_that_got_lost_makes_no_second_one() {
    for lost in ["POST /issues", "POST /issues/1/comments"] {
        let (place, hub) = github();
        let (dir, id) = approved(0);
        hub.lock().unwrap().loses = Some(lost.into());
        assert!(go(&dir, &place, &id).await.is_err(), "{lost}");
        assert_eq!(kept(&dir, &id).state, IssueState::Approved);
        go(&dir, &place, &id).await.unwrap();
        let hub = hub.lock().unwrap();
        assert_eq!((hub.issues.len(), hub.comments.len()), (1, 1), "{lost}");
    }
}

/// The answer got lost, so it may be there: it cannot be changed, only sent again
/// or taken back.
#[tokio::test]
async fn what_may_be_on_github_is_found_and_taken_back() {
    let (place, hub) = github();
    let (dir, id) = approved(0);
    hub.lock().unwrap().loses = Some("POST /issues".into());
    assert!(go(&dir, &place, &id).await.is_err());
    assert!(kept(&dir, &id).begun && is_from_here(&dir.0, &id).unwrap());
    take_back(&dir.0, &place, Some(&github::test_me(ME)), &id).await.unwrap();
    assert_eq!(hub.lock().unwrap().issues[0]["state"], "closed");
    assert!(!kept(&dir, &id).is_out());

    // Refused: nothing is there, so it can be changed again.
    with_issue(&dir.0, &id, |issue| issue.state = IssueState::Approved).unwrap();
    hub.lock().unwrap().refuses = true;
    assert!(go(&dir, &place, &id).await.is_err());
    assert!(!kept(&dir, &id).is_out());
}

#[tokio::test]
async fn an_issue_someone_deleted_does_not_block_a_new_one() {
    let (place, hub) = github();
    let (dir, id) = approved(0);
    hub.lock().unwrap().issues.push(json!({ "number": 1, "state": "deleted", "body": "", "user": { "id": ME } }));
    with_issue(&dir.0, &id, |issue| issue.posted = Some(Posted { number: Some(1), comment: None, is_new: true, at_ms: 0 })).unwrap();
    assert!(go(&dir, &place, &id).await.is_err());
    go(&dir, &place, &id).await.unwrap();
    assert_eq!(kept(&dir, &id).posted.unwrap().number, Some(2));
}

#[tokio::test]
async fn posted_in_the_browser_is_not_posted_again() {
    let (place, hub) = github();
    let (dir, id) = approved(0);
    page(&dir.0, &place, &id, &[], &[]).await.unwrap();
    // The person pressed Create there, and did not tell Loudio.
    let issue = kept(&dir, &id);
    let body = format!("{}\n\n{}", issue.text, mark_line(&issue.mark.unwrap(), Some("voice.not-typed")));
    hub.lock().unwrap().issues.push(json!({ "number": 1, "state": "open", "body": body, "user": { "id": ME } }));
    assert!(page(&dir.0, &place, &id, &[], &[]).await.unwrap().is_there);
    assert!(go(&dir, &place, &id).await.unwrap().is_there);
    let issue = kept(&dir, &id);
    assert_eq!((issue.state, issue.posted.unwrap().number), (IssueState::Posted, None));
    let hub = hub.lock().unwrap();
    assert_eq!((hub.issues.len(), hub.comments.len()), (1, 0));
}

#[test]
fn only_the_one_that_is_going_is_held() {
    let going = OnItsWay::start("held-in-this-test");
    assert!(is_on_its_way("held-in-this-test") && !is_on_its_way("another"));
    drop(going);
    assert!(!is_on_its_way("held-in-this-test"));
}

#[tokio::test]
async fn the_same_failure_is_added_to_the_open_issue_only() {
    let (place, hub) = github();
    let (first, one) = approved(0);
    go(&first, &place, &one).await.unwrap();
    let (second, two) = approved(0);
    assert_eq!(go(&second, &place, &two).await.unwrap().added_to, Some(1));
    let count = || {
        let hub = hub.lock().unwrap();
        (hub.issues.len(), hub.comments.len(), hub.issues[0]["state"] == "open")
    };
    assert_eq!(count(), (1, 2, true));
    // Someone else's issue stays open when only the comment is taken back.
    take_back(&second.0, &place, Some(&github::test_me(ME)), &two).await.unwrap();
    assert_eq!(count(), (1, 1, true));

    hub.lock().unwrap().issues[0]["state"] = json!("closed");
    let (third, three) = approved(0);
    assert_eq!(go(&third, &place, &three).await.unwrap().added_to, None);
    assert_eq!(hub.lock().unwrap().issues.len(), 2);
}

#[tokio::test]
async fn pictures_go_first_and_come_back() {
    let (mut place, hub) = github();
    place.pictures_issue = Some(7);
    let (dir, id) = approved(100_000);
    go(&dir, &place, &id).await.unwrap();
    {
        let hub = hub.lock().unwrap();
        assert_eq!(hub.seen.iter().filter(|line| *line == "POST /issues/7/comments").count(), 3, "133,336 letters are three parts");
        assert!(hub.comments[0].1["body"].as_str().unwrap().contains(&format!("/o/r/pictures/{}", hub.files[0])));
    }
    take_back(&dir.0, &place, Some(&github::test_me(ME)), &id).await.unwrap();
    assert!(hub.lock().unwrap().files.is_empty());

    // Too large: nothing is sent at all.
    let (dir, id) = approved(400_000);
    let before = hub.lock().unwrap().seen.len();
    assert!(go(&dir, &place, &id).await.unwrap_err().to_string().contains("too large"));
    assert_eq!(hub.lock().unwrap().seen.len(), before);
}

#[tokio::test]
async fn a_key_that_ended_changes_nothing() {
    let (place, hub) = github();
    hub.lock().unwrap().is_over = true;
    let (dir, id) = approved(0);
    let error = go(&dir, &place, &id).await.unwrap_err();
    assert!(github::is_over(&error), "{error:#}");
    let issue = kept(&dir, &id);
    assert_eq!((issue.state, issue.posted), (IssueState::Approved, None));
}

#[tokio::test]
async fn nothing_goes_out_while_something_looks_private() {
    let (place, hub) = github();
    let (dir, id) = approved(0);
    with_issue(&dir.0, &id, |issue| issue.text.push_str("\nSeen by Asha")).unwrap();
    let names = ["Asha".to_string()];
    let me = github::test_me(ME);
    assert_eq!(post(&dir.0, &place, &me, &id, &names, &[], "1").await.unwrap().private, ["Asha"]);
    assert_eq!(page(&dir.0, &place, &id, &names, &[]).await.unwrap().private, ["Asha"]);
    assert!(hub.lock().unwrap().seen.is_empty());
    assert!(post(&dir.0, &place, &me, &id, &names, &names, "1").await.unwrap().private.is_empty());
}

#[tokio::test]
async fn the_page_in_the_browser_is_filled_in() {
    let (place, hub) = github();
    let (dir, id) = approved(9);
    let done = page(&dir.0, &place, &id, &[], &[]).await.unwrap();
    assert!(done.address.contains("/o/r/issues/new?title=Dictation%3A%20Not%20typed&body=Not%20typed.%0A%0A"), "{}", done.address);
    assert_eq!((done.copy, done.added_to), (None, None));
    // Nothing is sent by asking.
    assert!(hub.lock().unwrap().seen.iter().all(|line| line.starts_with("GET ")));

    assert_eq!(fs::read_dir(pictures_folder(&dir.0, &id).unwrap()).unwrap().count(), 1);
    clear_folder(&dir.0);
    posted_there(&dir.0, &id).unwrap();
    assert!(!is_from_here(&dir.0, &id).unwrap());
    take_back(&dir.0, &place, None, &id).await.unwrap();
    assert_eq!(kept(&dir, &id).state, IssueState::Draft);

    // Too long for an address: the text goes on the clipboard.
    with_issue(&dir.0, &id, |issue| (issue.state, issue.text) = (IssueState::Approved, "नमस्ते ".repeat(900))).unwrap();
    let done = page(&dir.0, &place, &id, &[], &[]).await.unwrap();
    assert!(done.copy.unwrap().starts_with("नमस्ते") && done.address.ends_with("Not%20typed"));

    // Known already: its own page, and the text to paste.
    let (other, two) = approved(0);
    go(&other, &place, &two).await.unwrap();
    let done = page(&dir.0, &place, &id, &[], &[]).await.unwrap();
    assert!(done.address.ends_with("/o/r/issues/1") && done.added_to == Some(1) && done.copy.is_some());
}

#[test]
fn what_looks_private_is_found_and_loudios_own_text_is_not() {
    let names = ["Asha".to_string(), "New Delhi".into()];
    let text = "asha's file /Users/asha/x and C:\\Users, mail ravi@example.com (see plan.docx) https://example.com/a in new delhi";
    let found = private(text, &names);
    for one in ["/Users/asha/x", "C:\\Users", "ravi@example.com", "plan.docx", "https://example.com/a", "Asha", "New Delhi"] {
        assert!(found.iter().any(|word| word == one), "{one} in {found:?}");
    }
    assert!(private("Ashanti and Rasha met", &names).is_empty());

    let (dir, id) = approved(0);
    let issue = kept(&dir, &id);
    assert!(private(&format!("{}\n{}\nLoudio 1.1.0-alpha.11, yes/no", issue.title, issue.text), &names).is_empty());
}

#[test]
fn feedback_is_never_matched_by_its_code() {
    let mut book = super::super::book::Book::default();
    book.tell(Feedback { words: "Slow".into(), pictures: vec![] }, false, "1", 5);
    assert_eq!(code_of(&book.notes[0], &[]), None);
}

#[test]
fn steps_of_two_tools_are_two_issues() {
    let code = |detail: &str| {
        let mut book = super::super::book::Book::default();
        let mut matter = Matter::new(features::get("browser"), "work.step-failed", "A step failed");
        matter.detail = detail.into();
        book.take(Sight::Seen(matter), "1", 5);
        code_of(&book.notes[0], &["Asha".into()]).unwrap()
    };
    assert_eq!(code("open_page: it took too long"), "work.step-failed/open-page");
    assert_eq!(code("open_page: no such page"), code("open_page"));
    assert_ne!(code("write_file: no"), code("open_page: no"));
    // Unseen by the person, so neither a reason nor a name.
    assert_eq!(code("permission denied for the notes"), "work.step-failed");
    assert_eq!(code("Asha: no"), "work.step-failed");
}
