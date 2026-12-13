//! The browser as the model may use it. What may be done is decided by the
//! rules in `browser/rules.rs`; this asks for the OK or hands over to the
//! person, and says what came of it.

use anyhow::Result;
use serde_json::{json, Value};
use tauri::AppHandle;

use super::{
    chats::{self, Chat, Message, Mode, StepStatus},
    engine::{argument, tool, Outcome},
};
use crate::browser::{self, Act, Page, Verdict};
use crate::rewrite::converse::room;

pub const INSTRUCTIONS: &str = "You can use a web browser that the person sees too. Pages are given as text; each thing \
    that can be used has a number, like [7 button \"Search\"]. Do one small step, then look at what came of it. After filling a \
    field, a list to choose from may appear: click the right one. Fill in all you were told, the date too, before you press \
    a search button. Use only facts the person gave you; ask for what is missing, \
    such as a name. Go on by yourself until the task is done or only the person can go on: do not ask them what to \
    press. Signing in, passwords, codes, robot checks, cards and paying are the person's: use your_turn. \
    If a page shows another day than asked, choose the right day on it first. Tell only what the page says, and leave out a \
    number if you are not sure what it counts. \
    Before the last step, tell the person what will be booked, when and at what price.\n";

/// Asked by Loudio, not by the model: that one asked for the card in the chat.
const PAY: &str = "check the booking, and pay yourself";

/// "Friday" as a date: a small model counts days badly.
pub fn coming_days() -> String {
    let today = chrono::Local::now().date_naive();
    let days: Vec<String> = today.iter_days().skip(1).take(7).map(|day| day.format("%A = %d/%m/%Y").to_string()).collect();
    format!("Dates: tomorrow = {}; {}. Write a date the way its box wants it.\n", today.iter_days().nth(1).unwrap_or(today).format("%d/%m/%Y"), days.join("; "))
}

const NAMES: &[&str] = &["open_page", "read_page", "click", "fill", "choose", "your_turn"];

pub fn is_tool(name: &str) -> bool {
    NAMES.contains(&name)
}

pub fn tools(only_looks: bool) -> Vec<Value> {
    let text = |description: &str| json!({ "type": "string", "description": description });
    let number = json!({ "type": "integer", "description": "The number before it on the page" });
    let mut tools = vec![
        tool(
            "open_page",
            "Open a website, or search the web.",
            json!({ "address": text("An address such as irctc.co.in, or words to search for, with the places and names: trains Howrah to Pune") }),
            &["address"],
        ),
        tool(
            "read_page",
            "Read the page that is open now.",
            json!({ "part": { "type": "integer", "description": "Which part of a long page, from 1" } }),
            &[],
        ),
    ];
    if !only_looks {
        tools.extend([
            tool("click", "Press a button, link or choice on the page.", json!({ "number": number }), &["number"]),
            tool(
                "fill",
                "Type into a text box on the page.",
                json!({ "number": number, "text": text("What to type") }),
                &["number", "text"],
            ),
            tool(
                "choose",
                "Choose from a list on the page.",
                json!({ "number": number, "choice": text("One of its choices") }),
                &["number", "choice"],
            ),
            tool(
                "your_turn",
                "Ask the person to do something on the page that only they can do, and wait for them.",
                json!({ "what": text("What to do, in one sentence") }),
                &["what"],
            ),
        ]);
    }
    tools
}

/// Whether a step's result tells a page, and not only what went wrong.
pub fn has_page(result: &str) -> bool {
    result.contains("\nAddress: ")
}

/// Characters of a page told at once.
fn most() -> usize {
    if room() > 8_000 {
        9_000
    } else {
        4_500
    }
}

fn short(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > 90 { format!("{}…", text.chars().take(89).collect::<String>()) } else { text }
}

/// Uses a browser tool. `shown` is the label the person said yes to, or `None`
/// the first time. The OK is for that label only: a page that has put
/// something else in its place is asked about anew.
pub async fn use_tool(app: &AppHandle, chat: &Chat, name: &str, arguments: &Value, shown: Option<&str>) -> Outcome {
    match try_tool(app, chat, name, arguments, shown).await {
        Ok(outcome) => outcome,
        Err(error) => Outcome::failed(format!("Tried to {}", name.replace('_', " ")), error),
    }
}

async fn try_tool(app: &AppHandle, chat: &Chat, name: &str, arguments: &Value, shown: Option<&str>) -> Result<Outcome> {
    let is_ok = |label: &str| shown == Some(label);

    if name == "open_page" {
        let (address, site) = browser::destination(argument(arguments, "address")?)?;
        // The whole address: it can carry words out as well as bring a page.
        let label = format!("Open {}", short(&address));
        if chat.mode == Mode::Every || !browser::covers(&chat.sites, &site) {
            if !is_ok(&label) {
                return Ok(Outcome::waiting(label));
            }
            allow(app, chat, site)?;
        }
        if is_repeat(chat, name, arguments) {
            let page = look(app, chat, 1).await?.text;
            return Ok(Outcome::done(label, format!("{SEEN}\n{page}")));
        }
        browser::open(app, &address).await?;
        return Ok(came_to(label, look(app, chat, 1).await?));
    }

    // A link or a sign-in can lead to another site than the one allowed.
    let site = browser::current_site().ok_or_else(|| anyhow::anyhow!("No page is open. Use open_page first."))?;
    if !browser::covers(&chat.sites, &site) {
        let label = format!("Go on at {site}");
        if !is_ok(&label) {
            return Ok(Outcome::waiting(label));
        }
        allow(app, chat, site)?;
        // What was asked for was meant for the page before.
        return Ok(came_to(label, browser::look(app, 1, most()).await?));
    }

    match name {
        "read_page" => {
            let part = arguments["part"].as_u64().unwrap_or(1).max(1) as usize;
            let label = if part > 1 { format!("Read part {part} of the page at {site}") } else { format!("Read the page at {site}") };
            if chat.mode == Mode::Every && !is_ok(&label) {
                return Ok(Outcome::waiting(label));
            }
            let page = look(app, chat, part).await?.text;
            Ok(Outcome::done(label, if is_repeat(chat, name, arguments) { format!("{SEEN}\n{page}") } else { page }))
        }
        "your_turn" => {
            let what = short(argument(arguments, "what")?);
            hand_over(app, chat, what, shown).await
        }
        _ => {
            let number = number_of(arguments)?;
            let act = match name {
                "click" => Act::Click,
                "fill" => Act::Fill(argument(arguments, "text")?.to_string()),
                _ => Act::Choose(argument(arguments, "choice")?.to_string()),
            };
            let Some(thing) = browser::consider(app, number, act).await? else {
                // A wrong number is followed by the next wrong one, unless it sees the page.
                let page = look(app, chat, 1).await?.text;
                return Ok(Outcome::failed(format!("Tried to {name}"), format!("{number} is not on the page. The page now:\n{page}")));
            };
            let called = short(&thing.label);
            let label = match &thing.act {
                Act::Click => format!("Press “{called}” at {site}"),
                Act::Fill(text) => format!("Type “{}” in “{called}” at {site}", short(text)),
                Act::Choose(choice) => format!("Choose “{}” in “{called}” at {site}", short(choice)),
            };
            match thing.verdict {
                Verdict::Person(what) => return hand_over(app, chat, what, shown).await,
                Verdict::Ask if !is_ok(&label) => return Ok(Outcome::waiting(label)),
                Verdict::Free if chat.mode == Mode::Every && !is_ok(&label) => return Ok(Outcome::waiting(label)),
                _ => {}
            }
            browser::act(app, number, &thing.label, &thing.act).await?;
            Ok(came_to(label, look(app, chat, 1).await?))
        }
    }
}

/// Small models open or read a page again instead of using it.
const SEEN: &str = "You have this page already. Use what is on it: fill, choose or click, or answer the person.";

/// Whether the step before gave the same page. Each step but `read_page` shows
/// its first part.
fn is_repeat(chat: &Chat, name: &str, arguments: &Value) -> bool {
    let Some(Message::Step { tool, status: StepStatus::Done, arguments: before, result, .. }) = chat.messages.last() else {
        return false;
    };
    let is_first_part = arguments["part"].as_u64().unwrap_or(1) <= 1;
    (tool == name && before == arguments) || (name == "read_page" && is_first_part && tool != name && has_page(result))
}

/// A step that led to `page`. Where it wants a card, the person goes on.
fn came_to(label: String, page: Page) -> Outcome {
    Outcome { next: page.pays.then(|| PAY.to_string()), ..Outcome::done(label, page.text) }
}

/// Models write 7, "7" and 7.0.
fn number_of(arguments: &Value) -> Result<u64> {
    let given = &arguments["number"];
    given
        .as_u64()
        .or_else(|| given.as_f64().map(|number| number as u64))
        .or_else(|| given.as_str().and_then(|text| text.trim().parse().ok()))
        .filter(|number| *number > 0)
        .ok_or_else(|| anyhow::anyhow!("\"number\" is missing. Take it from the page."))
}

/// The page, unless it is at a site that was not allowed yet.
async fn look(app: &AppHandle, chat: &Chat, part: usize) -> Result<Page> {
    // Allowed since this chat was read, perhaps by this very step.
    let sites = chats::load(app, &chat.id)?.sites;
    match browser::current_site() {
        Some(site) if !browser::covers(&sites, &site) => Ok(Page {
            text: format!("The page led to another site, {site}. Use read_page: the person is asked first."),
            pays: false,
        }),
        _ => browser::look(app, part, most()).await,
    }
}

fn allow(app: &AppHandle, chat: &Chat, site: String) -> Result<()> {
    chats::update(app, &chat.id, |chat| {
        if !chat.sites.contains(&site) {
            chat.sites.push(site);
        }
    })
    .map(|_| ())
}

/// Waits for the person to do something. Once they say it is done, the page is
/// read as they left it.
async fn hand_over(app: &AppHandle, chat: &Chat, what: String, shown: Option<&str>) -> Result<Outcome> {
    let label = format!("Your turn: {what}");
    if shown == Some(label.as_str()) {
        let page = look(app, chat, 1).await?.text;
        return Ok(Outcome::done(label, format!("The person says it is done. The page now:\n{page}")));
    }
    browser::rest(app).await;
    Ok(Outcome { turn: Some(what), ..Outcome::waiting(label) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_read_however_they_are_written() {
        for given in [json!({ "number": 7 }), json!({ "number": "7" }), json!({ "number": 7.0 }), json!({ "number": " 7 " })] {
            assert_eq!(number_of(&given).unwrap(), 7);
        }
        for given in [json!({}), json!({ "number": 0 }), json!({ "number": "seven" }), json!({ "number": -2 })] {
            assert!(number_of(&given).is_err(), "{given}");
        }
    }

    #[test]
    fn a_page_that_takes_a_card_is_the_persons() {
        let page = |pays| Page { text: "Pay".into(), pays };
        assert_eq!(came_to("Press “Continue”".into(), page(true)).next.as_deref(), Some(PAY));
        assert_eq!(came_to("Press “Continue”".into(), page(false)).next, None);
    }

    #[test]
    fn a_plan_only_looks() {
        let names = |only| -> Vec<String> {
            tools(only).iter().map(|tool| tool["function"]["name"].as_str().unwrap().to_string()).collect()
        };
        assert_eq!(names(true), ["open_page", "read_page"]);
        assert_eq!(names(false), NAMES);
    }
}
