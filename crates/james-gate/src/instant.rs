//! Instant actions: a small English grammar read before any model is asked.
//!
//! ```text
//! press | hit | tap <key>         Enter, Return, Tab, Escape, Backspace, Delete,
//!                                 an arrow, Home, End, Space
//! enter | return | tab | escape   the same, said on its own
//! next field                      Tab
//! type "<text>" | type <text>     exactly that text (quote text that reads like a task)
//! click [at] X, Y                 one left click at screenshot pixels X, Y
//! ```
//!
//! A match becomes one ordinary [`Action`], reviewed exactly like one the
//! person picked on Computer control. Anything else, including a phrase that
//! only starts like one of these ("type a reply to Anna", "press the blue
//! button", "click Save"), is left for the model. A request that is clearly
//! an instant one but asks for an input James cannot send (a shortcut such as
//! Ctrl+S, a right or double click) is answered at once with a plain reason,
//! rather than sent to a model that could only fail at it.
//!
//! The grammar's shape (politeness stripped, unquoted text refused when it
//! reads like a task) follows Freefall's instant commands; see PROVENANCE.md.

use james_platform::{Action, Key};

/// What James made of a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reading {
    /// One action, ready to be reviewed.
    Action(Action),
    /// Clearly an instant request, for an input James cannot send. The text
    /// says why, in words for the person.
    Unsupported(String),
}

/// The longest request considered: "type" and James's 1,000-character limit,
/// with room for quotes and politeness.
const MAX_REQUEST_CHARS: usize = 1100;

/// The instant action `request` asks for, or `None` when it is a task for
/// the model (or not a request at all).
pub fn read(request: &str) -> Option<Reading> {
    let request = request.trim();
    if request.is_empty() || request.contains(['\n', '\r']) {
        return None;
    }
    if request.chars().count() > MAX_REQUEST_CHARS {
        return None;
    }
    let cleaned = clean(request);
    if cleaned.is_empty() {
        return None;
    }
    let (verb, rest) = match cleaned.split_once(char::is_whitespace) {
        Some((verb, rest)) => (verb.to_lowercase(), rest.trim()),
        None => (cleaned.to_lowercase(), ""),
    };
    match verb.as_str() {
        "type" => typing(rest),
        "press" | "hit" | "tap" | "push" if !rest.is_empty() => pressing(rest),
        "click" | "left-click" => clicking(rest),
        "double-click" | "doubleclick" | "right-click" | "rightclick" => Some(other_click()),
        "double" | "right" if first_word(rest) == "click" => Some(other_click()),
        _ => bare_key(&cleaned.to_lowercase()).map(|key| Reading::Action(Action::Key { key })),
    }
}

/// The review card's "Why" for an instant action: the person's own words,
/// on one line, and how James read them.
pub fn rationale(request: &str) -> String {
    let words: String = request
        .chars()
        .map(|c| {
            if c.is_whitespace() || james_platform::is_unreviewable(c) {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let shown = if words.chars().count() > 120 {
        let mut cut: String = words.chars().take(119).collect();
        cut.push('…');
        cut
    } else {
        words
    };
    format!("You asked: “{shown}”. James read this itself; no model was asked.")
}

/// Drops politeness and an address to James at the start, "please" at the
/// end, and closing punctuation outside quotes.
fn clean(request: &str) -> String {
    let mut s = request.to_owned();
    // ASCII-only, byte-safe comparisons: a character whose lowercase has a
    // different length (such as the Kelvin sign) can never shift a cut.
    let starts = |s: &str, prefix: &str| {
        s.get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
            && s[prefix.len()..].starts_with([' ', ','])
    };
    while let Some(prefix) = POLITE.iter().find(|p| starts(&s, p)) {
        s = s[prefix.len()..].trim_start_matches([' ', ',']).to_owned();
    }
    let mut s = s.trim_end_matches(['.', '!', '?', ' ']).to_owned();
    const PLEASE: &str = " please";
    if s.len() >= PLEASE.len()
        && s.get(s.len() - PLEASE.len()..)
            .is_some_and(|tail| tail.eq_ignore_ascii_case(PLEASE))
    {
        s.truncate(s.len() - PLEASE.len());
    }
    s.trim_end_matches([',', ' ']).trim().to_owned()
}

const POLITE: [&str; 9] = [
    "please",
    "hey james",
    "ok james",
    "okay james",
    "james",
    "can you",
    "could you",
    "would you",
    "will you",
];

fn first_word(text: &str) -> String {
    text.split_whitespace()
        .next()
        .unwrap_or_default()
        .to_lowercase()
}

fn typing(rest: &str) -> Option<Reading> {
    if rest.is_empty() {
        return None;
    }
    let text = match quoted(rest) {
        Some(inner) => inner.to_owned(),
        // Unquoted text is typed as written only when it does not read like
        // a task: "type a reply to Anna" is for the model.
        None if reads_like_a_task(rest) => return None,
        None => rest.to_owned(),
    };
    (!text.is_empty()).then_some(Reading::Action(Action::TypeText { text }))
}

/// The text between one pair of matching quotes around all of `s`.
fn quoted(s: &str) -> Option<&str> {
    for (open, close) in [('"', '"'), ('\'', '\''), ('“', '”'), ('‘', '’'), ('«', '»')] {
        if let Some(inner) = s.strip_prefix(open).and_then(|t| t.strip_suffix(close)) {
            return Some(inner);
        }
    }
    None
}

/// Words that make a phrase an instruction to the model rather than text to
/// type: connectives, and an opening article or pronoun.
fn reads_like_a_task(text: &str) -> bool {
    const LINKS: [&str; 22] = [
        "and", "then", "in", "into", "on", "onto", "to", "with", "for", "from", "at", "about",
        "after", "before", "until", "so", "that", "which", "if", "where", "when", "because",
    ];
    const OPENERS: [&str; 16] = [
        "a",
        "an",
        "the",
        "my",
        "your",
        "our",
        "some",
        "this",
        "that",
        "these",
        "those",
        "new",
        "out",
        "up",
        "something",
        "anything",
    ];
    if text.contains([',', ';', ':', '!', '?']) {
        return true;
    }
    let words: Vec<String> = text
        .split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .collect();
    words
        .first()
        .is_some_and(|first| OPENERS.contains(&first.as_str()))
        || words.iter().any(|w| LINKS.contains(&w.as_str()))
}

fn pressing(rest: &str) -> Option<Reading> {
    let lower = rest.to_lowercase().replace('-', " ");
    let mut name = lower.trim();
    name = name.strip_prefix("the ").unwrap_or(name).trim();
    for suffix in [" key", " keys", " button"] {
        name = name.strip_suffix(suffix).unwrap_or(name).trim();
    }
    if let Some(key) = key_named(name) {
        return Some(Reading::Action(Action::Key { key }));
    }
    let parts: Vec<&str> = name
        .split(|c: char| c == '+' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .collect();
    // A shortcut only when the whole phrase is a chord: modifiers and keys,
    // at least one modifier. "press the option to export" is a task.
    let chord = parts.len() <= 5
        && parts.iter().any(|p| MODIFIERS.contains(p))
        && parts
            .iter()
            .all(|p| MODIFIERS.contains(p) || key_named(p).is_some() || looks_like_a_key(&[p]));
    if chord {
        return Some(Reading::Unsupported(format!(
            "James presses one key at a time, so it can't send the shortcut “{}”. Press it yourself, or ask for one key such as Enter or Tab.",
            rest.trim()
        )));
    }
    if parts.len() <= 2 && looks_like_a_key(&parts) {
        return Some(Reading::Unsupported(format!(
            "James can't press “{}” yet. It can press {KEYS_JAMES_PRESSES}.",
            rest.trim()
        )));
    }
    // "press the blue button": a task for the model.
    None
}

const KEYS_JAMES_PRESSES: &str =
    "Enter, Tab, Escape, Backspace, Delete, an arrow key, Home, End or Space";

const MODIFIERS: [&str; 13] = [
    "ctrl", "control", "alt", "shift", "cmd", "command", "win", "windows", "super", "meta",
    "option", "opt", "fn",
];

/// Names of real keys James does not press: function keys, single
/// characters, paging and lock keys.
fn looks_like_a_key(parts: &[&str]) -> bool {
    let joined = parts.join(" ");
    let function_key = joined
        .strip_prefix('f')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=24).contains(&n));
    function_key
        || (parts.len() == 1 && joined.chars().count() == 1)
        || [
            "page up",
            "page down",
            "pageup",
            "pagedown",
            "pgup",
            "pgdn",
            "insert",
            "ins",
            "pause",
            "break",
            "print screen",
            "printscreen",
            "prtsc",
            "caps lock",
            "capslock",
            "num lock",
            "numlock",
            "scroll lock",
            "menu",
            "context menu",
        ]
        .contains(&joined.as_str())
}

fn key_named(name: &str) -> Option<Key> {
    Some(match name {
        "enter" | "return" => Key::Enter,
        "tab" => Key::Tab,
        "escape" | "esc" => Key::Escape,
        "backspace" | "back space" => Key::Backspace,
        "delete" | "del" => Key::Delete,
        "up" | "up arrow" | "arrow up" => Key::Up,
        "down" | "down arrow" | "arrow down" => Key::Down,
        "left" | "left arrow" | "arrow left" => Key::Left,
        "right" | "right arrow" | "arrow right" => Key::Right,
        "home" => Key::Home,
        "end" => Key::End,
        "space" | "spacebar" | "space bar" => Key::Space,
        _ => return None,
    })
}

/// A key named on its own. Deliberately short: words that are also ordinary
/// requests ("delete", "up", "end") need "press" in front.
fn bare_key(request: &str) -> Option<Key> {
    match request {
        "enter" | "return" => Some(Key::Enter),
        "tab" | "next field" => Some(Key::Tab),
        "escape" | "esc" => Some(Key::Escape),
        _ => None,
    }
}

fn clicking(rest: &str) -> Option<Reading> {
    let spaced: String = rest
        .chars()
        .map(|c| if "(),=:;".contains(c) { ' ' } else { c })
        .collect();
    let words: Vec<String> = spaced
        .split_whitespace()
        .map(str::to_lowercase)
        .filter(|w| {
            !["at", "on", "x", "y", "point", "position", "pixel", "pixels"].contains(&w.as_str())
        })
        .collect();
    match words.as_slice() {
        [] => Some(Reading::Unsupported(
            "Say where to click in screenshot pixels, such as “click at 640, 400”, or describe what to click and choose Suggest one action again with a vision model."
                .into(),
        )),
        [here] if ["here", "there", "it", "that", "this"].contains(&here.as_str()) => {
            Some(Reading::Unsupported(
                "James can't see where your pointer is. Say where to click in screenshot pixels, such as “click at 640, 400”, or describe what to click."
                    .into(),
            ))
        }
        [x, y] => match (x.parse::<u32>(), y.parse::<u32>()) {
            (Ok(x), Ok(y)) => Some(Reading::Action(Action::Click { x, y })),
            // "click Save button": a task for the model.
            _ => None,
        },
        _ => None,
    }
}

fn other_click() -> Reading {
    Reading::Unsupported(
        "James sends one ordinary left click at a time; right and double clicks aren't among its inputs yet."
            .into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(request: &str) -> Action {
        match read(request) {
            Some(Reading::Action(action)) => action,
            other => panic!("{request:?} read as {other:?}"),
        }
    }

    fn unsupported(request: &str) -> String {
        match read(request) {
            Some(Reading::Unsupported(why)) => why,
            other => panic!("{request:?} read as {other:?}"),
        }
    }

    fn key(key: Key) -> Action {
        Action::Key { key }
    }

    #[test]
    fn keys_are_read_in_the_ways_people_say_them() {
        for (said, expected) in [
            ("press enter", Key::Enter),
            ("Press Return.", Key::Enter),
            ("hit the enter key", Key::Enter),
            ("please press tab", Key::Tab),
            ("James, press escape please", Key::Escape),
            ("tap esc", Key::Escape),
            ("press backspace", Key::Backspace),
            ("press delete", Key::Delete),
            ("press the up arrow", Key::Up),
            ("press arrow down", Key::Down),
            ("press up-arrow", Key::Up),
            ("press back-space", Key::Backspace),
            ("press left", Key::Left),
            ("press the right arrow key", Key::Right),
            ("press home", Key::Home),
            ("press end", Key::End),
            ("press the space bar", Key::Space),
            ("Could you press spacebar?", Key::Space),
            ("enter", Key::Enter),
            ("Tab", Key::Tab),
            ("next field", Key::Tab),
            ("hey james, escape", Key::Escape),
        ] {
            assert_eq!(action(said), key(expected), "{said:?}");
        }
    }

    #[test]
    fn ambiguous_single_words_are_left_to_the_model() {
        for said in [
            "delete",
            "up",
            "end",
            "space",
            "home",
            "return the book",
            "enter my details",
        ] {
            assert_eq!(read(said), None, "{said:?}");
        }
    }

    #[test]
    fn quoted_text_is_typed_exactly() {
        for (said, text) in [
            ("type \"hello\"", "hello"),
            ("type “see you at 5, ok?”", "see you at 5, ok?"),
            ("type 'and then'", "and then"),
            ("please type \"Dear Anna,\"", "Dear Anna,"),
            ("type \"  spaced  \"", "  spaced  "),
            ("type “I’m late”", "I’m late"),
            ("type ‘ok’", "ok"),
            ("type 'don’t'", "don’t"),
        ] {
            assert_eq!(
                action(said),
                Action::TypeText { text: text.into() },
                "{said:?}"
            );
        }
    }

    #[test]
    fn unquoted_text_is_typed_only_when_it_is_not_a_task() {
        assert_eq!(
            action("type hello world"),
            Action::TypeText {
                text: "hello world".into()
            }
        );
        assert_eq!(action("Type Jev."), Action::TypeText { text: "Jev".into() });
        assert_eq!(action("type 42"), Action::TypeText { text: "42".into() });
        for task in [
            "type a reply to Anna",
            "type my address",
            "type the date",
            "type out the summary",
            "type hello and press enter",
            "type thanks, see you",
            "type something nice",
            "type",
            "type \"\"",
        ] {
            assert_eq!(read(task), None, "{task:?}");
        }
    }

    #[test]
    fn clicks_need_explicit_pixels() {
        for said in [
            "click at 640, 400",
            "click 640 400",
            "Click at (640, 400).",
            "click at x 640 y 400",
            "click x=640, y=400",
            "left-click 640 400",
        ] {
            assert_eq!(action(said), Action::Click { x: 640, y: 400 }, "{said:?}");
        }
        assert!(unsupported("click").contains("click at 640, 400"));
        assert!(unsupported("click here").contains("can't see where your pointer is"));
        for task in [
            "click Save",
            "click the save button",
            "click at -5, 3",
            "click 1 2 3",
        ] {
            assert_eq!(read(task), None, "{task:?}");
        }
    }

    #[test]
    fn inputs_james_cannot_send_are_answered_at_once() {
        assert!(unsupported("press ctrl+s").contains("one key at a time"));
        assert!(unsupported("press Control S").contains("“Control S”"));
        assert!(unsupported("press cmd-t").contains("shortcut"));
        assert!(unsupported("press F5").contains("can't press “F5”"));
        assert!(unsupported("press page down").contains("Enter, Tab"));
        assert!(unsupported("press q").contains("can't press"));
        assert!(unsupported("double click").contains("left click"));
        assert!(unsupported("right-click the file").contains("left click"));
        assert!(unsupported("double-click 10 10").contains("left click"));
        // Real tasks that merely start with a verb still go to the model.
        assert_eq!(read("press the blue button"), None);
        assert_eq!(read("press the button that says continue"), None);
        // A modifier's name inside an ordinary task is not a shortcut.
        for task in [
            "tap the control panel icon",
            "press the option to export as PDF",
            "push the windows update button",
            "hit the command palette entry",
            "press shift and click the file",
        ] {
            assert_eq!(read(task), None, "{task:?}");
        }
        assert!(unsupported("press ctrl+shift+t").contains("shortcut"));
        assert!(unsupported("press alt f4").contains("shortcut"));
        assert!(unsupported("press the windows key").contains("shortcut"));
        assert_eq!(read("double check the total"), None);
    }

    #[test]
    fn anything_else_goes_to_the_model() {
        for said in [
            "",
            "   ",
            "open Safari",
            "scroll down",
            "save the file",
            "Can you help me find the export setting?",
            "press enter\nand type hi",
            "james",
            "please",
        ] {
            assert_eq!(read(said), None, "{said:?}");
        }
        assert_eq!(read(&format!("type {}", "x".repeat(2000))), None);
        // Case folding that changes byte length never shifts a cut.
        assert_eq!(read("o\u{212A} james press enter"), None);
        assert_eq!(
            read("press enter PLEASE"),
            Some(Reading::Action(key(Key::Enter)))
        );
    }

    #[test]
    fn the_rationale_quotes_the_request_on_one_line() {
        assert_eq!(
            rationale("press  enter"),
            "You asked: “press enter”. James read this itself; no model was asked."
        );
        let hidden = rationale("type \u{202E}olleh");
        assert!(!hidden.contains('\u{202E}'));
        let long = rationale(&format!("type \"{}\"", "y".repeat(500)));
        assert!(long.contains('…') && long.chars().count() < 200);
    }
}
