//! Loudio's side of GitHub: signing in by a code, and asking for one thing.
//!
//! The key is the tester's own, for the issues of Loudio's repository only, and
//! is kept in the system's store for passwords (`key`). Nothing secret is in
//! Loudio: the id of its GitHub App is public.

use std::{fs, path::Path, sync::OnceLock, time::Duration};

use anyhow::{anyhow, bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::Mutex;

use super::{key, now_ms};

/// Of Loudio's GitHub App, "Loudio Hindsight". Without one there is only the way
/// through the browser.
const CLIENT_ID: &str = "Iv23liSaLbP3n26giN66";
/// The issue "Pictures on their way", once its job runs on GitHub
/// (`docs/hindsight/`). Until then pictures stay here.
const PICTURES_ISSUE: Option<u64> = None;

/// A key that ends sooner than this is made new first.
const SOON_MS: u64 = 5 * 60 * 1_000;

/// Where things are: GitHub, or a stand-in for tests.
#[derive(Debug, Clone, Deserialize)]
pub struct Place {
    pub web: String,
    pub api: String,
    pub files: String,
    pub repo: String,
    pub repo_id: u64,
    pub client_id: String,
    pub pictures_issue: Option<u64>,
}

pub fn place() -> &'static Place {
    static PLACE: OnceLock<Place> = OnceLock::new();
    PLACE.get_or_init(|| {
        test_place().unwrap_or_else(|| Place {
            web: "https://github.com".into(),
            api: "https://api.github.com".into(),
            files: "https://raw.githubusercontent.com".into(),
            repo: "sudsarkar13/loudio".into(),
            repo_id: 1_191_833_478,
            client_id: CLIENT_ID.into(),
            pictures_issue: PICTURES_ISSUE,
        })
    })
}

/// Only in a build for developers: a released Loudio cannot be sent elsewhere.
#[cfg(debug_assertions)]
fn test_place() -> Option<Place> {
    serde_json::from_str(&std::env::var("LOUDIO_TEST_GITHUB").ok()?).ok()
}

#[cfg(not(debug_assertions))]
fn test_place() -> Option<Place> {
    None
}

pub fn is_test() -> bool {
    test_place().is_some()
}

/// How the person wants issues to reach GitHub.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Way {
    /// Loudio posts them under the person's name.
    SignIn,
    /// GitHub's own page opens, filled in.
    Browser,
}

/// Nothing secret: the key itself is not in this file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Account {
    /// `None` until the person has chosen.
    pub way: Option<Way>,
    pub login: Option<String>,
}

pub fn account(dir: &Path) -> Account {
    fs::read(dir.join("github.json")).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()
}

pub fn keep_account(dir: &Path, account: &Account) -> Result<()> {
    let part = dir.join("github.json.part");
    fs::write(&part, serde_json::to_vec_pretty(account)?)?;
    Ok(fs::rename(part, dir.join("github.json"))?)
}

/// What is in the system's store.
#[derive(Clone, Serialize, Deserialize)]
struct Key {
    login: String,
    id: u64,
    access: String,
    #[serde(default)]
    refresh: Option<String>,
    #[serde(default)]
    until_ms: Option<u64>,
}

/// Who posts, and with what.
#[derive(Clone)]
pub struct Me {
    pub id: u64,
    access: String,
}

/// Read once: a Mac or a keyring may ask the person each time. Held while a key
/// is made new, as the old one ends with it.
static KEY: Mutex<Option<Key>> = Mutex::const_new(None);

/// GitHub answered, with no.
#[derive(Debug)]
pub struct Refused {
    pub status: u16,
    why: String,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "GitHub said no ({}): {}", self.status, self.why)
    }
}

impl std::error::Error for Refused {}

pub fn status_of(error: &anyhow::Error) -> Option<u16> {
    error.downcast_ref::<Refused>().map(|refused| refused.status)
}

fn client() -> Result<&'static reqwest::Client> {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client);
    }
    // The updater does the same; whoever is first wins, and both want this one.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let made = reqwest::Client::builder()
        .user_agent("Loudio")
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        // A key must not follow to another address.
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    Ok(CLIENT.get_or_init(|| made))
}

async fn answer(request: reqwest::RequestBuilder) -> Result<Value> {
    let answer = request.send().await.map_err(|_| anyhow!("GitHub could not be reached. Check your internet connection."))?;
    let status = answer.status().as_u16();
    let text = answer.text().await.map_err(|_| anyhow!("GitHub's answer broke off. Check your internet connection."))?;
    let body: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if !(200..300).contains(&status) {
        let why: String = body["message"].as_str().unwrap_or("no reason given").chars().take(160).collect();
        return Err(Refused { status, why }.into());
    }
    Ok(body)
}

/// One request about the repository: `path` starts with "/issues".
pub async fn ask(place: &Place, me: Option<&Me>, method: reqwest::Method, path: &str, body: Option<Value>) -> Result<Value> {
    let mut request = client()?
        .request(method, format!("{}/repos/{}{path}", place.api, place.repo))
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28");
    if let Some(me) = me {
        request = request.bearer_auth(&me.access);
    }
    if let Some(body) = body {
        request = request.json(&body);
    }
    answer(request).await
}

/// Whether a picture can be seen by anyone.
pub async fn is_there(place: &Place, name: &str) -> bool {
    let Ok(client) = client() else { return false };
    let seen = client.get(picture_address(place, name)).send().await;
    seen.is_ok_and(|answer| answer.status().is_success())
}

pub fn picture_address(place: &Place, name: &str) -> String {
    format!("{}/{}/pictures/{name}", place.files, place.repo)
}

// --- Signing in --------------------------------------------------------------------

/// What the person types in at GitHub.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Code {
    pub code: String,
    /// Which sign-in it is: a second one ends the first.
    pub turn: u64,
    #[serde(skip)]
    device: String,
    #[serde(skip)]
    every_s: u64,
    #[serde(skip)]
    until_ms: u64,
}

static TURN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static ASKED: std::sync::Mutex<Option<Code>> = std::sync::Mutex::new(None);

/// GitHub's sign-in answers 200 to a no as well, with an `error`.
async fn sign_in_request(place: &Place, path: &str, form: &[(&str, &str)]) -> Result<Value> {
    // Only what needs no escaping is ever sent: ids and keys.
    ensure!(form.iter().all(|(_, value)| value.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._:".contains(&b))), "GitHub gave a key Loudio cannot use");
    let body = form.iter().map(|(name, value)| format!("{name}={value}")).collect::<Vec<_>>().join("&");
    let request = client()?
        .post(format!("{}/login/{path}", place.web))
        .header("Accept", "application/json")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(body);
    answer(request).await
}

pub async fn sign_in(place: &Place) -> Result<Code> {
    ensure!(!place.client_id.is_empty(), "Signing in is not ready in this version.");
    // Asked first: without a place for the key, the person would sign in for nothing.
    key::read().await?;
    let got = sign_in_request(place, "device/code", &[("client_id", &place.client_id)]).await?;
    let text = |name: &str| got[name].as_str().map(str::to_string);
    let (Some(code), Some(device)) = (text("user_code"), text("device_code")) else {
        bail!("GitHub gave no code: {}", got["error"].as_str().unwrap_or("no reason given"));
    };
    let code = Code {
        code,
        device,
        turn: TURN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1,
        every_s: got["interval"].as_u64().unwrap_or(5),
        until_ms: now_ms() + got["expires_in"].as_u64().unwrap_or(900) * 1_000,
    };
    *ASKED.lock().unwrap_or_else(|broken| broken.into_inner()) = Some(code.clone());
    Ok(code)
}

pub fn stop_signing_in() {
    TURN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    *ASKED.lock().unwrap_or_else(|broken| broken.into_inner()) = None;
}

/// Waits until the person has typed the code in. `None` if it was stopped.
pub async fn signed_in(place: &Place, turn: u64) -> Result<Option<String>> {
    let asked = ASKED.lock().unwrap_or_else(|broken| broken.into_inner()).clone();
    let Some(asked) = asked.filter(|asked| asked.turn == turn) else { return Ok(None) };
    let is_stopped = || TURN.load(std::sync::atomic::Ordering::SeqCst) != turn;
    let mut every = asked.every_s;
    let repo = place.repo_id.to_string();
    loop {
        // In small steps, so that Cancel is felt at once.
        let next = now_ms() + every * 1_000;
        while now_ms() < next {
            if is_stopped() {
                return Ok(None);
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        if is_stopped() {
            return Ok(None);
        }
        ensure!(now_ms() < asked.until_ms, TOO_OLD);
        let form = [
            ("client_id", place.client_id.as_str()),
            ("device_code", &asked.device),
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            // The key is then for Loudio's repository only.
            ("repository_id", &repo),
        ];
        let got = match sign_in_request(place, "oauth/access_token", &form).await {
            Ok(got) => got,
            // The internet may come back while the code is good.
            Err(error) if status_of(&error).is_none_or(|status| status >= 500) => continue,
            Err(error) => return Err(error),
        };
        match got["error"].as_str() {
            Some("authorization_pending") => {}
            Some("slow_down") => every = got["interval"].as_u64().unwrap_or(every + 5),
            Some("access_denied") => bail!(SAID_NO),
            Some("expired_token") => bail!(TOO_OLD),
            Some(other) => bail!("GitHub did not sign Loudio in: {other}"),
            None => {
                let mut key = key_of(&got, String::new(), 0)?;
                let who = answer(client()?.get(format!("{}/user", place.api)).bearer_auth(&key.access)).await?;
                key.login = who["login"].as_str().context("GitHub did not say who signed in")?.to_string();
                key.id = who["id"].as_u64().context("GitHub did not say who signed in")?;
                if is_stopped() {
                    return Ok(None);
                }
                let mut held = KEY.lock().await;
                key::write(&serde_json::to_vec(&key)?).await?;
                // The system may have asked the person first, and that takes a while.
                if is_stopped() {
                    key::delete().await?;
                    return Ok(None);
                }
                let login = key.login.clone();
                *held = Some(key);
                return Ok(Some(login));
            }
        }
    }
}

fn key_of(got: &Value, login: String, id: u64) -> Result<Key> {
    Ok(Key {
        login,
        id,
        access: got["access_token"].as_str().context("GitHub gave no key")?.into(),
        refresh: got["refresh_token"].as_str().map(str::to_string),
        until_ms: got["expires_in"].as_u64().map(|seconds| now_ms() + seconds * 1_000),
    })
}

const TOO_OLD: &str = "The code is too old. Ask for a new one.";
const SAID_NO: &str = "You said no at GitHub, so Loudio is not signed in.";

/// The person did not sign in. That is no failure of Loudio.
pub fn is_their_no(error: &anyhow::Error) -> bool {
    [TOO_OLD, SAID_NO].contains(&error.to_string().as_str())
}

pub const AGAIN: &str = "The sign-in to GitHub has ended. Sign in again.";

/// GitHub does not take the key any more, or there is none.
pub fn is_over(error: &anyhow::Error) -> bool {
    status_of(error) == Some(401) || error.to_string() == AGAIN
}

/// The person's key, made new if it is about to end.
pub async fn me(place: &Place) -> Result<Me> {
    let mut held = KEY.lock().await;
    let key = match held.clone() {
        Some(key) => key,
        None => {
            let kept = key::read().await?.context(AGAIN)?;
            serde_json::from_slice::<Key>(&kept).map_err(|_| anyhow!(AGAIN))?
        }
    };
    if key.until_ms.is_none_or(|until| until > now_ms() + SOON_MS) {
        let me = Me { id: key.id, access: key.access.clone() };
        *held = Some(key);
        return Ok(me);
    }
    let refresh = key.refresh.as_deref().context(AGAIN)?;
    let form = [("client_id", place.client_id.as_str()), ("grant_type", "refresh_token"), ("refresh_token", refresh)];
    let got = sign_in_request(place, "oauth/access_token", &form).await?;
    ensure!(got["error"].is_null(), AGAIN);
    let new = key_of(&got, key.login, key.id)?;
    let me = Me { id: new.id, access: new.access.clone() };
    let text = serde_json::to_vec(&new)?;
    // The old one is no good any more, so the new one is used even if it cannot be kept.
    *held = Some(new);
    if let Err(error) = key::write(&text).await {
        eprintln!("Hindsight could not keep the sign-in to GitHub: {error:#}");
    }
    Ok(me)
}

pub async fn sign_out() -> Result<()> {
    stop_signing_in();
    let mut held = KEY.lock().await;
    *held = None;
    key::delete().await
}

/// For the parts of a request that are not about the text.
pub fn closed() -> Value {
    json!({ "state": "closed", "state_reason": "not_planned" })
}

#[cfg(test)]
pub fn test_me(id: u64) -> Me {
    Me { id, access: "test".into() }
}
