//! The browser as the model may use it. What may be done is decided by the
//! rules in `browser/rules.rs`; this asks for the OK or hands over to the
//! person, and says what came of it.

use anyhow::Result;
use serde_json::{json, Value};
use tauri::AppHandle;

use super::{
    chats::{self, Chat, Mode},
    engine::{argument, tool, Outcome},
};
use crate::browser::{self, Act, Verdict};
use crate::rewrite::converse::room;

pub const INSTRUCTIONS: &str = "You can use a web browser that the person sees too. Pages are given as text; each thing \
    that can be used has a number, like [7 button \"Search\"]. Do one small step, then look at what came of it. After filling a \
    field, a list to choose from may appear: click the right one. Use only facts the person gave you; ask for what is missing, \
    such as names and dates. Signing in, passwords, codes, robot checks, cards and paying are the person's: use your_turn. \
    Before the last step, tell the person what will be booked, when and at what price.\n";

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
            json!({ "address": text("An address such as irctc.co.in, or words to search for") }),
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
        browser::open(app, &address).await?;
        return Ok(Outcome::done(label, look(app, chat, 1).await?));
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
        return Ok(Outcome::done(label, browser::look(app, 1, most()).await?));
    }

    match name {
        "read_page" => {
            let part = arguments["part"].as_u64().unwrap_or(1).max(1) as usize;
            let label = if part > 1 { format!("Read part {part} of the page at {site}") } else { format!("Read the page at {site}") };
            if chat.mode == Mode::Every && !is_ok(&label) {
                return Ok(Outcome::waiting(label));
            }
            Ok(Outcome::done(label, look(app, chat, part).await?))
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
            let thing = browser::consider(app, number, &act).await?;
            let called = short(&thing.label);
            let label = match &act {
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
            browser::act(app, number, &thing.label, &act).await?;
            Ok(Outcome::done(label, look(app, chat, 1).await?))
        }
    }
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
async fn look(app: &AppHandle, chat: &Chat, part: usize) -> Result<String> {
    // Allowed since this chat was read, perhaps by this very step.
    let sites = chats::load(app, &chat.id)?.sites;
    match browser::current_site() {
        Some(site) if !browser::covers(&sites, &site) => {
            Ok(format!("The page led to another site, {site}. Use read_page: the person is asked first."))
        }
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
        let page = look(app, chat, 1).await?;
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
    fn a_plan_only_looks() {
        let names = |only| -> Vec<String> {
            tools(only).iter().map(|tool| tool["function"]["name"].as_str().unwrap().to_string()).collect()
        };
        assert_eq!(names(true), ["open_page", "read_page"]);
        assert_eq!(names(false), NAMES);
    }
}
