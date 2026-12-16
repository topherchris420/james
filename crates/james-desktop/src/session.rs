//! What James keeps on this computer, and how it keeps it private.
//!
//! Everything lives in one folder: `%LOCALAPPDATA%\Vers3Dynamics\James` on
//! Windows, `~/.james` elsewhere. On macOS and Linux the folder is owner-only
//! (0700) and every file James writes is owner-only (0600), so other accounts
//! on the computer cannot read conversations or a pending action. Windows
//! already limits `%LOCALAPPDATA%` to the signed-in user. None of this is
//! encryption: anyone who can sign in as you, or read the disk directly, can
//! read these files. Full-disk encryption (BitLocker, FileVault, LUKS) is what
//! protects them at rest.
use crate::conversations::{self, Conversation};
use james_models::{ChatMessage, LocalProvider};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const MAX_SAVED_MESSAGES: usize = 80;
pub const MAX_MESSAGE_BYTES: usize = 32_768;
// JSON can use six bytes for one control character ("\u0000"). Leave
// room for that expansion, settings and formatting below the load limit.
pub(crate) const MAX_HISTORY_BYTES: usize = 512 * 1024;
const MAX_SESSION_BYTES: u64 = 4 * 1024 * 1024;
const SHORTENED: &str = "\n\n[Message shortened to fit the conversation limit.]";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    /// Follow the operating system's light or dark setting.
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub theme: ThemeChoice,
    pub high_contrast: bool,
    /// Everything on screen is scaled by this, from 0.8 to 2.0.
    pub text_scale: f32,
    /// No animations, spinners or smooth scrolling.
    pub reduce_motion: bool,
    pub speak_replies: bool,
    /// Opt in to the system-wide shortcut that brings James to the front.
    pub summon_shortcut: bool,
    /// Opt-in chords for starting the existing Talk and Dictate flows.
    pub talk_shortcut: bool,
    pub dictation_shortcut: bool,
    pub dictation_other_app: bool,
    pub shortcut_chords: crate::shortcuts::ShortcutConfig,
    /// Guide me numbers its steps on the screenshot. Off by default: the
    /// model places the numbers, and small models often misplace them.
    pub guide_marks: bool,
    /// Before you review a proposed action, a second model pass checks it and
    /// adds a short note. On by default; it costs one extra model request.
    pub review_actions: bool,
    /// Keep a voice conversation listening for follow-ups instead of pausing
    /// after one silence, until [`crate::voice::LIVE_WINDOW`] passes without a
    /// spoken turn. On by default.
    pub live_voice: bool,
    /// Speak answers through Google Cloud Text-to-Speech instead of an
    /// installed voice. Off by default: the spoken text is sent to Google.
    pub google_tts: bool,
    /// The Google Cloud Text-to-Speech API key, kept in this computer's
    /// session file.
    pub google_tts_key: String,
    /// A BCP-47 language code for Google Cloud Text-to-Speech, like en-US.
    pub google_tts_language: String,
    /// A Google Cloud Text-to-Speech voice name, like en-US-Neural2-C.
    /// Empty is the language's default voice.
    pub google_tts_voice: String,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::System,
            high_contrast: false,
            text_scale: 1.0,
            reduce_motion: false,
            speak_replies: false,
            summon_shortcut: false,
            talk_shortcut: false,
            dictation_shortcut: false,
            dictation_other_app: false,
            shortcut_chords: crate::shortcuts::ShortcutConfig::default(),
            guide_marks: false,
            review_actions: true,
            live_voice: true,
            google_tts: false,
            google_tts_key: String::new(),
            google_tts_language: "en-US".into(),
            google_tts_voice: String::new(),
        }
    }
}

impl Preferences {
    pub fn text_scale(&self) -> f32 {
        if self.text_scale.is_finite() {
            self.text_scale.clamp(0.8, 2.0)
        } else {
            1.0
        }
    }
}

/// The first-run steps, in order. Progress is saved after every step so an
/// interrupted setup resumes where it stopped.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetupStep {
    #[default]
    Welcome,
    ModelApp,
    Connect,
    Test,
    Screen,
    Done,
}

impl SetupStep {
    pub const SHOWN: [Self; 5] = [
        Self::Welcome,
        Self::ModelApp,
        Self::Connect,
        Self::Test,
        Self::Screen,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Self::Welcome => "Welcome",
            Self::ModelApp => "Get a model app",
            Self::Connect => "Connect",
            Self::Test => "Say hello",
            Self::Screen => "Screen and safety",
            Self::Done => "Done",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    pub step: SetupStep,
    /// A test message got a real reply from the chosen model.
    pub test_passed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedSession {
    pub port: u16,
    pub provider: LocalProvider,
    pub model: String,
    /// Keep a known remote warning visible across restarts, including while
    /// waiting for the server to confirm its current capabilities.
    pub reported_remote: bool,
    pub messages: Vec<ChatMessage>,
    /// Other local conversations, newest first; absent in older session files.
    pub archives: Vec<Conversation>,
    pub lab_port: u16,
    pub whisper_program: String,
    pub whisper_model: String,
    /// The installed voice used to read answers aloud; empty is the system default.
    pub tts_voice: String,
    /// Off means conversations live in memory only and are gone when James closes.
    pub keep_history: bool,
    pub preferences: Preferences,
    /// Absent in sessions saved before guided setup existed.
    pub setup: Option<Setup>,
    /// The James version that last saved this session; empty in sessions
    /// saved before James recorded it.
    pub last_version: String,
    pub remember_reminders: bool,
    pub reminders: Vec<SavedReminder>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedReminder {
    pub text: String,
    pub due_unix_seconds: u64,
}

pub fn bounded_reminders(reminders: Vec<SavedReminder>) -> Vec<SavedReminder> {
    reminders
        .into_iter()
        .filter(|r| {
            !r.text.trim().is_empty()
                && r.text.chars().count() <= 100
                && !r.text.chars().any(char::is_control)
        })
        .take(10)
        .collect()
}

impl Default for SavedSession {
    fn default() -> Self {
        Self {
            port: 1234,
            provider: LocalProvider::LmStudio,
            model: String::new(),
            reported_remote: false,
            messages: Vec::new(),
            archives: Vec::new(),
            lab_port: 5173,
            whisper_program: String::new(),
            whisper_model: String::new(),
            tts_voice: String::new(),
            keep_history: true,
            preferences: Preferences::default(),
            setup: None,
            last_version: String::new(),
            remember_reminders: false,
            reminders: Vec::new(),
        }
    }
}

impl SavedSession {
    /// Setup progress, treating a session from before guided setup that
    /// already has a model as set up: an upgrade never forces the tour.
    pub fn setup(&self) -> Setup {
        self.setup.clone().unwrap_or_else(|| Setup {
            step: if self.model.trim().is_empty() {
                SetupStep::Welcome
            } else {
                SetupStep::Done
            },
            test_passed: false,
        })
    }
}

/// Where James keeps its files. Tests and portable use can override it.
pub fn default_session_path() -> PathBuf {
    if let Some(path) = std::env::var_os("JAMES_DATA_DIR").filter(|path| !path.is_empty()) {
        return PathBuf::from(path).join("session.json");
    }
    if let Some(path) = std::env::var_os("LOCALAPPDATA") {
        PathBuf::from(path).join("Vers3Dynamics/James/session.json")
    } else if let Some(path) = std::env::var_os("HOME") {
        PathBuf::from(path).join(".james/session.json")
    } else {
        PathBuf::from("james-session.json")
    }
}

pub fn intent_path(session: &Path) -> PathBuf {
    session.with_file_name("action-intent.json")
}

pub fn crash_report_path(session: &Path) -> PathBuf {
    session.with_file_name("crash.log")
}

/// Where the Team keeps its journal and stored text.
pub fn team_dir(session: &Path) -> PathBuf {
    session.with_file_name("team")
}

/// Keeps only well-formed, bounded conversation turns, newest last.
pub fn bounded(messages: Vec<ChatMessage>) -> Vec<ChatMessage> {
    let mut bytes = 0;
    let mut kept: Vec<ChatMessage> = messages
        .into_iter()
        .rev()
        .filter(|m| matches!(m.role.as_str(), "user" | "assistant"))
        .take(MAX_SAVED_MESSAGES)
        .map(|mut m| {
            if m.content.len() > MAX_MESSAGE_BYTES {
                let mut end = MAX_MESSAGE_BYTES - SHORTENED.len();
                while !m.content.is_char_boundary(end) {
                    end -= 1;
                }
                m.content.truncate(end);
                m.content.push_str(SHORTENED);
            }
            m
        })
        .take_while(|m| {
            bytes += m.content.len();
            bytes <= MAX_HISTORY_BYTES
        })
        .collect();
    kept.reverse();
    kept
}

/// What [`load`] read.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub session: SavedSession,
    /// Set when a saved file existed but could not be read as it was.
    pub unreadable: Option<Unreadable>,
}

/// A saved session that could not be read as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unreadable {
    /// Where the original file was kept, unchanged, or why it could not be.
    pub kept: Result<PathBuf, String>,
    /// Whether any settings or conversations were restored from it.
    pub recovered: bool,
}

/// Reads the saved session. A missing or empty file starts fresh.
///
/// A file that cannot be read as it is (damaged, oversized, or saved by a
/// version of James with a value this one does not know) is never left to be
/// overwritten by the next save: it is set aside unchanged as
/// `session.unreadable-<n>.json`, every top-level setting that still reads
/// on its own is restored and saved at once, and the result says so for the
/// person to see. Files written by older versions with looser permissions
/// are tightened on the way in.
pub fn load(path: &Path) -> Loaded {
    if let Some(parent) = path.parent() {
        let _ = tighten(parent, true);
    }
    for file in [
        path.to_path_buf(),
        intent_path(path),
        crash_report_path(path),
    ] {
        let _ = tighten(&file, false);
    }
    let bytes = match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Loaded {
                session: SavedSession::default(),
                unreadable: None,
            };
        }
        // Never read from a pipe, rename a directory or follow a link
        // while attempting to restore an ordinary session file.
        Ok(meta) if !meta.is_file() => {
            return Loaded {
                session: SavedSession::default(),
                unreadable: Some(Unreadable {
                    kept: Err("The session path is not a regular file".into()),
                    recovered: false,
                }),
            };
        }
        // Nothing to lose; the next save replaces it.
        Ok(meta) if meta.len() == 0 => {
            return Loaded {
                session: SavedSession::default(),
                unreadable: None,
            };
        }
        Ok(meta) if meta.len() > MAX_SESSION_BYTES => None,
        _ => std::fs::read(path).ok(),
    };
    if let Some(Ok(mut saved)) = bytes.as_deref().map(serde_json::from_slice::<SavedSession>) {
        enforce_history(&mut saved);
        return Loaded {
            session: saved,
            unreadable: None,
        };
    }
    let salvaged = bytes.as_deref().and_then(salvage);
    let recovered = salvaged.is_some();
    let kept = set_aside(path, bytes.as_deref());
    let mut session = salvaged.unwrap_or_default();
    enforce_history(&mut session);
    if recovered && kept.is_ok() {
        // The original is safe beside it; a restart keeps what was recovered.
        let _ = save(path, &session);
    }
    Loaded {
        session,
        unreadable: Some(Unreadable { kept, recovered }),
    }
}

/// Restores every top-level setting of an unreadable session that still
/// reads on its own, each checked against the defaults for the rest, so a
/// value this version does not know costs only that value. `None` when
/// nothing could be restored.
fn salvage(bytes: &[u8]) -> Option<SavedSession> {
    use serde_json::{Map, Value};
    let Value::Object(found) = serde_json::from_slice(bytes).ok()? else {
        return None;
    };
    let Value::Object(mut merged) = serde_json::to_value(SavedSession::default()).ok()? else {
        return None;
    };
    let mut recovered = false;
    for (name, value) in found {
        if !merged.contains_key(&name) {
            continue;
        }
        let alone = Value::Object(Map::from_iter([(name.clone(), value.clone())]));
        if serde_json::from_value::<SavedSession>(alone).is_ok() {
            merged.insert(name, value);
            recovered = true;
        }
    }
    if !recovered {
        return None;
    }
    serde_json::from_value(Value::Object(merged)).ok()
}

/// The name kept copies of unreadable session files start with.
fn unreadable_prefix(session: &Path) -> String {
    let stem = session
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("session");
    format!("{stem}.unreadable-")
}

/// Moves an unreadable session file to the first free
/// `session.unreadable-<n>.json` beside it, or, where renaming is refused,
/// writes a copy of the bytes that were read.
fn set_aside(path: &Path, bytes: Option<&[u8]>) -> Result<PathBuf, String> {
    let prefix = unreadable_prefix(path);
    let copy = (1_u32..)
        .map(|n| path.with_file_name(format!("{prefix}{n}.json")))
        .find(|candidate| std::fs::symlink_metadata(candidate).is_err())
        .ok_or("no free name for a copy")?;
    match std::fs::rename(path, &copy) {
        Ok(()) => {
            sync_dir(path.parent().unwrap_or(Path::new("")));
            Ok(copy)
        }
        // Windows refuses to rename a file another program has open, but
        // a copy can still be written.
        Err(rename) => match bytes {
            Some(bytes) => write_private(&copy, bytes)
                .map(|()| copy)
                .map_err(|e| e.to_string()),
            None => Err(rename.to_string()),
        },
    }
}

/// Copies of unreadable session files kept beside `session`.
fn unreadable_copies(session: &Path) -> Vec<PathBuf> {
    let prefix = unreadable_prefix(session);
    let dir = session
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut copies: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .and_then(|name| name.strip_prefix(&prefix))
                .and_then(|rest| rest.strip_suffix(".json"))
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
        .map(|entry| entry.path())
        .collect();
    copies.sort();
    copies
}

/// Writes the session atomically (temporary file, then rename) with
/// owner-only permissions. Without `keep_history`, no conversation text is
/// written at all.
pub fn save(path: &Path, session: &SavedSession) -> std::io::Result<()> {
    // Enforce retention here, even if a caller forgets to strip messages.
    let mut saved = session.clone();
    enforce_history(&mut saved);
    let bytes = serde_json::to_vec_pretty(&saved).map_err(std::io::Error::other)?;
    if bytes.len() as u64 > MAX_SESSION_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Settings exceed the saved-session size limit; the previous file was kept",
        ));
    }
    write_private(path, &bytes)
}

/// Applies the same privacy and whole-library retention boundary on both read
/// and write, including files produced by older versions or other callers.
fn enforce_history(saved: &mut SavedSession) {
    saved.reminders = if saved.remember_reminders {
        bounded_reminders(std::mem::take(&mut saved.reminders))
    } else {
        Vec::new()
    };
    if !saved.keep_history {
        saved.messages.clear();
        saved.archives.clear();
        return;
    }
    (saved.messages, saved.archives) = conversations::bounded(
        std::mem::take(&mut saved.messages),
        std::mem::take(&mut saved.archives),
    );
}

/// Creates the folder James keeps its files in, owner-only on Unix.
pub fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    if dir.as_os_str().is_empty() {
        return Ok(());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
    }
    #[cfg(not(unix))]
    std::fs::create_dir_all(dir)?;
    tighten(dir, true)
}

/// Removes group and world access from James's own folder or file.
fn tighten(path: &Path, dir: bool) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if path.as_os_str().is_empty() {
            return Ok(());
        }
        let meta = std::fs::symlink_metadata(path)?;
        // Never follow or change a link someone else placed here.
        if meta.file_type().is_symlink() || meta.is_dir() != dir {
            return Ok(());
        }
        if meta.permissions().mode() & 0o077 != 0 {
            let mode = if dir { 0o700 } else { 0o600 };
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
        }
    }
    #[cfg(not(unix))]
    let _ = (path, dir);
    Ok(())
}

/// Writes a whole file privately and atomically, and syncs it to disk.
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let parent = path.parent().unwrap_or(Path::new(""));
    create_private_dir(parent)?;
    let mut temp = path.as_os_str().to_owned();
    temp.push(".tmp");
    let temp = PathBuf::from(temp);
    // A leftover from a crash may have other permissions; start clean.
    match std::fs::remove_file(&temp) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temp)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = written.and_then(|()| std::fs::rename(&temp, path)) {
        // A failed save should not leave conversation text in a staging file.
        let _ = std::fs::remove_file(&temp);
        return Err(error);
    }
    sync_dir(parent);
    Ok(())
}

/// Makes a rename or new file durable on Unix by syncing its folder.
pub fn sync_dir(dir: &Path) {
    #[cfg(unix)]
    if !dir.as_os_str().is_empty()
        && let Ok(handle) = std::fs::File::open(dir)
    {
        let _ = handle.sync_all();
    }
    #[cfg(not(unix))]
    let _ = dir;
}

/// Deletes the conversation, settings, crash report, any kept copies of
/// unreadable session files and the Team's folder. Stop the Team first: on
/// Windows a journal it holds open cannot be deleted. An unresolved action
/// record is deliberately kept: it is removed only when the person confirms
/// they checked the target. Returns what was removed.
pub fn delete_all(session: &Path) -> Result<Vec<PathBuf>, String> {
    let mut temp = session.as_os_str().to_owned();
    temp.push(".tmp");
    let mut removed = Vec::new();
    for path in [
        session.to_path_buf(),
        PathBuf::from(temp),
        crash_report_path(session),
    ]
    .into_iter()
    .chain(unreadable_copies(session))
    {
        match std::fs::remove_file(&path) {
            Ok(()) => removed.push(path),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Could not delete {}: {e}", path.display())),
        }
    }
    // Removes a link named `team` itself, never what it points to.
    let team = team_dir(session);
    match std::fs::remove_dir_all(&team) {
        Ok(()) => removed.push(team),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("Could not delete {}: {e}", team.display())),
    }
    if let Some(parent) = session.parent() {
        sync_dir(parent);
    }
    Ok(removed)
}

#[cfg(test)]
pub(crate) fn scratch_dir(name: &str) -> PathBuf {
    // The clock alone can repeat: Windows counts in 100 ns steps, and tests
    // that start together then share a folder and collide on its files.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "james-{name}-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reminder_retention_is_explicit_bounded_and_independent_of_chat_history() {
        let mut saved = SavedSession {
            keep_history: false,
            reminders: vec![SavedReminder {
                text: "Remember this".into(),
                due_unix_seconds: 100,
            }],
            ..SavedSession::default()
        };
        enforce_history(&mut saved);
        assert!(saved.reminders.is_empty());
        saved.remember_reminders = true;
        saved.reminders = (0..20)
            .map(|n| SavedReminder {
                text: format!("Reminder {n}"),
                due_unix_seconds: 100,
            })
            .collect();
        saved.reminders.insert(
            0,
            SavedReminder {
                text: "Hidden\ntext".into(),
                due_unix_seconds: 100,
            },
        );
        enforce_history(&mut saved);
        assert_eq!(saved.reminders.len(), 10);
        assert_eq!(saved.reminders[0].text, "Reminder 0");
        assert!(!saved.keep_history);
    }

    #[test]
    fn old_sessions_load_with_safe_defaults() {
        let saved: SavedSession =
            serde_json::from_str(r#"{"port":1234,"model":"local","messages":[]}"#).unwrap();
        assert_eq!(saved.lab_port, 5173);
        assert_eq!(saved.provider, LocalProvider::LmStudio);
        assert!(saved.keep_history);
        assert!(saved.archives.is_empty());
        assert_eq!(saved.preferences, Preferences::default());
        // An upgrade with a working model skips the tour; a blank one starts it.
        assert_eq!(saved.setup().step, SetupStep::Done);
        assert_eq!(SavedSession::default().setup().step, SetupStep::Welcome);
        assert!(
            !serde_json::to_string(&saved)
                .unwrap()
                .contains("screenshot")
        );
    }

    #[test]
    fn saved_messages_are_bounded_and_well_formed() {
        let mut messages = vec![ChatMessage::new("system", "never restored")];
        for i in 0..100 {
            messages.push(ChatMessage::new("user", format!("q{i}")));
        }
        let kept = bounded(messages);
        assert_eq!(kept.len(), MAX_SAVED_MESSAGES);
        assert_eq!(kept.last().unwrap().content, "q99");
        assert!(
            kept.iter()
                .all(|m| m.role == "user" && m.content.len() < 10)
        );
        assert!(
            Preferences {
                text_scale: f32::NAN,
                ..Preferences::default()
            }
            .text_scale()
                == 1.0
        );
        assert!(
            Preferences {
                text_scale: 9.0,
                ..Preferences::default()
            }
            .text_scale()
                == 2.0
        );
    }

    #[test]
    fn sessions_round_trip_and_history_can_be_left_unsaved() {
        let dir = scratch_dir("session");
        let path = dir.join("session.json");
        let session = SavedSession {
            provider: LocalProvider::Ollama,
            port: 11434,
            model: "qwen:latest".into(),
            messages: vec![ChatMessage::new("user", "A question")],
            archives: vec![Conversation {
                id: "chat-older".into(),
                title: "An earlier question".into(),
                updated_at: 1,
                messages: vec![ChatMessage::new("user", "An earlier question")],
            }],
            preferences: Preferences {
                theme: ThemeChoice::Dark,
                high_contrast: true,
                text_scale: 1.5,
                reduce_motion: true,
                speak_replies: false,
                summon_shortcut: false,
                talk_shortcut: false,
                dictation_shortcut: false,
                dictation_other_app: false,
                shortcut_chords: crate::shortcuts::ShortcutConfig::default(),
                guide_marks: true,
                review_actions: false,
                live_voice: true,
                google_tts: false,
                google_tts_key: String::new(),
                google_tts_language: "en-US".into(),
                google_tts_voice: String::new(),
            },
            setup: Some(Setup {
                step: SetupStep::Test,
                test_passed: false,
            }),
            last_version: "0.4.0".into(),
            ..SavedSession::default()
        };
        save(&path, &session).unwrap();
        let loaded = load(&path).session;
        assert_eq!(loaded.provider, LocalProvider::Ollama);
        assert_eq!(loaded.messages, session.messages);
        assert_eq!(loaded.archives, session.archives);
        assert_eq!(loaded.preferences, session.preferences);
        assert_eq!(loaded.setup().step, SetupStep::Test);
        assert_eq!(loaded.last_version, "0.4.0");

        // Without history, a stray message in the file is not restored either.
        let unsaved = SavedSession {
            keep_history: false,
            ..session
        };
        save(&path, &unsaved).unwrap();
        assert!(
            !std::fs::read_to_string(&path)
                .unwrap()
                .contains("A question"),
            "history must be absent on disk, not merely ignored on load"
        );
        let on_disk = std::fs::read_to_string(&path).unwrap();
        assert!(!on_disk.contains("An earlier question"));
        let loaded = load(&path).session;
        assert!(loaded.messages.is_empty());
        assert!(loaded.archives.is_empty());
        // Enforce the same rule while loading a file whose writer kept text.
        std::fs::write(&path, serde_json::to_vec(&unsaved).unwrap()).unwrap();
        let loaded = load(&path).session;
        assert!(loaded.messages.is_empty());
        assert!(loaded.archives.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn oversized_unicode_messages_are_shortened_instead_of_disappearing() {
        let messages = bounded(vec![
            ChatMessage::new("system", "never restored"),
            ChatMessage::new("user", "A question"),
            ChatMessage::new("assistant", "🧪".repeat(MAX_MESSAGE_BYTES)),
        ]);
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].content, "A question");
        let answer = &messages[1].content;
        assert!(answer.starts_with("🧪"));
        assert!(answer.ends_with(SHORTENED));
        assert!(answer.len() <= MAX_MESSAGE_BYTES);
        assert_eq!(
            bounded(messages.clone()),
            messages,
            "bounding is idempotent"
        );
    }

    #[test]
    fn escaped_history_stays_loadable_and_keeps_the_newest_messages() {
        let dir = scratch_dir("escaped-history");
        let path = dir.join("session.json");
        let saved = SavedSession {
            model: "still configured".into(),
            messages: (0..MAX_SAVED_MESSAGES)
                .map(|i| ChatMessage::new("user", format!("{i}:{}", "\0".repeat(32_000))))
                .collect(),
            ..SavedSession::default()
        };
        save(&path, &saved).unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() <= MAX_SESSION_BYTES);
        let loaded = load(&path).session;
        assert_eq!(loaded.model, saved.model);
        assert!(!loaded.messages.is_empty());
        assert!(loaded.messages.len() < saved.messages.len());
        assert_eq!(loaded.messages.last(), saved.messages.last());
        assert_eq!(loaded.messages, bounded(saved.messages));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn current_and_archived_escaped_unicode_histories_share_one_retention_budget() {
        let dir = scratch_dir("archived-history");
        let path = dir.join("session.json");
        let content = "\0🧪\n".repeat(8_000);
        let saved = SavedSession {
            model: "still configured".into(),
            messages: vec![ChatMessage::new("user", "Current question")],
            archives: (0..40)
                .map(|i| Conversation {
                    id: format!("chat-{i}"),
                    title: "ignored oversized title".repeat(10_000),
                    updated_at: i,
                    messages: (0..20)
                        .map(|_| ChatMessage::new("user", content.clone()))
                        .collect(),
                })
                .collect(),
            ..SavedSession::default()
        };
        save(&path, &saved).unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() <= MAX_SESSION_BYTES);
        let loaded = load(&path).session;
        assert_eq!(loaded.model, saved.model);
        assert_eq!(loaded.messages, saved.messages);
        assert!(!loaded.archives.is_empty());
        assert!(loaded.archives.len() <= conversations::MAX_CONVERSATIONS);
        assert_eq!(loaded.archives[0].id, "chat-39");
        let messages: Vec<_> = loaded
            .messages
            .iter()
            .chain(loaded.archives.iter().flat_map(|chat| &chat.messages))
            .collect();
        assert!(messages.len() <= MAX_SAVED_MESSAGES);
        assert!(
            messages
                .iter()
                .map(|message| message.content.len())
                .sum::<usize>()
                <= MAX_HISTORY_BYTES
        );
        save(&path, &loaded).unwrap();
        let restored = load(&path).session;
        assert_eq!(restored.archives, loaded.archives);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn failed_rename_discards_the_temporary_copy() {
        let dir = scratch_dir("staging-cleanup");
        let path = dir.join("session.json");
        std::fs::create_dir_all(&path).unwrap();
        assert!(write_private(&path, b"conversation text").is_err());
        assert!(path.is_dir());
        assert!(!dir.join("session.json.tmp").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn oversized_settings_do_not_replace_a_valid_session() {
        let dir = scratch_dir("oversized-settings");
        let path = dir.join("session.json");
        save(&path, &SavedSession::default()).unwrap();
        let original = std::fs::read(&path).unwrap();
        let saved = SavedSession {
            model: "x".repeat(MAX_SESSION_BYTES as usize),
            ..SavedSession::default()
        };
        assert_eq!(
            save(&path, &saved).unwrap_err().kind(),
            std::io::ErrorKind::InvalidData
        );
        assert_eq!(std::fs::read(&path).unwrap(), original);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn files_are_private_to_the_owner() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch_dir("private");
        let path = dir.join("session.json");
        save(&path, &SavedSession::default()).unwrap();
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&dir), 0o700);
        assert_eq!(mode(&path), 0o600);
        // A file from an older version, readable by everyone, is tightened on load.
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        // An action record left by 0.3, which did not restrict permissions.
        let intent = intent_path(&path);
        std::fs::write(&intent, "{}").unwrap();
        std::fs::set_permissions(&intent, std::fs::Permissions::from_mode(0o644)).unwrap();
        load(&path);
        assert_eq!(
            (mode(&dir), mode(&path), mode(&intent)),
            (0o700, 0o600, 0o600)
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn delete_all_keeps_an_unresolved_action_record() {
        let dir = scratch_dir("delete");
        let session = dir.join("session.json");
        save(&session, &SavedSession::default()).unwrap();
        write_private(&crash_report_path(&session), b"report").unwrap();
        write_private(&intent_path(&session), b"{}").unwrap();
        let removed = delete_all(&session).unwrap();
        assert_eq!(removed.len(), 2);
        assert!(!session.exists() && !crash_report_path(&session).exists());
        assert!(intent_path(&session).exists());
        // Nothing left to delete is not an error.
        assert!(delete_all(&session).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Puts bytes where the session file goes, as another version of James,
    /// a hand edit or a damaged disk might have left them.
    fn write_raw(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn an_unreadable_session_is_kept_unchanged_instead_of_being_overwritten() {
        let dir = scratch_dir("unreadable");
        let path = dir.join("session.json");
        let original = br#"{"model": "qwen", "messages": [{"role": "user", "content": "A question I want back"#;
        write_raw(&path, original);

        let loaded = load(&path);
        assert_eq!(loaded.session.model, "", "nothing could be read");
        let unreadable = loaded.unreadable.expect("the person is told");
        assert!(!unreadable.recovered);
        let kept = unreadable.kept.expect("the original is kept");
        assert_eq!(kept, dir.join("session.unreadable-1.json"));
        assert_eq!(std::fs::read(&kept).unwrap(), original);

        // Saving the fresh session never replaces the kept copy.
        save(&path, &SavedSession::default()).unwrap();
        assert_eq!(std::fs::read(&kept).unwrap(), original);
        assert!(load(&path).unreadable.is_none(), "a readable file is quiet");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_later_unreadable_session_never_replaces_an_earlier_kept_copy() {
        let dir = scratch_dir("unreadable-twice");
        let path = dir.join("session.json");
        write_raw(&path, b"first damaged file");
        let first = load(&path).unreadable.unwrap().kept.unwrap();
        write_raw(&path, b"second damaged file");
        let second = load(&path).unreadable.unwrap().kept.unwrap();
        assert_eq!(second, dir.join("session.unreadable-2.json"));
        assert_eq!(std::fs::read(&first).unwrap(), b"first damaged file");
        assert_eq!(std::fs::read(&second).unwrap(), b"second damaged file");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_session_from_another_version_keeps_every_setting_that_still_reads() {
        let dir = scratch_dir("other-version");
        let path = dir.join("session.json");
        // A later James may know a model app this one does not.
        let original = br#"{
            "port": 11434,
            "provider": "a_model_app_from_the_future",
            "model": "gemma3:4b",
            "messages": [{"role": "user", "content": "An earlier question"}],
            "a_setting_from_the_future": true
        }"#;
        write_raw(&path, original);

        let loaded = load(&path);
        assert_eq!(loaded.session.port, 11434);
        assert_eq!(loaded.session.model, "gemma3:4b");
        assert_eq!(
            loaded.session.messages,
            vec![ChatMessage::new("user", "An earlier question")]
        );
        assert_eq!(
            loaded.session.provider,
            LocalProvider::LmStudio,
            "only the value this version cannot read falls back to its default"
        );
        let unreadable = loaded.unreadable.expect("the person is told");
        assert!(unreadable.recovered);
        assert_eq!(std::fs::read(unreadable.kept.unwrap()).unwrap(), original);

        // What was recovered is saved at once, so it survives a restart.
        let reopened = load(&path);
        assert!(reopened.unreadable.is_none());
        assert_eq!(reopened.session.model, "gemma3:4b");
        assert_eq!(reopened.session.messages, loaded.session.messages);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_oversized_session_is_kept_aside_unread() {
        let dir = scratch_dir("oversized-file");
        let path = dir.join("session.json");
        let original = vec![b' '; MAX_SESSION_BYTES as usize + 1];
        write_raw(&path, &original);
        let unreadable = load(&path).unreadable.expect("the person is told");
        assert!(!unreadable.recovered);
        assert_eq!(std::fs::read(unreadable.kept.unwrap()).unwrap(), original);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_missing_or_empty_session_starts_fresh_without_a_notice() {
        let dir = scratch_dir("fresh");
        let path = dir.join("session.json");
        assert!(load(&path).unreadable.is_none());
        write_raw(&path, b"");
        assert!(load(&path).unreadable.is_none());
        assert!(
            !dir.join("session.unreadable-1.json").exists(),
            "an empty file holds nothing to keep"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn delete_all_also_removes_the_teams_journal_and_stored_text() {
        let dir = scratch_dir("delete-team");
        let session = dir.join("session.json");
        save(&session, &SavedSession::default()).unwrap();
        let team = team_dir(&session);
        assert_eq!(team, dir.join("team"));
        std::fs::create_dir_all(team.join("blobs")).unwrap();
        std::fs::write(team.join("journal.jsonl"), b"{}\n").unwrap();
        std::fs::write(team.join("blobs").join("ab12"), b"a private note").unwrap();
        delete_all(&session).unwrap();
        assert!(!team.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn delete_all_also_removes_kept_copies_of_unreadable_sessions() {
        let dir = scratch_dir("delete-kept");
        let session = dir.join("session.json");
        write_raw(
            &session,
            b"{\"messages\": [\"private text in a damaged file\"",
        );
        let kept = load(&session).unreadable.unwrap().kept.unwrap();
        save(&session, &SavedSession::default()).unwrap();
        // Something else that happens to share the folder stays.
        write_raw(&dir.join("session.unreadable-notes.txt"), b"not James's");
        delete_all(&session).unwrap();
        assert!(!kept.exists() && !session.exists());
        assert!(dir.join("session.unreadable-notes.txt").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
