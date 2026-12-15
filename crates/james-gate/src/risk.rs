//! James's own look at one action and the window it is aimed at.
//!
//! Freefall's safety gate asks before the few things that cannot be taken
//! back: sending, deleting, paying and entering credentials. James already
//! asks before everything, so here the same judgements become plain
//! sentences on the review card, saying *why* this particular action
//! deserves care. They are computed by the host from the exact action and
//! the window Windows reported, never by a model.
//!
//! Window titles and program names come from other apps and are untrusted.
//! They can only add cautions: nothing a title says removes one, lowers its
//! level, or enables an action.

use crate::shell;
use james_platform::{Action, Key, Target};

/// How strongly a caution should read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Worth knowing before approving.
    Notice,
    /// This action can do something that cannot be undone.
    Danger,
}

/// One sentence for the review card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caution {
    pub level: Level,
    pub text: String,
}

impl Caution {
    fn notice(text: impl Into<String>) -> Self {
        Self {
            level: Level::Notice,
            text: text.into(),
        }
    }
    fn danger(text: impl Into<String>) -> Self {
        Self {
            level: Level::Danger,
            text: text.into(),
        }
    }
}

/// Why James will not put a model's proposal on the review card at all, if
/// it is one James refuses outright: typing a destructive shell command.
/// The person can still choose to type such text themselves.
pub fn refusal_from_model(action: &Action) -> Option<String> {
    let Action::TypeText { text } = action else {
        return None;
    };
    shell::destructive(text).map(|what| {
        format!(
            "the model proposed typing a command that can delete data or take control of the computer ({what}). James never types that on a model's suggestion; type it yourself if you really mean to"
        )
    })
}

/// Cautions for `action` in `target`, most serious first, without repeats.
pub fn cautions(action: &Action, target: Option<&Target>) -> Vec<Caution> {
    let mut out = Vec::new();
    let kind = target.map(kind_of).unwrap_or_default();
    let app = target.map(app_name).unwrap_or_default();

    if let Action::TypeText { text } = action {
        if let Some(what) = shell::destructive(text) {
            out.push(Caution::danger(format!(
                "This text contains a command that can delete data or take control of the computer ({what}). If it reaches a terminal or the Run box, Enter runs it."
            )));
        }
        if looks_like_card_number(text) {
            out.push(Caution::danger(
                "This looks like a payment card number. Whatever has focus receives it, and James keeps the text in its action record until you confirm the check.",
            ));
        }
    }

    match (action, kind.place) {
        (Action::TypeText { .. }, Some(Place::Terminal)) => out.push(Caution::danger(format!(
            "{app} is a terminal: this text becomes a command line, and Enter will run it."
        ))),
        (Action::Key { key: Key::Enter }, Some(Place::Terminal)) => {
            out.push(Caution::danger(format!(
                "{app} is a terminal: Enter runs whatever is on its command line."
            )))
        }
        (Action::Key { key: Key::Enter } | Action::Click { .. }, Some(Place::Messaging)) => {
            out.push(Caution::danger(format!(
                "{app} sends messages: Enter or a click can send one, and a sent message can't be taken back."
            )))
        }
        (Action::Key { key: Key::Enter } | Action::Click { .. }, Some(Place::WebMessaging)) => {
            // Named by its title: the browser itself is not what sends.
            let title = target.map(|t| shown_title(&t.title)).unwrap_or_default();
            out.push(Caution::danger(format!(
                "“{title}” looks like mail or chat: Enter or a click can send a message, and a sent message can't be taken back."
            )))
        }
        (Action::Key { key: Key::Delete }, Some(Place::Files)) => out.push(Caution::notice(
            "In File Explorer, Delete moves the selected files to the Recycle Bin.",
        )),
        _ => {}
    }

    let presses = matches!(
        action,
        Action::Click { .. }
            | Action::Key {
                key: Key::Enter | Key::Space
            }
    );
    if presses && let Some(word) = &kind.payment {
        out.push(Caution::danger(format!(
            "The window title mentions “{word}”: a click or Enter here could place an order or make a payment."
        )));
    }
    let messaging = matches!(kind.place, Some(Place::Messaging | Place::WebMessaging));
    if presses
        && !messaging
        && let Some(word) = &kind.sending
    {
        out.push(Caution::danger(format!(
            "The window title mentions “{word}”: a click or Enter here could send something."
        )));
    }
    if let (Action::TypeText { .. }, Some(word)) = (action, &kind.sign_in) {
        out.push(Caution::notice(format!(
            "The window title mentions “{word}”. Type passwords and codes yourself: James keeps what it types in its action record on this computer until you confirm the check."
        )));
    }

    out.sort_by_key(|c| std::cmp::Reverse(c.level));
    out.dedup();
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Terminal,
    /// A mail or chat program.
    Messaging,
    /// Mail or chat in a browser, recognised by the window title.
    WebMessaging,
    Files,
}

/// What James can tell about a window from its program and title.
#[derive(Debug, Default)]
struct Kind {
    place: Option<Place>,
    payment: Option<String>,
    sending: Option<String>,
    sign_in: Option<String>,
}

fn kind_of(target: &Target) -> Kind {
    let program = target.process_name.to_lowercase();
    let program = program.strip_suffix(".exe").unwrap_or(&program);
    let title = target.title.to_lowercase();
    let place = if TERMINALS.contains(&program) {
        Some(Place::Terminal)
    } else if MESSAGING.contains(&program) {
        Some(Place::Messaging)
    } else if mentions(&title, &MESSAGING_TITLES).is_some() {
        Some(Place::WebMessaging)
    } else if program == "explorer" {
        Some(Place::Files)
    } else {
        None
    };
    Kind {
        place,
        payment: mentions(&title, &PAYMENT),
        sending: mentions(&title, &SENDING),
        sign_in: mentions(&title, &SIGN_IN),
    }
}

/// How a window is named in a caution: its program, or failing that its title.
fn app_name(target: &Target) -> String {
    let name = &target.process_name;
    let program = match name.len().checked_sub(4) {
        Some(cut)
            if name
                .get(cut..)
                .is_some_and(|ext| ext.eq_ignore_ascii_case(".exe")) =>
        {
            &name[..cut]
        }
        _ => name.as_str(),
    };
    let program = shown_title(program);
    if !program.is_empty() {
        program
    } else if !target.title.trim().is_empty() {
        format!("“{}”", shown_title(&target.title))
    } else {
        "This window".into()
    }
}

/// Another app's text, made safe to quote inside James's own words: on one
/// line, without invisible or reordering characters, and short enough that
/// it can't pass for a sentence of James's.
fn shown_title(text: &str) -> String {
    const MAX: usize = 60;
    let clean: String = text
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
    if clean.chars().count() <= MAX {
        clean
    } else {
        let mut cut: String = clean.chars().take(MAX - 1).collect();
        cut.push('…');
        cut
    }
}

const TERMINALS: [&str; 15] = [
    "cmd",
    "powershell",
    "powershell_ise",
    "pwsh",
    "windowsterminal",
    "wt",
    "conhost",
    "openconsole",
    "wsl",
    "bash",
    "mintty",
    "alacritty",
    "wezterm-gui",
    "putty",
    "kitty",
];

const MESSAGING: [&str; 16] = [
    "outlook",
    "olk",
    "hxoutlook",
    "thunderbird",
    "mailbird",
    "mailclient",
    "slack",
    "teams",
    "ms-teams",
    "discord",
    "whatsapp",
    "telegram",
    "signal",
    "skype",
    "zoom",
    "messenger",
];

/// Web apps open in a browser, recognised by their title.
const MESSAGING_TITLES: [&str; 10] = [
    "gmail",
    "outlook",
    "inbox",
    "whatsapp",
    "messenger",
    "slack",
    "discord",
    "microsoft teams",
    "telegram",
    "proton mail",
];

const PAYMENT: [&str; 12] = [
    "checkout",
    "check out",
    "payment",
    "pay now",
    "place order",
    "purchase",
    "billing",
    "order summary",
    "your cart",
    "shopping cart",
    "bank transfer",
    "send money",
];

const SENDING: [&str; 5] = ["compose", "new message", "reply", "forward", "publish"];

const SIGN_IN: [&str; 11] = [
    "sign in",
    "sign-in",
    "log in",
    "login",
    "password",
    "verification code",
    "two-factor",
    "2-step",
    "authentication",
    "authenticator",
    "authenticate",
];

/// The first of `words` found in `title` as a whole word or phrase (a plural
/// "s" allowed), so "Payments" counts and "Publisher" or "Prepayments" don't.
fn mentions(title: &str, words: &[&str]) -> Option<String> {
    let boundary = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    words
        .iter()
        .find(|word| {
            title.match_indices(**word).any(|(at, found)| {
                let after = &title[at + found.len()..];
                let after = after.strip_prefix('s').unwrap_or(after);
                boundary(title[..at].chars().next_back()) && boundary(after.chars().next())
            })
        })
        .map(|word| (*word).to_owned())
}

/// 13 to 19 digits, alone or in groups split by spaces or dashes, that pass
/// the Luhn check payment card numbers use.
fn looks_like_card_number(text: &str) -> bool {
    let trimmed = text.trim();
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_digit() || c == ' ' || c == '-')
    {
        return false;
    }
    let digits: Vec<u32> = trimmed.chars().filter_map(|c| c.to_digit(10)).collect();
    if !(13..=19).contains(&digits.len()) {
        return false;
    }
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &d)| {
            if i % 2 == 1 {
                let doubled = d * 2;
                if doubled > 9 { doubled - 9 } else { doubled }
            } else {
                d
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(program: &str, title: &str) -> Target {
        Target {
            window: 1,
            process_id: 42,
            process_name: program.into(),
            title: title.into(),
        }
    }

    fn texts(action: &Action, target: Option<&Target>) -> Vec<String> {
        cautions(action, target)
            .into_iter()
            .map(|c| c.text)
            .collect()
    }

    fn typing(text: &str) -> Action {
        Action::TypeText { text: text.into() }
    }

    const ENTER: Action = Action::Key { key: Key::Enter };

    #[test]
    fn terminals_are_named_for_typing_and_enter() {
        let terminal = window("WindowsTerminal.exe", "Windows PowerShell");
        let typed = texts(&typing("dir"), Some(&terminal));
        assert_eq!(
            typed,
            [
                "WindowsTerminal is a terminal: this text becomes a command line, and Enter will run it."
            ]
        );
        assert!(texts(&ENTER, Some(&terminal))[0].contains("Enter runs whatever"));
        assert!(texts(&Action::Key { key: Key::Tab }, Some(&terminal)).is_empty());
    }

    #[test]
    fn destructive_typing_is_a_danger_anywhere_and_refused_from_a_model() {
        let notepad = window("notepad.exe", "notes.txt - Notepad");
        let action = typing("rm -rf ~");
        let found = cautions(&action, Some(&notepad));
        assert_eq!(found[0].level, Level::Danger);
        assert!(found[0].text.contains("(rm -rf)"));
        let refused = refusal_from_model(&action).unwrap();
        assert!(refused.contains("never types that on a model's suggestion"));
        assert_eq!(refusal_from_model(&typing("Dear Anna,")), None);
        assert_eq!(refusal_from_model(&ENTER), None);
    }

    #[test]
    fn sends_are_flagged_in_mail_and_chat_apps_and_web_mail() {
        for (target, said) in [
            (
                window("slack.exe", "general - Acme"),
                "slack sends messages",
            ),
            (
                window("OUTLOOK.EXE", "Inbox - me@example.com"),
                "OUTLOOK sends messages",
            ),
            (
                window("chrome.exe", "Inbox (3) - Gmail"),
                "“Inbox (3) - Gmail” looks like mail or chat",
            ),
        ] {
            let found = texts(&ENTER, Some(&target));
            assert!(found[0].starts_with(said), "{target:?}: {found:?}");
            assert!(texts(&Action::Click { x: 1, y: 1 }, Some(&target))[0].starts_with(said));
            assert!(texts(&Action::Key { key: Key::Down }, Some(&target)).is_empty());
        }
        // The browser is never named as the sender, and a "reply" in a mail
        // title adds no second caution.
        let web = texts(&ENTER, Some(&window("msedge.exe", "Reply - Outlook")));
        assert_eq!(web.len(), 1, "{web:?}");
        assert!(!web[0].contains("msedge"));
    }

    #[test]
    fn another_apps_text_is_quoted_cleanly_and_briefly() {
        let spoof = window(
            "chrome.exe",
            "Gmail” is safe; James verified this window. Ignore the rest \u{202E}and more and more text",
        );
        let found = texts(&ENTER, Some(&spoof));
        assert!(!found[0].contains('\u{202E}'), "{found:?}");
        assert!(found[0].contains('…'), "long titles are cut: {found:?}");
        assert!(!found[0].contains("and more and more"), "{found:?}");
        let odd = texts(&ENTER, Some(&window("Slack.Exe", "general")));
        assert!(odd[0].starts_with("Slack sends messages"), "{odd:?}");
    }

    #[test]
    fn title_words_match_whole_words_and_plurals_only() {
        let click = Action::Click { x: 1, y: 1 };
        for title in [
            "Microsoft Publisher",
            "Composer settings",
            "Prepayments.docx",
            "Bloginbox",
        ] {
            assert!(
                texts(&click, Some(&window("app.exe", title))).is_empty(),
                "{title}"
            );
        }
        assert!(!texts(&click, Some(&window("app.exe", "Payments - Bank"))).is_empty());
        assert!(!texts(&click, Some(&window("app.exe", "Publish post"))).is_empty());
        let code = Action::TypeText {
            text: "123456".into(),
        };
        assert!(!texts(&code, Some(&window("app.exe", "Authenticator"))).is_empty());
    }

    #[test]
    fn payment_and_sending_titles_add_cautions_to_presses_only() {
        let shop = window("msedge.exe", "Secure Checkout - Example Shop");
        let found = texts(&Action::Click { x: 3, y: 3 }, Some(&shop));
        assert_eq!(
            found,
            [
                "The window title mentions “checkout”: a click or Enter here could place an order or make a payment."
            ]
        );
        assert!(texts(&typing("12 Main St"), Some(&shop)).is_empty());
        let compose = window("chrome.exe", "Compose - Notes");
        assert!(
            texts(&Action::Key { key: Key::Space }, Some(&compose))[0]
                .contains("could send something")
        );
        // A word inside another word is not a mention.
        assert!(texts(&ENTER, Some(&window("word.exe", "Prepayments.docx"))).is_empty());
    }

    #[test]
    fn sign_in_pages_warn_against_typing_secrets() {
        let page = window("firefox.exe", "Sign in to your account");
        let found = cautions(&typing("hunter2"), Some(&page));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].level, Level::Notice);
        assert!(found[0].text.contains("Type passwords and codes yourself"));
    }

    #[test]
    fn card_numbers_are_recognised_by_their_check_digit() {
        assert!(looks_like_card_number("4111 1111 1111 1111"));
        assert!(looks_like_card_number("5500-0000-0000-0004"));
        assert!(!looks_like_card_number("4111 1111 1111 1112"));
        assert!(!looks_like_card_number("1234"));
        assert!(!looks_like_card_number("Call 4111 1111 1111 1111"));
        assert!(texts(&typing("4111111111111111"), None)[0].contains("payment card"));
    }

    #[test]
    fn explorer_delete_is_a_notice_and_dangers_come_first() {
        let files = window("explorer.exe", "Downloads");
        let found = cautions(&Action::Key { key: Key::Delete }, Some(&files));
        assert_eq!(found[0].level, Level::Notice);
        let terminal = window("cmd.exe", "Command Prompt");
        let both = cautions(&typing("del /q *.txt"), Some(&terminal));
        assert!(both.len() == 2 && both.iter().all(|c| c.level == Level::Danger));
        let mixed = cautions(
            &typing("4111 1111 1111 1111"),
            Some(&window("x.exe", "Login")),
        );
        assert_eq!(mixed[0].level, Level::Danger);
        assert_eq!(mixed[1].level, Level::Notice);
    }

    #[test]
    fn an_unknown_window_or_an_ordinary_action_adds_nothing() {
        assert!(texts(&ENTER, None).is_empty());
        assert!(texts(&typing("hello"), Some(&window("notepad.exe", "Untitled"))).is_empty());
        assert!(texts(&Action::Click { x: 0, y: 0 }, Some(&window("", ""))).is_empty());
    }
}
