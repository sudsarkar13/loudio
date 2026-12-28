//! What is said in Chat and Code that Hindsight takes note of. A message's words
//! are never written down: a note holds a general name for what was asked, or
//! says in which chat the message is.

/// Something a message asks Chat to do that Chat does not do.
pub struct Asked {
    pub code: &'static str,
    /// "send an e-mail".
    pub what: &'static str,
    /// The feature that does it elsewhere in Loudio, and where. None: Loudio can't.
    pub instead: Option<(&'static str, &'static str)>,
    /// The words it starts with, and one that has to follow somewhere. An empty
    /// one is there in every message.
    verbs: &'static [&'static str],
    things: &'static [&'static str],
}

/// What Loudio has comes first: that must never be called missing.
const ASKED: &[Asked] = &[
    Asked {
        code: "asked.transcribe",
        what: "turn a sound file into text",
        instead: Some(("files", "History, Transcribe a file")),
        verbs: &["transcribe"],
        things: &[""],
    },
    Asked {
        code: "asked.take-notes",
        what: "take notes of a call",
        instead: Some(("notes", "Notes")),
        verbs: &["record", "take notes", "write down", "note down"],
        things: &["call", "meeting"],
    },
    Asked {
        code: "asked.dictionary",
        what: "add a word to the Dictionary",
        instead: Some(("words", "Dictionary")),
        verbs: &["add", "put"],
        things: &["dictionary"],
    },
    Asked {
        code: "asked.update",
        what: "update Loudio",
        instead: Some(("updates", "Settings")),
        verbs: &["update", "upgrade"],
        things: &["loudio", "yourself"],
    },
    Asked {
        code: "asked.read-aloud",
        what: "read an answer aloud",
        instead: Some(("read-aloud", "Read aloud, under each answer")),
        verbs: &["read", "say", "speak"],
        things: &["aloud", "out loud"],
    },
    Asked {
        code: "asked.model",
        what: "change the model",
        instead: Some(("models", "Settings, Models")),
        verbs: &["change", "switch", "download", "delete"],
        things: &["model"],
    },
    Asked {
        code: "asked.web",
        what: "use a website",
        instead: Some(("browser", "Code, with the browser")),
        verbs: &["open", "go to", "book", "browse", "search"],
        things: &["website", "web site", ".com", "flight", "train", "hotel", "ticket", "the web", "the internet", "online", "google"],
    },
    Asked { code: "asked.email", what: "send an e-mail", instead: None, verbs: &["send", "email", "e-mail", "mail", "forward", "reply to"], things: &["mail"] },
    Asked {
        code: "asked.message",
        what: "send a message",
        instead: None,
        verbs: &["send", "text", "message", "whatsapp"],
        things: &["message", "whatsapp", "sms", "slack", "telegram", "text "],
    },
    Asked { code: "asked.call", what: "make a phone call", instead: None, verbs: &["call", "phone", "ring", "dial"], things: &[""] },
    Asked {
        code: "asked.reminder",
        what: "remind at a time",
        instead: None,
        verbs: &["set", "remind", "wake", "start"],
        things: &["alarm", "timer", "reminder", "remind me", "wake me"],
    },
    Asked {
        code: "asked.calendar",
        what: "change the calendar",
        instead: None,
        verbs: &["add", "put", "schedule", "create", "book", "move", "cancel"],
        things: &["calendar", "appointment", "meeting"],
    },
    Asked { code: "asked.music", what: "play music", instead: None, verbs: &["play"], things: &["music", "song", "playlist", "album", "spotify"] },
    Asked {
        code: "asked.picture",
        what: "make a picture",
        instead: None,
        verbs: &["draw", "generate", "create", "make", "paint", "design"],
        things: &["picture", "image", "photo", "logo", "drawing", "illustration"],
    },
    Asked { code: "asked.print", what: "print something", instead: None, verbs: &["print"], things: &[""] },
];

pub fn by_code(code: &str) -> Option<&'static Asked> {
    ASKED.iter().find(|asked| asked.code == code)
}

/// Said before what is asked.
const POLITE: &[&str] = &[
    "please", "hey", "hi", "ok", "okay", "loudio", "can you", "could you", "would you", "will you", "i want you to", "i need you to",
    "i would like you to", "i'd like you to", "now", "just", "then", "and", "also",
];

/// Lower case, with plain apostrophes and one space between words.
fn plain(text: &str) -> String {
    text.to_lowercase().replace('’', "'").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What follows `start` as whole words.
fn after<'a>(text: &'a str, start: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(start)?;
    (!rest.starts_with(|next: char| next.is_alphanumeric() || next == '\'')).then(|| rest.trim_start_matches([',', '.', '!', ':', ' ']))
}

/// Only what is asked for outright: "How do I send an e-mail?" can be answered.
pub fn asked_for(message: &str) -> Option<&'static Asked> {
    let message = plain(message);
    let mut said = message.as_str();
    while let Some(rest) = POLITE.iter().find_map(|polite| after(said, polite)) {
        said = rest;
    }
    // A long message says what it wants at its start, and brings its material after.
    let said: String = said.split(['\n', '.', '?']).next().unwrap_or_default().chars().take(160).collect();
    let said = if said.is_empty() { message.chars().take(160).collect() } else { said };
    // ".com" was cut off with the sentence.
    let whole: String = message.chars().take(200).collect();
    ASKED.iter().find(|asked| {
        asked.verbs.iter().any(|verb| after(&said, verb).is_some())
            && asked.things.iter().any(|thing| if thing.starts_with('.') { whole.contains(thing) } else { said.contains(thing) })
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Remark {
    Problem,
    Wish,
}

/// A problem or a wish about Loudio, said plainly. "This is broken" alone can be
/// about anything the person works on, so Loudio has to be what is spoken of.
pub fn remark(message: &str) -> Option<Remark> {
    const WISHES: &[&str] = &[
        "i wish loudio", "i wish you could", "i wish you would", "loudio should", "loudio could", "feature request", "it would be nice if loudio",
        "it would be nice if you", "it would be good if loudio", "it would be great if loudio", "add this to loudio", "add a feature",
    ];
    const WRONG_ANSWER: &[&str] = &[
        "you didn't do", "you did not do", "you didn't change", "that's not what i asked", "that is not what i asked", "that's wrong", "that is wrong",
        "your answer is wrong", "you got it wrong", "you made that up", "you are wrong", "you're wrong", "you said you did", "nothing happened", "nothing changed",
        "it still doesn't work", "it still does not work",
    ];
    const LOUDIO: &[&str] = &["loudio", "dictation", "the bar ", "your voice", "this app"];
    const TROUBLE: &[&str] = &[
        "broken", "doesn't work", "does not work", "not working", "isn't working", "stopped working", "crash", "freezes", "frozen", "too slow", "very slow",
        "so slow", "a bug", "keeps failing", "wrong word", "wrong words", "hangs", "stuck",
    ];
    // What is pasted below is not what is said.
    let said = plain(&message.chars().take(400).collect::<String>());
    let has = |words: &[&str]| words.iter().any(|word| said.contains(word));
    if has(WISHES) {
        Some(Remark::Wish)
    } else if has(WRONG_ANSWER) || (has(LOUDIO) && has(TROUBLE)) {
        Some(Remark::Problem)
    } else {
        None
    }
}

/// Whether an answer says at its start that Loudio cannot do it.
pub fn says_it_cannot(answer: &str) -> bool {
    let start = plain(&answer.chars().take(250).collect::<String>());
    ["i can't", "i cannot", "i can not", "i'm unable", "i am unable", "i'm not able", "i am not able", "i don't have access", "i do not have access",
     "i don't have the ability", "i do not have the ability", "i don't have a tool", "i do not have a tool"]
        .iter()
        .any(|words| start.contains(words))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(message: &str) -> Option<&'static str> {
        asked_for(message).map(|asked| asked.code)
    }

    /// The test of the plan, section 11: never missing when Loudio has it.
    #[test]
    fn what_loudio_has_is_never_called_missing() {
        for message in [
            "Transcribe interview.mp3",
            "Can you transcribe this recording for me?",
            "Please take notes of my call",
            "Record the meeting at three",
            "Add Priyanka to the dictionary",
            "Loudio, update yourself",
            "Read that out loud",
            "Switch to a bigger model",
            "Book a flight to Pune",
            "Open example.com and tell me the price",
        ] {
            assert!(asked_for(message).is_some_and(|asked| asked.instead.is_some()), "{message}");
        }
    }

    #[test]
    fn what_loudio_lacks_is_named_in_general_words() {
        for (message, expected) in [
            ("Send an email to Priya about Friday", "asked.email"),
            ("could you please send this by e-mail", "asked.email"),
            ("Email the report to the team by mail", "asked.email"),
            ("Send Tom a WhatsApp message", "asked.message"),
            ("Call my dentist", "asked.call"),
            ("Set a timer for ten minutes", "asked.reminder"),
            ("Remind me to water the plants at six", "asked.reminder"),
            ("Put lunch with Asha in my calendar", "asked.calendar"),
            ("Play some music", "asked.music"),
            ("Hey Loudio, make a picture of a red boat", "asked.picture"),
        ] {
            assert_eq!(code(message), Some(expected), "{message}");
            assert!(asked_for(message).is_some_and(|asked| asked.instead.is_none()));
        }
    }

    #[test]
    fn what_chat_does_is_left_alone() {
        for message in [
            "Write an email to Priya about Friday",
            "How do I send an email with an attachment?",
            "What can be cleaned on this computer?",
            "Clean 1 and 3",
            "Close Chrome",
            "Remember that my office is in Pune",
            "Make a packing list for a week in the mountains",
            "Summarise this message: please call me, and send an email",
            "Printing costs are too high, write a note about it",
            "Is my computer slow?",
            "",
            "Please.",
        ] {
            assert_eq!(code(message), None, "{message}");
        }
    }

    #[test]
    fn a_remark_has_to_be_about_loudio() {
        for message in ["Loudio is not working today", "The dictation keeps failing in Mail", "That's not what I asked", "You didn’t do it"] {
            assert_eq!(remark(message), Some(Remark::Problem), "{message}");
        }
        for message in ["I wish Loudio could read PDFs", "I wish you could send mail", "Loudio should have a light theme"] {
            assert_eq!(remark(message), Some(Remark::Wish), "{message}");
        }
        for message in ["My printer is broken", "The login page is not working, fix it", "Is this slow?", "Write a story about a crash"] {
            assert_eq!(remark(message), None, "{message}");
        }
    }

    #[test]
    fn an_answer_that_admits_it_is_seen() {
        assert!(says_it_cannot("I’m sorry, but I can’t open files on your phone."));
        assert!(says_it_cannot("I do not have access to the internet."));
        assert!(!says_it_cannot("Here is the letter you asked for."));
    }
}
