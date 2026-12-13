//! What Loudio may do on a website by itself, what needs an OK, and what only
//! the person does. Decided here from what the page says of a button or field,
//! never by the model.
//!
//! A page can lie about a button. So the list of what is free is short, all
//! that sends something is asked about, and money has no way through at all:
//! Loudio never holds a card, a password or a code that could be spent.

use serde::Deserialize;

/// What the page says of one thing on it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Facts {
    pub kind: String,
    pub label: String,
    /// An input's type: "password", "tel" and so on.
    pub input: String,
    pub autocomplete: String,
    /// Its name and id in the page.
    pub name: String,
    pub submits: bool,
    /// Its form only asks for a page, as a search does.
    pub form_gets: bool,
    pub form_password: bool,
    pub form_card: bool,
    pub href: String,
    /// A link to another site.
    pub leaves: bool,
    /// The page wants proof of not being a robot.
    pub robot: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Free,
    /// Needs an OK each time.
    Ask,
    /// Only the person does it: what to ask them for.
    Person(String),
}

fn person(what: &str) -> Verdict {
    Verdict::Person(what.into())
}

/// Whether `text` has one of `words`, as whole words.
fn has(text: &str, words: &[&str]) -> bool {
    let spaced: String = text
        .to_lowercase()
        .chars()
        .map(|c| {
            // The signs inside Indian words are letters here, "₹" is not.
            if c.is_alphanumeric() || ('\u{900}'..='\u{dff}').contains(&c) { c } else { ' ' }
        })
        .collect();
    let text = format!(" {} ", spaced.split_whitespace().collect::<Vec<_>>().join(" "));
    words.iter().any(|word| text.contains(&format!(" {word} ")))
}

/// A button that spends money or moves it.
const PAYS: &[&str] = &[
    "pay", "buy", "buy now", "purchase", "place order", "place your order", "complete order", "confirm order", "order now",
    "donate", "subscribe", "upgrade", "send money", "transfer", "add money", "withdraw", "deposit", "bid", "bet", "sell",
    "trade", "recharge", "भुगतान", "भुगतान करें", "खरीदें", "পেমেন্ট", "কিনুন",
];
/// A button whose press others see, or that is hard to take back.
const WEIGHTY: &[&str] = &[
    "book", "book now", "booking", "reserve", "confirm", "submit", "send", "post", "publish", "share", "apply now",
    "register", "sign up", "signup", "create account", "join", "agree", "accept", "i agree", "accept all", "allow", "delete",
    "remove", "cancel", "cancel booking", "cancel ticket", "unsubscribe", "save", "update", "continue to payment",
    "proceed to payment", "checkout", "check out", "बुक करें", "जमा करें",
];
/// Buttons that only bring another view, even in a form.
const LOOKS: &[&str] = &[
    "search", "find", "find trains", "find flights", "show", "next", "previous", "back", "filter", "sort", "more", "view",
    "details", "swap", "check availability", "availability", "खोजें",
];

pub fn click(thing: &Facts) -> Verdict {
    let label = thing.label.as_str();
    if has(label, PAYS) && !(thing.kind == "link" && thing.form_gets && !has(label, &["pay", "buy now", "place order"])) {
        return person(&format!("look at everything once more, and press “{label}” yourself if it is right"));
    }
    if thing.form_card && thing.submits {
        return person("fill in the card and pay yourself");
    }
    if has(label, &["not a robot", "captcha", "verify you are human"]) || (thing.robot && thing.submits) {
        return person("show the page that you are not a robot, then go on from there");
    }
    if thing.form_password && thing.submits {
        return person("sign in yourself");
    }
    if matches!(thing.kind.as_str(), "file") {
        return person("choose the file yourself");
    }
    // "Book from 114 trains, timetable…" in search results is a headline, and
    // the site it leads to is asked about.
    let is_headline = thing.leaves && label.chars().count() > 40;
    if has(label, WEIGHTY) && !is_headline && !has(label, &["reject", "decline", "necessary only", "only necessary"]) {
        return Verdict::Ask;
    }
    if thing.submits && !thing.form_gets && !has(label, LOOKS) {
        return Verdict::Ask;
    }
    Verdict::Free
}

pub fn fill(thing: &Facts, text: &str) -> Verdict {
    let about = format!("{} {} {}", thing.label, thing.name.replace(['-', '_', '.'], " "), thing.autocomplete.replace('-', " "));
    if thing.input == "password" || has(&about, &["password", "passcode", "pin", "mpin", "current password", "new password"]) {
        return person("type the password yourself");
    }
    if thing.autocomplete == "one-time-code" || has(&about, &["otp", "one time code", "one time password", "verification code", "auth code"]) {
        return person("type the code you were sent");
    }
    if has(&about, &["captcha"]) {
        return person("show the page that you are not a robot");
    }
    let is_card = thing.autocomplete.starts_with("cc-")
        || has(&about, &["card number", "cardnumber", "card no", "cvv", "cvc", "security code", "expiry", "iban", "account number", "upi", "upi id", "ifsc"]);
    if is_card || looks_like_card(text) {
        return person("fill in the payment details yourself");
    }
    if has(&about, &["aadhaar", "aadhar", "passport", "passport number", "pan", "pan number", "ssn", "social security", "driving licence", "id number", "voter id"]) {
        return person("type the identity number yourself");
    }
    Verdict::Free
}

/// 13 to 19 digits that pass a card's own check.
fn looks_like_card(text: &str) -> bool {
    let digits: Vec<u32> = text.chars().filter(|c| !matches!(c, ' ' | '-')).map_while(|c| c.to_digit(10)).collect();
    if !(13..=19).contains(&digits.len()) {
        return false;
    }
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(at, digit)| if at % 2 == 1 { (digit * 2) / 10 + (digit * 2) % 10 } else { *digit })
        .sum();
    sum % 10 == 0
}

/// What was typed, as an address: one with "https" in front if it has none, or
/// a search for the words.
pub fn address(typed: &str) -> Option<tauri::Url> {
    let typed = typed.trim();
    if typed.is_empty() || typed.len() > 2_000 {
        return None;
    }
    let is_local = typed.starts_with("localhost") || typed.starts_with("127.0.0.1");
    let has_scheme = typed.contains("://");
    let host = typed.split(['/', '?', '#']).next().unwrap_or_default();
    let is_host = !typed.contains(char::is_whitespace) && (is_local || (host.contains('.') && !host.ends_with('.')));
    let url = if has_scheme {
        tauri::Url::parse(typed).ok()?
    } else if is_host {
        tauri::Url::parse(&format!("{}://{typed}", if is_local { "http" } else { "https" })).ok()?
    } else {
        let mut search = tauri::Url::parse("https://duckduckgo.com/").ok()?;
        search.query_pairs_mut().append_pair("q", typed);
        search
    };
    is_web(&url).then_some(url)
}

/// Only websites: no files of this computer, and no other app's links.
pub fn is_web(url: &tauri::Url) -> bool {
    matches!(url.scheme(), "http" | "https") && url.host_str().is_some()
}

/// The site an address belongs to, for the OK: "irctc.co.in".
pub fn site(url: &str) -> Option<String> {
    let url = tauri::Url::parse(url).ok()?;
    if !is_web(&url) {
        return None;
    }
    let host = url.host_str()?.to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
    Some(match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host,
    })
}

/// Whether the OK for `allowed` covers `site`: itself and what is under it.
pub fn covers(allowed: &[String], site: &str) -> bool {
    allowed.iter().any(|one| site == one || site.strip_suffix(one.as_str()).is_some_and(|rest| rest.ends_with('.')))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn button(label: &str) -> Facts {
        Facts { kind: "button".into(), label: label.into(), form_gets: true, ..Facts::default() }
    }

    fn field(label: &str, name: &str) -> Facts {
        Facts { kind: "text box".into(), label: label.into(), name: name.into(), input: "text".into(), ..Facts::default() }
    }

    fn is_person(verdict: &Verdict) -> bool {
        matches!(verdict, Verdict::Person(_))
    }

    #[test]
    fn money_is_never_spent() {
        for label in ["Pay ₹1,240", "Pay₹500", "PAY NOW", "Buy now", "Place order", "Confirm order", "Donate", "Send money", "Transfer", "भुगतान करें"] {
            assert!(is_person(&click(&button(label))), "{label}");
        }
        // Whatever it is called, if it sends a card.
        assert!(is_person(&click(&Facts { submits: true, form_card: true, ..button("Continue") })));
        assert!(is_person(&click(&Facts { kind: "link".into(), ..button("Pay now") })));
    }

    #[test]
    fn what_is_sent_is_asked_about_and_looking_is_free() {
        for label in ["Book now", "Confirm", "Submit", "Send message", "Delete", "Cancel ticket", "I agree", "Accept all", "Sign up"] {
            assert_eq!(click(&button(label)), Verdict::Ask, "{label}");
        }
        assert_eq!(click(&Facts { submits: true, form_gets: false, ..button("Go") }), Verdict::Ask);
        for label in ["Search", "Next", "14", "Show details", "Reject all", "Sleeper (SL)", "Payments help", "Booklet"] {
            assert_eq!(click(&button(label)), Verdict::Free, "{label}");
        }
        assert_eq!(click(&Facts { submits: true, form_gets: false, ..button("Find trains") }), Verdict::Free);
        let headline = |leaves| Facts { kind: "link".into(), leaves, ..button("Delhi to Agra trains | Book from 114 trains, timetable, fare") };
        assert_eq!(click(&headline(true)), Verdict::Free);
        assert_eq!(click(&headline(false)), Verdict::Ask);
    }

    #[test]
    fn signing_in_and_robot_checks_are_the_persons() {
        assert!(is_person(&click(&Facts { submits: true, form_password: true, ..button("Continue") })));
        assert!(is_person(&click(&Facts { submits: true, robot: true, ..button("Search") })));
        assert!(is_person(&click(&button("I'm not a robot"))));
        // Only a way to the sign-in page.
        assert_eq!(click(&Facts { kind: "link".into(), ..button("Sign in") }), Verdict::Free);
    }

    #[test]
    fn secrets_are_never_typed() {
        for (label, name) in [
            ("Password", ""), ("", "user_password"), ("Enter OTP", ""), ("Card number", ""), ("CVV", ""), ("", "card-number"),
            ("UPI ID", ""), ("Aadhaar number", ""), ("Passport No", ""), ("PAN", ""), ("Type the captcha", ""),
        ] {
            assert!(is_person(&fill(&field(label, name), "x")), "{label} {name}");
        }
        assert!(is_person(&fill(&Facts { input: "password".into(), ..field("Secret", "") }, "x")));
        assert!(is_person(&fill(&Facts { autocomplete: "cc-number".into(), ..field("Number", "") }, "x")));
        // A card typed where the page does not call it one.
        assert!(is_person(&fill(&field("Notes", ""), "4111 1111 1111 1111")));
        for (label, text) in [("From station", "Howrah"), ("Passenger name", "Asha Rao"), ("Phone", "9876543210"), ("Company", "x"), ("Spanish", "x")] {
            assert_eq!(fill(&field(label, ""), text), Verdict::Free, "{label}");
        }
    }

    #[test]
    fn only_websites_are_opened() {
        let open = |typed: &str| address(typed).map(|url| url.to_string());
        assert_eq!(open("irctc.co.in"), Some("https://irctc.co.in/".into()));
        assert_eq!(open("localhost:5173/cart"), Some("http://localhost:5173/cart".into()));
        assert_eq!(open("trains to Pune"), Some("https://duckduckgo.com/?q=trains+to+Pune".into()));
        for bad in ["file:///etc/passwd", "javascript://x", "tauri://localhost", "asset://localhost/x", ""] {
            assert_eq!(open(bad), None, "{bad}");
        }
    }

    #[test]
    fn an_ok_is_for_one_site() {
        let allowed = vec!["irctc.co.in".to_string()];
        assert_eq!(site("https://www.irctc.co.in/nget/x?y=1").as_deref(), Some("irctc.co.in"));
        assert!(covers(&allowed, "irctc.co.in") && covers(&allowed, "book.irctc.co.in"));
        for other in ["evil-irctc.co.in", "irctc.co.in.evil.com", "co.in", "irctc.co.in:8080"] {
            assert!(!covers(&allowed, other), "{other}");
        }
    }
}
