//! Local-only HTTP adapters for selected inference providers.
//!
//! The transport is `james-loopback`: a port number is the whole address, so
//! neither a model nor a configuration string can direct a request off this
//! machine. Replies stream as the server generates them. The caller receives
//! every piece of assistant text in order, plus an [`AbortHandle`] that ends
//! the transfer on the wire when the user presses Stop.
//!
//! Network locality does NOT prove that the inference backend itself is local:
//! a loopback server may relay to a cloud model. James reports the endpoint it
//! talked to; the server's own configuration decides the rest.

mod capabilities;

use base64::{Engine as _, engine::general_purpose::STANDARD};
pub use capabilities::{ModelInfo, Support};
pub use james_loopback::AbortHandle;
use james_loopback::{Client, Error as HttpError, Limits, Timeouts};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;
use std::time::{Duration, Instant};

/// Discovery and non-streaming bodies.
const MAX_REPLY_BYTES: usize = 1_048_576;
/// Raw bytes of one streamed reply: JSON framing around at most 32 KiB of text.
const MAX_STREAM_BYTES: usize = 4 * 1_048_576;
/// One server-sent event or NDJSON line.
const MAX_FRAME_BYTES: usize = 262_144;
const MAX_MESSAGES: usize = 80;
const MAX_MESSAGE_BYTES: usize = 32_768;
const MAX_TOTAL_BYTES: usize = 262_144;
/// One screenshot and up to eight explicitly selected image attachments.
const MAX_IMAGES: usize = 9;
const MAX_IMAGE_BYTES: usize = 16 * 1024 * 1024;
/// Prepared PNG bytes before base64 encoding, shared by all images in a turn.
const MAX_TOTAL_IMAGE_BYTES: usize = 32 * 1024 * 1024;
const MAX_ERROR_BYTES: usize = 4_096;
const MAX_ERROR_DETAIL_CHARS: usize = 300;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(15);
/// How long James waits between two pieces of a reply, including before the
/// first one. Prompt processing on a CPU can take a long time, so the server
/// is only judged gone when it falls silent for this long; a long reply that
/// keeps arriving is never cut off by a total timeout.
pub const REPLY_IDLE_TIMEOUT: Duration = Duration::from_secs(120);
/// The longest James waits for one whole reply, however steadily it arrives.
/// The 32 KiB reply cap already bounds the text; this bounds a server that
/// trickles bytes forever.
pub const REPLY_TOTAL_TIMEOUT: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

impl ChatMessage {
    pub fn new(role: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: content.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    InvalidConfig(String),
    /// Nothing accepted a connection on the port: usually the server is not
    /// running, or it listens on another port.
    Unreachable(String),
    Transport(String),
    Protocol(String),
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(s)
            | Self::Unreachable(s)
            | Self::Transport(s)
            | Self::Protocol(s) => f.write_str(s),
        }
    }
}

impl std::error::Error for ApiError {}

/// The kind of trouble behind an [`ApiError`], so the desktop can say what to
/// do next in plain words. It is read from the error and the server's own
/// message; when nothing matches, the server's words are shown as they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// Nothing is listening on the port.
    NotRunning,
    /// The server does not have the requested model, or has none loaded.
    ModelMissing,
    /// The conversation does not fit in the model's context window.
    ContextFull,
    /// The model cannot read the attached image.
    NoImages,
    /// The model is not a chat model (for example, an embedding model).
    NotAChatModel,
    /// The server is still loading the model.
    StillLoading,
    /// The server stopped sending, or the reply took too long overall.
    TooSlow,
    /// The server wants a sign-in or key, as Ollama does for cloud models.
    /// James never signs in or stores credentials.
    NeedsSignIn,
    Other,
}

impl ApiError {
    pub fn problem(&self) -> Problem {
        if matches!(self, Self::Unreachable(_)) {
            return Problem::NotRunning;
        }
        let text = self.to_string().to_ascii_lowercase();
        let any = |needles: &[&str]| needles.iter().any(|n| text.contains(n));
        // Context first: Ollama's context message also says "longer than".
        if any(&[
            "context size",
            "context length",
            "context window",
            "exceeds the available context",
            "n_ctx",
            "prompt is too long",
            "too many tokens",
        ]) {
            Problem::ContextFull
        } else if any(&[
            "image input is not supported",
            "does not support image",
            "does not support vision",
            "multimodal data provided",
            "vision is not supported",
            "images are not supported",
            "mmproj",
        ]) {
            Problem::NoImages
        } else if any(&[
            "does not support chat",
            "does not support generate",
            "does not support completion",
        ]) {
            Problem::NotAChatModel
        } else if any(&["loading model", "model is loading", "still loading"]) {
            Problem::StillLoading
        } else if any(&[
            "no models loaded",
            "model_not_found",
            "not found, try pulling",
            "model not found",
            "no model loaded",
        ]) || (text.contains("model") && text.contains("not found"))
        {
            Problem::ModelMissing
        } else if any(&["went silent", "took longer than", "timed out"]) {
            Problem::TooSlow
        } else if any(&[
            "http 401",
            "http 403",
            "unauthorized",
            "forbidden",
            "api key",
        ]) {
            Problem::NeedsSignIn
        } else {
            Problem::Other
        }
    }
}

/// What a streaming request reports while it runs.
#[derive(Debug, Clone)]
pub enum StreamEvent {
    /// The request is on the wire. [`AbortHandle::abort`] ends the transfer at
    /// once, including while James is still waiting for the first byte.
    Connected(AbortHandle),
    /// One piece of assistant text, in order. Concatenating every delta gives
    /// exactly the text the call returns.
    Delta(String),
    /// The model is reasoning before it answers. Its reasoning text is not
    /// kept or shown; this only tells the user that work is happening.
    Thinking,
}

/// User-selected API protocol. Other OpenAI-compatible servers use the same
/// bounded /v1 endpoints; they must still be configured on loopback.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocalProvider {
    #[default]
    LmStudio,
    Ollama,
    LlamaCpp,
    OpenAiCompatible,
}
impl LocalProvider {
    pub const ALL: [Self; 4] = [
        Self::LmStudio,
        Self::Ollama,
        Self::LlamaCpp,
        Self::OpenAiCompatible,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::LmStudio => "LM Studio",
            Self::Ollama => "Ollama",
            Self::LlamaCpp => "llama.cpp server",
            Self::OpenAiCompatible => "Other OpenAI-compatible server",
        }
    }
    pub fn default_port(self) -> u16 {
        match self {
            Self::LmStudio | Self::OpenAiCompatible => 1234,
            Self::Ollama => 11434,
            Self::LlamaCpp => 8080,
        }
    }
    /// Where [`find_servers`] looks by default, in order of preference. The
    /// generic OpenAI-compatible preset shares LM Studio's port and protocol,
    /// so it is not probed separately.
    pub fn detectable() -> Vec<(Self, u16)> {
        [Self::LmStudio, Self::Ollama, Self::LlamaCpp]
            .into_iter()
            .map(|provider| (provider, provider.default_port()))
            .collect()
    }
}

/// A local server that answered model discovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundServer {
    pub provider: LocalProvider,
    pub port: u16,
    /// What the server offers. Empty means it is running with no model available.
    pub models: Vec<String>,
    /// The listed models the server itself says run on another computer.
    pub remote: Vec<String>,
}

/// A server's model list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelList {
    pub models: Vec<String>,
    /// Models the server says run elsewhere (Ollama cloud models). James
    /// shows them but never selects one on the user's behalf.
    pub remote: Vec<String>,
}

/// Asks every candidate loopback port, all at once, for its model list and
/// returns the servers that answered with one, in candidate order. Only the
/// discovery request is sent. A port that refuses the connection or answers
/// with something other than a model list is skipped, so an unrelated web
/// server on a default port is never mistaken for a model server.
pub fn find_servers(candidates: &[(LocalProvider, u16)]) -> Vec<FoundServer> {
    inspect_servers(candidates, |_| {})
        .into_iter()
        .filter_map(Result::ok)
        .collect()
}

/// A failed discovery attempt. Do not surface arbitrary HTTP response bodies
/// from unrelated services that happen to listen on a default port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiscoveryError {
    pub provider: LocalProvider,
    pub port: u16,
    pub problem: Problem,
}

/// Return one outcome per endpoint in input order. Workers are scoped to the
/// scan, and every connected socket is exposed to the caller's Stop control.
/// The desktop supplies three defaults or one user-selected local port.
pub fn inspect_servers(
    candidates: &[(LocalProvider, u16)],
    on_connect: impl Fn(AbortHandle) + Sync,
) -> Vec<Result<FoundServer, DiscoveryError>> {
    let mut results = Vec::with_capacity(candidates.len());
    for batch in candidates.chunks(4) {
        std::thread::scope(|scope| {
            let jobs: Vec<_> = batch
                .iter()
                .map(|&(provider, port)| {
                    let notify = &on_connect;
                    let job = scope.spawn(move || {
                        LocalClient::for_provider(provider, port)
                            .and_then(|client| client.list_with(notify))
                            .map(|list| FoundServer {
                                provider,
                                port,
                                models: list.models,
                                remote: list.remote,
                            })
                            .map_err(|error| error.problem())
                    });
                    (provider, port, job)
                })
                .collect();
            for (provider, port, job) in jobs {
                results.push(
                    job.join()
                        .unwrap_or(Err(Problem::Other))
                        .map_err(|problem| DiscoveryError {
                            provider,
                            port,
                            problem,
                        }),
                );
            }
        });
    }
    results
}

/// The model to select when the user has not picked one: the first that does
/// not look like an embedding model, which cannot chat. Falls back to the
/// first model so an unusual naming scheme still gets a choice. A model in
/// `remote` (one the server says runs elsewhere) is never chosen: sending a
/// conversation off this computer must be the user's own decision.
pub fn preferred_chat_model<'a>(models: &'a [String], remote: &[String]) -> Option<&'a String> {
    let remote: std::collections::HashSet<_> = remote.iter().collect();
    let local = || models.iter().filter(|id| !remote.contains(id));
    local()
        .find(|id| !id.to_ascii_lowercase().contains("embed"))
        .or_else(|| local().next())
}

#[derive(Debug, Clone, Copy)]
pub struct LocalClient {
    port: u16,
    provider: LocalProvider,
}

impl LocalClient {
    pub fn new(port: u16) -> Result<Self, ApiError> {
        Self::for_provider(LocalProvider::LmStudio, port)
    }

    pub fn for_provider(provider: LocalProvider, port: u16) -> Result<Self, ApiError> {
        if port == 0 {
            return Err(ApiError::InvalidConfig(
                "Choose a nonzero local server port".into(),
            ));
        }
        Ok(Self { port, provider })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn provider(&self) -> LocalProvider {
        self.provider
    }

    fn http(&self, timeouts: Timeouts, body_cap: usize) -> Result<Client, ApiError> {
        Client::new(self.port)
            .map(|client| {
                client.with_timeouts(timeouts).with_limits(Limits {
                    headers: 16 * 1024,
                    body: body_cap,
                })
            })
            .map_err(map_http_error)
    }

    /// Model IDs the server lists, sorted.
    pub fn models(&self) -> Result<Vec<String>, ApiError> {
        self.list().map(|list| list.models)
    }

    /// The model list, with models the server says run elsewhere marked.
    pub fn list(&self) -> Result<ModelList, ApiError> {
        self.list_with(|_| {})
    }

    fn list_with(&self, notify: impl FnOnce(AbortHandle)) -> Result<ModelList, ApiError> {
        let ollama = self.provider == LocalProvider::Ollama;
        let path = if ollama { "/api/tags" } else { "/v1/models" };
        let response = self
            .http(
                Timeouts {
                    connect: CONNECT_TIMEOUT,
                    idle: DISCOVERY_TIMEOUT,
                    total: Some(DISCOVERY_TIMEOUT),
                },
                MAX_REPLY_BYTES,
            )?
            .get(path)
            .on_connect(notify)
            .header("Accept", "application/json")
            .send()
            .map_err(map_http_error)?;
        let body = read_ok_body(response)?;
        if ollama {
            Ok(ModelList {
                models: parse_ollama_models(&body)?,
                remote: parse_ollama_remote(&body),
            })
        } else {
            Ok(ModelList {
                models: parse_models(&body)?,
                remote: Vec::new(),
            })
        }
    }

    /// Whole reply, assembled from the stream. Prefer [`Self::chat_stream`]
    /// when the user is watching.
    pub fn chat(&self, model: &str, messages: &[ChatMessage]) -> Result<String, ApiError> {
        self.chat_stream(model, messages, None, |_| {})
    }

    /// Attach one explicitly selected PNG to the final user turn only.
    /// Image bytes never enter ChatMessage or conversation persistence.
    pub fn chat_with_image(
        &self,
        model: &str,
        messages: &[ChatMessage],
        png: Option<&[u8]>,
    ) -> Result<String, ApiError> {
        self.chat_stream(model, messages, png, |_| {})
    }

    /// Streams one reply with several explicitly selected PNGs on the final
    /// user turn only. Not every vision model accepts more than one image;
    /// the server decides and any error it returns is reported as-is.
    /// At most nine PNGs are accepted, each at most 16 MiB and together at
    /// most 32 MiB before base64 encoding. Callers prepare and decode images;
    /// this adapter checks their PNG signatures and serialized payload bounds.
    pub fn chat_stream_many(
        &self,
        model: &str,
        messages: &[ChatMessage],
        images: &[&[u8]],
        on_event: impl FnMut(StreamEvent),
    ) -> Result<String, ApiError> {
        let started = Instant::now();
        let ollama = self.provider == LocalProvider::Ollama;
        let request = if ollama {
            build_ollama_request_many(model, messages, images)?
        } else {
            build_request_many(model, messages, images)?
        };
        self.stream_request(request, ollama, started, on_event)
    }

    /// Streams one reply. `on_event` sees [`StreamEvent::Connected`] once,
    /// then every [`StreamEvent::Delta`] in order; the returned string is their
    /// concatenation. On an error the deltas already delivered are all the
    /// caller has, and they are an honest partial reply, not a complete one.
    ///
    /// A server that ignores `stream: true` and answers with one JSON document
    /// is accepted; its text arrives as a single delta.
    pub fn chat_stream(
        &self,
        model: &str,
        messages: &[ChatMessage],
        png: Option<&[u8]>,
        on_event: impl FnMut(StreamEvent),
    ) -> Result<String, ApiError> {
        let images: Vec<&[u8]> = png.into_iter().collect();
        self.chat_stream_many(model, messages, &images, on_event)
    }

    /// Shared streaming loop for a prepared request body.
    fn stream_request(
        &self,
        request: String,
        ollama: bool,
        started: Instant,
        mut on_event: impl FnMut(StreamEvent),
    ) -> Result<String, ApiError> {
        let path = if ollama {
            "/api/chat"
        } else {
            "/v1/chat/completions"
        };
        let response = self
            .http(
                Timeouts {
                    connect: CONNECT_TIMEOUT,
                    idle: REPLY_IDLE_TIMEOUT,
                    total: Some(REPLY_TOTAL_TIMEOUT),
                },
                MAX_STREAM_BYTES,
            )?
            .post(path)
            .header(
                "Accept",
                "text/event-stream, application/x-ndjson, application/json",
            )
            .body("application/json", request.as_bytes())
            .on_connect(|handle| on_event(StreamEvent::Connected(handle)))
            .send()
            .map_err(|error| stream_error(error, started))?;
        if response.status() != 200 {
            return Err(status_error(response));
        }
        let abort = response.abort_handle();
        let mut body = response.into_body();

        // Skip leading blank lines, then look at the first real one.
        let first = loop {
            match body
                .next_line(MAX_FRAME_BYTES)
                .map_err(|error| stream_error(error, started))?
            {
                None => return Err(no_content(ollama)),
                Some(line) if line.iter().all(u8::is_ascii_whitespace) => continue,
                Some(line) => break utf8_line(line)?,
            }
        };
        if !ollama && first.trim_start().starts_with('{') {
            // Not an event stream: the server sent one JSON document instead.
            let mut whole = first.into_bytes();
            whole.push(b'\n');
            whole.extend(
                body.read_to_end(MAX_REPLY_BYTES)
                    .map_err(|error| stream_error(error, started))?,
            );
            let whole = String::from_utf8(whole)
                .map_err(|_| ApiError::Protocol("Local model response was not UTF-8".into()))?;
            let content = parse_chat(&whole)?;
            on_event(StreamEvent::Delta(content.clone()));
            return Ok(content);
        }

        let mut content = String::new();
        let mut pending = Some(first);
        let mut thinking_reported: Option<Instant> = None;
        loop {
            let line = match pending.take() {
                Some(line) => line,
                None => match body.next_line(MAX_FRAME_BYTES) {
                    Ok(Some(line)) => utf8_line(line)?,
                    Ok(None) => break,
                    Err(error) => return Err(stream_error(error, started)),
                },
            };
            let frame = if ollama {
                parse_ndjson_line(&line)?
            } else {
                parse_sse_line(&line)?
            };
            if let Some(delta) = frame.text {
                if content.len() + delta.len() > MAX_MESSAGE_BYTES {
                    abort.abort();
                    return Err(ApiError::Protocol(
                        "Assistant reply exceeds the 32 KiB conversation message limit".into(),
                    ));
                }
                if !delta.is_empty() {
                    content.push_str(&delta);
                    on_event(StreamEvent::Delta(delta));
                }
            }
            // Reasoning text is not kept; only report, at most twice a
            // second, that the model is working before it answers.
            if frame.thinking
                && thinking_reported.is_none_or(|at| at.elapsed() >= Duration::from_millis(500))
            {
                thinking_reported = Some(Instant::now());
                on_event(StreamEvent::Thinking);
            }
            if frame.finished {
                break;
            }
        }
        if content.trim().is_empty() {
            return Err(no_content(ollama));
        }
        Ok(content)
    }
}

fn no_content(ollama: bool) -> ApiError {
    ApiError::Protocol(if ollama {
        "Ollama returned no assistant content".into()
    } else {
        "Chat response had no assistant message content".into()
    })
}

fn utf8_line(line: Vec<u8>) -> Result<String, ApiError> {
    String::from_utf8(line)
        .map_err(|_| ApiError::Protocol("Local model stream was not UTF-8".into()))
}

/// One decoded stream frame: possibly some text, possibly the end marker.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Frame {
    text: Option<String>,
    finished: bool,
    /// The frame carried reasoning (llama.cpp `reasoning_content`, other
    /// servers' `reasoning`, Ollama's `thinking`) rather than answer text.
    thinking: bool,
}

fn has_text(value: Option<&Value>) -> bool {
    value
        .and_then(Value::as_str)
        .is_some_and(|text| !text.is_empty())
}

/// The idle limit and the total limit both surface as a timeout; say which.
fn stream_error(error: HttpError, started: Instant) -> ApiError {
    if error == HttpError::TimedOut && started.elapsed() >= REPLY_TOTAL_TIMEOUT {
        return ApiError::Transport(format!(
            "The reply took longer than {} minutes, so James stopped waiting. Try a shorter question or a smaller model.",
            REPLY_TOTAL_TIMEOUT.as_secs() / 60
        ));
    }
    map_http_error(error)
}

/// One line of a `text/event-stream` body from an OpenAI-compatible server.
/// Comments and non-data fields carry nothing; `data: [DONE]` ends the reply.
fn parse_sse_line(line: &str) -> Result<Frame, ApiError> {
    let line = line.trim_end();
    if line.is_empty() || line.starts_with(':') {
        return Ok(Frame::default());
    }
    let Some((field, value)) = line.split_once(':') else {
        return Err(ApiError::Protocol(
            "Malformed frame in the local model stream".into(),
        ));
    };
    if field != "data" {
        return Ok(Frame::default());
    }
    let payload = value.trim();
    if payload == "[DONE]" {
        return Ok(Frame {
            finished: true,
            ..Frame::default()
        });
    }
    let value: Value = serde_json::from_str(payload)
        .map_err(|_| ApiError::Protocol("Malformed JSON in the local model stream".into()))?;
    if let Some(detail) = server_error_detail(payload) {
        if value.get("error").is_some() {
            return Err(ApiError::Protocol(format!(
                "Local model server reported: {detail}"
            )));
        }
    }
    Ok(Frame {
        text: value
            .pointer("/choices/0/delta/content")
            .and_then(Value::as_str)
            .map(str::to_owned),
        finished: false,
        thinking: has_text(value.pointer("/choices/0/delta/reasoning_content"))
            || has_text(value.pointer("/choices/0/delta/reasoning")),
    })
}

/// One line of Ollama's native `/api/chat` stream. The final object carries
/// `done: true`; a non-streaming answer is the same shape on a single line.
fn parse_ndjson_line(line: &str) -> Result<Frame, ApiError> {
    let line = line.trim();
    if line.is_empty() {
        return Ok(Frame::default());
    }
    let value: Value = serde_json::from_str(line)
        .map_err(|_| ApiError::Protocol("Malformed JSON in the Ollama stream".into()))?;
    if value.get("error").is_some() {
        let detail = server_error_detail(line).unwrap_or_else(|| "unknown error".into());
        return Err(ApiError::Protocol(format!(
            "Local model server reported: {detail}"
        )));
    }
    Ok(Frame {
        text: value
            .pointer("/message/content")
            .and_then(Value::as_str)
            .map(str::to_owned),
        finished: value.get("done").and_then(Value::as_bool).unwrap_or(false),
        thinking: has_text(value.pointer("/message/thinking")),
    })
}

/// The conversation with every instruction joined, in order, into one leading
/// system message. Some chat templates (Qwen's, for one) refuse a second
/// system message, and the server then fails the whole request.
fn one_system_message(messages: &[ChatMessage]) -> Vec<ChatMessage> {
    let system: Vec<&str> = messages
        .iter()
        .filter(|m| m.role == "system")
        .map(|m| m.content.as_str())
        .collect();
    let rest = messages.iter().filter(|m| m.role != "system").cloned();
    if system.is_empty() {
        return rest.collect();
    }
    std::iter::once(ChatMessage::new("system", system.join("\n\n")))
        .chain(rest)
        .collect()
}

fn validate_images(images: &[&[u8]]) -> Result<(), ApiError> {
    if images.len() > MAX_IMAGES {
        return Err(ApiError::InvalidConfig(
            "A request supports at most nine images, including its screenshot".into(),
        ));
    }
    let mut total = 0_usize;
    for bytes in images {
        if bytes.len() > MAX_IMAGE_BYTES || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err(ApiError::InvalidConfig(
                "Screenshots and attached images must be PNGs of at most 16 MiB".into(),
            ));
        }
        total = total.saturating_add(bytes.len());
        if total > MAX_TOTAL_IMAGE_BYTES {
            return Err(ApiError::InvalidConfig(
                "Images together must be at most 32 MiB before base64 encoding".into(),
            ));
        }
    }
    Ok(())
}

/// Checks the images and returns the index of the final user turn that must
/// carry them. Image bytes never enter ChatMessage or persistence.
fn final_user_turn(messages: &[ChatMessage], images: &[&[u8]]) -> Result<usize, ApiError> {
    validate_images(images)?;
    if images.is_empty() {
        return Ok(messages.len().saturating_sub(1));
    }
    let Some(last) = messages.len().checked_sub(1) else {
        return Err(ApiError::InvalidConfig(
            "An image requires a final user question".into(),
        ));
    };
    if messages[last].role != "user" {
        return Err(ApiError::InvalidConfig(
            "An image requires a final user question".into(),
        ));
    }
    Ok(last)
}

#[cfg(test)]
fn build_request(
    model: &str,
    messages: &[ChatMessage],
    png: Option<&[u8]>,
) -> Result<String, ApiError> {
    let images: Vec<&[u8]> = png.into_iter().collect();
    build_request_many(model, messages, &images)
}

fn build_request_many(
    model: &str,
    messages: &[ChatMessage],
    images: &[&[u8]],
) -> Result<String, ApiError> {
    validate_request(model, messages)?;
    let messages = &one_system_message(messages);
    let mut wire =
        serde_json::to_value(messages).map_err(|err| ApiError::Protocol(err.to_string()))?;
    let last = final_user_turn(messages, images)?;
    if !images.is_empty() {
        let text = &messages[last].content;
        let mut parts = vec![serde_json::json!({"type":"text", "text":text})];
        parts.extend(images.iter().map(|bytes| {
            serde_json::json!({
                "type":"image_url",
                "image_url":{"url":format!("data:image/png;base64,{}", STANDARD.encode(bytes))}
            })
        }));
        wire[last]["content"] = Value::Array(parts);
    }
    serde_json::to_string(&serde_json::json!({"model":model,"messages":wire,"stream":true}))
        .map_err(|err| ApiError::Protocol(format!("Cannot serialize request: {err}")))
}

#[cfg(test)]
fn build_ollama_request(
    model: &str,
    messages: &[ChatMessage],
    png: Option<&[u8]>,
) -> Result<String, ApiError> {
    let images: Vec<&[u8]> = png.into_iter().collect();
    build_ollama_request_many(model, messages, &images)
}

fn build_ollama_request_many(
    model: &str,
    messages: &[ChatMessage],
    images: &[&[u8]],
) -> Result<String, ApiError> {
    validate_request(model, messages)?;
    let messages = &one_system_message(messages);
    let mut wire =
        serde_json::to_value(messages).map_err(|err| ApiError::Protocol(err.to_string()))?;
    let last = final_user_turn(messages, images)?;
    if !images.is_empty() {
        wire[last]["images"] = serde_json::json!(
            images
                .iter()
                .map(|bytes| STANDARD.encode(bytes))
                .collect::<Vec<_>>()
        );
    }
    serde_json::to_string(&serde_json::json!({
        "model": model, "messages": wire, "stream": true
    }))
    .map_err(|err| ApiError::Protocol(format!("Cannot serialize request: {err}")))
}

fn map_http_error(error: HttpError) -> ApiError {
    match error {
        HttpError::Unreachable(detail) => ApiError::Unreachable(format!(
            "Cannot reach the selected local model server: {detail}"
        )),
        HttpError::TimedOut => ApiError::Transport(format!(
            "The local model server went silent for {} seconds. It may be busy with a long prompt; try again or choose a smaller model.",
            REPLY_IDLE_TIMEOUT.as_secs()
        )),
        HttpError::Closed => ApiError::Transport(
            "The local model server closed the connection before the reply was complete".into(),
        ),
        HttpError::TooLarge => {
            ApiError::Protocol("Local model response exceeded its size limit".into())
        }
        HttpError::Malformed(detail) | HttpError::Unsupported(detail) => ApiError::Protocol(
            format!("Unexpected response from the local model server: {detail}"),
        ),
        HttpError::InvalidRequest(detail) => ApiError::InvalidConfig(detail),
        HttpError::Io(detail) => ApiError::Transport(format!(
            "Connection to the local model server failed: {detail}"
        )),
    }
}

/// Turns a non-200 response into an error that quotes the server's own
/// explanation (for example, a model without image support) as data.
fn status_error(response: james_loopback::Response) -> ApiError {
    let code = response.status();
    let body = response
        .into_body()
        .read_prefix(MAX_ERROR_BYTES)
        .unwrap_or_default();
    match server_error_detail(&String::from_utf8_lossy(&body)) {
        Some(detail) => {
            ApiError::Transport(format!("Local model server returned HTTP {code}: {detail}"))
        }
        None => ApiError::Transport(format!(
            "Local model server returned HTTP {code}. Check the selected model and provider."
        )),
    }
}

fn read_ok_body(response: james_loopback::Response) -> Result<String, ApiError> {
    if response.status() != 200 {
        return Err(status_error(response));
    }
    let bytes = response
        .read_to_end(MAX_REPLY_BYTES)
        .map_err(|error| match error {
            HttpError::TooLarge => {
                ApiError::Protocol("Local model response exceeded 1 MiB limit".into())
            }
            other => map_http_error(other),
        })?;
    String::from_utf8(bytes)
        .map_err(|_| ApiError::Protocol("Local model response was not UTF-8".into()))
}

/// Extracts a short, printable message from an OpenAI-style, Ollama or LM Studio
/// error body. LM Studio may wrap the engine's JSON error inside the outer string.
fn server_error_detail(body: &str) -> Option<String> {
    fn message(value: &Value) -> Option<&str> {
        let error = value.get("error")?;
        error
            .as_str()
            .or_else(|| error.get("message").and_then(Value::as_str))
    }
    let mut detail = message(&serde_json::from_str(body).ok()?)?.to_owned();
    if let Some(inner) = detail
        .find('{')
        .and_then(|start| serde_json::from_str::<Value>(&detail[start..]).ok())
        .and_then(|value| message(&value).map(str::to_owned))
    {
        detail = inner;
    }
    let detail: String = detail
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(MAX_ERROR_DETAIL_CHARS)
        .collect();
    let detail = detail.trim();
    (!detail.is_empty()).then(|| detail.to_owned())
}

fn validate_request(model: &str, messages: &[ChatMessage]) -> Result<(), ApiError> {
    if !valid_model_id(model) {
        return Err(ApiError::InvalidConfig("Select a valid model ID".into()));
    }
    if messages.is_empty() || messages.len() > MAX_MESSAGES {
        return Err(ApiError::InvalidConfig(
            "Conversation length is outside the allowed range".into(),
        ));
    }
    let mut total_bytes = 0_usize;
    for message in messages {
        if !matches!(message.role.as_str(), "system" | "user" | "assistant")
            || message.content.len() > MAX_MESSAGE_BYTES
        {
            return Err(ApiError::InvalidConfig(
                "Invalid role or oversized message".into(),
            ));
        }
        total_bytes = total_bytes.saturating_add(message.content.len());
    }
    if total_bytes > MAX_TOTAL_BYTES {
        return Err(ApiError::InvalidConfig(
            "Conversation context exceeds 256 KiB".into(),
        ));
    }
    Ok(())
}

// IDs go directly into the picker and back to the server. Never display a
// disguised newline or trim one ID into another (possibly remote) model.
/// Validate model IDs consistently for discovery, manual entry and chat.
pub fn valid_model_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 256
        && id.trim() == id
        && !id.chars().any(|c| {
            c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
}

pub fn parse_models(body: &str) -> Result<Vec<String>, ApiError> {
    let value: Value = serde_json::from_str(body)
        .map_err(|_| ApiError::Protocol("Malformed JSON in /v1/models".into()))?;
    let rows = value
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| ApiError::Protocol("Model list did not contain a data array".into()))?;
    let mut models: Vec<String> = rows
        .iter()
        .filter_map(|item| item.get("id").and_then(Value::as_str))
        .filter(|id| valid_model_id(id))
        .map(str::to_owned)
        .collect();
    models.sort();
    models.dedup();
    Ok(models)
}

/// Ollama's native model discovery returns models[].name, not data[].id.
pub fn parse_ollama_models(body: &str) -> Result<Vec<String>, ApiError> {
    let value: Value = serde_json::from_str(body)
        .map_err(|_| ApiError::Protocol("Malformed JSON in /api/tags".into()))?;
    let rows = value
        .get("models")
        .and_then(Value::as_array)
        .ok_or_else(|| ApiError::Protocol("Ollama model list did not contain models".into()))?;
    let mut models: Vec<String> = rows
        .iter()
        .filter_map(|item| item.get("name").and_then(Value::as_str))
        .filter(|id| valid_model_id(id))
        .map(str::to_owned)
        .collect();
    models.sort();
    models.dedup();
    Ok(models)
}

/// A tag that Ollama uses to signal remote inference. This is a warning
/// signal, never proof that any other model stays on this computer.
pub fn ollama_cloud_tag(name: &str) -> bool {
    let tag = name.rsplit(':').next().unwrap_or(name).to_ascii_lowercase();
    tag == "cloud" || tag.ends_with("-cloud")
}

/// The Ollama models that run on another computer: entries with a
/// `remote_host` (how Ollama lists cloud models), or a `-cloud` / `:cloud`
/// tag, Ollama's naming for them.
pub fn parse_ollama_remote(body: &str) -> Vec<String> {
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let mut remote: Vec<String> = value
        .get("models")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let name = item
                .get("name")
                .and_then(Value::as_str)
                .filter(|id| valid_model_id(id))?;
            let host = item
                .get("remote_host")
                .and_then(Value::as_str)
                .is_some_and(|host| !host.trim().is_empty());
            (host || ollama_cloud_tag(name)).then(|| name.to_owned())
        })
        .collect();
    remote.sort();
    remote.dedup();
    remote
}

/// Native Ollama /api/chat result. Tool-only responses are not misrepresented
/// as visible answers or executable actions.
pub fn parse_ollama_chat(body: &str) -> Result<String, ApiError> {
    let value: Value = serde_json::from_str(body)
        .map_err(|_| ApiError::Protocol("Malformed JSON in Ollama chat response".into()))?;
    let content = value
        .pointer("/message/content")
        .and_then(Value::as_str)
        .filter(|answer| !answer.trim().is_empty())
        .ok_or_else(|| ApiError::Protocol("Ollama returned no assistant content".into()))?;
    if content.len() > MAX_MESSAGE_BYTES {
        return Err(ApiError::Protocol(
            "Assistant reply exceeds the 32 KiB conversation message limit".into(),
        ));
    }
    Ok(content.to_owned())
}

/// A complete (non-streamed) OpenAI-compatible chat completion.
pub fn parse_chat(body: &str) -> Result<String, ApiError> {
    let value: Value = serde_json::from_str(body)
        .map_err(|_| ApiError::Protocol("Malformed JSON in chat response".into()))?;
    let content = value
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .filter(|answer| !answer.trim().is_empty())
        .ok_or_else(|| {
            ApiError::Protocol("Chat response had no assistant message content".into())
        })?;
    if content.len() > MAX_MESSAGE_BYTES {
        return Err(ApiError::Protocol(
            "Assistant reply exceeds the 32 KiB conversation message limit".into(),
        ));
    }
    Ok(content.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use socket2::{Domain, Socket, Type};
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{SocketAddr, TcpListener};
    use std::sync::{Arc, Mutex, PoisonError};
    use std::thread;
    use std::time::Instant;

    enum Step {
        Write(Vec<u8>),
        Sleep(Duration),
    }

    /// A scripted server on a random loopback port. It reads the whole request
    /// (so closing never resets the client's send), then plays `steps` and
    /// returns the raw request for inspection.
    fn serve(steps: Vec<Step>) -> (u16, thread::JoinHandle<Vec<u8>>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let worker = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            let mut reader = BufReader::new(socket.try_clone().unwrap());
            let mut request = Vec::new();
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            assert!(
                line.starts_with("GET /v1/models ")
                    || line.starts_with("POST /v1/chat/completions ")
                    || line.starts_with("GET /api/tags ")
                    || line.starts_with("POST /api/chat "),
                "{line}"
            );
            request.extend_from_slice(line.as_bytes());
            let mut body_size = 0_usize;
            loop {
                line.clear();
                reader.read_line(&mut line).unwrap();
                request.extend_from_slice(line.as_bytes());
                if line == "\r\n" || line == "\n" {
                    break;
                }
                if let Some((name, value)) = line.split_once(':') {
                    if name.eq_ignore_ascii_case("content-length") {
                        body_size = value.trim().parse().unwrap();
                    }
                }
            }
            if body_size > 0 {
                assert!(body_size <= 262_144 + 20 * 1024 * 1024);
                let mut request_body = vec![0_u8; body_size];
                reader.read_exact(&mut request_body).unwrap();
                request.extend_from_slice(&request_body);
            }
            for step in steps {
                match step {
                    Step::Write(bytes) => {
                        if socket.write_all(&bytes).is_err() {
                            break;
                        }
                    }
                    Step::Sleep(duration) => thread::sleep(duration),
                }
            }
            let _ = socket.flush();
            request
        });
        (port, worker)
    }

    fn mock(
        body: &'static str,
        status: &'static str,
    ) -> (LocalClient, thread::JoinHandle<Vec<u8>>) {
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let (port, worker) = serve(vec![Step::Write(response.into_bytes())]);
        (LocalClient::new(port).unwrap(), worker)
    }

    fn chunk(data: &[u8]) -> Vec<u8> {
        let mut out = format!("{:x}\r\n", data.len()).into_bytes();
        out.extend_from_slice(data);
        out.extend_from_slice(b"\r\n");
        out
    }

    const SSE_HEAD: &[u8] =
        b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n";
    const NDJSON_HEAD: &[u8] =
        b"HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n";

    fn sse_delta(text: &str) -> String {
        format!(
            "data: {}\n\n",
            serde_json::json!({"id":"x","choices":[{"index":0,"delta":{"content":text},"finish_reason":null}]})
        )
    }

    /// Collects stream events; the abort handle is kept for cancellation tests.
    fn collect(
        client: &LocalClient,
        model: &str,
        messages: &[ChatMessage],
    ) -> (Result<String, ApiError>, Vec<String>, Option<AbortHandle>) {
        let mut deltas = Vec::new();
        let mut handle = None;
        let result = client.chat_stream(model, messages, None, |event| match event {
            StreamEvent::Connected(abort) => {
                assert!(deltas.is_empty(), "Connected must come first");
                handle = Some(abort);
            }
            StreamEvent::Delta(text) => deltas.push(text),
            StreamEvent::Thinking => {}
        });
        (result, deltas, handle)
    }

    #[test]
    fn instructions_reach_the_server_as_one_leading_system_message() {
        // Qwen's chat template fails a request that has a second system message.
        let messages = vec![
            ChatMessage::new("system", "Be careful."),
            ChatMessage::new("system", "Guide the user."),
            ChatMessage::new("user", "What now?"),
        ];
        for body in [
            build_request("m", &messages, None).unwrap(),
            build_ollama_request("m", &messages, None).unwrap(),
        ] {
            let wire: Value = serde_json::from_str(&body).unwrap();
            assert_eq!(wire["messages"].as_array().unwrap().len(), 2);
            assert_eq!(wire["messages"][0]["role"], "system");
            assert_eq!(
                wire["messages"][0]["content"],
                "Be careful.\n\nGuide the user."
            );
            assert_eq!(wire["messages"][1]["content"], "What now?");
        }
    }

    #[test]
    fn vision_attaches_only_to_last_user_turn_and_preserves_text_history() {
        let messages = vec![
            ChatMessage::new("system", "Context"),
            ChatMessage::new("user", "What is here?"),
        ];
        let wire: Value = serde_json::from_str(
            &build_request("vision", &messages, Some(b"\x89PNG\r\n\x1a\n")).unwrap(),
        )
        .unwrap();
        assert_eq!(wire["messages"][0]["content"], "Context");
        assert_eq!(wire["messages"][1]["content"][0]["text"], "What is here?");
        assert_eq!(
            wire["messages"][1]["content"][1]["image_url"]["url"],
            "data:image/png;base64,iVBORw0KGgo="
        );
        assert_eq!(wire["stream"], true);
        assert_eq!(messages[1].content, "What is here?");
        assert!(build_request("vision", &messages, Some(b"not png")).is_err());
        assert!(
            build_request(
                "vision",
                &[ChatMessage::new("assistant", "Hi")],
                Some(b"\x89PNG\r\n\x1a\n")
            )
            .is_err()
        );
    }

    #[test]
    fn loopback_client_refuses_redirects() {
        let (port, worker) = serve(vec![Step::Write(
            b"HTTP/1.1 302 Found\r\nLocation: http://192.0.2.1/v1/models\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
        )]);
        let client = LocalClient::new(port).unwrap();
        let error = client.models().unwrap_err().to_string();
        assert!(error.contains("HTTP 302"), "{error}");
        worker.join().unwrap();
    }

    #[test]
    fn rejects_zero_port_and_invalid_payloads() {
        assert!(LocalClient::new(0).is_err());
        assert!(validate_request("", &[ChatMessage::new("user", "Hi")]).is_err());
        assert!(validate_request("qwen", &[ChatMessage::new("tool", "Hi")]).is_err());
        assert!(validate_request("qwen", &[ChatMessage::new("user", "x".repeat(32_769))]).is_err());
    }

    #[test]
    fn parses_models_with_deterministic_order_and_deduplication() {
        let items =
            parse_models(r#"{"data":[{"id":"z"},{"id":"a"},{"id":"a"},{"other":1}]}"#).unwrap();
        assert_eq!(items, vec!["a", "z"]);
        assert!(parse_models(r#"{"hello":true}"#).is_err());
    }

    #[test]
    fn parses_chat_and_fails_on_missing_content() {
        assert_eq!(
            parse_chat(r#"{"choices":[{"message":{"content":"Evidence remains tentative."}}]}"#)
                .unwrap(),
            "Evidence remains tentative."
        );
        assert!(parse_chat(r#"{"choices":[]}"#).is_err());
    }

    #[test]
    fn localhost_model_discovery_uses_expected_path() {
        let (client, worker) = mock(r#"{"data":[{"id":"qwen-local"}]}"#, "200 OK");
        assert_eq!(client.models().unwrap(), vec!["qwen-local"]);
        let request = String::from_utf8(worker.join().unwrap()).unwrap();
        assert!(request.starts_with("GET /v1/models HTTP/1.1\r\n"));
        assert!(request.contains("\r\nAccept: application/json\r\n"));
    }

    #[test]
    fn a_server_that_ignores_streaming_is_still_understood() {
        let (client, worker) = mock(
            r#"{"choices":[{"message":{"role":"assistant","content":"A testable idea."}}]}"#,
            "200 OK",
        );
        let (result, deltas, handle) = collect(
            &client,
            "qwen-local",
            &[ChatMessage::new("user", "Propose a test")],
        );
        assert_eq!(result.unwrap(), "A testable idea.");
        assert_eq!(deltas, vec!["A testable idea."]);
        assert!(handle.is_some());
        let request = String::from_utf8(worker.join().unwrap()).unwrap();
        assert!(request.starts_with("POST /v1/chat/completions HTTP/1.1\r\n"));
        assert!(
            request.contains(
                "\r\nAccept: text/event-stream, application/x-ndjson, application/json\r\n"
            )
        );
        assert!(request.ends_with(r#""stream":true}"#), "{request}");
    }

    #[test]
    fn sse_deltas_arrive_in_order_across_fragmented_chunks() {
        let mut stream = SSE_HEAD.to_vec();
        // A comment, a role-only first delta and an event id carry no text.
        stream.extend(chunk(b": keep-alive\n\n"));
        stream.extend(chunk(
            b"data: {\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\"},\"finish_reason\":null}]}\n\nid: 7\n",
        ));
        let frames = format!(
            "{}{}{}",
            sse_delta("Evidence "),
            sse_delta("comes first, caf\u{e9}"),
            sse_delta(".")
        );
        // Split frames at awkward places: inside "data:", inside the JSON and
        // between the two bytes of the UTF-8 "é".
        let bytes = frames.as_bytes();
        let cut_inside_e_acute = frames.find("caf\u{e9}").unwrap() + 4;
        let mut steps = vec![Step::Write(stream)];
        let cuts = [
            3_usize,
            20,
            cut_inside_e_acute,
            bytes.len() - 5,
            bytes.len(),
        ];
        let mut start = 0;
        for cut in cuts {
            steps.push(Step::Write(chunk(&bytes[start..cut])));
            steps.push(Step::Sleep(Duration::from_millis(15)));
            start = cut;
        }
        steps.push(Step::Write(chunk(
            b"data: {\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n",
        )));
        steps.push(Step::Write(b"0\r\n\r\n".to_vec()));
        let (port, worker) = serve(steps);
        let client = LocalClient::for_provider(LocalProvider::LlamaCpp, port).unwrap();
        let (result, deltas, _) = collect(&client, "qwen", &[ChatMessage::new("user", "Go")]);
        assert_eq!(result.unwrap(), "Evidence comes first, café.");
        assert_eq!(deltas, vec!["Evidence ", "comes first, café", "."]);
        worker.join().unwrap();
    }

    #[test]
    fn ollama_ndjson_stream_ends_at_done_and_keeps_order() {
        let mut stream = NDJSON_HEAD.to_vec();
        let lines = [
            r#"{"model":"qwen2.5:7b","message":{"role":"assistant","content":"Local "},"done":false}"#,
            r#"{"model":"qwen2.5:7b","message":{"role":"assistant","content":"answer."},"done":false}"#,
            r#"{"model":"qwen2.5:7b","message":{"role":"assistant","content":""},"done":true,"total_duration":1}"#,
            r#"{"ignored":"anything after done is never read as content"}"#,
        ];
        let joined = lines.join("\n") + "\n";
        let bytes = joined.as_bytes();
        stream.extend(chunk(&bytes[..30]));
        stream.extend(chunk(&bytes[30..]));
        stream.extend_from_slice(b"0\r\n\r\n");
        let (port, worker) = serve(vec![Step::Write(stream)]);
        let client = LocalClient::for_provider(LocalProvider::Ollama, port).unwrap();
        let (result, deltas, _) =
            collect(&client, "qwen2.5:7b", &[ChatMessage::new("user", "Hello")]);
        assert_eq!(result.unwrap(), "Local answer.");
        assert_eq!(deltas, vec!["Local ", "answer."]);
        let request = String::from_utf8(worker.join().unwrap()).unwrap();
        assert!(request.starts_with("POST /api/chat HTTP/1.1\r\n"));
        assert!(request.ends_with(r#""stream":true}"#), "{request}");
    }

    #[test]
    fn a_malformed_frame_fails_closed_after_delivering_earlier_text() {
        let mut stream = SSE_HEAD.to_vec();
        stream.extend(chunk(sse_delta("So far ").as_bytes()));
        stream.extend(chunk(
            b"data: {\"choices\": [{\"delta\": {\"content\": \"never\n\n",
        ));
        stream.extend(chunk(sse_delta("not seen").as_bytes()));
        stream.extend_from_slice(b"0\r\n\r\n");
        let (port, worker) = serve(vec![Step::Write(stream)]);
        let client = LocalClient::new(port).unwrap();
        let (result, deltas, _) = collect(&client, "qwen", &[ChatMessage::new("user", "Go")]);
        assert_eq!(
            result,
            Err(ApiError::Protocol(
                "Malformed JSON in the local model stream".into()
            ))
        );
        assert_eq!(deltas, vec!["So far "]);
        worker.join().unwrap();

        let mut stream = SSE_HEAD.to_vec();
        stream.extend(chunk(b"<html>not an event stream</html>\n"));
        stream.extend_from_slice(b"0\r\n\r\n");
        let (port, worker) = serve(vec![Step::Write(stream)]);
        let client = LocalClient::new(port).unwrap();
        let (result, deltas, _) = collect(&client, "qwen", &[ChatMessage::new("user", "Go")]);
        assert!(matches!(result, Err(ApiError::Protocol(_))), "{result:?}");
        assert!(deltas.is_empty());
        worker.join().unwrap();
    }

    #[test]
    fn a_disconnect_mid_stream_is_an_error_not_a_finished_reply() {
        let mut stream = SSE_HEAD.to_vec();
        stream.extend(chunk(sse_delta("Partial ").as_bytes()));
        stream.extend(chunk(sse_delta("reply").as_bytes()));
        // Announce a chunk and vanish: HTTP framing says the message is incomplete.
        stream.extend_from_slice(b"40\r\ndata: {\"choices\":[{\"delta\":{\"con");
        let (port, worker) = serve(vec![Step::Write(stream)]);
        let client = LocalClient::new(port).unwrap();
        let (result, deltas, _) = collect(&client, "qwen", &[ChatMessage::new("user", "Go")]);
        assert_eq!(
            result,
            Err(ApiError::Transport(
                "The local model server closed the connection before the reply was complete".into()
            ))
        );
        assert_eq!(deltas, vec!["Partial ", "reply"]);
        worker.join().unwrap();
    }

    #[test]
    fn a_clean_end_without_a_done_marker_is_a_complete_reply() {
        // Some servers close after the last event without `[DONE]`; the chunked
        // terminator proves they meant to stop.
        let mut stream = SSE_HEAD.to_vec();
        stream.extend(chunk(sse_delta("Whole").as_bytes()));
        stream.extend_from_slice(b"0\r\n\r\n");
        let (port, worker) = serve(vec![Step::Write(stream)]);
        let client = LocalClient::new(port).unwrap();
        let (result, deltas, _) = collect(&client, "qwen", &[ChatMessage::new("user", "Go")]);
        assert_eq!(result.unwrap(), "Whole");
        assert_eq!(deltas, vec!["Whole"]);
        worker.join().unwrap();
    }

    #[test]
    fn an_oversized_streamed_reply_is_cut_off_and_the_connection_closed() {
        let mut stream = SSE_HEAD.to_vec();
        let piece = "x".repeat(1000);
        for _ in 0..40 {
            stream.extend(chunk(sse_delta(&piece).as_bytes()));
        }
        stream.extend(chunk(b"data: [DONE]\n\n"));
        stream.extend_from_slice(b"0\r\n\r\n");
        let (port, worker) = serve(vec![Step::Write(stream)]);
        let client = LocalClient::new(port).unwrap();
        let (result, deltas, _) = collect(&client, "qwen", &[ChatMessage::new("user", "Go")]);
        assert_eq!(
            result,
            Err(ApiError::Protocol(
                "Assistant reply exceeds the 32 KiB conversation message limit".into()
            ))
        );
        let delivered: usize = deltas.iter().map(String::len).sum();
        assert!(delivered <= MAX_MESSAGE_BYTES, "{delivered}");
        assert_eq!(deltas.len(), 32);
        worker.join().unwrap();
    }

    #[test]
    fn abort_ends_a_stalled_stream_promptly_and_keeps_what_arrived() {
        let mut head = SSE_HEAD.to_vec();
        head.extend(chunk(sse_delta("First").as_bytes()));
        let (port, worker) = serve(vec![
            Step::Write(head),
            Step::Sleep(Duration::from_secs(5)),
            Step::Write(chunk(sse_delta("late").as_bytes())),
            Step::Write(b"0\r\n\r\n".to_vec()),
        ]);
        let client = LocalClient::new(port).unwrap();
        let handle: Arc<Mutex<Option<AbortHandle>>> = Arc::new(Mutex::new(None));
        let deltas: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let aborter = {
            let handle = Arc::clone(&handle);
            let deltas = Arc::clone(&deltas);
            thread::spawn(move || {
                // Wait for the first delta, then cancel like a Stop button would.
                let started = Instant::now();
                while deltas.lock().unwrap().is_empty() {
                    assert!(started.elapsed() < Duration::from_secs(4), "no first delta");
                    thread::sleep(Duration::from_millis(10));
                }
                handle.lock().unwrap().as_ref().unwrap().abort();
            })
        };
        let started = Instant::now();
        let result =
            client.chat_stream(
                "qwen",
                &[ChatMessage::new("user", "Go")],
                None,
                |event| match event {
                    StreamEvent::Connected(abort) => *handle.lock().unwrap() = Some(abort),
                    StreamEvent::Delta(text) => deltas.lock().unwrap().push(text),
                    StreamEvent::Thinking => {}
                },
            );
        assert!(matches!(result, Err(ApiError::Transport(_))), "{result:?}");
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "abort must not wait for the server: {:?}",
            started.elapsed()
        );
        assert_eq!(*deltas.lock().unwrap(), vec!["First"]);
        aborter.join().unwrap();
        worker.join().unwrap();
    }

    #[test]
    fn error_frames_inside_a_stream_are_surfaced_as_server_messages() {
        let mut stream = NDJSON_HEAD.to_vec();
        stream.extend(chunk(b"{\"error\":\"model 'nope' not found\"}\n"));
        stream.extend_from_slice(b"0\r\n\r\n");
        let (port, worker) = serve(vec![Step::Write(stream)]);
        let client = LocalClient::for_provider(LocalProvider::Ollama, port).unwrap();
        let (result, _, _) = collect(&client, "nope", &[ChatMessage::new("user", "Go")]);
        assert_eq!(
            result,
            Err(ApiError::Protocol(
                "Local model server reported: model 'nope' not found".into()
            ))
        );
        worker.join().unwrap();

        let mut stream = SSE_HEAD.to_vec();
        stream.extend(chunk(
            b"data: {\"error\":{\"message\":\"context length exceeded\",\"type\":\"invalid_request_error\"}}\n\n",
        ));
        stream.extend_from_slice(b"0\r\n\r\n");
        let (port, worker) = serve(vec![Step::Write(stream)]);
        let client = LocalClient::new(port).unwrap();
        let (result, _, _) = collect(&client, "qwen", &[ChatMessage::new("user", "Go")]);
        assert_eq!(
            result,
            Err(ApiError::Protocol(
                "Local model server reported: context length exceeded".into()
            ))
        );
        worker.join().unwrap();
    }

    #[test]
    fn frames_are_decoded_strictly() {
        assert_eq!(parse_sse_line("").unwrap(), Frame::default());
        assert_eq!(parse_sse_line(": ping").unwrap(), Frame::default());
        assert_eq!(parse_sse_line("event: message").unwrap(), Frame::default());
        assert_eq!(
            parse_sse_line("data: [DONE]").unwrap(),
            Frame {
                finished: true,
                ..Frame::default()
            }
        );
        assert_eq!(
            parse_sse_line(r#"data:{"choices":[{"delta":{"content":"hi"}}]}"#)
                .unwrap()
                .text
                .as_deref(),
            Some("hi")
        );
        assert_eq!(
            parse_sse_line(r#"data: {"choices":[{"delta":{"role":"assistant"}}]}"#)
                .unwrap()
                .text,
            None
        );
        assert!(parse_sse_line("data: {oops").is_err());
        assert!(parse_sse_line("garbage without a field").is_err());
        assert_eq!(
            parse_ndjson_line(r#"{"message":{"content":"a"},"done":false}"#).unwrap(),
            Frame {
                text: Some("a".into()),
                ..Frame::default()
            }
        );
        assert_eq!(
            parse_ndjson_line(r#"{"message":{"content":""},"done":true}"#).unwrap(),
            Frame {
                text: Some(String::new()),
                finished: true,
                ..Frame::default()
            }
        );
        assert!(parse_ndjson_line("{").is_err());
    }

    #[test]
    fn ollama_native_routes_and_payloads_work_with_loopback_fixture() {
        let (client, worker) = mock(
            r#"{"models":[{"name":"qwen2.5:7b"},{"name":"qwen2.5:7b"},{"name":"llava:latest"}]}"#,
            "200 OK",
        );
        let client = LocalClient::for_provider(LocalProvider::Ollama, client.port).unwrap();
        assert_eq!(client.models().unwrap(), vec!["llava:latest", "qwen2.5:7b"]);
        let request = String::from_utf8(worker.join().unwrap()).unwrap();
        assert!(request.starts_with("GET /api/tags HTTP/1.1\r\n"));
        // A non-streaming Ollama answer is one NDJSON line with done:true.
        let (client, worker) = mock(
            r#"{"message":{"role":"assistant","content":"Local answer."},"done":true}"#,
            "200 OK",
        );
        let client = LocalClient::for_provider(LocalProvider::Ollama, client.port).unwrap();
        assert_eq!(
            client
                .chat("qwen2.5:7b", &[ChatMessage::new("user", "Hello")])
                .unwrap(),
            "Local answer."
        );
        worker.join().unwrap();
    }

    #[test]
    fn ollama_vision_request_is_explicit_and_bounded() {
        let input = [ChatMessage::new("user", "Describe this")];
        let wire: Value = serde_json::from_str(
            &build_ollama_request("vision", &input, Some(b"\x89PNG\r\n\x1a\n")).unwrap(),
        )
        .unwrap();
        assert_eq!(wire["messages"][0]["images"][0], "iVBORw0KGgo=");
        assert_eq!(wire["stream"], true);
        assert!(build_ollama_request("vision", &input, Some(b"bad")).is_err());
        assert!(parse_ollama_models(r#"{"models":null}"#).is_err());
        assert!(parse_ollama_chat(r#"{"message":{"content":""}}"#).is_err());
    }

    #[test]
    fn provider_defaults_are_explicit_and_local_only() {
        assert_eq!(LocalProvider::LmStudio.default_port(), 1234);
        assert_eq!(LocalProvider::Ollama.default_port(), 11434);
        assert_eq!(LocalProvider::LlamaCpp.default_port(), 8080);
        assert!(LocalClient::for_provider(LocalProvider::OpenAiCompatible, 0).is_err());
    }

    #[test]
    fn failed_server_status_is_not_presented_as_a_reply() {
        let (client, worker) = mock("{}", "404 Not Found");
        let err = client.models().unwrap_err();
        assert!(err.to_string().contains("HTTP 404"));
        worker.join().unwrap();
    }

    #[test]
    fn server_error_message_is_surfaced() {
        let (client, worker) = mock(
            r#"{"error":"Engine protocol predict request returned 500: {\"error\":{\"code\":500,\"message\":\"image input is not supported - hint: if this is unexpected, you may need to provide the mmproj\",\"type\":\"server_error\"}}"}"#,
            "400 Bad Request",
        );
        let err = client
            .chat("qwen-local", &[ChatMessage::new("user", "Hi")])
            .unwrap_err()
            .to_string();
        assert_eq!(
            err,
            "Local model server returned HTTP 400: image input is not supported - hint: if this is unexpected, you may need to provide the mmproj"
        );
        worker.join().unwrap();
    }

    #[test]
    fn server_error_detail_is_bounded_and_printable() {
        assert_eq!(
            server_error_detail(r#"{"error":{"message":"Model not loaded"}}"#).as_deref(),
            Some("Model not loaded")
        );
        let long = format!(r#"{{"error":"a\nb{}"}}"#, "x".repeat(1000));
        let detail = server_error_detail(&long).unwrap();
        assert!(detail.starts_with("a b") && detail.chars().count() == MAX_ERROR_DETAIL_CHARS);
        assert_eq!(server_error_detail("not json"), None);
        assert_eq!(server_error_detail(r#"{"error":"  "}"#), None);
    }

    #[test]
    fn nothing_listening_is_reported_as_unreachable() {
        let port = closed_port();
        let err = LocalClient::new(port).unwrap().models().unwrap_err();
        assert!(matches!(err, ApiError::Unreachable(_)), "{err:?}");
        assert!(
            err.to_string()
                .starts_with("Cannot reach the selected local model server")
        );
    }

    /// Sockets holding the ports `closed_port` handed out until the tests
    /// end: bound, so no other bind is given the port, and not listening, so
    /// connections to it are refused.
    static RESERVED: Mutex<Vec<Socket>> = Mutex::new(Vec::new());

    /// A loopback port with nothing listening, for the whole test run.
    /// Binding a port and closing it isn't enough: Windows readily hands a
    /// just-closed port to the next bind, so another test's server can land
    /// on it.
    fn closed_port() -> u16 {
        let socket = Socket::new(Domain::IPV4, Type::STREAM, None).unwrap();
        socket
            .bind(&SocketAddr::from(([127, 0, 0, 1], 0)).into())
            .unwrap();
        let port = socket.local_addr().unwrap().as_socket().unwrap().port();
        RESERVED
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(socket);
        port
    }

    fn reply(body: &str) -> Vec<Step> {
        vec![Step::Write(
            format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .into_bytes(),
        )]
    }

    #[test]
    fn discovery_keeps_errors_in_order_without_exposing_the_response_body() {
        let closed = closed_port();
        let (empty, worker) = serve(reply(r#"{"data":[]}"#));
        let (wrong, other) = serve(reply(r#"{"status":"unrelated private service"}"#));
        let outcomes = inspect_servers(
            &[
                (LocalProvider::Ollama, closed),
                (LocalProvider::LlamaCpp, empty),
                (LocalProvider::LmStudio, wrong),
            ],
            |_| {},
        );
        worker.join().unwrap();
        other.join().unwrap();
        assert_eq!(outcomes.len(), 3);
        assert_eq!(
            outcomes[0],
            Err(DiscoveryError {
                provider: LocalProvider::Ollama,
                port: closed,
                problem: Problem::NotRunning,
            })
        );
        assert!(outcomes[1].as_ref().unwrap().models.is_empty());
        assert_eq!(outcomes[2].as_ref().unwrap_err().port, wrong);
        assert!(!format!("{outcomes:?}").contains("private service"));
    }

    #[test]
    fn invalid_or_disguised_ids_are_never_offered_or_sent() {
        let body = r#"{"models":[{"name":" a "},{"name":"a\ncamouflage"},{"name":"local\u202eabc"},{"name":"x:CLOUD"},{"name":"y:4B-Cloud"}]}"#;
        let models = parse_ollama_models(body).unwrap();
        assert_eq!(models, ["x:CLOUD", "y:4B-Cloud"]);
        assert_eq!(
            preferred_chat_model(&models, &parse_ollama_remote(body)),
            None
        );
        assert!(
            parse_models(r#"{"data":[{"id":" a "},{"id":"hi\tthere"}]}"#)
                .unwrap()
                .is_empty()
        );
        for id in [" a ", "name\n", "\u{2066}alias", &"é".repeat(129)] {
            assert!(validate_request(id, &[ChatMessage::new("user", "test")]).is_err());
        }
    }

    #[test]
    fn find_servers_reports_answering_servers_in_candidate_order() {
        let (ollama, ollama_worker) = serve(reply(
            r#"{"models":[{"name":"qwen3:4b"},{"name":"gemma3:4b"}]}"#,
        ));
        let (empty, empty_worker) = serve(reply(r#"{"data":[]}"#));
        let found = find_servers(&[
            (LocalProvider::LmStudio, closed_port()),
            (LocalProvider::Ollama, ollama),
            (LocalProvider::LlamaCpp, empty),
        ]);
        assert_eq!(
            found,
            vec![
                FoundServer {
                    provider: LocalProvider::Ollama,
                    port: ollama,
                    models: vec!["gemma3:4b".into(), "qwen3:4b".into()],
                    remote: Vec::new(),
                },
                FoundServer {
                    provider: LocalProvider::LlamaCpp,
                    port: empty,
                    models: Vec::new(),
                    remote: Vec::new(),
                },
            ]
        );
        assert!(
            String::from_utf8(ollama_worker.join().unwrap())
                .unwrap()
                .starts_with("GET /api/tags ")
        );
        assert!(
            String::from_utf8(empty_worker.join().unwrap())
                .unwrap()
                .starts_with("GET /v1/models ")
        );
    }

    #[test]
    fn find_servers_skips_a_port_that_is_not_a_model_server() {
        let page = "<html>a development web server</html>";
        let (port, worker) = serve(vec![Step::Write(
            format!(
                "HTTP/1.1 404 Not Found\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
                page.len()
            )
            .into_bytes(),
        )]);
        assert!(find_servers(&[(LocalProvider::LlamaCpp, port)]).is_empty());
        worker.join().unwrap();
        let (port, worker) = serve(reply(r#"{"status":"ok"}"#));
        assert!(find_servers(&[(LocalProvider::LmStudio, port)]).is_empty());
        worker.join().unwrap();
    }

    #[test]
    fn default_detection_covers_each_provider_on_its_own_port() {
        assert_eq!(
            LocalProvider::detectable(),
            vec![
                (LocalProvider::LmStudio, 1234),
                (LocalProvider::Ollama, 11434),
                (LocalProvider::LlamaCpp, 8080),
            ]
        );
    }

    #[test]
    fn preferred_model_skips_embedding_models() {
        let models: Vec<String> = ["nomic-embed-text:latest", "Text-Embedding-3", "qwen3:4b"]
            .map(String::from)
            .into();
        assert_eq!(preferred_chat_model(&models, &[]).unwrap(), "qwen3:4b");
        let only_embeddings = vec!["nomic-embed-text:latest".to_owned()];
        assert_eq!(
            preferred_chat_model(&only_embeddings, &[]).unwrap(),
            "nomic-embed-text:latest"
        );
        assert_eq!(preferred_chat_model(&[], &[]), None);
    }

    #[test]
    fn a_remote_model_is_never_chosen_for_the_user() {
        let models: Vec<String> = ["gpt-oss:120b-cloud", "qwen3:4b"].map(String::from).into();
        let remote = vec!["gpt-oss:120b-cloud".to_owned()];
        assert_eq!(preferred_chat_model(&models, &remote).unwrap(), "qwen3:4b");
        // Only cloud models listed: nothing is selected automatically.
        assert_eq!(preferred_chat_model(&remote, &remote), None);
    }

    #[test]
    fn ollama_cloud_models_are_recognised_in_the_listing() {
        let body = r#"{"models":[
            {"name":"gemma3:4b","model":"gemma3:4b","capabilities":["completion","vision"]},
            {"name":"gpt-oss:120b-cloud","remote_model":"gpt-oss:120b","remote_host":"https://ollama.com:443"},
            {"name":"deepseek-v3.1:671b-cloud"},
            {"name":"mystery:latest","remote_host":"  "},
            {"name":"cloud-helper:7b"}]}"#;
        assert_eq!(
            parse_ollama_remote(body),
            vec!["deepseek-v3.1:671b-cloud", "gpt-oss:120b-cloud"]
        );
        assert!(parse_ollama_remote("not json").is_empty());

        let (port, worker) = serve(reply(body));
        let list = LocalClient::for_provider(LocalProvider::Ollama, port)
            .unwrap()
            .list()
            .unwrap();
        assert_eq!(list.models.len(), 5);
        assert_eq!(list.remote.len(), 2);
        worker.join().unwrap();
    }

    #[test]
    fn errors_are_sorted_into_problems_a_person_can_fix() {
        let cases = [
            (ApiError::Unreachable("refused".into()), Problem::NotRunning),
            // llama.cpp, LM Studio and Ollama phrasings.
            (
                ApiError::Transport("Local model server returned HTTP 400: request (5000 tokens) exceeds the available context size (4096 tokens), try increasing it".into()),
                Problem::ContextFull,
            ),
            (
                ApiError::Protocol("Local model server reported: the prompt is longer than the context length currently available to the model".into()),
                Problem::ContextFull,
            ),
            (
                ApiError::Transport("Local model server returned HTTP 400: image input is not supported - hint: if this is unexpected, you may need to provide the mmproj".into()),
                Problem::NoImages,
            ),
            (
                ApiError::Transport("Local model server returned HTTP 404: model 'gemma3:4b' not found".into()),
                Problem::ModelMissing,
            ),
            (
                ApiError::Transport("Local model server returned HTTP 400: No models loaded. Please load a model in the developer page or use the `lms load` command.".into()),
                Problem::ModelMissing,
            ),
            (
                ApiError::Transport("Local model server returned HTTP 503: Loading model".into()),
                Problem::StillLoading,
            ),
            (
                ApiError::Transport("The local model server went silent for 120 seconds.".into()),
                Problem::TooSlow,
            ),
            (
                ApiError::Transport("The reply took longer than 30 minutes, so James stopped waiting.".into()),
                Problem::TooSlow,
            ),
            // Recorded from Ollama 0.40.3: an embedding model asked to chat,
            // and a text-only model sent an image.
            (
                ApiError::Transport("Local model server returned HTTP 400: \"nomic-embed-text:latest\" does not support chat".into()),
                Problem::NotAChatModel,
            ),
            (
                ApiError::Transport("Local model server returned HTTP 400: Multimodal data provided, but model does not support multimodal requests.".into()),
                Problem::NoImages,
            ),
            // Recorded from Ollama 0.40.3 for a cloud model without sign-in.
            (
                ApiError::Transport("Local model server returned HTTP 401: Unauthorized".into()),
                Problem::NeedsSignIn,
            ),
            (ApiError::Protocol("Malformed JSON in chat response".into()), Problem::Other),
        ];
        for (error, problem) in cases {
            assert_eq!(error.problem(), problem, "{error}");
        }
    }

    #[test]
    fn reasoning_frames_signal_thinking_without_becoming_the_answer() {
        let frame =
            parse_sse_line(r#"data: {"choices":[{"delta":{"reasoning_content":"Let me think"}}]}"#)
                .unwrap();
        assert!(frame.thinking && frame.text.is_none());
        let frame = parse_ndjson_line(
            r#"{"message":{"role":"assistant","content":"","thinking":"Hmm"},"done":false}"#,
        )
        .unwrap();
        assert!(frame.thinking);
        assert_eq!(frame.text.as_deref(), Some(""));

        let mut stream = NDJSON_HEAD.to_vec();
        for line in [
            r#"{"message":{"role":"assistant","content":"","thinking":"Weighing it up"},"done":false}"#,
            r#"{"message":{"role":"assistant","content":"Answer."},"done":false}"#,
            r#"{"message":{"role":"assistant","content":""},"done":true}"#,
        ] {
            stream.extend(chunk(format!("{line}\n").as_bytes()));
        }
        stream.extend_from_slice(b"0\r\n\r\n");
        let (port, worker) = serve(vec![Step::Write(stream)]);
        let client = LocalClient::for_provider(LocalProvider::Ollama, port).unwrap();
        let mut events = Vec::new();
        let result =
            client.chat_stream("qwen3", &[ChatMessage::new("user", "Go")], None, |event| {
                events.push(match event {
                    StreamEvent::Connected(_) => "connected".to_owned(),
                    StreamEvent::Delta(text) => text,
                    StreamEvent::Thinking => "thinking".to_owned(),
                })
            });
        assert_eq!(result.unwrap(), "Answer.");
        assert_eq!(events, ["connected", "thinking", "Answer."]);
        worker.join().unwrap();
    }

    fn two_pngs() -> (Vec<u8>, Vec<u8>) {
        // As in the existing single-image adapter fixtures, the transport only
        // needs a PNG signature. Image decoding belongs to the desktop tests.
        (
            b"\x89PNG\r\n\x1a\nfirst".to_vec(),
            b"\x89PNG\r\n\x1a\nsecond".to_vec(),
        )
    }

    #[test]
    fn ollama_two_images_land_only_on_the_final_user_turn_in_order() {
        let (first, second) = two_pngs();
        let messages = [
            ChatMessage::new("system", "Be brief."),
            ChatMessage::new("user", "Earlier question"),
            ChatMessage::new("assistant", "Earlier answer"),
            ChatMessage::new("user", "Describe both"),
        ];
        let body = build_ollama_request_many("gemma3", &messages, &[&first, &second]).unwrap();
        let request: serde_json::Value = serde_json::from_str(&body).unwrap();
        let wire = request["messages"].as_array().unwrap();
        assert_eq!(wire.len(), messages.len());
        for (index, message) in wire.iter().enumerate() {
            let images = message["images"].as_array();
            assert_eq!(
                images.is_some(),
                index == wire.len() - 1,
                "only the final user turn carries images"
            );
            if let Some(images) = images {
                let decoded: Vec<Vec<u8>> = images
                    .iter()
                    .map(|value| STANDARD.decode(value.as_str().unwrap()).unwrap())
                    .collect();
                assert_eq!(
                    decoded.iter().map(Vec::as_slice).collect::<Vec<_>>(),
                    [first.as_slice(), second.as_slice()],
                    "order is preserved"
                );
            }
        }
    }

    #[test]
    fn openai_two_images_land_only_on_the_final_user_turn_in_order() {
        let (first, second) = two_pngs();
        let messages = [
            ChatMessage::new("system", "Be brief."),
            ChatMessage::new("user", "Earlier question"),
            ChatMessage::new("assistant", "Earlier answer"),
            ChatMessage::new("user", "Describe both"),
        ];
        let body = build_request_many("qwen", &messages, &[&first, &second]).unwrap();
        let request: serde_json::Value = serde_json::from_str(&body).unwrap();
        let wire = request["messages"].as_array().unwrap();
        for (index, message) in wire.iter().enumerate() {
            if index == wire.len() - 1 {
                let parts = message["content"].as_array().unwrap();
                assert_eq!(parts.len(), 3, "question text plus two images");
                assert_eq!(parts[0]["type"], "text");
                assert_eq!(parts[0]["text"], "Describe both");
                let urls: Vec<&str> = parts[1..]
                    .iter()
                    .map(|part| part["image_url"]["url"].as_str().unwrap())
                    .collect();
                assert_eq!(
                    urls,
                    [
                        format!("data:image/png;base64,{}", STANDARD.encode(&first)),
                        format!("data:image/png;base64,{}", STANDARD.encode(&second)),
                    ],
                    "order is preserved"
                );
            } else {
                assert!(
                    message["content"].is_string(),
                    "earlier turns stay plain text"
                );
            }
        }
    }

    #[test]
    fn one_image_apis_still_carry_a_single_image() {
        let (png, _) = two_pngs();
        let messages = [ChatMessage::new("user", "Look")];
        let ollama = build_ollama_request("gemma3", &messages, Some(&png)).unwrap();
        let request: serde_json::Value = serde_json::from_str(&ollama).unwrap();
        let images = request["messages"][0]["images"].as_array().unwrap();
        assert_eq!(images.len(), 1);
        let openai = build_request("qwen", &messages, Some(&png)).unwrap();
        let request: serde_json::Value = serde_json::from_str(&openai).unwrap();
        let parts = request["messages"][0]["content"].as_array().unwrap();
        assert_eq!(parts.len(), 2);
    }

    #[test]
    fn images_without_a_final_user_question_are_refused() {
        let (png, _) = two_pngs();
        let messages = [
            ChatMessage::new("user", "Question"),
            ChatMessage::new("assistant", "Answer"),
        ];
        assert!(build_request_many("qwen", &messages, &[&png]).is_err());
        assert!(build_ollama_request_many("gemma3", &messages, &[&png]).is_err());
    }

    #[test]
    fn image_count_and_prepared_byte_limits_are_inclusive() {
        let signature = b"\x89PNG\r\n\x1a\n";
        let batch: Vec<&[u8]> = vec![signature; MAX_IMAGES];
        assert!(validate_images(&batch).is_ok());
        let too_many: Vec<&[u8]> = vec![signature; MAX_IMAGES + 1];
        assert!(validate_images(&too_many).is_err());

        let mut largest = vec![0; MAX_IMAGE_BYTES];
        largest[..signature.len()].copy_from_slice(signature);
        assert!(validate_images(&[&largest, &largest]).is_ok());
        assert!(validate_images(&[&largest, &largest, signature]).is_err());
        largest.push(0);
        assert!(validate_images(&[&largest]).is_err());
        assert!(validate_images(&[b"not png"]).is_err());
        assert!(validate_images(&[b""]).is_err());
    }

    #[test]
    fn both_serializers_reject_invalid_image_batches_and_missing_questions() {
        let signature = b"\x89PNG\r\n\x1a\n";
        let messages = [ChatMessage::new("user", "Look")];
        for build in [build_request_many, build_ollama_request_many] {
            let too_many: Vec<&[u8]> = vec![signature; MAX_IMAGES + 1];
            assert!(build("vision", &messages, &too_many).is_err());
            assert!(build("vision", &messages, &[signature, b"bad"]).is_err());
            assert!(build("vision", &[], &[signature]).is_err());
            assert!(
                build(
                    "vision",
                    &[ChatMessage::new("system", "Only rules")],
                    &[signature]
                )
                .is_err()
            );
        }
    }

    #[test]
    fn multiple_images_follow_the_final_question_after_merging_system_messages() {
        let (first, second) = two_pngs();
        let messages = [
            ChatMessage::new("system", "First rule"),
            ChatMessage::new("user", "Earlier question"),
            ChatMessage::new("system", "Second rule"),
            ChatMessage::new("assistant", "Earlier answer"),
            ChatMessage::new("user", "Compare"),
        ];
        let original = messages.clone();
        for build in [build_request_many, build_ollama_request_many] {
            let body = build("vision", &messages, &[&first, &second]).unwrap();
            let request: Value = serde_json::from_str(&body).unwrap();
            let wire = request["messages"].as_array().unwrap();
            assert_eq!(wire.len(), 4);
            assert_eq!(wire[0]["content"], "First rule\n\nSecond rule");
            assert_eq!(wire[1]["content"], "Earlier question");
            assert_eq!(wire[2]["content"], "Earlier answer");
            assert_eq!(wire[3]["role"], "user");
            assert!(
                wire[..3]
                    .iter()
                    .all(|message| message.get("images").is_none())
            );
        }
        assert_eq!(
            messages, original,
            "serialization never changes stored messages"
        );
    }

    #[test]
    fn empty_and_single_image_batches_preserve_the_existing_wire_formats() {
        let (png, _) = two_pngs();
        let messages = [ChatMessage::new("user", "Look")];
        assert_eq!(
            build_request("vision", &messages, None).unwrap(),
            build_request_many("vision", &messages, &[]).unwrap()
        );
        assert_eq!(
            build_request("vision", &messages, Some(&png)).unwrap(),
            build_request_many("vision", &messages, &[&png]).unwrap()
        );
        assert_eq!(
            build_ollama_request("vision", &messages, None).unwrap(),
            build_ollama_request_many("vision", &messages, &[]).unwrap()
        );
        assert_eq!(
            build_ollama_request("vision", &messages, Some(&png)).unwrap(),
            build_ollama_request_many("vision", &messages, &[&png]).unwrap()
        );
    }
}
