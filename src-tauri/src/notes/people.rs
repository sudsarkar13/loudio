//! Who is on the call, by name, and who says what.
//!
//! The browser extension in `browser-extension/` reads names and moving
//! voice-level indicators off a Google Meet page and posts them here. Loudio
//! listens only while a note is being taken, only on this computer, and only
//! to that extension: a web page cannot pretend to be it, because the browser
//! sets the Origin header.
//!
//! The indicators are rough from moment to moment, so a name is given to a
//! voice by the whole call: the one that was lit up most while it talked. Two
//! voices with the same name become one person, which also mends a voice the
//! speaker engine had split in several.

use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};

use super::{
    log,
    speakers::Turn,
    store::{self, Note, Participant, Segment},
};

/// Also in `browser-extension/background.js`.
const PORT: u16 = 47_823;
/// The extension's id, fixed by the key in its manifest.
const EXTENSION: &str = "chrome-extension://iipkpnlgjcfobaehfedgkdmghchdhebn";
const MAX_REQUEST: usize = 128 * 1024;
const MAX_PEOPLE: usize = 500;
const MAX_NAME: usize = 80;
/// Stretches of speech closer than this (ms) are one.
const JOINED_WITHIN: u64 = 1_000;
/// How often the names are written down, in case Loudio is closed mid-call.
const SAVE_EVERY: Duration = Duration::from_secs(5);

const FILES: [(&str, &[u8]); 4] = [
    ("manifest.json", include_bytes!("../../../browser-extension/manifest.json")),
    ("background.js", include_bytes!("../../../browser-extension/background.js")),
    ("meet.js", include_bytes!("../../../browser-extension/meet.js")),
    ("icon.png", include_bytes!("../../../browser-extension/icon.png")),
];

/// What the extension sends: times are milliseconds since 1970.
#[derive(Debug, Deserialize)]
struct Seen {
    call: String,
    people: Vec<SeenPerson>,
    spoken: Vec<Spoken>,
}

#[derive(Debug, Deserialize)]
struct SeenPerson {
    name: String,
    you: bool,
    here: bool,
}

#[derive(Debug, Deserialize)]
struct Spoken {
    name: String,
    from: f64,
    to: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Person {
    name: String,
    you: bool,
    /// Since the note started, as everything below.
    first_ms: u64,
    last_ms: u64,
    /// When their indicator moved.
    lit: Vec<(u64, u64)>,
}

/// Everyone seen on the call a note is being taken of.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Roster {
    note_id: String,
    started_ms: u64,
    call: Option<String>,
    people: Vec<Person>,
    /// When the extension last sent something, since the note started.
    #[serde(default)]
    heard_ms: Option<u64>,
}

static ROSTER: Mutex<Option<Roster>> = Mutex::new(None);

impl Roster {
    fn new(note_id: &str, started_ms: u64) -> Self {
        Self { note_id: note_id.into(), started_ms, ..Self::default() }
    }

    /// The person a tile's name stands for. Someone sharing their screen has a
    /// second tile, "Asha Rao (Presenting)", in whatever language Meet is in.
    fn owner<'a>(&self, name: &'a str, here: &[String]) -> &'a str {
        let name = name.trim();
        let before = name.strip_suffix(')').and_then(|rest| rest.rsplit_once(" (")).map(|(before, _)| before.trim());
        before
            .filter(|before| here.iter().any(|one| one == before) || self.people.iter().any(|one| one.name == *before))
            .unwrap_or(name)
    }

    /// Takes in what the extension saw. `false` when it is about another call.
    fn add(&mut self, seen: Seen, now_ms: u64) -> bool {
        // Two calls open in two tabs: the note is of the first one heard from.
        if self.call.get_or_insert_with(|| seen.call.clone()) != &seen.call {
            return false;
        }
        let now = now_ms.saturating_sub(self.started_ms);
        // Those there when the extension is first heard from did not join then.
        let joined = if self.heard_ms.is_some() { now } else { 0 };
        self.heard_ms = Some(now);
        let here: Vec<String> = seen.people.iter().map(|one| one.name.trim().to_string()).collect();
        for one in seen.people.iter().take(MAX_PEOPLE) {
            let name = self.owner(&one.name, &here);
            if name.is_empty() || name.chars().count() > MAX_NAME {
                continue;
            }
            let person = match self.people.iter().position(|person| person.name == name) {
                Some(index) => &mut self.people[index],
                None if self.people.len() >= MAX_PEOPLE || !one.here => continue,
                None => {
                    self.people.push(Person { name: name.into(), first_ms: joined, ..Person::default() });
                    self.people.last_mut().expect("just added")
                }
            };
            person.you |= one.you;
            if one.here {
                person.last_ms = now;
            }
        }
        for stretch in seen.spoken {
            // Speech from before the note, or from a clock gone wrong.
            if !(stretch.from.is_finite() && stretch.to.is_finite()) || stretch.to > (now_ms + 1_000) as f64 {
                continue;
            }
            let from = (stretch.from.max(0.0) as u64).saturating_sub(self.started_ms);
            let to = (stretch.to.max(0.0) as u64).saturating_sub(self.started_ms);
            let name = self.owner(&stretch.name, &here);
            let Some(person) = self.people.iter_mut().find(|person| person.name == name) else {
                continue;
            };
            if to <= from {
                continue;
            }
            match person.lit.last_mut() {
                Some(last) if from <= last.1 + JOINED_WITHIN => last.1 = last.1.max(to),
                _ => person.lit.push((from, to)),
            }
        }
        true
    }

    /// Works out who is taking the notes when the page does not say: the one
    /// lit while the microphone, and not the call, carried a voice.
    pub fn find_you(&mut self, segments: &[Segment]) {
        /// Seconds lit that are needed to tell.
        const ENOUGH: f32 = 1.0;

        if self.people.iter().any(|person| person.you) {
            return;
        }
        let lit_with = |person: &Person, source: &str| -> f32 {
            segments
                .iter()
                .filter(|segment| segment.source == source)
                .map(|segment| {
                    let end = segment.end_ms.unwrap_or(segment.start_ms);
                    lit_during(person, &Turn { start: segment.start_ms as f32 / 1000.0, end: end as f32 / 1000.0, speaker: 0 })
                })
                .sum()
        };
        let yours: Vec<(f32, f32)> =
            self.people.iter().map(|person| (lit_with(person, "you"), lit_with(person, "others"))).collect();
        let best = (0..yours.len()).max_by(|&a, &b| (yours[a].0 - yours[a].1).total_cmp(&(yours[b].0 - yours[b].1)));
        if let Some(index) = best.filter(|&index| yours[index].0 >= ENOUGH && yours[index].0 > yours[index].1 * 2.0) {
            self.people[index].you = true;
        }
    }

    fn others(&self) -> Vec<&Person> {
        self.people.iter().filter(|person| !person.you).collect()
    }
}

/// How long (seconds) a person's indicator moved during a turn.
fn lit_during(person: &Person, turn: &Turn) -> f32 {
    person
        .lit
        .iter()
        .map(|&(from, to)| (turn.end.min(to as f32 / 1000.0) - turn.start.max(from as f32 / 1000.0)).max(0.0))
        .sum()
}

/// The voices told apart by the speaker engine, given names. Returns the turns
/// with one number for each person, and the names in the order those people
/// are first heard, empty for a voice no name fits. Without the engine
/// (`turns` empty) the names' own times are used.
pub fn name_turns(turns: Vec<Turn>, roster: &Roster) -> (Vec<Turn>, Vec<String>) {
    /// A name must be lit for this much of a voice's speech: Meet shows a soft
    /// voice only now and then...
    const COVERS: f32 = 0.15;
    /// ...and make up this much of all the names lit during it.
    const STANDS_OUT: f32 = 0.5;
    /// A turn this long (seconds) can go against its voice's name, when one
    /// person was lit for nearly all of it and the voice's was not: the engine
    /// sometimes takes two people for one.
    const LONG_TURN: f32 = 1.5;

    let others = roster.others();
    if others.is_empty() {
        return (turns, Vec::new());
    }
    let mut turns = turns;
    let mut voice_names: std::collections::BTreeMap<u32, Option<usize>> = Default::default();
    if turns.is_empty() {
        for (index, person) in others.iter().enumerate() {
            voice_names.insert(index as u32, Some(index));
            turns.extend(person.lit.iter().map(|&(from, to)| Turn {
                start: from as f32 / 1000.0,
                end: to as f32 / 1000.0,
                speaker: index as u32,
            }));
        }
        turns.sort_by(|a, b| a.start.total_cmp(&b.start));
    } else {
        for voice in turns.iter().map(|turn| turn.speaker).collect::<std::collections::BTreeSet<_>>() {
            let said: Vec<&Turn> = turns.iter().filter(|turn| turn.speaker == voice).collect();
            let length: f32 = said.iter().map(|turn| turn.end - turn.start).sum();
            let lit: Vec<f32> =
                others.iter().map(|person| said.iter().map(|turn| lit_during(person, turn)).sum()).collect();
            let all: f32 = lit.iter().sum();
            let best = (0..others.len()).max_by(|&a, &b| lit[a].total_cmp(&lit[b]));
            // With one other person on the call there is nobody else it can be.
            let name = if others.len() == 1 {
                Some(0)
            } else {
                best.filter(|&index| lit[index] >= length * COVERS && lit[index] >= all * STANDS_OUT)
            };
            voice_names.insert(voice, name);
        }
    }

    // People keep their place in `others`; a voice without a name goes after.
    let key = |voice: u32, name: Option<usize>| name.map_or(others.len() as u32 + voice, |index| index as u32);
    let mut named: Vec<Turn> = turns
        .into_iter()
        .map(|turn| {
            let length = turn.end - turn.start;
            let voice = voice_names.get(&turn.speaker).copied().flatten();
            let covers = |index: usize| lit_during(others[index], &turn) / length.max(0.01);
            let instead = (length >= LONG_TURN && voice.is_none_or(|index| covers(index) < 0.2))
                .then(|| (0..others.len()).filter(|&index| covers(index) >= 0.8).collect::<Vec<_>>())
                .filter(|lit| lit.len() == 1)
                .map(|lit| lit[0]);
            Turn { speaker: key(turn.speaker, instead.or(voice)), ..turn }
        })
        .collect();
    named.sort_by(|a, b| a.start.total_cmp(&b.start));

    let mut order: Vec<u32> = Vec::new();
    for turn in &named {
        if !order.contains(&turn.speaker) {
            order.push(turn.speaker);
        }
    }
    let names = order
        .iter()
        .map(|&speaker| others.get(speaker as usize).map(|person| person.name.clone()).unwrap_or_default())
        .collect();
    (named, names)
}

/// Writes into the note who was there, and for how long each is heard in the
/// transcript. Someone with no lines was there but silent.
pub fn add_participants(note: &mut Note, roster: &Roster) {
    let heard = |person: &Person| -> u64 {
        note.segments
            .iter()
            .filter(|segment| {
                if person.you {
                    return segment.source == "you";
                }
                segment
                    .speaker
                    .and_then(|number| note.speaker_names.get(number as usize - 1))
                    .is_some_and(|name| *name == person.name)
            })
            .map(|segment| segment.end_ms.unwrap_or(segment.start_ms).saturating_sub(segment.start_ms))
            .sum()
    };
    // Nobody lit all call means the page could not be read, not that everybody
    // was silent. One other person is named without it.
    let others = roster.others();
    let knows = others.len() < 2 || others.iter().any(|person| !person.lit.is_empty());
    let participants = roster
        .people
        .iter()
        .map(|person| Participant {
            name: person.name.clone(),
            you: person.you,
            joined_ms: person.first_ms,
            last_seen_ms: person.last_ms,
            spoke_ms: (person.you || knows).then(|| heard(person)),
        })
        .collect();
    note.participants = participants;
}

fn roster_path(app: &AppHandle, note_id: &str) -> Result<PathBuf> {
    Ok(crate::paths::work_dir(app)?.join(format!("note-{note_id}-people.json")))
}

/// The names for a note whose recording has ended, or of one cut short by
/// Loudio closing. They are then only in the note.
pub fn take(app: &AppHandle, note_id: &str) -> Option<Roster> {
    let live = ROSTER.lock().ok()?.take_if(|roster| roster.note_id == note_id);
    let path = roster_path(app, note_id).ok()?;
    let saved = || serde_json::from_slice(&std::fs::read(&path).ok()?).ok();
    let roster = live.or_else(saved);
    let _ = std::fs::remove_file(&path);
    let roster = roster.filter(|roster: &Roster| !roster.people.is_empty())?;
    let lit: u64 = roster.people.iter().flat_map(|person| &person.lit).map(|(from, to)| to - from).sum();
    log(
        app,
        "info",
        "People on the call".into(),
        serde_json::json!({
            "people": roster.people.len(),
            "litSeconds": lit / 1000,
            "lit": roster.people.iter().filter(|person| !person.lit.is_empty()).count(),
        }),
    );
    Some(roster)
}

/// Adds who is on the call to a note still being taken.
pub fn show_live(note: &mut Note) {
    if let Ok(slot) = ROSTER.lock() {
        if let Some(roster) = slot.as_ref().filter(|roster| roster.note_id == note.id) {
            add_participants(note, roster);
        }
    }
}

/// When the call's sound began, which is what the transcript counts from.
pub fn sound_started(note_id: &str, at_ms: u64) {
    if let Ok(mut slot) = ROSTER.lock() {
        if let Some(roster) = slot.as_mut().filter(|roster| roster.note_id == note_id && roster.people.is_empty()) {
            roster.started_ms = at_ms;
        }
    }
}

/// What to do when a browser call is being noted without names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NamesHelp {
    /// The extension was never set up.
    SetUp,
    /// It was, but nothing comes from it.
    Reload,
}

/// Whether the note being taken is missing the names it could have.
pub fn names_help(app: &AppHandle) -> Option<NamesHelp> {
    const FIRST_WITHIN: u64 = 20_000;
    /// Chrome lets a hidden tab report only once a minute.
    const AGAIN_WITHIN: u64 = 90_000;

    {
        let slot = ROSTER.lock().ok()?;
        let roster = slot.as_ref()?;
        let now = store::now_ms().saturating_sub(roster.started_ms);
        let is_fine = match roster.heard_ms {
            Some(heard) => now.saturating_sub(heard) < AGAIN_WITHIN,
            None => now < FIRST_WITHIN,
        };
        if is_fine {
            return None;
        }
    }
    if !super::meetings::is_browser_call() {
        return None;
    }
    let is_set_up = extension_dir(app).is_ok_and(|dir| dir.join(FILES[0].0).exists());
    Some(if is_set_up { NamesHelp::Reload } else { NamesHelp::SetUp })
}

/// Listens for the extension until the note's recording stops.
pub fn listen(app: &AppHandle, note_id: &str, started_ms: u64, stop: Arc<AtomicBool>) {
    if let Ok(mut slot) = ROSTER.lock() {
        *slot = Some(Roster::new(note_id, started_ms));
    }
    refresh_extension(app);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        // A note started right after another may find the port not yet free.
        let mut listener = None;
        for _ in 0..10 {
            listener = TcpListener::bind(("127.0.0.1", PORT)).await.ok();
            if listener.is_some() || stop.load(Ordering::SeqCst) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        let Some(listener) = listener else {
            log(&app, "warn", format!("Names from a call cannot be received: port {PORT} is in use"), serde_json::Value::Null);
            return;
        };
        let mut saved = Instant::now();
        let (mut checked, mut told) = (Instant::now(), false);
        while !stop.load(Ordering::SeqCst) {
            // Said once, on the Bar: the person is looking at their call.
            if !told && checked.elapsed() >= Duration::from_secs(5) {
                checked = Instant::now();
                if names_help(&app) == Some(NamesHelp::Reload) {
                    told = true;
                    crate::dictation::say(&app, "No names from Google Meet. Reload the Meet tab and rejoin.".into());
                }
            }
            let Ok(Ok((mut stream, _))) = timeout(Duration::from_millis(500), listener.accept()).await else {
                continue;
            };
            // One at a time: there is one extension, and it waits for each reply.
            let (status, reply) = match timeout(Duration::from_secs(2), read_request(&mut stream)).await {
                Ok(Ok(body)) => (receive(&app, &body, &mut saved), "{}"),
                _ => (403, r#"{"error":"Only the Loudio extension may send here."}"#),
            };
            let reason = if status == 200 { "OK" } else { "Refused" };
            let response = format!(
                "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                reply.len()
            );
            let _ = timeout(Duration::from_secs(2), stream.write_all(response.as_bytes())).await;
        }
    });
}

fn receive(app: &AppHandle, body: &[u8], saved: &mut Instant) -> u16 {
    let Ok(seen) = serde_json::from_slice::<Seen>(body) else {
        return 400;
    };
    let Ok(mut slot) = ROSTER.lock() else {
        return 500;
    };
    let Some(roster) = slot.as_mut() else {
        return 410;
    };
    let before = roster.people.len();
    if !roster.add(seen, store::now_ms()) {
        return 409;
    }
    if saved.elapsed() >= SAVE_EVERY || roster.people.len() != before {
        *saved = Instant::now();
        if let (Ok(path), Ok(json)) = (roster_path(app, &roster.note_id), serde_json::to_vec(roster)) {
            let _ = std::fs::write(path, json);
        }
    }
    if roster.people.len() != before {
        let _ = app.emit(store::CHANGED_EVENT, &roster.note_id);
    }
    200
}

/// The body of a request from the extension; an error for anything else.
async fn read_request(stream: &mut TcpStream) -> Result<Vec<u8>> {
    let mut read = Vec::new();
    let mut chunk = [0u8; 8 * 1024];
    let (head_end, length) = loop {
        let count = stream.read(&mut chunk).await?;
        read.extend_from_slice(&chunk[..count]);
        if let Some(end) = read.windows(4).position(|window| window == b"\r\n\r\n") {
            break (end + 4, allowed_length(std::str::from_utf8(&read[..end])?)?);
        }
        if count == 0 || read.len() > MAX_REQUEST {
            return Err(anyhow!("Not a request"));
        }
    };
    while read.len() < head_end + length {
        let count = stream.read(&mut chunk).await?;
        if count == 0 {
            return Err(anyhow!("Cut short"));
        }
        read.extend_from_slice(&chunk[..count]);
    }
    Ok(read[head_end..head_end + length].to_vec())
}

/// The body's length, if the headers are the extension's.
fn allowed_length(head: &str) -> Result<usize> {
    let mut lines = head.split("\r\n");
    if lines.next().is_none_or(|line| !line.starts_with("POST /meet HTTP/1.")) {
        return Err(anyhow!("Not for names"));
    }
    let header = |wanted: &str| {
        head.split("\r\n").skip(1).find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.trim().eq_ignore_ascii_case(wanted).then(|| value.trim())
        })
    };
    if header("Origin") != Some(EXTENSION) || header("Host") != Some(format!("127.0.0.1:{PORT}").as_str()) {
        return Err(anyhow!("Not from the extension"));
    }
    let length: usize = header("Content-Length").context("No length")?.parse()?;
    if length > MAX_REQUEST {
        return Err(anyhow!("Too long"));
    }
    Ok(length)
}

fn extension_dir(app: &AppHandle) -> Result<PathBuf> {
    Ok(crate::paths::app_data_dir(app)?.join("Loudio for Google Meet"))
}

/// Puts the extension in a folder Chrome can load it from.
pub fn write_extension(app: &AppHandle) -> Result<PathBuf> {
    let dir = extension_dir(app)?;
    std::fs::create_dir_all(&dir)?;
    for (name, contents) in FILES {
        std::fs::write(dir.join(name), contents).with_context(|| format!("Could not write {name}"))?;
    }
    Ok(dir)
}

/// Brings an extension set up earlier up to date; Chrome uses the new files
/// the next time it starts.
fn refresh_extension(app: &AppHandle) {
    let Ok(dir) = extension_dir(app) else {
        return;
    };
    let is_old = |(name, contents): &(&str, &[u8])| std::fs::read(dir.join(name)).is_ok_and(|found| found != *contents);
    if FILES.iter().any(is_old) {
        let _ = write_extension(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roster(people: &[(&str, bool, &[(u64, u64)])]) -> Roster {
        let mut roster = Roster::new("note", 0);
        roster.people = people
            .iter()
            .map(|(name, you, lit)| Person {
                name: (*name).into(),
                you: *you,
                lit: lit.iter().map(|(from, to)| (from * 1000, to * 1000)).collect(),
                ..Person::default()
            })
            .collect();
        roster
    }

    fn turn(start: f32, end: f32, speaker: u32) -> Turn {
        Turn { start, end, speaker }
    }

    #[test]
    fn a_voice_split_in_several_becomes_one_person() {
        // The speaker engine heard four voices; two people spoke.
        let turns = vec![turn(0.0, 10.0, 0), turn(11.0, 20.0, 1), turn(21.0, 30.0, 2), turn(31.0, 40.0, 3)];
        let roster = roster(&[("Me", true, &[(0, 40)]), ("Asha", false, &[(0, 10), (21, 30)]), ("Ben", false, &[(11, 20), (31, 40)])]);
        let (turns, names) = name_turns(turns, &roster);
        assert_eq!(names, ["Asha", "Ben"]);
        assert_eq!(turns.iter().map(|turn| turn.speaker).collect::<Vec<_>>(), [0, 1, 0, 1]);
    }

    #[test]
    fn a_stray_movement_does_not_take_a_name_away() {
        let turns = vec![turn(0.0, 30.0, 0), turn(31.0, 60.0, 1)];
        let roster = roster(&[("Asha", false, &[(1, 28)]), ("Ben", false, &[(5, 8), (32, 58)]), ("Cleo", false, &[])]);
        assert_eq!(name_turns(turns, &roster).1, ["Asha", "Ben"]);
    }

    #[test]
    fn two_people_taken_for_one_voice_are_told_apart() {
        let turns = vec![turn(0.0, 20.0, 0), turn(21.0, 26.0, 0)];
        let roster = roster(&[("Asha", false, &[(0, 20)]), ("Ben", false, &[(21, 26)])]);
        let (turns, names) = name_turns(turns, &roster);
        assert_eq!(names, ["Asha", "Ben"]);
        assert_ne!(turns[0].speaker, turns[1].speaker);
    }

    #[test]
    fn a_voice_nobody_was_lit_for_stays_a_number() {
        let turns = vec![turn(0.0, 10.0, 0), turn(11.0, 20.0, 1)];
        let roster = roster(&[("Asha", false, &[(0, 10)]), ("Ben", false, &[])]);
        assert_eq!(name_turns(turns, &roster).1, ["Asha", ""]);
    }

    #[test]
    fn names_work_without_the_speaker_engine_and_with_one_other_person() {
        let two = roster(&[("Asha", false, &[(5, 10)]), ("Ben", false, &[(1, 4)])]);
        let (turns, names) = name_turns(Vec::new(), &two);
        assert_eq!((turns.len(), names), (2, vec!["Ben".to_string(), "Asha".to_string()]));
        let one = roster(&[("Me", true, &[]), ("Asha", false, &[])]);
        assert_eq!(name_turns(vec![turn(0.0, 5.0, 3), turn(6.0, 9.0, 1)], &one).1, ["Asha"]);
        assert!(name_turns(vec![turn(0.0, 5.0, 3)], &Roster::default()).1.is_empty());
    }

    #[test]
    fn what_the_extension_sends_is_added_up() {
        let seen = |call: &str, people: &str, spoken: &str| -> Seen {
            serde_json::from_str(&format!(r#"{{"call":"{call}","people":[{people}],"spoken":[{spoken}]}}"#)).expect("json")
        };
        let mut roster = Roster::new("note", 100_000);
        let asha = r#"{"name":"Asha","you":false,"here":true}"#;
        assert!(roster.add(seen("abc", asha, r#"{"name":"Asha","from":101000.5,"to":102000}"#), 102_000));
        assert!(roster.add(seen("abc", asha, r#"{"name":"Asha","from":102000,"to":103000}"#), 103_000));
        // Before the note, in the future, of nobody, and from another call.
        assert!(roster.add(
            seen("abc", asha, r#"{"name":"Asha","from":1,"to":2},{"name":"Asha","from":1,"to":9e15},{"name":"X","from":104000,"to":105000}"#),
            105_000
        ));
        assert!(!roster.add(seen("xyz", r#"{"name":"Eve","you":false,"here":true}"#, ""), 106_000));
        assert_eq!(roster.people.len(), 1);
        assert_eq!(roster.people[0].lit, [(1000, 3000)]);
        assert_eq!((roster.people[0].first_ms, roster.people[0].last_ms), (0, 5000));
        assert!(roster.add(seen("abc", &format!(r#"{asha},{{"name":"Ben","you":false,"here":true}}"#), ""), 200_000));
        assert_eq!(roster.people[1].first_ms, 100_000);
    }

    #[test]
    fn the_note_taker_is_known_by_the_microphone() {
        let said = |source: &str, start: u64, end: u64| -> Segment {
            serde_json::from_value(serde_json::json!({
                "source": source, "startMs": start * 1000, "endMs": end * 1000, "text": "Hello."
            }))
            .expect("segment")
        };
        let segments = [said("you", 10, 14), said("others", 20, 26), said("you", 30, 33), said("others", 40, 44)];
        let you = |people: &[(&str, bool, &[(u64, u64)])]| {
            let mut roster = roster(people);
            roster.find_you(&segments);
            roster.people.iter().find(|person| person.you).map(|person| person.name.clone())
        };
        // As Meet showed it on 2026-12-13: neither marked as the note-taker.
        let seen: &[(&str, bool, &[(u64, u64)])] = &[("Asha", false, &[(21, 25), (41, 43)]), ("Me", false, &[(11, 13), (30, 32)])];
        assert_eq!(you(seen).as_deref(), Some("Me"));
        // The page's own word stands.
        assert_eq!(you(&[("Asha", true, &[(11, 13)]), ("Me", false, &[(30, 33)])]).as_deref(), Some("Asha"));
        // Too little, or as much with the call: nobody is guessed.
        assert_eq!(you(&[("Asha", false, &[(21, 25)]), ("Me", false, &[])]), None);
        assert_eq!(you(&[("Asha", false, &[(11, 13), (21, 25)])]), None);
    }

    /// `MEET_CALL=<folder>` with `people.json` and `note.json` saved from a
    /// live call: who is who, without the speaker engine.
    #[test]
    #[ignore]
    fn people_of_a_live_call() {
        let folder = std::env::var("MEET_CALL").expect("MEET_CALL");
        let read = |name: &str| std::fs::read(format!("{folder}/{name}")).expect("file");
        let mut roster: Roster = serde_json::from_slice(&read("people.json")).expect("people");
        let mut note: Note = serde_json::from_slice(&read("note.json")).expect("note");
        roster.find_you(&note.segments);
        let (turns, names) = name_turns(Vec::new(), &roster);
        note.speaker_names = names;
        for segment in note.segments.iter_mut().filter(|segment| segment.source == "others") {
            segment.speaker = super::super::speakers::speaker_for(
                &turns,
                segment.start_ms,
                segment.end_ms.unwrap_or(segment.start_ms),
            );
        }
        add_participants(&mut note, &roster);
        for segment in &note.segments {
            println!("{}s {}: {}", segment.start_ms / 1000, store::speaker_label(&note, segment), segment.text);
        }
        println!("{:#?}", note.participants);
    }

    #[test]
    fn nobody_is_called_silent_when_the_page_could_not_be_read() {
        let note = |roster: &Roster| {
            let mut note: Note = serde_json::from_value(serde_json::json!({
                "id": "n", "title": "", "createdAtMs": 0, "status": "done",
                "segments": [{ "source": "you", "startMs": 0, "endMs": 2000, "text": "Hello." }],
            }))
            .expect("note");
            add_participants(&mut note, roster);
            note.participants.iter().map(|person| person.spoke_ms).collect::<Vec<_>>()
        };
        let dark = roster(&[("Me", true, &[]), ("Asha", false, &[]), ("Ben", false, &[])]);
        assert_eq!(note(&dark), [Some(2000), None, None]);
        let read = roster(&[("Me", true, &[]), ("Asha", false, &[(1, 2)]), ("Ben", false, &[])]);
        assert_eq!(note(&read), [Some(2000), Some(0), Some(0)]);
    }

    #[test]
    fn a_shared_screen_is_not_another_person() {
        let mut roster = Roster::new("note", 0);
        let seen = |people: &[&str]| Seen {
            call: "abc".into(),
            people: people.iter().map(|name| SeenPerson { name: (*name).into(), you: false, here: true }).collect(),
            spoken: vec![Spoken { name: "Asha Rao (Presenting, annotating)".into(), from: 1000.0, to: 4000.0 }],
        };
        assert!(roster.add(seen(&["Asha Rao (Presenting, annotating)", "Asha Rao", "Ben (Finance)"]), 5000));
        let names: Vec<&str> = roster.people.iter().map(|person| person.name.as_str()).collect();
        assert_eq!(names, ["Asha Rao", "Ben (Finance)"]);
        assert_eq!(roster.people[0].lit, [(1000, 4000)]);
    }

    /// For checking against a real call: `MEET_CALL=<folder>` holds
    /// `turns.txt` (the speaker engine's lines) and `people.json`
    /// (`{"name": [[from_ms, to_ms], ...]}`).
    #[test]
    #[ignore]
    fn names_for_a_real_call() {
        let folder = std::env::var("MEET_CALL").expect("MEET_CALL");
        let read = |name: &str| std::fs::read_to_string(format!("{folder}/{name}")).expect("file");
        let lit: std::collections::BTreeMap<String, Vec<(u64, u64)>> =
            serde_json::from_str(&read("people.json")).expect("json");
        let mut roster = Roster::new("note", 0);
        roster.people = lit.into_iter().map(|(name, lit)| Person { name, lit, ..Person::default() }).collect();
        let (turns, names) = name_turns(super::super::speakers::parse_turns(&read("turns.txt")), &roster);
        for turn in &turns {
            let number = super::super::speakers::speaker_for(&turns, (turn.start * 1000.0) as u64, (turn.end * 1000.0) as u64);
            let name = number.and_then(|number| names.get(number as usize - 1)).cloned().unwrap_or_default();
            println!("{:.2}\t{:.2}\t{name}", turn.start, turn.end);
        }
    }

    #[test]
    fn only_the_extension_may_send() {
        let head = |line: &str, origin: &str, host: &str| format!("{line}\r\nhost: {host}\r\nOrigin: {origin}\r\nContent-Length: 7");
        let (post, here) = ("POST /meet HTTP/1.1", "127.0.0.1:47823");
        assert_eq!(allowed_length(&head(post, EXTENSION, here)).ok(), Some(7));
        assert!(allowed_length(&head(post, "https://evil.example", here)).is_err());
        assert!(allowed_length(&head(post, EXTENSION, "evil.example")).is_err());
        assert!(allowed_length(&head("GET /meet HTTP/1.1", EXTENSION, here)).is_err());
        assert!(allowed_length("POST /meet HTTP/1.1\r\nHost: 127.0.0.1:47823\r\nContent-Length: 7").is_err());
    }

    #[test]
    fn the_extension_and_loudio_agree() {
        use sha2::{Digest, Sha256};
        let manifest: serde_json::Value = serde_json::from_slice(FILES[0].1).expect("manifest");
        let key = base64::Engine::decode(
            &base64::engine::general_purpose::STANDARD,
            manifest["key"].as_str().expect("key"),
        )
        .expect("base64");
        let id: String = Sha256::digest(key)[..16]
            .iter()
            .flat_map(|byte| [byte >> 4, byte & 15])
            .map(|nibble| char::from(b'a' + nibble))
            .collect();
        assert_eq!(format!("chrome-extension://{id}"), EXTENSION);
        assert!(String::from_utf8_lossy(FILES[1].1).contains(&format!("127.0.0.1:{PORT}/meet")));
    }
}
