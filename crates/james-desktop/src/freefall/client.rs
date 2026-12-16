//! Freefall's stateless HTTP MCP endpoint. Each button starts a fresh
//! handshake. The only tool names and arguments live here, never in a model
//! response. An observation can start capture in the external server.
use crate::{Job, MAX_IMAGE_SIDE, PixelRect};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use eframe::egui;
use james_loopback::{Client, Limits, Response, Timeouts};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{collections::HashSet, io::Cursor, time::Duration};

const VERSION: &str = "2025-06-18";
const TASK_BYTES: usize = 512 * 1024;
const FRAME_BYTES: usize = 8 * 1024 * 1024;
const INVALID: &str = "Unexpected Freefall response. Check the MCP server and version.";
const BAD_FRAME: &str = "Freefall did not return a readable JPEG within the image limits.";

#[derive(Clone, Copy)]
pub enum Read {
    Tasks,
    Frame,
}

pub struct Snapshot {
    pub tasks: Vec<Task>,
    pub frame: Option<Frame>,
}

#[derive(Clone, Copy)]
pub(super) struct Scope {
    pub original: [u32; 2],
    pub area: PixelRect,
}

pub struct Frame {
    pub original: [u32; 2],
    pub seq: u64,
    pub mode: String,
    pub png: Vec<u8>,
    pub preview: egui::ColorImage,
}

#[derive(Deserialize)]
pub struct Task {
    pub task_id: u64,
    pub title: String,
    state: String,
    origin: String,
    notes: Vec<String>,
}

impl Task {
    pub fn active(&self) -> bool {
        self.state == "active"
    }

    /// This exact plain text is shown before it can become a numbered source.
    pub fn source(&self) -> String {
        let mut text = format!(
            "Freefall task #{} · {} · origin {}\n{}",
            self.task_id, self.state, self.origin, self.title
        );
        for note in &self.notes {
            text.push_str("\nNote · ");
            text.push_str(note);
        }
        text
    }
}

fn validate(tasks: &mut [Task], token: &str) -> Result<(), String> {
    let mut ids = HashSet::new();
    if tasks.len() > 256 {
        return Err("Freefall returned more than 256 tasks.".into());
    }
    for task in tasks {
        if task.task_id == 0
            || !ids.insert(task.task_id)
            || !matches!(task.origin.as_str(), "user" | "model")
            || !matches!(
                task.state.as_str(),
                "active" | "queued" | "done" | "stopped"
            )
            || task.notes.len() > 10
            || task.title.len() > 2048
        {
            return Err(INVALID.into());
        }
        for line in std::iter::once(&mut task.title).chain(&mut task.notes) {
            *line = line.replace(james_platform::is_unreviewable, " ");
        }
        let source = task.source();
        if task.title.trim().is_empty() || source.len() > 24 * 1024 || source.contains(token) {
            return Err(INVALID.into());
        }
    }
    Ok(())
}

pub fn valid_token(token: &str) -> bool {
    (32..=512).contains(&token.len()) && token.bytes().all(|b| b.is_ascii_graphic())
}

pub fn fetch(port: u16, token: &str, read: Read, job: &Job) -> Result<Snapshot, String> {
    request(port, token, read, None, job)
}

pub(super) fn observe_live(
    port: u16,
    token: &str,
    scope: Scope,
    job: &Job,
) -> Result<Snapshot, String> {
    request(port, token, Read::Frame, Some(scope), job)
}

fn request(
    port: u16,
    token: &str,
    read: Read,
    scope: Option<Scope>,
    job: &Job,
) -> Result<Snapshot, String> {
    if !valid_token(token) {
        return Err(
            "Freefall needs a token of 32 to 512 visible ASCII characters without spaces.".into(),
        );
    }
    let client = Client::new(port)
        .map_err(|_| "Check the Freefall port.")?
        .ipv4_only()
        .with_timeouts(Timeouts {
            connect: Duration::from_secs(2),
            idle: Duration::from_secs(6),
            total: Some(Duration::from_secs(10)),
        });
    let post = |message: Value, cap| -> Result<Response, String> {
        if job.cancel.is_cancelled() {
            return Err("Stopped.".into());
        }
        let request = client
            .with_limits(Limits {
                headers: 16384,
                body: cap,
            })
            .post("/mcp")
            .header("Authorization", format!("Bearer {token}"))
            .header("Accept", "application/json, text/event-stream")
            .header("MCP-Protocol-Version", VERSION)
            .body(
                "application/json",
                &serde_json::to_vec(&message).map_err(|_| INVALID)?,
            )
            .on_connect(|handle| job.arm(handle))
            .send()
            .map_err(|_| "Could not reach Freefall. Check the local MCP server and port.")?;
        match request.status() {
            401 | 403 => Err("Freefall denied access. Check the MCP token.".into()),
            200 | 202 if request.header("mcp-session-id").is_none() => Ok(request),
            _ => Err(INVALID.into()),
        }
    };
    let init = post(
        json!({
            "jsonrpc":"2.0","id":1,"method":"initialize","params":{
                "protocolVersion":VERSION, "capabilities":{},
                "clientInfo":{"name":"james","version":env!("CARGO_PKG_VERSION")}
            }
        }),
        32768,
    )?;
    let hello: Value = result(init, 1, 32768)?;
    if hello["protocolVersion"] != VERSION
        || hello["serverInfo"]["name"] != "freefall"
        || !hello["capabilities"]["tools"].is_object()
    {
        return Err(INVALID.into());
    }
    let ready = post(
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        1024,
    )?;
    if ready.status() != 202 || !ready.read_to_end(1024).map_err(|_| INVALID)?.is_empty() {
        return Err(INVALID.into());
    }
    let (name, cap) = match read {
        Read::Tasks => ("freefall_tasks", TASK_BYTES),
        Read::Frame => ("freefall_observe", FRAME_BYTES),
    };
    let response = post(
        json!({
            "jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":name,"arguments":{}}
        }),
        cap,
    )?;
    let mut snapshot = match read {
        Read::Tasks => {
            let response: Tasks = result(response, 2, cap)?;
            if response.is_error {
                return Err("Freefall could not list tasks. Check its app connection and local control permissions.".into());
            }
            Snapshot {
                tasks: response.structured_content.ok_or(INVALID)?.result,
                frame: None,
            }
        }
        Read::Frame => observation(result(response, 2, cap)?, scope)?,
    };
    validate(&mut snapshot.tasks, token)?;
    if scope.is_some() {
        snapshot.tasks.clear();
    }
    Ok(snapshot)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply<T> {
    jsonrpc: String,
    id: u64,
    result: T,
}

// FastMCP emits one data line per stateless reply. Reject a second payload,
// missing event boundary or mismatched RPC id, even if one result looks valid.
fn payload<T: DeserializeOwned>(body: &[u8], sse: bool, id: u64) -> Result<T, String> {
    let mut data = std::str::from_utf8(body).map_err(|_| INVALID)?;
    if sse {
        let mut message = None;
        let mut complete = false;
        for line in data.lines() {
            if let Some(value) = line.strip_prefix("data:") {
                if message.replace(value).is_some() {
                    return Err(INVALID.into());
                }
            } else if line.is_empty() {
                complete |= message.is_some();
            } else if !line.starts_with(':') && line != "event: message" {
                return Err(INVALID.into());
            }
        }
        data = message.filter(|_| complete).ok_or(INVALID)?;
    }
    let reply: Reply<T> = serde_json::from_str(data).map_err(|_| INVALID)?;
    if reply.id != id || reply.jsonrpc != "2.0" {
        return Err(INVALID.into());
    }
    Ok(reply.result)
}

fn result<T: DeserializeOwned>(response: Response, id: u64, cap: usize) -> Result<T, String> {
    if response.status() != 200 {
        return Err(INVALID.into());
    }
    let sse = match response.media_type().as_deref() {
        Some("text/event-stream") => true,
        Some("application/json") => false,
        _ => return Err(INVALID.into()),
    };
    let body = response
        .read_to_end(cap)
        .map_err(|_| "Freefall's reply was incomplete or too large.")?;
    payload(&body, sse, id)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tasks {
    is_error: bool,
    structured_content: Option<TaskList>,
}
#[derive(Deserialize)]
struct TaskList {
    result: Vec<Task>,
}

#[derive(Deserialize)]
struct Observation {
    #[serde(rename = "isError")]
    is_error: bool,
    content: Vec<Block>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Block {
    Text {
        text: String,
    },
    Image {
        #[serde(rename = "mimeType")]
        mime: String,
        data: String,
    },
}

#[derive(Deserialize)]
struct Metadata {
    seq: u64,
    mode: String,
    tasks: Vec<Task>,
}

fn observation(reply: Observation, scope: Option<Scope>) -> Result<Snapshot, String> {
    if reply.is_error {
        return Err("Freefall could not share a frame. Check its capture permissions.".into());
    }
    let [Block::Text { text }, Block::Image { mime, data }] = reply.content.as_slice() else {
        return Err(INVALID.into());
    };
    if text.len() > TASK_BYTES || mime != "image/jpeg" {
        return Err(INVALID.into());
    }
    let Metadata { seq, mode, tasks } = serde_json::from_str(text).map_err(|_| INVALID)?;
    if !matches!(mode.as_str(), "guide" | "dry-run" | "drive" | "background") {
        return Err(INVALID.into());
    }
    let bytes = STANDARD.decode(data).map_err(|_| BAD_FRAME)?;
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Jpeg);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().map_err(|_| BAD_FRAME)?;
    let original = [image.width(), image.height()];
    // Strip JPEG metadata. The preview and the eventual attachment share pixels.
    let image = if image.width().max(image.height()) > MAX_IMAGE_SIDE {
        image.thumbnail(MAX_IMAGE_SIDE, MAX_IMAGE_SIDE)
    } else {
        image
    }
    .into_rgb8();
    // Scope is in the exact same pixel space as the user's preview. Do
    // this before encoding, so a live model job never holds a full PNG.
    let image = if let Some(scope) = scope {
        let area = scope.area;
        if scope.original != original
            || area.width == 0
            || area.height == 0
            || area.x.saturating_add(area.width) > image.width()
            || area.y.saturating_add(area.height) > image.height()
        {
            return Err(
                "Freefall image size changed. Preview the new frame and select an area again."
                    .into(),
            );
        }
        image::imageops::crop_imm(&image, area.x, area.y, area.width, area.height).to_image()
    } else {
        image
    };
    let preview = egui::ColorImage::from_rgb(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    );
    let mut png = Cursor::new(Vec::new());
    image
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|_| BAD_FRAME)?;
    Ok(Snapshot {
        tasks,
        frame: Some(Frame {
            original,
            seq,
            mode,
            png: png.into_inner(),
            preview,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_are_visible_ascii_only() {
        let token = "x".repeat(32);
        assert!(valid_token(&token));
        for invalid in [
            "x".repeat(31),
            "x".repeat(513),
            format!("{token} "),
            format!("{token}\r\n"),
            format!("{token}é"),
        ] {
            assert!(!valid_token(&invalid));
        }
    }

    #[test]
    fn a_stateless_reply_has_exactly_one_matching_result() {
        let data = r#"{"jsonrpc":"2.0","id":2,"result":{}}"#;
        let event = format!(": ping\r\n\r\nevent: message\r\ndata: {data}\r\n\r\n");
        assert!(payload::<Value>(event.as_bytes(), true, 2).is_ok());
        for invalid in [
            event.repeat(2),
            format!("data: {data}\n"),
            format!("event: error\ndata: {data}\n\n"),
            event.replace("\"id\":2", "\"id\":1"),
            event.replace("\"result\"", "\"error\":{},\"result\""),
            event.replace("2.0", "1.0"),
        ] {
            assert!(payload::<Value>(invalid.as_bytes(), true, 2).is_err());
        }
    }

    #[test]
    fn untrusted_tasks_cannot_hide_lines_echo_credentials_or_reuse_ids() {
        let task = || Task {
            task_id: 7,
            state: "active".into(),
            origin: "model".into(),
            title: "Look\u{202e}\nagain".into(),
            notes: vec!["hello\x00there".into()],
        };
        let token = "z".repeat(32);
        let mut tasks = [task()];
        validate(&mut tasks, &token).unwrap();
        assert_eq!(
            tasks[0].source(),
            "Freefall task #7 · active · origin model\nLook  again\nNote · hello there"
        );
        assert!(validate(&mut [task(), task()], &token).is_err());
        tasks[0].notes.push(token.clone());
        assert!(validate(&mut tasks, &token).is_err());
        tasks[0].notes = vec!["a".repeat(24 * 1024)];
        assert!(validate(&mut tasks, &token).is_err());
        tasks[0].notes.clear();
        tasks[0].state = "approved".into();
        assert!(validate(&mut tasks, &token).is_err());
    }

    #[test]
    fn frame_requires_valid_jpeg_with_bounded_dimensions() {
        let frame = |mime: &str, data: String| Observation {
            is_error: false,
            content: vec![
                Block::Text {
                    text: r#"{"seq":1,"mode":"guide","tasks":[]}"#.into(),
                },
                Block::Image {
                    mime: mime.into(),
                    data,
                },
            ],
        };
        let oversized = image::RgbImage::new(4097, 8);
        let encode = |format| {
            let mut bytes = Cursor::new(Vec::new());
            oversized.write_to(&mut bytes, format).unwrap();
            STANDARD.encode(bytes.into_inner())
        };
        for invalid in [
            frame("image/png", encode(image::ImageFormat::Png)),
            frame("image/jpeg", encode(image::ImageFormat::Png)),
            frame("image/jpeg", encode(image::ImageFormat::Jpeg)),
            frame("image/jpeg", "not valid base64!".into()),
        ] {
            assert!(observation(invalid, None).is_err());
        }
    }
}
