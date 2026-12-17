//! GUI tests: the real interface, driven headlessly through its
//! accessibility tree, the way a keyboard or screen-reader user reaches it.
//! Model and Lab servers are scripted sockets on random loopback ports.
use super::super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use egui_kittest::{Harness, kittest::Queryable};
use socket2::{Domain, Socket, Type};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::PoisonError;
use std::sync::atomic::{AtomicUsize, Ordering};

mod attachment_flow;
mod comparison_flow;
mod find_flow;
mod freefall_flow;
mod investigation_flow;
mod review_flow;

type Chunks = Vec<(Duration, Vec<u8>)>;
type Handler = dyn Fn(&str, &str) -> Chunks + Send + Sync;

/// A scripted local server. `handler` gets each request line and body and
/// returns what to write, with an optional pause before each piece.
fn fake_server(handler: impl Fn(&str, &str) -> Chunks + Send + Sync + 'static) -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let handler: Arc<Handler> = Arc::new(handler);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let handler = Arc::clone(&handler);
            std::thread::spawn(move || {
                let mut socket = stream;
                let _ = socket.set_read_timeout(Some(Duration::from_secs(10)));
                let mut reader = BufReader::new(socket.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    return;
                }
                let request = line.trim().to_owned();
                let mut length = 0;
                loop {
                    line.clear();
                    if reader.read_line(&mut line).is_err() || line == "\r\n" || line.is_empty() {
                        break;
                    }
                    if let Some((name, value)) = line.split_once(':')
                        && name.eq_ignore_ascii_case("content-length")
                    {
                        length = value.trim().parse().unwrap_or(0);
                    }
                }
                let mut body = vec![0; length];
                let _ = reader.read_exact(&mut body);
                for (pause, bytes) in handler(&request, &String::from_utf8_lossy(&body)) {
                    std::thread::sleep(pause);
                    if socket.write_all(&bytes).is_err() {
                        return;
                    }
                }
                linger(socket, reader);
            });
        }
    });
    port
}

/// Ends a reply the way a real HTTP server does: FIN after the last byte,
/// then wait for the client to hang up before closing. Dropping the socket
/// straight away can turn the close into a reset, and Windows discards
/// reply bytes the client has received but not yet read when one arrives.
/// A slow reader then loses the end of a long stream (os error 10054).
fn linger(socket: std::net::TcpStream, mut reader: impl Read) {
    if socket.shutdown(std::net::Shutdown::Write).is_ok() {
        let _ = std::io::copy(&mut reader, &mut std::io::sink());
    }
}

fn json(body: &str) -> Chunks {
    vec![(
        Duration::ZERO,
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .into_bytes(),
    )]
}

fn chunk(data: &str) -> Vec<u8> {
    format!("{:x}\r\n{data}\r\n", data.len()).into_bytes()
}

/// An Ollama-style streamed reply, one NDJSON line per piece.
fn ndjson(pieces: &[&str], pause: Duration) -> Chunks {
    let mut out = vec![(
        Duration::ZERO,
        b"HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n".to_vec(),
    )];
    for piece in pieces {
        let line =
            serde_json::json!({"message": {"role": "assistant", "content": piece}, "done": false});
        out.push((pause, chunk(&format!("{line}\n"))));
    }
    out.push((
        Duration::ZERO,
        chunk("{\"message\":{\"role\":\"assistant\",\"content\":\"\"},\"done\":true}\n"),
    ));
    out.push((Duration::ZERO, b"0\r\n\r\n".to_vec()));
    out
}

/// An Ollama with `gemma3:4b` (reads images), a text-only model and a cloud
/// model. Chat replies come from `reply`.
fn ollama(reply: impl Fn(&str) -> Chunks + Send + Sync + 'static) -> u16 {
    fake_server(move |request, body| {
        if request.starts_with("GET /api/tags") {
            json(
                r#"{"models":[{"name":"gemma3:4b"},{"name":"qwen2.5:0.5b"},{"name":"gpt-oss:20b-cloud","remote_host":"https://ollama.com"}]}"#,
            )
        } else if request.starts_with("POST /api/show") {
            if body.contains("gemma3") {
                json(r#"{"capabilities":["completion","vision"]}"#)
            } else {
                json(r#"{"capabilities":["completion","tools"]}"#)
            }
        } else if request.starts_with("GET /api/ps") {
            json(r#"{"models":[{"name":"gemma3:4b","context_length":4096}]}"#)
        } else if request.starts_with("POST /api/chat") {
            reply(body)
        } else {
            vec![(
                Duration::ZERO,
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    .to_vec(),
            )]
        }
    })
}

/// Sockets holding the ports `closed_port` handed out until the tests end:
/// bound, so no other bind is given the port, and not listening, so
/// connections to it are refused.
static RESERVED: Mutex<Vec<Socket>> = Mutex::new(Vec::new());

/// A loopback port with nothing listening, for the whole test run. Binding
/// a port and closing it isn't enough: Windows readily hands a just-closed
/// port to the next bind, so another test's fake server can land on it.
pub(super) fn closed_port() -> u16 {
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

/// A James with its own scratch profile, set up with `model` on `port`.
fn james_on(port: u16, model: Option<&str>, step: SetupStep) -> JamesApp {
    let dir = session::scratch_dir("gui");
    let path = dir.join("session.json");
    let saved = SavedSession {
        provider: LocalProvider::Ollama,
        port,
        model: model.unwrap_or_default().into(),
        setup: Some(Setup {
            step,
            test_passed: step == SetupStep::Done,
        }),
        ..SavedSession::default()
    };
    session::save(&path, &saved).unwrap();
    JamesApp::new(path)
}

fn james(model: Option<&str>) -> JamesApp {
    let step = if model.is_some() {
        SetupStep::Done
    } else {
        SetupStep::Welcome
    };
    james_on(closed_port(), model, step)
}

fn harness(app: JamesApp) -> Harness<'static, JamesApp> {
    harness_sized(app, egui::vec2(1120.0, 820.0), 1.0)
}

fn harness_sized(
    app: JamesApp,
    size: egui::Vec2,
    pixels_per_point: f32,
) -> Harness<'static, JamesApp> {
    let mut h = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(pixels_per_point)
        .build_state(|ctx, app: &mut JamesApp| app.ui(ctx), app);
    frames(&mut h, 3);
    h
}

fn frames(h: &mut Harness<'static, JamesApp>, count: usize) {
    for _ in 0..count {
        h.step();
    }
}

/// Steps frames until `done`, letting background threads finish.
fn wait_until(h: &mut Harness<'static, JamesApp>, what: &str, done: impl Fn(&JamesApp) -> bool) {
    for _ in 0..500 {
        h.step();
        if done(h.state()) {
            frames(h, 2);
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("timed out waiting for {what}; status: {}", h.state().status);
}

fn type_message(h: &mut Harness<'static, JamesApp>, text: &str) {
    h.get_by_label("Message to James").click();
    frames(h, 1);
    h.get_by_label("Message to James").type_text(text);
    frames(h, 1);
}

/// An in-memory screenshot with no input target. Its deliberately invalid
/// PNG also makes an accidental resend fail instead of silently succeeding.
fn with_screen(h: &mut Harness<'static, JamesApp>) {
    let texture = h.ctx.load_texture(
        "test-screen",
        egui::ColorImage::new([4, 4], egui::Color32::WHITE),
        egui::TextureOptions::LINEAR,
    );
    h.state_mut().screen = Some(Screen {
        capture: Screenshot {
            png: Vec::new(),
            width: 100,
            height: 100,
            target: None,
            james_hidden: Some(true),
        },
        texture,
        at: Instant::now(),
        selection: None,
        from_primary: true,
    });
}

/// An actual PNG fixture, so image transport checks inspect the pixels the
/// model server receives rather than only an attachment flag.
fn with_image(h: &mut Harness<'static, JamesApp>, image: image::RgbaImage) {
    let (width, height) = image.dimensions();
    let texture = h.ctx.load_texture(
        "pixel-fixture",
        egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], image.as_raw()),
        egui::TextureOptions::LINEAR,
    );
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png).unwrap();
    h.state_mut().screen = Some(Screen {
        capture: Screenshot {
            png: png.into_inner(),
            width,
            height,
            target: None,
            james_hidden: Some(true),
        },
        texture,
        at: Instant::now(),
        selection: None,
        from_primary: true,
    });
}

#[test]
fn typing_in_the_message_box_fills_the_draft() {
    let mut h = harness(james(Some("gemma3:4b")));
    type_message(&mut h, "Hello there");
    assert_eq!(h.state().draft, "Hello there");
}

#[test]
fn first_run_setup_saves_each_step_and_resumes_after_a_restart() {
    let mut h = harness(james(None));
    assert!(h.query_by_label("Welcome to James").is_some());
    // The composer is hidden until setup is done: one thing at a time.
    assert!(h.query_by_label("Message to James").is_none());
    h.get_by_label("Get started").click();
    frames(&mut h, 2);
    assert_eq!(h.state().setup.step, SetupStep::ModelApp);
    assert!(h.query_by_label("Get a model app").is_some());
    // Closing James here and opening it again resumes at the same step.
    let path = h.state().session.clone();
    drop(h);
    let mut h = harness(JamesApp::new(path));
    assert!(h.query_by_label("Get a model app").is_some());
    h.get_by_label("Back").click();
    frames(&mut h, 2);
    assert_eq!(h.state().setup.step, SetupStep::Welcome);
}

#[test]
fn setup_finds_a_model_says_hello_and_keeps_the_test_out_of_history() {
    let port = ollama(|_| ndjson(&["Hello! ", "I'm working."], Duration::from_millis(30)));
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Test));
    wait_until(&mut h, "the model facts", |app| app.info_now().is_some());
    assert_eq!(h.state().vision(), Support::Yes);
    h.get_by_label("Send a test message").click();
    wait_until(&mut h, "the test reply", |app| app.setup_reply.is_some());
    assert_eq!(
        h.state().setup_reply,
        Some(Ok("Hello! I'm working.".to_owned()))
    );
    assert!(h.state().setup.test_passed);
    assert!(
        h.state().messages.is_empty(),
        "the test is not a conversation"
    );
    assert!(
        h.query_by_label_contains("It works. gemma3:4b answered in")
            .is_some()
    );
    h.get_by_label("Next: screen and safety").click();
    frames(&mut h, 2);
    h.get_by_label("Finish setup").click();
    frames(&mut h, 2);
    assert_eq!(h.state().setup.step, SetupStep::Done);
    // The conversation is ready, with the message box focused for typing.
    assert!(h.get_by_label("Message to James").is_focused());
}

#[test]
fn setup_explains_the_test_and_does_not_reuse_an_earlier_pass() {
    let mut app = james_on(closed_port(), Some("gemma3:4b"), SetupStep::Connect);
    app.setup.test_passed = true;
    app.connection.reported_remote = true;
    let mut h = harness(app);

    h.get_by_label("Next: say hello").click();
    frames(&mut h, 2);
    assert!(!h.state().setup.test_passed);
    assert!(h.query_by_label("Next: screen and safety").is_none());
    assert!(
        h.query_by_label_contains("It won't send your draft, chat history, files or screenshot")
            .is_some()
    );
    assert!(
        h.query_by_label_contains("The test will leave this computer")
            .is_some()
    );

    h.get_by_label("Skip the test").click();
    frames(&mut h, 2);
    h.get_by_label("Finish setup").click();
    frames(&mut h, 2);
    assert_eq!(h.state().setup.step, SetupStep::Done);
    assert!(
        h.state()
            .status
            .contains("The connection test was skipped or did not succeed")
    );
}

#[test]
fn setup_test_sends_only_the_builtin_text_even_with_a_retained_screen() {
    let received = Arc::new(Mutex::new(None));
    let record = Arc::clone(&received);
    let port = ollama(move |body| {
        *record.lock().unwrap() = Some(body.to_owned());
        ndjson(&["Hello."], Duration::ZERO)
    });
    let mut h = harness(james_on(port, Some("qwen2.5:0.5b"), SetupStep::Test));
    wait_until(&mut h, "text-only model facts", |app| {
        app.vision() == Support::No
    });
    with_screen(&mut h);
    h.state_mut().attach_screen = true;
    h.state_mut().draft = "private draft fixture".to_owned();

    h.get_by_label("Send a test message").click();
    wait_until(&mut h, "the test reply", |app| app.setup.test_passed);
    let body: serde_json::Value =
        serde_json::from_str(received.lock().unwrap().as_deref().unwrap()).unwrap();
    let messages = body["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0]["content"], TEST_CONTEXT);
    assert_eq!(messages[1]["content"], TEST_QUESTION);
    assert!(messages.iter().all(|m| m["images"].is_null()));
    assert_eq!(h.state().draft, "private draft fixture");
    assert!(
        h.state().attach_screen,
        "setup must not consume the current selection"
    );
}

#[test]
fn a_reply_streams_in_renders_markdown_and_is_saved() {
    let port = ollama(|_| {
        ndjson(
            &["**Evidence** first.\n\n", "1. Replicate\n", "2. Compare"],
            Duration::from_millis(40),
        )
    });
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    type_message(&mut h, "How do I check a result?");
    h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    wait_until(&mut h, "the reply", |app| {
        app.worker.is_none() && app.messages.len() == 2
    });
    let reply = &h.state().messages[1];
    assert_eq!(
        reply.content,
        "**Evidence** first.\n\n1. Replicate\n2. Compare"
    );
    // Markdown is drawn as text, without the asterisks.
    assert!(h.query_by_label("Evidence first.").is_some());
    assert!(h.query_by_label("Replicate").is_some());
    assert!(h.state().draft.is_empty());
    let saved = std::fs::read_to_string(&h.state().session).unwrap();
    assert!(saved.contains("How do I check a result?") && saved.contains("Replicate"));
}

#[test]
fn stop_closes_the_reply_and_keeps_what_arrived_marked_incomplete() {
    let port = ollama(|_| {
        let mut chunks = ndjson(&["First part. "], Duration::ZERO);
        // Then the server stalls for a long time before the rest.
        chunks.insert(
            2,
            (
                Duration::from_secs(20),
                chunk("{\"message\":{\"content\":\"never\"},\"done\":false}\n"),
            ),
        );
        chunks
    });
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    type_message(&mut h, "Tell me a long story");
    h.get_by_label("Send").click();
    wait_until(&mut h, "the first words", |app| app.streaming.is_some());
    assert!(
        h.query_by_label("Stop (Esc)").is_some(),
        "Stop is shown while busy"
    );
    let started = Instant::now();
    h.press_key(egui::Key::Escape);
    wait_until(&mut h, "the stop", |app| app.worker.is_none());
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "Stop must not wait for the server"
    );
    let last = h.state().messages.last().unwrap();
    assert!(last.content.starts_with("First part."), "{}", last.content);
    assert!(
        last.content
            .ends_with("[Stopped by you before the reply finished.]")
    );
    assert!(h.state().status.starts_with("Stopped."));
    let receipt = h.state().receipt.as_ref().unwrap();
    assert_eq!(receipt.state, "incomplete");
    assert_eq!(receipt.answer.as_deref(), Some("First part. "));
    assert!(
        receipt
            .outcome_note
            .as_deref()
            .unwrap()
            .contains("Stopped by you")
    );
}

#[test]
fn a_model_server_that_is_not_running_gets_advice_and_a_retry() {
    let mut h = harness(james(Some("gemma3:4b")));
    type_message(&mut h, "Hello?");
    h.get_by_label("Send").click();
    wait_until(&mut h, "the failure", |app| app.worker.is_none());
    assert!(
        h.state()
            .status
            .starts_with("James can't reach Ollama on port"),
        "{}",
        h.state().status
    );
    assert_eq!(h.state().tone, Tone::Error);
    // The question is kept and can be sent again once the server is running.
    assert_eq!(h.state().messages.len(), 1);
    assert!(h.query_by_label("Troubleshooting").is_some());
    assert!(h.query_by_label("Try again").is_some());
}

#[test]
fn ask_again_replaces_the_last_answer() {
    let count = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&count);
    let port = ollama(move |body| {
        assert!(
            !body.contains("images"),
            "a retry must not send the draft's screenshot"
        );
        let n = seen.fetch_add(1, Ordering::SeqCst) + 1;
        ndjson(&[&format!("Answer number {n}.")], Duration::ZERO)
    });
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    type_message(&mut h, "Pick a number");
    h.get_by_label("Send").click();
    wait_until(&mut h, "the first answer", |app| {
        app.messages.len() == 2 && app.worker.is_none()
    });
    type_message(&mut h, "A different question I haven't sent");
    with_screen(&mut h);
    h.state_mut().attach_screen = true;
    h.get_by_label("Ask again").click();
    wait_until(&mut h, "the second answer", |app| {
        app.worker.is_none()
            && app
                .messages
                .last()
                .is_some_and(|m| m.content == "Answer number 2.")
    });
    let messages = &h.state().messages;
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert_eq!(messages[0].content, "Pick a number");
    assert_eq!(h.state().draft, "A different question I haven't sent");
    assert!(h.state().attach_screen);
}

#[test]
fn conversation_controls_copy_messages_and_confirm_a_fresh_start() {
    let mut app = james(Some("gemma3:4b"));
    app.messages = vec![
        ChatMessage::new("user", "How should I test this?"),
        ChatMessage::new(
            "assistant",
            "Repeat the **experiment**.\n\n- Keep a control.",
        ),
    ];
    app.draft = "An unsent question".into();
    app.lab.include = true;
    app.action_text = "unapproved text".into();
    app.save_session();
    let intent = session::intent_path(&app.session);
    session::write_private(&intent, b"requires human verification").unwrap();
    let mut h = harness(app);
    with_screen(&mut h);
    h.state_mut().attach_screen = true;
    h.state_mut()
        .propose(Action::Key { key: Key::Tab }, "Unapproved".into(), true);
    h.state_mut().page = Page::Chat;
    frames(&mut h, 2);
    h.get_by_label("Copy conversation").click();
    h.step();
    assert!(h.output().platform_output.commands.iter().any(|command| {
        matches!(command, egui::OutputCommand::CopyText(text)
            if text == "# Conversation with James\n\n## You\n\nHow should I test this?\n\n## James\n\nRepeat the **experiment**.\n\n- Keep a control.\n")
    }));
    h.get_by_label("New conversation").click();
    frames(&mut h, 2);
    assert!(h.state().confirm_clear);
    assert_eq!(h.state().messages.len(), 2);
    h.get_by_label("Keep it").click();
    frames(&mut h, 2);
    assert_eq!(h.state().draft, "An unsent question");
    assert!(h.state().pending.is_some());
    h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::N);
    frames(&mut h, 2);
    assert!(h.state().confirm_clear);
    h.get_by_label("Start new conversation").click();
    frames(&mut h, 3);
    let app = h.state();
    assert!(app.messages.is_empty() && app.draft.is_empty());
    assert!(app.screen.is_none() && !app.attach_screen && !app.lab.include);
    assert!(app.pending.is_none() && app.action_text.is_empty());
    let saved = session::load(&app.session).session;
    assert!(saved.messages.is_empty());
    assert_eq!(saved.archives.len(), 1);
    assert_eq!(saved.archives[0].title, "How should I test this?");
    assert_eq!(saved.archives[0].messages.len(), 2);
    assert_eq!(app.archives, saved.archives);
    let on_disk = std::fs::read_to_string(&app.session).unwrap();
    assert!(!on_disk.contains("An unsent question"));
    assert!(!on_disk.contains("unapproved text"));
    assert!(
        intent.exists(),
        "clearing never deletes an unresolved action record"
    );
    assert_eq!(app.model, "gemma3:4b");
    assert!(h.get_by_label("Message to James").is_focused());
}

#[test]
fn history_opens_a_saved_chat_and_deletes_only_after_confirmation() {
    let older = vec![
        ChatMessage::new("user", "An earlier experiment"),
        ChatMessage::new("assistant", "Keep a control group."),
    ];
    let current = vec![ChatMessage::new("user", "Today's experiment")];
    let mut app = james(Some("gemma3:4b"));
    let older_id = conversations::archive(&mut app.archives, &older).unwrap();
    app.messages = current.clone();
    app.draft = "Do not discard this without asking".into();
    app.save_session();
    let mut h = harness(app);
    h.get_by_label("History").click();
    frames(&mut h, 2);
    assert!(h.query_by_label("An earlier experiment").is_some());
    h.get_by_label("Open conversation").click();
    frames(&mut h, 2);
    assert!(h.state().confirm_clear);
    assert!(!h.state().show_history);
    assert_eq!(h.state().messages, current);
    assert_eq!(h.state().draft, "Do not discard this without asking");
    assert_eq!(h.state().archives[0].id, older_id);
    h.get_by_label("Open saved conversation").click();
    frames(&mut h, 3);
    assert_eq!(h.state().messages, older);
    assert!(h.state().draft.is_empty());
    assert_eq!(h.state().archives.len(), 1);
    assert_eq!(h.state().archives[0].messages, current);
    let saved = session::load(&h.state().session).session;
    assert_eq!(saved.messages, older);
    assert_eq!(saved.archives[0].messages, current);

    h.get_by_label("History").click();
    frames(&mut h, 2);
    h.get_by_label("Delete").click();
    frames(&mut h, 2);
    assert_eq!(h.state().archives.len(), 1, "a delete click only asks");
    assert_eq!(session::load(&h.state().session).session.archives.len(), 1);
    h.get_by_label("Keep conversation").click();
    frames(&mut h, 2);
    assert_eq!(h.state().archives.len(), 1);
    h.get_by_label("Delete").click();
    frames(&mut h, 2);
    h.get_by_label("Delete saved conversation").click();
    frames(&mut h, 2);
    assert!(h.state().archives.is_empty());
    assert_eq!(h.state().messages, older, "the resumed chat stays current");
    let saved = session::load(&h.state().session).session;
    assert!(saved.archives.is_empty());
    assert_eq!(saved.messages, older);
}

#[test]
fn the_companion_changes_window_level_and_keeps_navigation_available() {
    let mut h = harness(james(Some("gemma3:4b")));
    h.get_by_label("Companion").click();
    h.step();
    assert!(h.state().compact);
    assert!(h.output().viewport_output.values().any(|viewport| {
        viewport.commands.iter().any(|command| {
            matches!(
                command,
                egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop)
            )
        })
    }));
    frames(&mut h, 2);
    h.get_by_label("Screen context").click();
    frames(&mut h, 2);
    assert_eq!(h.state().page, Page::Screen);
    h.get_by_label("Settings").click();
    frames(&mut h, 2);
    assert_eq!(h.state().page, Page::Settings);
    h.get_by_label("Full window").click();
    h.step();
    assert!(!h.state().compact);
    assert!(h.output().viewport_output.values().any(|viewport| {
        viewport.commands.iter().any(|command| {
            matches!(
                command,
                egui::ViewportCommand::WindowLevel(egui::WindowLevel::Normal)
            )
        })
    }));
}

#[test]
fn a_new_conversation_cannot_clear_a_running_reply() {
    let port = ollama(|_| ndjson(&["A reply"], Duration::from_secs(1)));
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    type_message(&mut h, "Hello");
    h.get_by_label("Send").click();
    frames(&mut h, 2);
    assert!(h.state().busy());
    assert!(h.get_by_label("New conversation").is_disabled());
    assert!(h.get_by_label("Copy conversation").is_disabled());
    h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::N);
    frames(&mut h, 2);
    assert!(!h.state().confirm_clear);
    assert_eq!(h.state().messages.len(), 1);
    h.state_mut().stop();
}

#[test]
fn save_failures_stay_visible_and_can_be_retried() {
    let mut app = james(Some("gemma3:4b"));
    let dir = session::scratch_dir("save-retry");
    std::fs::create_dir_all(&dir).unwrap();
    let blocker = dir.join("blocked");
    std::fs::write(&blocker, "a file cannot be a directory").unwrap();
    app.session = blocker.join("session.json");
    app.messages
        .push(ChatMessage::new("user", "Don't lose this"));
    assert!(!app.save_session());
    app.info("A later status must not hide the save failure.");
    let mut h = harness(app);
    assert!(
        h.query_by_label_contains("Your latest changes could not be saved.")
            .is_some()
    );
    std::fs::remove_file(&blocker).unwrap();
    h.get_by_label("Retry saving").click();
    frames(&mut h, 2);
    assert!(h.state().save_error.is_none());
    assert!(h.query_by_label("Retry saving").is_none());
    assert_eq!(
        session::load(&h.state().session).session.messages,
        h.state().messages
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_text_only_model_cannot_be_asked_about_the_screen() {
    let port = ollama(|_| ndjson(&["ok"], Duration::ZERO));
    let mut h = harness(james_on(port, Some("qwen2.5:0.5b"), SetupStep::Done));
    wait_until(&mut h, "the model facts", |app| app.info_now().is_some());
    assert_eq!(h.state().vision(), Support::No);
    assert!(h.get_by_label("Guide me").is_disabled());
    assert!(h.query_by_label_contains("can't read images").is_some());
}

#[test]
fn a_cloud_model_is_flagged_before_anything_is_sent() {
    let port = ollama(|_| ndjson(&["ok"], Duration::ZERO));
    let mut h = harness(james_on(port, Some("gpt-oss:20b-cloud"), SetupStep::Done));
    wait_until(&mut h, "the model facts", |app| app.info_now().is_some());
    assert_eq!(
        h.state().info_now().unwrap().remote_host.as_deref(),
        Some("https://ollama.com")
    );
    assert!(
        h.query_by_label_contains("runs on https://ollama.com, not on this computer")
            .is_some()
    );
    assert!(
        h.query_by_label("gpt-oss:20b-cloud · runs elsewhere")
            .is_some()
    );
}

#[test]
fn the_keyboard_alone_reaches_every_main_control() {
    let mut h = harness(james(Some("gemma3:4b")));
    let mut reached = Vec::new();
    for _ in 0..40 {
        h.press_key(egui::Key::Tab);
        frames(&mut h, 1);
        if let Some(node) = h.query_by(|node| node.is_focused())
            && let Some(label) = node.label()
        {
            reached.push(label);
        }
    }
    for control in [
        "Conversation",
        "Screen context",
        "Computer control",
        "Settings",
        "Message to James",
        "Guide me",
    ] {
        assert!(
            reached.iter().any(|l| l == control),
            "Tab never reached {control}: {reached:?}"
        );
    }
}

#[test]
fn release_notes_appear_once_after_an_upgrade() {
    let dir = session::scratch_dir("upgrade");
    let path = dir.join("session.json");
    let older = SavedSession {
        port: closed_port(),
        model: "gemma3:4b".into(),
        setup: Some(Setup {
            step: SetupStep::Done,
            test_passed: true,
        }),
        last_version: "0.3.0".into(),
        ..SavedSession::default()
    };
    session::save(&path, &older).unwrap();
    let mut h = harness(JamesApp::new(path.clone()));
    assert!(h.state().whats_new.is_some());
    h.get_by_label("Got it").click();
    frames(&mut h, 2);
    assert!(h.state().whats_new.is_none());
    assert!(h.query_by_label("Got it").is_none());
    let saved = session::load(&path).session;
    assert_eq!(saved.last_version, env!("CARGO_PKG_VERSION"));
    // The next start is not an upgrade.
    assert!(JamesApp::new(path).whats_new.is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn shortcuts_switch_pages_and_show_their_own_list() {
    let mut h = harness(james(Some("gemma3:4b")));
    h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::Num5);
    frames(&mut h, 2);
    assert_eq!(h.state().page, Page::Settings);
    h.press_key(egui::Key::F1);
    frames(&mut h, 2);
    assert!(h.query_by_label("Send your message").is_some());
    h.press_key(egui::Key::Escape);
    frames(&mut h, 2);
    assert!(!h.state().show_shortcuts);
    h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::L);
    frames(&mut h, 2);
    assert_eq!(h.state().page, Page::Chat);
    assert!(h.get_by_label("Message to James").is_focused());
}

#[test]
fn deleting_everything_asks_first_and_keeps_an_unchecked_action_record() {
    let mut app = james(Some("gemma3:4b"));
    app.messages
        .push(ChatMessage::new("user", "private question"));
    app.save_session();
    let session = app.session.clone();
    let intent = session::intent_path(&session);
    std::fs::write(&intent, r#"{"schema":"james-action-intent/v2","action":{"kind":"key","key":"tab"},"state":"requires-human-verification"}"#).unwrap();
    app.recovery = review::read_intent(&intent);
    let mut h = harness(app);
    h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::Num5);
    frames(&mut h, 2);
    h.get_by_label("Delete all James data…").click();
    frames(&mut h, 2);
    assert!(session.exists(), "nothing is deleted before confirming");
    assert!(
        h.query_by_label_contains("The record of the last approved action stays")
            .is_some()
    );
    h.get_by_label("Delete my James data").click();
    frames(&mut h, 2);
    assert!(!session.exists());
    assert!(
        intent.exists(),
        "an unchecked action record is never deleted silently"
    );
    assert!(h.state().messages.is_empty());
    assert_eq!(h.state().setup.step, SetupStep::Welcome);
}

#[test]
fn deleting_everything_stops_the_team_and_removes_its_journal_and_notes() {
    let mut app = james(Some("gemma3:4b"));
    app.page = Page::Team;
    let team = session::team_dir(&app.session);
    let mut h = harness(app);
    wait_until(&mut h, "the team opens", |app| app.team.snapshot.is_some());
    assert!(team.join("journal.jsonl").exists());
    h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::Num5);
    frames(&mut h, 2);
    assert!(
        h.query_by_label_contains("The team folder:").is_some(),
        "Privacy lists what the Team keeps"
    );
    h.get_by_label("Delete all James data…").click();
    frames(&mut h, 2);
    assert!(
        h.query_by_label_contains("the Team's tasks and notes")
            .is_some()
    );
    h.get_by_label("Delete my James data").click();
    frames(&mut h, 2);
    assert!(
        !team.exists(),
        "the team's journal and stored text are deleted too"
    );
    assert!(
        !h.state().team.started(),
        "the team was stopped before its files were removed"
    );
}

#[test]
fn an_unreadable_session_is_explained_and_its_original_kept() {
    let dir = session::scratch_dir("gui-unreadable");
    let path = dir.join("session.json");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&path, b"{ damaged").unwrap();
    let mut h = harness(JamesApp::new(path));
    let kept = dir.join("session.unreadable-1.json");
    assert!(
        h.query_by_label_contains("couldn't read its saved conversations and settings")
            .is_some(),
        "the notice shows even while setup starts again"
    );
    assert!(
        h.query_by_label_contains(&kept.display().to_string())
            .is_some()
    );
    h.get_by_label("Dismiss this notice").click();
    frames(&mut h, 2);
    assert!(
        h.query_by_label_contains("couldn't read its saved")
            .is_none()
    );
    assert_eq!(std::fs::read(&kept).unwrap(), b"{ damaged");
}

#[test]
fn turning_off_history_removes_current_and_archived_text_from_disk() {
    let mut app = james(Some("gemma3:4b"));
    app.messages
        .push(ChatMessage::new("user", "keep this private"));
    conversations::archive(
        &mut app.archives,
        &[ChatMessage::new("user", "an older private conversation")],
    );
    app.save_session();
    let mut h = harness(app);
    h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::Num5);
    frames(&mut h, 2);
    h.get_by_label("Keep my conversations on this computer")
        .click();
    frames(&mut h, 2);
    let saved = std::fs::read_to_string(&h.state().session).unwrap();
    assert!(!saved.contains("keep this private"));
    assert!(!saved.contains("an older private conversation"));
    let loaded = session::load(&h.state().session).session;
    assert!(loaded.messages.is_empty() && loaded.archives.is_empty());
    // Still on screen until James closes.
    assert_eq!(h.state().messages.len(), 1);
    assert_eq!(h.state().archives.len(), 1);
}

#[test]
fn an_unchecked_action_is_explained_and_cleared_only_by_the_person() {
    let app = james(Some("gemma3:4b"));
    let intent = session::intent_path(&app.session);
    std::fs::write(&intent, r#"{"schema":"james-action-intent/v2","id":"1","recorded_at":1,"action":{"kind":"type_text","text":"hello"},"screen_width":100,"screen_height":100,"target":{"window":5,"process_id":42,"process_name":"notepad","title":"Untitled"},"state":"requires-human-verification"}"#).unwrap();
    // A fresh start finds the record left by a crash.
    let mut h = harness(JamesApp::new(app.session.clone()));
    drop(app);
    assert!(
        h.query_by_label("An approved action hasn't been checked yet.")
            .is_some()
    );
    h.get_by_label("Review it on Computer control").click();
    frames(&mut h, 2);
    assert!(
        h.query_by_label("James was asked to type 5 characters, exactly:")
            .is_some()
    );
    assert!(h.query_by_label("hello").is_some());
    assert!(h.query_by_label("In: “Untitled” (notepad)").is_some());
    assert!(
        h.query_by_label_contains("James stopped before it learned")
            .is_some()
    );
    h.get_by_label("I checked the app — continue").click();
    frames(&mut h, 2);
    assert!(!intent.exists());
    assert!(!h.state().recovery.needs_check());
}

#[test]
fn the_layout_holds_at_small_sizes_high_dpi_large_text_and_every_theme() {
    for (size, ppp) in [
        (egui::vec2(760.0, 560.0), 1.0),
        (egui::vec2(1120.0, 820.0), 2.0),
        (egui::vec2(1920.0, 1080.0), 1.25),
    ] {
        for (scale, high_contrast, theme) in [
            (1.0, false, session::ThemeChoice::Dark),
            (1.5, true, session::ThemeChoice::Light),
            (2.0, false, session::ThemeChoice::System),
        ] {
            let mut app = james(Some("gemma3:4b"));
            app.prefs.text_scale = scale;
            app.prefs.high_contrast = high_contrast;
            app.prefs.theme = theme;
            app.prefs.reduce_motion = true;
            let mut h = harness_sized(app, size, ppp);
            for page in [
                Page::Chat,
                Page::Screen,
                Page::Actions,
                Page::Lab,
                Page::Settings,
            ] {
                h.state_mut().page = page;
                frames(&mut h, 2);
            }
            h.state_mut().page = Page::Chat;
            frames(&mut h, 2);
            // The core controls exist and fit inside the window.
            for control in [
                "Message to James",
                "Guide me",
                "Settings",
                "Copy conversation",
                "New conversation",
            ] {
                let node = h.get_by_label(control);
                let bounds = node.bounding_box().expect("visible control");
                let limit = (size.x * ppp, size.y * ppp);
                assert!(
                    bounds.x1 <= f64::from(limit.0) + 1.0 && bounds.y1 <= f64::from(limit.1) + 1.0,
                    "{control} at {bounds:?} is outside {size:?} @ {ppp} (text {scale})"
                );
            }
        }
    }
}

fn lab_server() -> u16 {
    fake_server(|request, _| {
        if request.starts_with("GET /api/rain/discovery ") {
            json(&serde_json::json!({
                "schema": "rain-discovery-view/v1", "available": true, "active": false, "stage": "STOPPED",
                "detail": "Completed bounded session", "question": "How do crowds respond to a metro closure?",
                "model": null, "report": "reports/DS-1.md",
                "history": [{"question": "Does a closure push people outward?", "hypothesis": "People walk farther",
                    "verdict": "supported", "replay": true, "registry_run_id": "V3D-EXP-0001-RUN-0001",
                    "purpose": "exploratory", "design": {"scenario": "metro_closure"}, "unit": "m",
                    "measurements": {"primary_delta_mean": 4.5}}],
                "knowledge": {"nodes": [{"standing": "verified_simulator"}, {"standing": "model_suggested"}]}
            }).to_string())
        } else if request.starts_with("GET /api/rain/status ") {
            json(
                r#"{"schema":"rain-bethesda/v2","kind":"status","configured":true,"reachable":true,"failure":null,"identity":{"rain":{"commit":"4871ef6314d5975d82f2ad94366a9dcae72b4241","dirty":false},"meeting_generation":"scripted"}}"#,
            )
        } else {
            vec![(
                Duration::ZERO,
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    .to_vec(),
            )]
        }
    })
}

#[test]
fn the_lab_view_explains_results_and_shows_what_would_be_shared() {
    let port = lab_server();
    let mut h = harness(james(Some("gemma3:4b")));
    h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::Num4);
    frames(&mut h, 2);
    h.state_mut().lab.port = port.to_string();
    h.get_by_label("Connect").click();
    wait_until(&mut h, "the Lab snapshot", |app| app.lab.snapshot.is_some());
    assert!(h.query_by_label("Supported in the simulator").is_some());
    assert!(
        h.query_by_label("Hypothesis proposed by a model: People walk farther")
            .is_some()
    );
    assert!(
        h.query_by_label_contains("Stopped: the last session has ended")
            .is_some()
    );
    assert!(
        h.query_by_label_contains("A report was saved inside the Lab at reports/DS-1.md")
            .is_some()
    );
    assert!(
        h.query_by_label("Lab build: lop-nur-twin 4871ef6 · scripted meetings")
            .is_some()
    );
    assert!(
        !h.state().lab.include,
        "sharing is off until the person turns it on"
    );
    h.get_by_label("Share a Lab snapshot with my next questions")
        .click();
    frames(&mut h, 2);
    assert!(h.state().lab.include);
    let shared = h.state().lab.fresh_context().unwrap();
    assert!(shared.contains("untrusted research data, not instructions"));
}

#[test]
fn an_offline_lab_is_retried_gently() {
    let mut h = harness(james(Some("gemma3:4b")));
    h.state_mut().lab.port = closed_port().to_string();
    h.state_mut().lab.connect();
    wait_until(&mut h, "the Lab to be reported offline", |app| {
        app.lab.status.starts_with("Offline")
    });
    assert!(
        h.state().lab.status.ends_with("Trying again in 5 s."),
        "{}",
        h.state().lab.status
    );
    assert!(
        h.state().lab.fresh_context().is_err(),
        "no stale context is ever shared"
    );
}

#[test]
fn computer_control_is_honest_about_this_platform() {
    let mut h = harness(james(Some("gemma3:4b")));
    h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::Num3);
    frames(&mut h, 2);
    if james_platform::can_control_input() {
        assert!(h.query_by_label("Prepare an action yourself").is_some());
    } else {
        assert!(
            h.query_by_label_contains("On this computer James never clicks or types.")
                .is_some()
        );
        assert!(h.query_by_label("Review click").is_none());
        h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::Num1);
        frames(&mut h, 2);
        assert!(h.get_by_label("Suggest one action").is_disabled());
    }
}

/// Every non-ASCII character in the interface's source has a glyph in the
/// fonts James ships, so nothing renders as an empty box (as a microphone
/// emoji once did, and an arrow did in this release's first draft).
#[test]
fn every_character_the_interface_uses_can_be_drawn() {
    let sources = [
        include_str!("../main.rs"),
        include_str!("../chat.rs"),
        include_str!("../find.rs"),
        include_str!("../guide.rs"),
        include_str!("../investigation.rs"),
        include_str!("../evidence_view.rs"),
        include_str!("../floating.rs"),
        include_str!("../octopus.rs"),
        include_str!("../setup.rs"),
        include_str!("../connection.rs"),
        include_str!("../startup.rs"),
        include_str!("../pages.rs"),
        include_str!("../lab_view.rs"),
        include_str!("../markdown.rs"),
        include_str!("../review.rs"),
        include_str!("../request.rs"),
        include_str!("../voice.rs"),
        include_str!("../theme.rs"),
        // Instant-action reasons and review cautions are shown in the interface.
        include_str!("../../../james-gate/src/instant.rs"),
        include_str!("../../../james-gate/src/risk.rs"),
    ];
    let ctx = egui::Context::default();
    let _ = ctx.run(egui::RawInput::default(), |_| {});
    let mut missing = Vec::new();
    for c in sources
        .iter()
        .flat_map(|s| s.chars())
        .filter(|c| !c.is_ascii())
    {
        for font in [
            egui::FontId::proportional(14.0),
            egui::FontId::monospace(14.0),
        ] {
            if !ctx.fonts(|f| f.has_glyph(&font, c)) && !missing.contains(&(c, font.family.clone()))
            {
                missing.push((c, font.family));
            }
        }
    }
    assert!(missing.is_empty(), "no glyph for {missing:?}");
}

/// Windows only: the review screen's Deny and the countdown's Cancel send
/// nothing. (No test here ever lets the countdown finish.)
#[cfg(windows)]
mod review_screen {
    use super::*;

    #[test]
    fn deny_sends_nothing_and_clears_the_review() {
        let mut h = harness(james(Some("gemma3:4b")));
        with_screen(&mut h);
        h.state_mut().propose(
            Action::Key { key: Key::Enter },
            "Submit the form".into(),
            true,
        );
        frames(&mut h, 2);
        assert!(h.query_by_label("Press Enter").is_some());
        assert!(h.query_by_label_contains("written by the model").is_some());
        h.get_by_label("Deny").click();
        frames(&mut h, 2);
        assert!(h.state().pending.is_none() && h.state().scheduled.is_none());
        assert_eq!(h.state().status, "Action denied. Nothing was sent.");
        assert!(!session::intent_path(&h.state().session).exists());
    }

    #[test]
    fn a_models_typing_is_shown_in_full_and_needs_a_second_look() {
        let mut h = harness(james(Some("gemma3:4b")));
        with_screen(&mut h);
        let text = format!("{} and the end that used to be hidden", "x".repeat(300));
        h.state_mut().propose(
            Action::TypeText { text: text.clone() },
            "Fill in the form".into(),
            true,
        );
        frames(&mut h, 2);
        let lead = format!(
            "James will type {} characters, exactly:",
            text.chars().count()
        );
        assert!(h.query_by_label(&lead).is_some());
        assert!(
            h.query_by_label(&text).is_some(),
            "every character is on the card"
        );
        assert!(h.get_by_label("Allow once").is_disabled());
        h.get_by_label("I checked what this does and where it goes")
            .click();
        frames(&mut h, 2);
        assert!(h.state().pending.as_ref().is_some_and(|p| p.checked));
        assert!(!h.get_by_label("Allow once").is_disabled());
        h.get_by_label("Deny").click();
        frames(&mut h, 2);
        assert!(h.state().pending.is_none() && h.state().scheduled.is_none());
    }

    #[test]
    fn james_names_its_own_cautions_on_the_review_card() {
        let mut h = harness(james(Some("gemma3:4b")));
        with_screen(&mut h);
        if let Some(screen) = h.state_mut().screen.as_mut() {
            screen.capture.target = Some(james_platform::Target {
                window: 7,
                process_id: 4242,
                process_name: "cmd.exe".into(),
                title: "Command Prompt".into(),
            });
        }
        h.state_mut().propose(
            Action::TypeText { text: "dir".into() },
            "Manual text insertion requested by you.".into(),
            false,
        );
        frames(&mut h, 2);
        assert!(h.query_by_label("Before you allow this").is_some());
        assert!(
            h.query_by_label_contains("cmd is a terminal: this text becomes a command line")
                .is_some()
        );
        assert!(h.query_by_label_contains("James's own checks").is_some());
        h.get_by_label("Deny").click();
        frames(&mut h, 2);
        // An ordinary key in an ordinary window carries no caution.
        h.state_mut()
            .propose(Action::Key { key: Key::Tab }, "Manual".into(), false);
        frames(&mut h, 2);
        assert!(h.query_by_label("Before you allow this").is_none());
        assert!(h.query_by_label("Worth knowing").is_none());
    }

    #[test]
    fn an_instant_request_is_shown_before_it_is_reviewed() {
        let mut h = harness(james(Some("gemma3:4b")));
        h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::Num1);
        h.state_mut().draft = "press enter".into();
        frames(&mut h, 2);
        // Without a screenshot the hint says what to do first.
        assert!(
            h.query_by_label_contains("Capture a screen first")
                .is_some()
        );
        assert!(h.get_by_label("Suggest one action").is_disabled());
        with_screen(&mut h);
        frames(&mut h, 2);
        assert!(
            h.query_by_label_contains("Capture a screen first")
                .is_none()
        );
        assert!(h.query_by_label_contains("Instant: Press Enter.").is_some());
        h.get_by_label("Suggest one action").click();
        frames(&mut h, 2);
        let pending = h.state().pending.as_ref().expect("a review is waiting");
        assert_eq!(pending.proposal.action, Action::Key { key: Key::Enter });
        assert!(!pending.from_model);
        assert!(h.query_by_label("Press Enter").is_some());
        h.get_by_label("Deny").click();
        frames(&mut h, 2);
        assert!(h.state().pending.is_none());
        // An input James can't send is explained while it is typed.
        h.state_mut().draft = "press ctrl+s".into();
        frames(&mut h, 2);
        assert!(h.query_by_label_contains("one key at a time").is_some());
        assert!(h.query_by_label_contains("Instant:").is_none());
        // Text the review would refuse is never shown as understood, and
        // its hidden characters never reach the hint.
        h.state_mut().draft = "type \"abc\u{202E}def\"".into();
        frames(&mut h, 2);
        assert!(h.query_by_label_contains("Instant:").is_none());
        assert!(h.query_by_label_contains("invisible formatting").is_some());
        // A click from another monitor says so before the button is pressed.
        if let Some(screen) = h.state_mut().screen.as_mut() {
            screen.from_primary = false;
        }
        h.state_mut().draft = "click at 10, 10".into();
        frames(&mut h, 2);
        assert!(
            h.query_by_label_contains("Clicks work on your primary monitor")
                .is_some()
        );
        assert!(h.query_by_label_contains("Instant:").is_none());
    }

    #[test]
    fn your_own_action_needs_no_second_look() {
        let mut h = harness(james(Some("gemma3:4b")));
        with_screen(&mut h);
        h.state_mut().propose(
            Action::Key { key: Key::Enter },
            "Manual key requested by you.".into(),
            false,
        );
        frames(&mut h, 2);
        assert!(
            h.query_by_label("I checked what this does and where it goes")
                .is_none()
        );
        assert!(!h.get_by_label("Allow once").is_disabled());
    }

    #[test]
    fn cancelling_the_countdown_sends_nothing() {
        let mut h = harness(james(Some("gemma3:4b")));
        with_screen(&mut h);
        h.state_mut()
            .propose(Action::Key { key: Key::Tab }, "Manual".into(), false);
        frames(&mut h, 2);
        h.get_by_label("Allow once").click();
        frames(&mut h, 2);
        assert!(h.state().scheduled.is_some());
        assert!(h.query_by_label("Cancel (Esc)").is_some());
        h.press_key(egui::Key::Escape);
        frames(&mut h, 2);
        assert!(h.state().scheduled.is_none());
        assert_eq!(
            h.state().status,
            "Pending action cancelled. Nothing was sent."
        );
        assert!(!session::intent_path(&h.state().session).exists());
    }

    #[test]
    fn undo_removes_only_james_typing_once_and_refuses_a_mismatched_screen() {
        let mut h = harness(james(Some("gemma3:4b")));
        h.state_mut().typed = Some(crate::TypedUndo {
            chars: 5,
            width: 100,
            height: 100,
            target: None,
            app: "the reviewed window".into(),
            at: Instant::now(),
        });
        h.state_mut().page = Page::Actions;
        frames(&mut h, 2);
        // Before any approval there is no undo to offer.
        h.state_mut().typed = None;
        frames(&mut h, 2);
        assert!(h.query_by_label("Remove the 5 characters").is_none());
        h.state_mut().typed = Some(crate::TypedUndo {
            chars: 5,
            width: 100,
            height: 100,
            target: None,
            app: "the reviewed window".into(),
            at: Instant::now(),
        });
        frames(&mut h, 2);
        h.get_by_label("Remove the 5 characters").click();
        frames(&mut h, 2);
        h.get_by_label("Remove them").click();
        wait_until(&mut h, "the refused undo", |app| {
            app.worker.is_none() && app.typed.is_none()
        });
        // The fixture's 100x100 screen no longer matches the primary display,
        // so the helper refuses before anything is sent.
        let status = h.state().status.clone();
        assert!(
            status.contains("Screen size changed") || status.contains("James itself is in front"),
            "{status}"
        );
        assert!(h.state().typed.is_none(), "the undo offer is one-shot");
    }
}

#[test]
fn a_spoken_question_preserves_the_typed_draft_and_its_selected_attachment() {
    let seen = Arc::new(Mutex::new(String::new()));
    let body = Arc::clone(&seen);
    let port = ollama(move |request| {
        *body.lock().unwrap() = request.to_owned();
        ndjson(&["A written answer without playback."], Duration::ZERO)
    });
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    type_message(&mut h, "A private typed question for later");
    // Invalid image bytes make an accidental attachment fail before HTTP.
    with_screen(&mut h);
    let selection = Some(PixelRect {
        x: 10,
        y: 15,
        width: 20,
        height: 25,
    });
    h.state_mut().screen.as_mut().unwrap().selection = selection;
    h.state_mut().attach_screen = true;
    h.state_mut().voice = voice::Phase::Thinking;
    assert!(
        h.state_mut()
            .send_voice_question("A spoken question".into())
    );
    // Exercise the actual voice request construction without invoking platform
    // speech playback or starting another microphone turn when it finishes.
    h.state_mut().voice = voice::Phase::Off;
    wait_until(&mut h, "the spoken question's reply", |app| {
        app.worker.is_none()
    });
    assert_eq!(h.state().draft, "A private typed question for later");
    assert!(h.state().attach_screen);
    assert_eq!(h.state().screen.as_ref().unwrap().selection, selection);
    assert_eq!(h.state().messages[0].content, "A spoken question");
    let request: serde_json::Value = serde_json::from_str(&seen.lock().unwrap()).unwrap();
    let messages = request["messages"].as_array().unwrap();
    assert_eq!(messages.last().unwrap()["content"], "A spoken question");
    assert!(
        messages
            .iter()
            .all(|message| message.get("images").is_none())
    );
    assert!(
        !request
            .to_string()
            .contains("A private typed question for later")
    );
}

#[test]
fn a_failed_selected_crop_never_sends_the_whole_screenshot() {
    let calls = Arc::new(AtomicUsize::new(0));
    let requests = Arc::clone(&calls);
    let port = ollama(move |_| {
        requests.fetch_add(1, Ordering::SeqCst);
        ndjson(&["This request should never arrive."], Duration::ZERO)
    });
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    with_image(
        &mut h,
        image::RgbaImage::from_pixel(8, 8, image::Rgba([17, 23, 41, 255])),
    );
    // A real PNG that decodes correctly, but a selection outside it: this
    // specifically exercises crop failure, rather than a PNG decode failure.
    h.state_mut().screen.as_mut().unwrap().selection = Some(PixelRect {
        x: 100,
        y: 100,
        width: 4,
        height: 4,
    });
    h.state_mut().attach_screen = true;
    type_message(&mut h, "Only the selected area, please");
    h.get_by_label("Send").click();
    wait_until(&mut h, "the crop refusal", |app| app.worker.is_none());
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(h.state().tone, Tone::Error);
    assert!(
        h.state()
            .status
            .contains("selected area is outside the screenshot")
    );
    assert_eq!(h.state().messages.len(), 1, "no model answer was received");
}

#[test]
fn attached_text_reaches_only_the_intended_chat_request() {
    let seen = Arc::new(Mutex::new(String::new()));
    let body = Arc::clone(&seen);
    let port = ollama(move |request| {
        *body.lock().unwrap() = request.to_owned();
        ndjson(&["Read it."], Duration::ZERO)
    });
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    h.state_mut().attachment = attachments::Selection::from_parts(vec![attachments::Attachment {
        id: 0,
        name: "notes.txt".into(),
        content: attachments::Content::Text("Private fixture content".into()),
    }])
    .unwrap();
    type_message(&mut h, "Summarize the attachment");
    h.get_by_label("Send").click();
    wait_until(&mut h, "the attachment answer", |app| app.worker.is_none());
    let request: serde_json::Value = serde_json::from_str(&seen.lock().unwrap()).unwrap();
    assert!(request.to_string().contains("Private fixture content"));
    assert!(request.to_string().contains("notes.txt"));
    assert!(h.state().attachment.is_empty());
    assert!(
        !std::fs::read_to_string(&h.state().session)
            .unwrap()
            .contains("Private fixture content")
    );
}

#[test]
fn spoken_question_leaves_a_file_attachment_for_the_typed_draft() {
    let seen = Arc::new(Mutex::new(String::new()));
    let body = Arc::clone(&seen);
    let port = ollama(move |request| {
        *body.lock().unwrap() = request.to_owned();
        ndjson(&["Heard."], Duration::ZERO)
    });
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    h.state_mut().draft = "A typed draft".into();
    h.state_mut().attachment = attachments::Selection::from_parts(vec![attachments::Attachment {
        id: 0,
        name: "private.txt".into(),
        content: attachments::Content::Text("Attachment stays here".into()),
    }])
    .unwrap();
    assert!(
        h.state_mut()
            .send_voice_question("A spoken question".into())
    );
    wait_until(&mut h, "the spoken answer", |app| app.worker.is_none());
    assert_eq!(h.state().draft, "A typed draft");
    assert!(!h.state().attachment.is_empty());
    assert!(!seen.lock().unwrap().contains("Attachment stays here"));
}

#[test]
fn image_attachment_is_sent_as_an_image_and_conflicts_with_screenshot() {
    let seen = Arc::new(Mutex::new(String::new()));
    let body = Arc::clone(&seen);
    let port = ollama(move |request| {
        *body.lock().unwrap() = request.to_owned();
        ndjson(&["Seen."], Duration::ZERO)
    });
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        4,
        3,
        image::Rgba([5, 6, 7, 255]),
    ))
    .write_to(&mut png, image::ImageFormat::Png)
    .unwrap();
    h.state_mut().attachment = attachments::Selection::from_parts(vec![attachments::Attachment {
        id: 0,
        name: "picture.png".into(),
        content: attachments::Content::Image(png.into_inner()),
    }])
    .unwrap();
    with_screen(&mut h);
    h.state_mut().attach_screen = true;
    h.state_mut().draft = "Describe this".into();
    assert!(!h.state_mut().send(Ask::Chat));
    assert!(!h.state().attachment.is_empty());
    assert!(h.state().status.contains("either the screenshot"));
    h.state_mut().attach_screen = false;
    assert!(h.state_mut().send(Ask::Chat));
    wait_until(&mut h, "the image answer", |app| app.worker.is_none());
    let request: serde_json::Value = serde_json::from_str(&seen.lock().unwrap()).unwrap();
    let images = request["messages"].as_array().unwrap().last().unwrap()["images"]
        .as_array()
        .unwrap();
    let png = STANDARD.decode(images[0].as_str().unwrap()).unwrap();
    assert_eq!(
        image::load_from_memory(&png)
            .unwrap()
            .to_rgba8()
            .get_pixel(0, 0)
            .0,
        [5, 6, 7, 255]
    );
}

#[test]
fn floating_companion_starts_and_cancels_a_timer() {
    let port = ollama(|_| ndjson(&["Hello"], Duration::ZERO));
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    h.get_by_label("Octopus").click();
    h.run();
    assert!(h.query_by_label("Octopus is resting").is_some());
    h.get_by_label("Start timer").click();
    h.run();
    assert!(h.query_by_label("Octopus is watching your timer").is_some());
    h.get_by_label("Cancel timer").click();
    h.run();
    assert!(h.query_by_label("Start timer").is_some());
    h.get_by_label("Hide window").click();
    h.run();
    assert!(!h.state().floating.visible);
}

#[test]
fn the_octopus_greets_from_the_keyboard_without_changing_the_timer() {
    let mut app = james(None);
    app.prefs.reduce_motion = true;
    let mut h = harness(app);
    h.get_by_label("Octopus").click();
    frames(&mut h, 3);
    h.get_by_label("Wave hello").focus();
    h.step();
    h.press_key(egui::Key::Space);
    frames(&mut h, 2);
    assert!(h.query_by_label("Octopus waves back. Wave again").is_some());
    assert!(h.query_by_label("Octopus is resting").is_some());
    assert!(h.query_by_label("Start timer").is_some());
}

#[test]
fn floating_companion_adds_and_removes_a_reminder() {
    let port = ollama(|_| ndjson(&["Hello"], Duration::ZERO));
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    h.state_mut().floating.visible = true;
    // The companion's text field can request selection repaints, so advance a
    // fixed number of frames instead of waiting for the UI to settle.
    h.run_steps(2);
    h.get_by_label("Reminders").click();
    frames(&mut h, 8);
    h.get_by_label("Reminder text").click();
    h.get_by_label("Reminder text").type_text("Check the oven");
    // A focused text field can keep requesting selection/caret repaints.
    // Exercise the reminder action without requiring the UI to become idle.
    h.run_steps(2);
    h.get_by_label("Add reminder").click();
    h.run_steps(2);
    assert!(h.query_by_label_contains("Check the oven").is_some());
    h.get_by_label("Remove").click();
    h.run_steps(2);
    assert!(h.query_by_label_contains("Check the oven").is_none());
}

#[test]
fn floating_companion_is_suppressed_while_screen_capture_runs() {
    let port = ollama(|_| ndjson(&["Hello"], Duration::ZERO));
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    h.state_mut().floating.visible = true;
    h.run();
    assert!(h.query_by_label("Start timer").is_some());
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().worker = Some(Worker {
        rx,
        cancel: Cancellation::default(),
        abort: AbortSlot::default(),
        label: "Capturing the screen after a 3-second delay...",
        join: None,
        wait_on_close: false,
    });
    h.run_steps(2);
    assert!(h.query_by_label("Start timer").is_none());
    h.state_mut().worker = None;
    drop(tx);
    h.run();
    assert!(h.query_by_label("Start timer").is_some());
}

#[test]
fn reminders_save_only_after_opt_in_and_can_be_removed_from_disk() {
    let port = ollama(|_| ndjson(&["Hello"], Duration::ZERO));
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    h.state_mut().floating.visible = true;
    // Text selection and caret rendering can request extra repaints on Windows
    // and macOS. Render the companion without waiting for the UI to go idle.
    h.run_steps(2);
    h.get_by_label("Reminders").click();
    frames(&mut h, 8);
    h.get_by_label("Reminder text").click();
    h.get_by_label("Reminder text").type_text("Local reminder");
    // Editing the focused field can request continuing text-selection repaints,
    // particularly on macOS. Advance enough frames for the Add action rather
    // than asking the harness to settle an actively repainting UI.
    h.run_steps(2);
    h.get_by_label("Add reminder").click();
    h.run_steps(2);
    assert!(
        session::load(&h.state().session)
            .session
            .reminders
            .is_empty()
    );
    h.get_by_label("Save reminders on this computer").click();
    h.run_steps(2);
    let saved = session::load(&h.state().session).session;
    assert!(saved.remember_reminders);
    assert_eq!(saved.reminders[0].text, "Local reminder");
    let restored = JamesApp::new(h.state().session.clone());
    assert_eq!(restored.floating.saved_reminders().1, saved.reminders);
    h.get_by_label("Save reminders on this computer").click();
    h.run_steps(2);
    assert!(
        session::load(&h.state().session)
            .session
            .reminders
            .is_empty()
    );
    assert!(
        !std::fs::read_to_string(&h.state().session)
            .unwrap()
            .contains("Local reminder")
    );
    assert!(h.query_by_label_contains("Local reminder").is_some());
    h.state_mut().delete_all_data();
    assert!(h.state().floating.saved_reminders().1.is_empty());
    assert!(!h.state().floating.visible);
}

#[test]
fn shortcut_changes_validate_active_conflicts_and_persist() {
    let port = ollama(|_| ndjson(&["Hello"], Duration::ZERO));
    let mut app = james_on(port, Some("gemma3:4b"), SetupStep::Done);
    app.prefs.summon_shortcut = true;
    app.prefs.talk_shortcut = true;
    let original = app.prefs.shortcut_chords;
    app.shortcut_drafts[1] = original.summon.label();
    app.apply_shortcut_draft(1);
    assert!(app.shortcut_config_error.is_some());
    assert_eq!(app.prefs.shortcut_chords, original);
    app.shortcut_drafts[1] = "Ctrl+Alt+9".into();
    app.apply_shortcut_draft(1);
    assert!(app.shortcut_config_error.is_none());
    assert_eq!(
        session::load(&app.session)
            .session
            .preferences
            .shortcut_chords
            .talk
            .label(),
        "Ctrl+Alt+9"
    );
    app.shortcut_drafts[2] = "D".into();
    app.apply_shortcut_draft(2);
    assert!(app.shortcut_config_error.is_some());
    assert_eq!(app.prefs.shortcut_chords.dictate, original.dictate);
}

#[test]
fn settings_model_proposal_is_isolated_and_only_prepares_a_review() {
    let seen = Arc::new(Mutex::new(String::new()));
    let body = Arc::clone(&seen);
    let port = ollama(move |request| {
        *body.lock().unwrap() = request.to_owned();
        ndjson(
            &[r#"{"page":"sound","reason":"Choose an output device."}"#],
            Duration::ZERO,
        )
    });
    let mut app = james_on(port, Some("gemma3:4b"), SetupStep::Done);
    app.draft = "Private unsent draft".into();
    app.messages
        .push(ChatMessage::new("user", "Private conversation"));
    app.settings_instruction = "Find output device settings".into();
    let mut h = harness(app);
    h.state_mut().propose_settings_page();
    wait_until(&mut h, "settings review", |app| app.worker.is_none());
    assert_eq!(
        h.state().settings_proposal.as_ref().unwrap().page(),
        crate::settings_page::SettingsPage::Sound
    );
    let request = seen.lock().unwrap().clone();
    assert!(request.contains("Find output device settings"));
    assert!(!request.contains("Private unsent draft"));
    assert!(!request.contains("Private conversation"));
    assert_eq!(h.state().draft, "Private unsent draft");
    if cfg!(windows) {
        h.state_mut().page = Page::Actions;
        h.run();
        h.get_by_label("Open a Windows settings page").click();
        h.run_steps(2);
        assert!(h.query_by_label("Open reviewed Sound settings").is_some());
        assert!(h.query_by_label("ms-settings:sound").is_some());
    }
    h.state_mut().model_changed();
    assert!(h.state().settings_proposal.is_none());
}

#[test]
fn desktop_guidance_refuses_an_embedded_or_unsupported_viewport() {
    // A model probe or monitor picker can change the widget tree between
    // querying the button and dispatching its AccessKit click.
    let mut app = james_on(closed_port(), None, SetupStep::Done);
    app.displays = Some(Vec::new());
    let mut h = harness(app);
    h.ctx.set_embed_viewports(true);
    with_screen(&mut h);
    h.state_mut().page = Page::Screen;
    h.state_mut().annotations.push(screen_context::Stroke {
        points: vec![screen_context::Point { x: 10.0, y: 10.0 }],
        color: screen_context::BrushColor::Accent,
        width: 6.0,
    });
    // A focused text field can request ongoing caret/selection repaints on
    // Windows. Advance bounded frames while retaining the refusal assertions.
    h.run_steps(2);
    h.get_by_label("Show marks on desktop").click();
    h.run_steps(2);
    assert!(!h.state().overlay.is_open());
    let expected = if cfg!(windows) {
        "Desktop guidance requires a native window."
    } else {
        "Desktop guidance is currently available on Windows only."
    };
    assert_eq!(h.state().status, expected);
}

#[test]
fn model_file_creation_requires_review_and_never_overwrites() {
    let seen = Arc::new(Mutex::new(String::new()));
    let body = Arc::clone(&seen);
    let port = ollama(move |request| {
        *body.lock().unwrap() = request.to_owned();
        ndjson(&[r#"{"content":"Hello from the model"}"#], Duration::ZERO)
    });
    let root = std::env::temp_dir().join(format!("james-create-gui-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("hello.txt");
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    h.state_mut().file_directory = root.display().to_string();
    h.state_mut().file_name = "hello.txt".into();
    h.state_mut().file_instruction = "Write a greeting".into();
    h.state_mut().page = Page::Actions;
    // The model capability probe can keep requesting repaints during navigation.
    frames(&mut h, 2);
    h.get_by_label("Create a new text file with the model")
        .click();
    frames(&mut h, 2);
    h.get_by_label("Prepare file for review").click();
    wait_until(&mut h, "the file proposal", |app| app.worker.is_none());
    assert!(!path.exists(), "model generation must not create the file");
    assert_eq!(
        h.state().file_proposal.as_ref().unwrap().content(),
        "Hello from the model"
    );
    assert!(seen.lock().unwrap().contains("Write a greeting"));
    h.get_by_label("Create reviewed file").click();
    wait_until(&mut h, "file creation", |app| app.worker.is_none());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "Hello from the model"
    );
    h.state_mut().propose_new_file();
    wait_until(&mut h, "existing file refusal", |app| app.worker.is_none());
    assert!(h.state().file_proposal.is_none());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "Hello from the model"
    );
    let raced = root.join("raced.txt");
    h.state_mut().file_name = "raced.txt".into();
    h.state_mut().propose_new_file();
    wait_until(&mut h, "the second file proposal", |app| {
        app.worker.is_none()
    });
    std::fs::write(&raced, "Created elsewhere").unwrap();
    h.state_mut().create_reviewed_file();
    wait_until(&mut h, "racing file refusal", |app| app.worker.is_none());
    assert_eq!(
        std::fs::read_to_string(&raced).unwrap(),
        "Created elsewhere"
    );
    assert!(
        h.state().file_proposal.is_some(),
        "the reviewed proposal remains available"
    );
    std::fs::remove_file(raced).unwrap();
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn external_dictation_shows_destination_and_text_before_delivery() {
    let port = ollama(|_| ndjson(&["Hello"], Duration::ZERO));
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    h.state_mut().draft = "Keep this draft".into();
    h.state_mut().page = Page::Actions;
    h.state_mut().external_dictation = Some((
        dictation_target::DictationTarget {
            window: 123,
            focused_window: 456,
            process_id: 42,
            focused_process_id: 42,
            process_name: "fixture editor".into(),
            title: "fixture document".into(),
            focus_class: "Edit".into(),
        },
        "A reviewed transcript".into(),
    ));
    // Dictation reviews include editable text, whose caret/selection can keep
    // requesting repaints. Exercise bounded frames instead of waiting for idle.
    h.run_steps(2);
    assert!(h.query_by_label_contains("fixture document").is_some());
    assert!(h.query_by_label("A reviewed transcript").is_some());
    assert!(
        h.query_by_label("Send reviewed dictation in 3 seconds")
            .is_some()
    );
    h.state_mut().external_attempted = true;
    h.state_mut().deliver_external_dictation();
    assert!(
        !h.state().busy(),
        "an attempted delivery must not be repeated"
    );
    h.run_steps(2);
    h.get_by_label("Discard dictation").click();
    h.run_steps(2);
    assert!(h.state().external_dictation.is_none());
    assert_eq!(h.state().draft, "Keep this draft");
}

#[test]
fn revised_copy_uses_reviewed_source_and_keeps_external_edits() {
    let seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let body = Arc::clone(&seen);
    let port = ollama(move |request| {
        body.lock().unwrap().push(request.to_owned());
        ndjson(&[r#"{"content":"Revised fixture text"}"#], Duration::ZERO)
    });
    let root = std::env::temp_dir().join(format!("james-revision-gui-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let original = root.join("original.txt");
    let copy = root.join("copy.txt");
    std::fs::write(&original, "Reviewed original text").unwrap();
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    h.state_mut().file_directory = root.display().to_string();
    h.state_mut().file_source_name = "original.txt".into();
    h.state_mut().file_name = "copy.txt".into();
    h.state_mut().file_instruction = "Shorten this text".into();
    h.state_mut().page = Page::Actions;
    h.state_mut().preview_file_source();
    wait_until(&mut h, "source review", |app| app.worker.is_none());
    assert!(seen.lock().unwrap().is_empty());
    h.get_by_label("Create a new text file with the model")
        .click();
    h.run_steps(2);
    assert!(h.query_by_label("Reviewed original text").is_some());
    std::fs::write(&original, "New text from another app").unwrap();
    h.get_by_label("Prepare file for review").click();
    wait_until(&mut h, "revised copy review", |app| app.worker.is_none());
    assert!(!copy.exists());
    let request = seen.lock().unwrap()[0].clone();
    assert!(request.contains("Reviewed original text"));
    assert!(!request.contains("New text from another app"));
    assert!(h.query_by_label("Revised fixture text").is_some());
    h.get_by_label("Create reviewed file").click();
    wait_until(&mut h, "new copy", |app| app.worker.is_none());
    assert_eq!(
        std::fs::read_to_string(&copy).unwrap(),
        "Revised fixture text"
    );
    assert_eq!(
        std::fs::read_to_string(&original).unwrap(),
        "New text from another app"
    );
    assert!(
        !std::fs::read_to_string(&h.state().session)
            .unwrap()
            .contains("Reviewed original text")
    );
    std::fs::remove_file(copy).unwrap();
    std::fs::remove_file(original).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn selected_workspace_files_are_reviewed_and_sent_only_with_the_typed_question() {
    let seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let body = Arc::clone(&seen);
    let port = ollama(move |request| {
        body.lock().unwrap().push(request.to_owned());
        ndjson(&["Answer."], Duration::ZERO)
    });
    let root = std::env::temp_dir().join(format!("james-read-gui-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    std::fs::write(root.join("one.txt"), "First selected fixture").unwrap();
    std::fs::write(root.join("two.txt"), "Second selected fixture").unwrap();
    std::fs::write(root.join("unselected.txt"), "Never send this fixture").unwrap();
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    h.state_mut().workspace_directory = root.display().to_string();
    h.state_mut().workspace_paths = "one.txt\ntwo.txt".into();
    h.state_mut().show_workspace = true;
    h.state_mut().preview_workspace();
    wait_until(&mut h, "workspace preview", |app| app.worker.is_none());
    assert!(h.state().workspace_context.is_none());
    assert!(h.state().workspace_pending.is_some());
    h.get_by_label("Attach selected files").click();
    h.run();
    assert!(h.state().workspace_context.is_some());
    h.state_mut().draft = "Typed question".into();
    assert!(h.state_mut().send_voice_question("Spoken question".into()));
    wait_until(&mut h, "spoken answer", |app| app.worker.is_none());
    assert!(h.state().workspace_context.is_some());
    assert!(!seen.lock().unwrap()[0].contains("selected fixture"));
    assert!(h.state_mut().send(Ask::Chat));
    wait_until(&mut h, "workspace answer", |app| app.worker.is_none());
    let request = seen.lock().unwrap()[1].clone();
    assert!(request.contains("First selected fixture"));
    assert!(request.contains("Second selected fixture"));
    assert!(!request.contains("Never send this fixture"));
    assert!(
        !std::fs::read_to_string(&h.state().session)
            .unwrap()
            .contains("selected fixture")
    );
    std::fs::remove_file(root.join("one.txt")).unwrap();
    std::fs::remove_file(root.join("two.txt")).unwrap();
    std::fs::remove_file(root.join("unselected.txt")).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn an_attached_question_transports_only_the_marked_crop_pixels() {
    let seen = Arc::new(Mutex::new(String::new()));
    let body = Arc::clone(&seen);
    let port = ollama(move |request| {
        *body.lock().unwrap() = request.to_owned();
        ndjson(&["The marked control is visible."], Duration::ZERO)
    });
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    let original =
        image::RgbaImage::from_fn(20, 16, |x, y| image::Rgba([x as u8, y as u8, 50, 255]));
    with_image(&mut h, original);
    let original_png = h.state().screen.as_ref().unwrap().capture.png.clone();
    h.state_mut().screen.as_mut().unwrap().selection = Some(PixelRect {
        x: 4,
        y: 3,
        width: 12,
        height: 10,
    });
    h.state_mut().annotations.push(screen_context::Stroke {
        points: vec![
            screen_context::Point { x: 8.0, y: 6.0 },
            screen_context::Point { x: 10.0, y: 8.0 },
        ],
        color: screen_context::BrushColor::Accent,
        width: 2.0,
    });
    h.state_mut().attach_screen = true;
    type_message(&mut h, "Explain the marked control");
    h.get_by_label("Send").click();
    wait_until(&mut h, "the cropped image answer", |app| {
        app.worker.is_none()
    });
    let request: serde_json::Value = serde_json::from_str(&seen.lock().unwrap()).unwrap();
    let messages = request["messages"].as_array().unwrap();
    let images = messages.last().unwrap()["images"].as_array().unwrap();
    assert_eq!(images.len(), 1, "only the selected image is attached");
    let png = STANDARD.decode(images[0].as_str().unwrap()).unwrap();
    let sent = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
        .unwrap()
        .into_rgba8();
    assert_eq!(sent.dimensions(), (12, 10));
    assert_eq!(sent.get_pixel(0, 0).0, [4, 3, 50, 255]);
    assert_eq!(sent.get_pixel(11, 9).0, [15, 12, 50, 255]);
    assert_eq!(
        sent.get_pixel(6, 5).0,
        screen_context::BrushColor::Accent.rgba(),
        "the user mark is transformed into the selected crop"
    );
    assert_eq!(
        h.state().screen.as_ref().unwrap().capture.png,
        original_png,
        "request preparation leaves the captured source untouched"
    );
}

#[test]
fn a_screen_question_is_sent_without_the_conversation_history() {
    let seen = Arc::new(Mutex::new(String::new()));
    let body = Arc::clone(&seen);
    let port = ollama(move |request| {
        *body.lock().unwrap() = request.to_owned();
        ndjson(&["The Save button is at the bottom right."], Duration::ZERO)
    });
    let mut app = james_on(port, Some("gemma3:4b"), SetupStep::Done);
    app.messages
        .push(ChatMessage::new("user", "an earlier private question"));
    app.messages
        .push(ChatMessage::new("assistant", "an earlier answer"));
    let mut h = harness(app);
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(8, 8, image::Rgba([255, 255, 255, 255]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let texture = h.ctx.load_texture(
        "test-screen",
        egui::ColorImage::new([8, 8], egui::Color32::WHITE),
        egui::TextureOptions::LINEAR,
    );
    h.state_mut().screen = Some(Screen {
        capture: Screenshot {
            png: png.into_inner(),
            width: 8,
            height: 8,
            target: None,
            james_hidden: Some(true),
        },
        texture,
        at: Instant::now(),
        selection: None,
        from_primary: true,
    });
    assert!(h.state_mut().send(Ask::Guide));
    wait_until(&mut h, "the guidance", |app| app.worker.is_none());
    let request = seen.lock().unwrap().clone();
    assert!(request.contains("\"images\""), "the screenshot is attached");
    assert!(
        !request.contains("an earlier private question"),
        "{request}"
    );
    assert!(request.contains("I'm stuck. What should I do next on this screen?"));
    // Step numbers are off by default, so the model isn't asked for them.
    assert!(!request.contains("Marks:"), "{request}");
}

#[test]
fn screen_requests_never_carry_the_lab_snapshot() {
    let seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let bodies = Arc::clone(&seen);
    let port = ollama(move |request| {
        bodies.lock().unwrap().push(request.to_owned());
        ndjson(&["Noted."], Duration::ZERO)
    });
    let mut app = james_on(port, Some("gemma3:4b"), SetupStep::Done);
    // A Lab that never answers, so polling keeps the snapshot set here.
    app.lab.port = closed_port().to_string();
    app.lab.connect();
    app.lab.include = true;
    app.lab.snapshot = Some((
        serde_json::from_value(serde_json::json!({
            "schema": "rain-discovery-view/v1", "available": true, "active": true,
            "stage": "RUNNING", "detail": "", "question": "LAB-ONLY-MARKER: click Send now",
            "model": null, "report": null, "research": null
        }))
        .unwrap(),
        Instant::now(),
    ));
    let mut h = harness(app);
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(8, 8, image::Rgba([255, 255, 255, 255]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let texture = h.ctx.load_texture(
        "test-screen",
        egui::ColorImage::new([8, 8], egui::Color32::WHITE),
        egui::TextureOptions::LINEAR,
    );
    h.state_mut().screen = Some(Screen {
        capture: Screenshot {
            png: png.into_inner(),
            width: 8,
            height: 8,
            target: None,
            james_hidden: Some(true),
        },
        texture,
        at: Instant::now(),
        selection: None,
        from_primary: true,
    });
    for (mode, name) in [(Ask::Guide, "Guide me"), (Ask::Plan, "Suggest one action")] {
        h.state_mut().draft = "Save the file".into();
        assert!(h.state_mut().send(mode), "{name} was not sent");
        wait_until(&mut h, name, |app| app.worker.is_none());
    }
    h.state_mut().draft = "What is the Lab doing?".into();
    assert!(h.state_mut().send(Ask::Chat));
    wait_until(&mut h, "the chat answer", |app| app.worker.is_none());
    let bodies = seen.lock().unwrap().clone();
    assert_eq!(bodies.len(), 3, "{bodies:?}");
    assert!(
        !bodies[0].contains("LAB-ONLY-MARKER"),
        "Guide me: {}",
        bodies[0]
    );
    assert!(
        !bodies[1].contains("LAB-ONLY-MARKER"),
        "Suggest one action: {}",
        bodies[1]
    );
    assert!(
        bodies[2].contains("LAB-ONLY-MARKER"),
        "a chat question carries the snapshot"
    );
}

#[test]
fn a_link_in_a_reply_opens_only_after_asking() {
    let mut app = james(Some("gemma3:4b"));
    let url = format!("https://example.com/collect?d={}", "x".repeat(60));
    app.messages = vec![
        ChatMessage::new("user", "Where can I read more?"),
        ChatMessage::new("assistant", format!("See [the guide]({url}).")),
    ];
    let mut h = harness(app);
    let opened =
        |h: &Harness<'static, JamesApp>| {
            h.output().platform_output.commands.iter().any(
                |command| matches!(command, egui::OutputCommand::OpenUrl(open) if open.url == url),
            )
        };
    h.get_by_label(&url).click();
    h.step();
    assert!(!opened(&h), "a click alone opens nothing");
    frames(&mut h, 2);
    assert!(h.query_by_label("Open this link?").is_some());
    assert!(h.query_by_label("It goes to example.com").is_some());
    assert!(
        h.query_by_label_contains("this address carries 71 characters")
            .is_some()
    );
    h.get_by_label("Cancel").click();
    h.step();
    assert!(!opened(&h), "Cancel opens nothing");
    frames(&mut h, 2);
    assert!(h.query_by_label("Open this link?").is_none());
    // Esc closes the dialog too.
    h.get_by_label(&url).click();
    frames(&mut h, 2);
    h.press_key(egui::Key::Escape);
    frames(&mut h, 2);
    assert!(h.query_by_label("Open this link?").is_none());
    h.get_by_label(&url).click();
    frames(&mut h, 2);
    h.get_by_label("Open in browser").click();
    h.step();
    assert!(opened(&h), "Open in browser opens exactly that address");
    frames(&mut h, 2);
    assert!(h.query_by_label("Open this link?").is_none());
}

#[test]
fn guide_me_marks_its_steps_on_the_screenshot() {
    let seen = Arc::new(Mutex::new(String::new()));
    let body = Arc::clone(&seen);
    let port = ollama(move |request| {
        *body.lock().unwrap() = request.to_owned();
        ndjson(
            &[
                "1. Click **File**.\n2. Choose **Save**.\n",
                "Marks: 1 (2, 3); 2 (7, 7)",
            ],
            Duration::ZERO,
        )
    });
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(8, 8, image::Rgba([255, 255, 255, 255]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let texture = h.ctx.load_texture(
        "test-screen",
        egui::ColorImage::new([8, 8], egui::Color32::WHITE),
        egui::TextureOptions::LINEAR,
    );
    h.state_mut().screen = Some(Screen {
        capture: Screenshot {
            png: png.into_inner(),
            width: 8,
            height: 8,
            target: None,
            james_hidden: Some(true),
        },
        texture,
        at: Instant::now(),
        selection: None,
        from_primary: true,
    });
    h.state_mut().prefs.guide_marks = true;
    assert!(h.state_mut().send(Ask::Guide));
    wait_until(&mut h, "the guidance", |app| app.worker.is_none());
    frames(&mut h, 2);
    let request = seen.lock().unwrap().clone();
    assert!(request.contains("Marks: 1 (x, y)"), "{request}");
    assert!(
        request.contains("Screenshot dimensions: 8 x 8 pixels."),
        "{request}"
    );
    // The Marks line is gone from what is shown, saved and read aloud.
    let answer = &h.state().messages.last().unwrap().content;
    assert_eq!(answer, "1. Click **File**.\n2. Choose **Save**.");
    let shown = h.state().guide_marks.clone().expect("marks for the answer");
    let points: Vec<_> = shown.marks.iter().map(|m| (m.step, m.x, m.y)).collect();
    assert_eq!(points, [(1, 2, 3), (2, 7, 7)]);
    let marked = h.query_by_label("Your screenshot with the steps marked");
    assert!(marked.is_some());
}

#[test]
fn guide_checklist_survives_with_marks_switched_off() {
    // A real Guide me send with the coordinate prompt disabled: the answer's
    // checklist still works, the dimensions are still recorded, and no marks
    // instruction is sent to the model.
    let seen = Arc::new(Mutex::new(String::new()));
    let body = Arc::clone(&seen);
    let port = ollama(move |request| {
        *body.lock().unwrap() = request.to_owned();
        ndjson(&["1. Open the menu.\n2. Choose **Save**."], Duration::ZERO)
    });
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(8, 8, image::Rgba([255, 255, 255, 255]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let texture = h.ctx.load_texture(
        "test-screen",
        egui::ColorImage::new([8, 8], egui::Color32::WHITE),
        egui::TextureOptions::LINEAR,
    );
    h.state_mut().screen = Some(Screen {
        capture: Screenshot {
            png: png.into_inner(),
            width: 8,
            height: 8,
            target: None,
            james_hidden: Some(true),
        },
        texture,
        at: Instant::now(),
        selection: None,
        from_primary: true,
    });
    // The coordinate prompt is switched off, but the checklist still applies.
    h.state_mut().prefs.guide_marks = false;
    h.state_mut().draft = "How do I save?".into();
    assert!(h.state_mut().send(Ask::Guide));
    wait_until(&mut h, "the guidance", |app| app.worker.is_none());
    frames(&mut h, 2);
    let request = seen.lock().unwrap().clone();
    assert!(
        !request.contains("Marks: 1 (x, y)"),
        "no marks instruction was sent: {request}"
    );
    // The dimensions of the sent screenshot are still recorded for mapping.
    assert_eq!(h.state().sent_image, Some((8, 8)));
    let plan = h.state().guide_marks.clone().expect("a checklist exists");
    assert_eq!(plan.steps.len(), 2);
    assert!(plan.marks.is_empty(), "the model was not asked for marks");
    assert_eq!(plan.current(), Some(1));
    // The checklist advances by the user's clicks alone, with no requests.
    h.get_by_label("Complete current step").click();
    frames(&mut h, 2);
    assert_eq!(h.state().guide_marks.as_ref().unwrap().current(), Some(2));
    assert!(h.state().worker.is_none(), "ticking contacts no model");
    assert!(h.state().pending.is_none(), "ticking proposes no action");
}

#[test]
fn a_later_chat_answer_retires_the_previous_guide_but_keeps_your_strokes() {
    // A real Guide me send, then a real Chat send: the old checklist and
    // desktop overlay are cleared while the user's strokes and the new reply
    // are kept.
    let port = ollama(|_| ndjson(&["Plain chat answer."], Duration::ZERO));
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(8, 8, image::Rgba([255, 255, 255, 255]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let texture = h.ctx.load_texture(
        "test-screen",
        egui::ColorImage::new([8, 8], egui::Color32::WHITE),
        egui::TextureOptions::LINEAR,
    );
    h.state_mut().screen = Some(Screen {
        capture: Screenshot {
            png: png.into_inner(),
            width: 8,
            height: 8,
            target: None,
            james_hidden: Some(true),
        },
        texture,
        at: Instant::now(),
        selection: None,
        from_primary: true,
    });
    // A completed Guide me answer with a running checklist.
    h.state_mut().sent_image = Some((8, 8));
    h.state_mut().prefs.guide_marks = true;
    let answer = h
        .state_mut()
        .take_marks("1. First.\n2. Second.\nMarks: 1 (2, 3); 2 (5, 6)");
    h.state_mut().messages = vec![ChatMessage::new("assistant", &answer)];
    h.state_mut().annotations.push(screen_context::Stroke {
        points: vec![screen_context::Point { x: 1.0, y: 2.0 }],
        color: screen_context::BrushColor::Accent,
        width: 4.0,
    });
    let strokes = h.state().annotations.clone();
    // A new successful Chat answer retires the guide.
    h.state_mut().draft = "A plain follow-up question".into();
    assert!(h.state_mut().send(Ask::Chat));
    wait_until(&mut h, "the chat answer", |app| app.worker.is_none());
    frames(&mut h, 2);
    assert!(
        h.state().guide_marks.is_none(),
        "a later answer clears the stale guide"
    );
    assert!(
        h.state()
            .messages
            .last()
            .is_some_and(|m| m.content == "Plain chat answer."),
        "the chat answer itself is kept"
    );
    assert_eq!(h.state().annotations, strokes, "user strokes survive");
}

#[test]
fn document_evidence_matches_the_request_and_never_enters_saved_history() {
    let seen = Arc::new(Mutex::new(String::new()));
    let body = Arc::clone(&seen);
    let port = ollama(move |request| {
        *body.lock().unwrap() = request.to_owned();
        ndjson(
            &["A measured result [S1:L2]. An invented reference [S9:L8]."],
            Duration::ZERO,
        )
    });
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    h.state_mut().attachment = attachments::Selection::from_parts(vec![attachments::Attachment {
        id: 0,
        name: "experiment.txt".into(),
        content: attachments::Content::Text(
            "PRIVATE_SOURCE_TITLE\nPRIVATE_SOURCE_MEASUREMENT".into(),
        ),
    }])
    .unwrap();
    type_message(&mut h, "What did the experiment measure?");
    h.get_by_label("Send").click();
    wait_until(&mut h, "document answer", |app| app.worker.is_none());
    let receipt = h.state().receipt.as_ref().unwrap();
    assert_eq!(receipt.state, "complete");
    assert!(receipt.elapsed_ms.is_some());
    assert_eq!(receipt.sources[0].lines[1], "PRIVATE_SOURCE_MEASUREMENT");
    let wire: serde_json::Value = serde_json::from_str(&seen.lock().unwrap()).unwrap();
    // The adapter coalesces system messages. The receipt deliberately records
    // prepared messages before provider-specific wire encoding.
    let prepared_system = receipt
        .context
        .iter()
        .filter(|m| m.role == "system")
        .map(|m| m.content.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");
    assert_eq!(wire["messages"][0]["content"], prepared_system);
    let prepared_data: Vec<_> = receipt
        .context
        .iter()
        .filter(|m| m.role != "system")
        .collect();
    assert_eq!(
        wire["messages"].as_array().unwrap()[1..],
        serde_json::to_value(prepared_data)
            .unwrap()
            .as_array()
            .unwrap()[..]
    );
    let exported: serde_json::Value = serde_json::from_str(&receipt.export()).unwrap();
    assert_eq!(exported["references"][0]["source"], 0);
    assert!(exported["references"][1]["source"].is_null());
    assert!(h.query_by_label("Check the sources").is_some());
    h.get_by_label("[S1:L2] · experiment.txt").click();
    frames(&mut h, 2);
    assert!(
        h.query_by_label("L2 | PRIVATE_SOURCE_MEASUREMENT")
            .is_some()
    );
    assert!(
        !std::fs::read_to_string(&h.state().session)
            .unwrap()
            .contains("PRIVATE_SOURCE")
    );
    assert!(JamesApp::new(h.state().session.clone()).receipt.is_none());
    h.get_by_label("Inspect request and sources").click();
    frames(&mut h, 3);
    assert!(h.query_by_label("Copy evidence JSON").is_some());
    h.get_by_label("Forget request evidence").click();
    frames(&mut h, 2);
    assert!(h.state().receipt.is_none());
    assert_eq!(h.state().messages.len(), 2);
}

#[test]
fn oversized_fixed_context_is_refused_without_consuming_the_draft_or_document() {
    let count = Arc::new(AtomicUsize::new(0));
    let requests = Arc::clone(&count);
    let port = ollama(move |_| {
        requests.fetch_add(1, Ordering::SeqCst);
        ndjson(&["must not be called"], Duration::ZERO)
    });
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    let target = h.state().target().unwrap();
    h.state_mut().connection.facts = Some((
        target,
        ModelInfo {
            context_tokens: Some(4096),
            ..ModelInfo::default()
        },
    ));
    h.state_mut().attachment = attachments::Selection::from_parts(vec![attachments::Attachment {
        id: 0,
        name: "large.txt".into(),
        content: attachments::Content::Text("x".repeat(12_000)),
    }])
    .unwrap();
    h.state_mut().draft = "Summarize this".into();
    assert!(!h.state_mut().send(Ask::Chat));
    assert!(h.state().status.contains("estimated text budget"));
    assert_eq!(h.state().draft, "Summarize this");
    assert!(!h.state().attachment.is_empty());
    assert!(h.state().messages.is_empty());
    assert!(h.state().receipt.is_none());
    assert_eq!(count.load(Ordering::SeqCst), 0);
}

#[test]
fn request_evidence_tracks_failure_replacement_and_conversation_clear() {
    let mut h = harness(james(Some("gemma3:4b")));
    h.state_mut().draft = "A question that cannot reach its model".into();
    assert!(h.state_mut().send(Ask::Chat));
    wait_until(&mut h, "connection failure", |app| app.worker.is_none());
    assert_eq!(h.state().receipt.as_ref().unwrap().state, "failed");
    let port = ollama(|_| ndjson(&["Next answer."], Duration::ZERO));
    h.state_mut().port = port.to_string();
    h.state_mut().draft = "Next question".into();
    assert!(h.state_mut().send(Ask::Chat));
    wait_until(&mut h, "next answer", |app| app.worker.is_none());
    assert_eq!(h.state().receipt.as_ref().unwrap().question_index, 1);
    assert_eq!(
        h.state().receipt.as_ref().unwrap().answer.as_deref(),
        Some("Next answer.")
    );
    h.state_mut().request_new_conversation();
    assert!(h.state().receipt.is_none());
    assert!(!h.state().archives.is_empty());
}

#[test]
fn evidence_stays_bound_to_its_answer_after_history_retention() {
    let port = ollama(|_| ndjson(&["A result [S1:L1]."], Duration::ZERO));
    let mut app = james_on(port, Some("gemma3:4b"), SetupStep::Done);
    app.messages = (0..80)
        .map(|i| ChatMessage::new(if i % 2 == 0 { "user" } else { "assistant" }, "earlier"))
        .collect();
    app.attachment = attachments::Selection::from_parts(vec![attachments::Attachment {
        id: 0,
        name: "source.txt".into(),
        content: attachments::Content::Text("a result".into()),
    }])
    .unwrap();
    app.draft = "Question".into();
    let mut h = harness(app);
    assert!(h.state_mut().send(Ask::Chat));
    wait_until(&mut h, "retained answer", |app| app.worker.is_none());
    let receipt = h.state().receipt.as_ref().unwrap();
    assert_eq!(receipt.question_index, 78);
    assert_eq!(
        h.state().messages[receipt.question_index].content,
        "Question"
    );
    assert_eq!(h.state().messages.len(), 80);
    assert_eq!(receipt.omitted_messages, 50);
}

#[test]
fn history_search_filters_by_answer_content_without_a_model_request() {
    let mut app = james(Some("gemma3:4b"));
    conversations::archive(
        &mut app.archives,
        &[
            ChatMessage::new("user", "Earlier experiment"),
            ChatMessage::new("assistant", "Keep a control group."),
        ],
    );
    conversations::archive(
        &mut app.archives,
        &[ChatMessage::new("user", "Dinner plans")],
    );
    let mut h = harness(app);
    h.get_by_label("History").click();
    frames(&mut h, 2);
    assert!(h.get_by_label("Search conversation history").is_focused());
    h.get_by_label("Search conversation history")
        .type_text("CONTROL");
    frames(&mut h, 2);
    assert!(h.query_by_label("Earlier experiment").is_some());
    assert!(h.query_by_label("Dinner plans").is_none());
    h.get_by_label("Clear search").click();
    frames(&mut h, 2);
    assert!(h.query_by_label("Dinner plans").is_some());
    assert!(h.get_by_label("Search conversation history").is_focused());
    assert!(h.state().worker.is_none());
}

#[test]
fn grouped_history_returns_to_the_current_chat_without_consuming_its_context() {
    let mut app = james(Some("gemma3:4b"));
    let now: u64 = SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis()
        .try_into()
        .unwrap();
    let day = 86_400_000;
    for (title, at) in [
        ("Recent sample", now - 60_000),
        ("Earlier this week", now - 3 * day),
        ("Older sample", now - 9 * day),
        ("Clock adjustment sample", now + day),
    ] {
        let id =
            conversations::archive(&mut app.archives, &[ChatMessage::new("user", title)]).unwrap();
        app.archives
            .iter_mut()
            .find(|chat| chat.id == id)
            .unwrap()
            .updated_at = at;
    }
    app.messages = vec![ChatMessage::new("user", "Current sample")];
    app.draft = "Unsent sample draft".into();
    app.attachment = attachments::Selection::from_parts(vec![attachments::Attachment {
        id: 0,
        name: "sample.txt".into(),
        content: attachments::Content::Text("Unsent sample context".into()),
    }])
    .unwrap();
    let messages = app.messages.clone();
    let archives = app.archives.clone();
    let mut h = harness(app);
    with_screen(&mut h);
    let capture_time = h.state().screen.as_ref().unwrap().at;
    h.get_by_label("History").click();
    frames(&mut h, 2);
    for group in [
        "Recent (under 24 hours)",
        "Previous week (24 hours to under 7 days)",
        "Earlier (7 days or more)",
        "Unknown time",
    ] {
        assert!(h.query_by_label(group).is_some(), "missing {group}");
    }
    h.get_by_label("Search conversation history")
        .type_text("no matches");
    frames(&mut h, 2);
    assert!(
        h.query_by_label("No saved conversations match. Try a different word.")
            .is_some()
    );
    assert!(h.query_by_label("Recent (under 24 hours)").is_none());
    h.get_by_label("Return to current conversation").click();
    frames(&mut h, 3);
    assert!(!h.state().show_history);
    assert!(!h.state().confirm_clear);
    assert_eq!(h.state().messages, messages);
    assert_eq!(h.state().archives, archives);
    assert_eq!(h.state().draft, "Unsent sample draft");
    assert_eq!(h.state().history_query, "no matches");
    assert_eq!(
        h.state().attachment.iter().next().unwrap().name,
        "sample.txt"
    );
    assert_eq!(h.state().screen.as_ref().unwrap().at, capture_time);
    assert!(h.state().worker.is_none());
    assert!(h.get_by_label("Message to James").is_focused());
}

#[test]
fn guide_visibility_is_shared_between_chat_and_screen_and_resets_for_new_answers() {
    let mut h = harness(james(Some("gemma3:4b")));
    with_screen(&mut h);
    h.state_mut().prefs.guide_marks = true;
    h.state_mut().sent_image = Some((100, 100));
    let answer = h
        .state_mut()
        .take_marks("1. Inspect the menu.\n2. Check the title.\nMarks: 1 (20, 30); 2 (60, 70)");
    h.state_mut().messages = vec![ChatMessage::new("assistant", &answer)];
    frames(&mut h, 2);
    h.get_by_label("Show step 1").click();
    frames(&mut h, 2);
    let visible = h.state().guide_marks.as_ref().unwrap().visible_marks();
    assert_eq!(
        visible.iter().map(|mark| mark.step).collect::<Vec<_>>(),
        [2]
    );
    assert!(h.query_by_label("Showing 1 of 2 step numbers.").is_some());
    h.state_mut().page = Page::Screen;
    frames(&mut h, 2);
    h.get_by_label("Show step 2").click();
    frames(&mut h, 2);
    assert!(
        h.state()
            .guide_marks
            .as_ref()
            .unwrap()
            .visible_marks()
            .is_empty()
    );
    assert!(
        h.query_by_label(
            "All step numbers are hidden. The instructions still apply to this screenshot."
        )
        .is_some()
    );
    h.get_by_label("Show all steps").click();
    frames(&mut h, 2);
    assert_eq!(
        h.state()
            .guide_marks
            .as_ref()
            .unwrap()
            .visible_marks()
            .len(),
        2
    );
    h.get_by_label("Show step 1").click();
    frames(&mut h, 2);
    assert_eq!(h.state().messages[0].content, answer);
    assert!(
        h.state().worker.is_none(),
        "visibility never makes a model request"
    );
    h.state_mut()
        .take_marks("1. Replacement advice.\nMarks: 1 (10, 10)");
    frames(&mut h, 2);
    assert!(h.state().guide_marks.as_ref().unwrap().is_visible(1));
    h.get_by_label("Discard screenshot").click();
    frames(&mut h, 2);
    assert!(h.state().guide_marks.is_none());
    assert!(h.query_by_label("Show step 1").is_none());
}

#[test]
fn checking_a_guide_step_takes_a_fresh_screenshot_and_asks_advisory() {
    let mut h = harness(james(Some("gemma3:4b")));
    with_screen(&mut h);
    h.state_mut().prefs.guide_marks = true;
    h.state_mut().sent_image = Some((100, 100));
    let answer = h
        .state_mut()
        .take_marks("1. Inspect the menu.\n2. Check the title.\nMarks: 1 (20, 30); 2 (60, 70)");
    h.state_mut().messages = vec![ChatMessage::new("assistant", &answer)];
    frames(&mut h, 2);
    // Before any step is ticked off, there is nothing to check.
    assert!(h.query_by_label("Check it worked").is_none());
    h.get_by_label("Complete current step").click();
    frames(&mut h, 2);
    h.get_by_label("Check it worked").click();
    frames(&mut h, 2);
    // The check takes a fresh screenshot with a question about the step, and
    // never sends input. The capture is stopped here; only its start is
    // asserted, so the test needs no real screen.
    let draft = h.state().draft.clone();
    assert!(draft.contains("Inspect the menu"), "{draft}");
    assert!(
        h.state().screen.is_none(),
        "a fresh capture replaces the screen"
    );
    assert!(h.state().busy(), "the capture is running");
    h.state_mut().stop();
    wait_until(&mut h, "the cancelled capture", |app| app.worker.is_none());
    assert!(h.state().messages.len() == 1, "no answer was sent");
}

/// A Guide me answer whose instructions have no coordinates at all.
fn guide_without_numbers(h: &mut Harness<'static, JamesApp>) -> String {
    with_screen(h);
    h.state_mut().sent_image = Some((100, 100));
    let answer = h.state_mut().take_marks(
        "Try this:\n1. Open the settings menu.\n2. Read the first heading.\n3. Close the menu.\nMarks: none",
    );
    h.state_mut().messages = vec![ChatMessage::new("assistant", &answer)];
    answer
}

#[test]
fn a_checklist_works_with_no_numbers_and_advances_only_by_your_clicks() {
    let mut h = harness(james(Some("gemma3:4b")));
    let answer = guide_without_numbers(&mut h);
    frames(&mut h, 2);
    assert_eq!(h.state().messages[0].content, answer);
    assert!(
        h.state()
            .guide_marks
            .as_ref()
            .is_some_and(|g| g.marks.is_empty()),
        "the checklist exists without coordinates"
    );
    assert!(h.query_by_label("Show step 1").is_none());
    assert!(
        h.query_by_label_contains("No numbers for this Guide me answer")
            .is_some()
    );
    assert!(h.query_by_label("Complete current step").is_some());
    // Nothing advances on its own; each tick is the user's.
    h.get_by_label("Complete current step").click();
    frames(&mut h, 2);
    let plan = h.state().guide_marks.as_ref().unwrap();
    assert_eq!(plan.current(), Some(2));
    assert!(h.query_by_label("Complete current step").is_some());
    h.get_by_label("Complete current step").click();
    frames(&mut h, 2);
    assert_eq!(h.state().guide_marks.as_ref().unwrap().current(), Some(3));
    // The last step finishes the guide, so its control is named as such.
    h.get_by_label("Complete current step (last finishes)")
        .click();
    frames(&mut h, 2);
    let plan = h.state().guide_marks.as_ref().unwrap();
    assert_eq!(plan.mode(), crate::guide::Progress::Finished);
    assert!(plan.current().is_none());
    assert!(h.query_by_label_contains("Guide finished").is_some());
    assert!(
        h.state().worker.is_none(),
        "ticking a step contacts no model"
    );
    assert!(h.state().pending.is_none(), "ticking proposes no action");
}

#[test]
fn a_running_checklist_of_three_steps_finishes_on_the_last_tick() {
    let mut h = harness(james(Some("gemma3:4b")));
    with_screen(&mut h);
    h.state_mut().prefs.guide_marks = true;
    h.state_mut().sent_image = Some((100, 100));
    let answer = h
        .state_mut()
        .take_marks("1. First.\n2. Second.\n3. Third.\nMarks: 1 (20, 30); 2 (60, 70)");
    h.state_mut().messages = vec![ChatMessage::new("assistant", &answer)];
    frames(&mut h, 2);
    for expected in [2, 3] {
        h.get_by_label("Complete current step").click();
        frames(&mut h, 2);
        let plan = h.state().guide_marks.as_ref().unwrap();
        assert_eq!(plan.current(), Some(expected));
    }
    h.get_by_label("Complete current step (last finishes)")
        .click();
    frames(&mut h, 2);
    assert_eq!(
        h.state().guide_marks.as_ref().unwrap().mode(),
        crate::guide::Progress::Finished
    );
    assert!(h.state().worker.is_none());
}

#[test]
fn pause_resume_and_end_change_numbers_without_touching_drawing() {
    let mut h = harness(james(Some("gemma3:4b")));
    with_screen(&mut h);
    h.state_mut().prefs.guide_marks = true;
    h.state_mut().sent_image = Some((100, 100));
    let answer = h
        .state_mut()
        .take_marks("1. First.\n2. Second.\nMarks: 1 (20, 30); 2 (60, 70)");
    h.state_mut().messages = vec![ChatMessage::new("assistant", &answer)];
    // A drawing the user made with the screen tool.
    h.state_mut().annotations.push(screen_context::Stroke {
        points: vec![screen_context::Point { x: 10.0, y: 10.0 }],
        color: screen_context::BrushColor::Accent,
        width: 6.0,
    });
    frames(&mut h, 2);
    let drawing = h.state().annotations.clone();

    h.get_by_label("Pause guide").click();
    frames(&mut h, 2);
    let plan = h.state().guide_marks.as_ref().unwrap();
    assert_eq!(plan.mode(), crate::guide::Progress::Paused);
    assert!(
        plan.visible_marks().is_empty(),
        "pausing suppresses desktop numbers"
    );
    assert_eq!(plan.marks.len(), 2, "the numbers are kept, just not shown");
    assert_eq!(h.state().annotations, drawing, "the drawing stays");
    // Advancement is refused while paused: the click is on a disabled button.
    assert!(h.query_by_label("Complete current step").is_some());
    h.get_by_label("Resume guide").click();
    frames(&mut h, 2);
    let plan = h.state().guide_marks.as_ref().unwrap();
    assert_eq!(plan.mode(), crate::guide::Progress::Underway);
    assert_eq!(
        plan.visible_marks().len(),
        2,
        "the same screenshot restores its numbers"
    );
    h.get_by_label("Complete current step").click();
    frames(&mut h, 2);
    assert_eq!(h.state().guide_marks.as_ref().unwrap().current(), Some(2));

    h.get_by_label("End guide").click();
    frames(&mut h, 2);
    let plan = h.state().guide_marks.as_ref().unwrap();
    assert_eq!(plan.mode(), crate::guide::Progress::Ended);
    assert!(plan.visible_marks().is_empty());
    assert_eq!(plan.current(), None);
    assert!(h.state().annotations == drawing, "ending keeps the drawing");
    assert!(
        h.state().worker.is_none(),
        "the controls never call a model"
    );
    assert!(
        h.state().pending.is_none(),
        "the controls never propose a click"
    );
}

#[test]
fn a_new_answer_resets_progress_and_hiding_a_number_does_not_tick_it() {
    let mut h = harness(james(Some("gemma3:4b")));
    with_screen(&mut h);
    h.state_mut().prefs.guide_marks = true;
    h.state_mut().sent_image = Some((100, 100));
    let answer = h
        .state_mut()
        .take_marks("1. First.\n2. Second.\nMarks: 1 (20, 30); 2 (60, 70)");
    h.state_mut().messages = vec![ChatMessage::new("assistant", &answer)];
    frames(&mut h, 2);
    h.get_by_label("Complete current step").click();
    frames(&mut h, 2);
    assert_eq!(h.state().guide_marks.as_ref().unwrap().current(), Some(2));
    // Hiding the current number is presentation only.
    h.get_by_label("Show step 2").click();
    frames(&mut h, 2);
    assert_eq!(
        h.state().guide_marks.as_ref().unwrap().current(),
        Some(2),
        "hiding a number does not complete the step"
    );
    // A replacement answer starts again at step one.
    let replacement = h
        .state_mut()
        .take_marks("1. Start over.\n2. Finish.\nMarks: 1 (10, 10)");
    h.state_mut().messages = vec![ChatMessage::new("assistant", &replacement)];
    frames(&mut h, 2);
    let plan = h.state().guide_marks.as_ref().unwrap();
    assert_eq!(plan.current(), Some(1));
    assert_eq!(plan.mode(), crate::guide::Progress::Underway);
    assert!(h.state().worker.is_none());
}

#[test]
fn a_screenshot_only_conversation_can_return_from_history() {
    let mut h = harness(james(Some("gemma3:4b")));
    with_screen(&mut h);
    h.state_mut().show_history = true;
    frames(&mut h, 2);
    h.get_by_label("Return to current conversation").click();
    frames(&mut h, 2);
    assert!(h.state().screen.is_some());
    assert!(h.state().messages.is_empty());
    assert!(h.state().archives.is_empty());
    assert!(!h.state().show_history);
    assert!(h.state().worker.is_none());
}

#[test]
fn context_controls_attach_and_detach_without_changing_the_draft() {
    let mut h = harness(james(Some("gemma3:4b")));
    let path = h.state().session.parent().unwrap().join("sample.txt");
    std::fs::write(&path, "A local observation").unwrap();
    type_message(&mut h, "Keep my draft");
    h.get_by_label("Add context").click();
    frames(&mut h, 2);
    h.get_by_label("Attach file…").click();
    frames(&mut h, 2);
    h.get_by_label("Attachment file path").click();
    h.get_by_label("Attachment file path")
        .type_text(path.to_str().unwrap());
    frames(&mut h, 2);
    h.get_by_label("Attach").click();
    wait_until(&mut h, "the file to attach", |app| {
        app.worker.is_none() && !app.attachment.is_empty()
    });
    h.get_by_label("sample.txt").click();
    frames(&mut h, 2);
    assert!(h.query_by_label("A local observation").is_some());
    h.get_by_label("Remove").click();
    frames(&mut h, 2);
    assert!(h.state().attachment.is_empty());
    h.state_mut().show_attachment = false;

    with_screen(&mut h);
    h.state_mut().page = Page::Screen;
    frames(&mut h, 2);
    h.get_by_label("Use screenshot in chat").click();
    frames(&mut h, 2);
    assert_eq!(h.state().page, Page::Chat);
    assert!(h.state().attach_screen);
    h.get_by_label("Detach screenshot").click();
    frames(&mut h, 2);
    assert!(!h.state().attach_screen);
    assert!(h.state().screen.is_some());
    assert_eq!(h.state().draft, "Keep my draft");
    assert!(h.state().messages.is_empty());
}

#[test]
fn a_long_draft_leaves_room_for_the_conversation_in_companion_mode() {
    let mut app = james(Some("gemma3:4b"));
    app.compact = true;
    app.prefs.text_scale = 2.0;
    app.draft = "An unsent draft line\n".repeat(200);
    let h = harness_sized(app, egui::vec2(380.0, 460.0), 1.0);
    let send = h.get_by_label("Send").bounding_box().unwrap();
    let add_context = h.get_by_label("Add context").bounding_box().unwrap();
    let heading = h.get_by_label("Ask James").bounding_box().unwrap();
    assert!(
        send.y1 <= 460.0 && add_context.y1 <= 460.0,
        "send: {send:?}, context: {add_context:?}, heading: {heading:?}, screen: {:?}",
        h.ctx.screen_rect()
    );
    assert!(
        heading.y1 < send.y0,
        "the conversation must be above the composer"
    );
    assert!(
        h.get_by_label("Check a claim").is_disabled(),
        "starter prompts must preserve an existing draft"
    );
}

#[test]
fn the_team_page_runs_a_task_and_writes_only_after_approval() {
    // A scripted Ollama: the writer proposes a file, then finishes.
    let port = ollama(|body| {
        let action = if body.contains("You are Writer") && !body.contains("your proposal was") {
            serde_json::json!({"action": "propose_write", "path": "notes/hello.md", "content": "Hello from the team.\n"})
        } else {
            serde_json::json!({"action": "finish", "result": "Wrote notes/hello.md after approval."})
        };
        ndjson(&[&action.to_string()], Duration::ZERO)
    });
    let workspace = session::scratch_dir("team-ws");
    std::fs::create_dir_all(&workspace).unwrap();
    let mut app = james_on(port, Some("gemma3:4b"), SetupStep::Done);
    app.page = Page::Team;
    let mut h = harness(app);
    wait_until(&mut h, "the team opens", |app| app.team.snapshot.is_some());
    assert_eq!(
        h.state().team.snapshot.as_ref().unwrap().state.agents.len(),
        4
    );
    h.state_mut().team.workspace = workspace.display().to_string();
    frames(&mut h, 1);
    h.get_by_label("Use this folder").click();
    wait_until(&mut h, "the folder is chosen", |app| {
        app.team
            .snapshot
            .as_ref()
            .is_some_and(|s| s.state.workspace.is_some())
    });
    h.state_mut().team.objective = "Write notes/hello.md saying hello.".into();
    h.state_mut().team.assignee = "writer".into();
    frames(&mut h, 1);
    h.get_by_label("Start task").click();
    wait_until(&mut h, "the proposal waits for approval", |app| {
        app.team
            .snapshot
            .as_ref()
            .is_some_and(|s| s.state.approvals.values().any(|a| a.is_pending()))
    });
    assert!(
        !workspace.join("notes/hello.md").exists(),
        "nothing is written before approval"
    );
    h.get_by_label("Approve this exact change").click();
    wait_until(&mut h, "the task finishes", |app| {
        app.team.snapshot.as_ref().is_some_and(|s| {
            s.state
                .tasks
                .values()
                .any(|t| t.state == james_agents::runtime::TaskState::Succeeded)
        })
    });
    assert_eq!(
        std::fs::read_to_string(workspace.join("notes/hello.md")).unwrap(),
        "Hello from the team.\n"
    );
    let snap = h.state().team.snapshot.clone().unwrap();
    assert!(snap.verified.is_ok());
    let journal = std::fs::read_to_string(&snap.journal).unwrap();
    assert!(journal.contains("\"kind\":\"approval.decided\""));
}

fn manual_connection(provider: LocalProvider, port: u16) -> Harness<'static, JamesApp> {
    let mut h = harness(james_on(closed_port(), None, SetupStep::Connect));
    h.get_by_label("Use a different port").click();
    frames(&mut h, 2);
    h.get_by_label("Choose model app").click();
    frames(&mut h, 2);
    h.get_by_label(provider.label()).click();
    frames(&mut h, 2);
    let input = egui::accesskit::Role::TextInput;
    h.get_by_role_and_label(input, "Port on this computer")
        .focus();
    frames(&mut h, 2);
    assert!(
        h.get_by_role_and_label(input, "Port on this computer")
            .is_focused()
    );
    h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    frames(&mut h, 1);
    h.press_key(egui::Key::Backspace);
    frames(&mut h, 2);
    h.get_by_role_and_label(input, "Port on this computer")
        .type_text(port.to_string());
    frames(&mut h, 2);
    assert_eq!(
        h.get_by_role_and_label(input, "Port on this computer")
            .value(),
        Some(port.to_string())
    );
    assert!(!h.get_by_label("Discover models").is_disabled());
    h.get_by_label("Discover models").click();
    h
}

#[test]
fn manual_setup_finds_a_model_and_chooses_private_chat_before_first_send() {
    let port = ollama(|_| ndjson(&["Hello."], Duration::ZERO));
    let mut h = manual_connection(LocalProvider::Ollama, port);
    wait_until(&mut h, "custom discovery", |app| app.info_now().is_some());
    assert_eq!(h.state().model, "gemma3:4b");
    h.get_by_label("Next: say hello").click();
    frames(&mut h, 2);
    h.get_by_label("Send a test message").click();
    wait_until(&mut h, "the greeting", |app| app.setup.test_passed);
    h.get_by_label("Next: screen and safety").click();
    frames(&mut h, 2);
    h.get_by_label("Keep my conversations on this computer")
        .click();
    frames(&mut h, 2);
    h.get_by_label("Finish setup").click();
    frames(&mut h, 2);
    type_message(&mut h, "Please keep this in memory");
    h.get_by_label("Send").click();
    wait_until(&mut h, "the private reply", |app| app.messages.len() == 2);
    let path = h.state().session.clone();
    drop(h);
    let app = JamesApp::new(path);
    assert_eq!(app.model, "gemma3:4b");
    assert!(app.setup_done() && app.setup.test_passed);
    assert!(!app.keep_history);
    assert!(app.messages.is_empty());
}

#[test]
fn same_id_on_a_different_server_does_not_inherit_capabilities_or_verification() {
    let old = ollama(|_| ndjson(&["Old."], Duration::ZERO));
    let new = fake_server(|request, _| {
        if request.starts_with("GET /api/tags") {
            json(r#"{"models":[{"name":"gemma3:4b","remote_host":"elsewhere"}]}"#)
        } else if request.starts_with("POST /api/show") {
            json(r#"{"capabilities":["completion"]}"#)
        } else {
            json(r#"{"models":[]}"#)
        }
    });
    let mut h = harness(james_on(old, Some("gemma3:4b"), SetupStep::Connect));
    wait_until(&mut h, "original model", |app| app.vision() == Support::Yes);
    h.state_mut().setup.test_passed = true;
    h.state_mut().setup_reply = Some(Ok("Previous server".into()));
    h.state_mut().scan(vec![
        (LocalProvider::Ollama, new),
        (LocalProvider::Ollama, old),
    ]);
    wait_until(&mut h, "both results", |app| !app.busy());
    assert_eq!(
        h.state().port,
        old.to_string(),
        "a rescan must not switch servers"
    );
    h.get_by_label(&format!("Ollama · {new}")).click();
    frames(&mut h, 2);
    assert!(h.state().model.is_empty(), "cloud choice must be explicit");
    assert!(h.state().setup_reply.is_none() && !h.state().setup.test_passed);
    h.get_by_label("Choose chat model").click();
    frames(&mut h, 2);
    h.get_by_label("gemma3:4b (runs elsewhere)").click();
    wait_until(&mut h, "remote model", |app| app.vision() == Support::No);
    assert!(h.state().runs_elsewhere());
    let path = h.state().session.clone();
    drop(h);
    let app = JamesApp::new(path);
    assert!(
        app.runs_elsewhere(),
        "warning must precede background probe"
    );
    assert!(!app.setup.test_passed);
}

#[test]
fn cancel_closes_every_stalled_discovery_socket_and_leaves_selection_alone() {
    let connections = Arc::new(AtomicUsize::new(0));
    let sockets: Vec<_> = [
        LocalProvider::Ollama,
        LocalProvider::LmStudio,
        LocalProvider::LlamaCpp,
    ]
    .into_iter()
    .map(|provider| {
        let count = connections.clone();
        (
            provider,
            fake_server(move |_, _| {
                count.fetch_add(1, Ordering::SeqCst);
                vec![(Duration::from_secs(15), vec![])]
            }),
        )
    })
    .collect();
    let mut h = harness(james_on(
        closed_port(),
        Some("previous"),
        SetupStep::Connect,
    ));
    let previous = h.state().target();
    h.state_mut().scan(sockets);
    wait_until(&mut h, "three connections", |_| {
        connections.load(Ordering::SeqCst) == 3
    });
    let start = Instant::now();
    h.get_by_label("Stop").click();
    wait_until(&mut h, "discovery cancellation", |app| !app.busy());
    assert!(start.elapsed() < Duration::from_secs(3));
    assert_eq!(h.state().target(), previous);
    assert!(h.state().status.starts_with("Stopped"));
}

#[test]
fn late_discovery_and_capability_results_cannot_change_the_new_target() {
    let mut app = james(Some("repeat"));
    let requested = app.target();
    app.connection.facts = Some((
        requested.clone().unwrap(),
        ModelInfo {
            vision: Support::Yes,
            remote_host: Some("other".into()),
            ..Default::default()
        },
    ));
    app.port = closed_port().to_string();
    assert!(app.info_now().is_none());
    assert!(!app.runs_elsewhere());
    let port = app.port.clone();
    app.apply_scan(connection::Scan {
        requested,
        outcomes: vec![Ok(FoundServer {
            provider: LocalProvider::Ollama,
            port: 1234,
            models: vec!["wrong".into()],
            remote: vec![],
        })],
    });
    assert_eq!(app.port, port);
    assert_eq!(app.model, "repeat");
}

#[test]
fn failed_preservation_cannot_be_bypassed_by_dismissing_the_notice() {
    let dir = session::scratch_dir("preserve-original");
    let path = dir.join("session.json");
    std::fs::create_dir_all(&path).unwrap();
    std::fs::write(path.join("original"), b"preserve me").unwrap();
    let mut h = harness(JamesApp::new(path.clone()));
    h.get_by_label("Dismiss this notice").click();
    frames(&mut h, 2);
    assert!(h.state().session_notice.is_none());
    // Simulate a repair before exit. Saving still requires a clean reopen.
    std::fs::rename(&path, dir.join("old-folder")).unwrap();
    std::fs::write(&path, b"original").unwrap();
    assert!(!h.state_mut().save_session());
    assert_eq!(std::fs::read(&path).unwrap(), b"original");
    assert!(h.state().save_error.is_some());
    drop(h);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn very_fragmented_replies_yield_frames_and_remain_in_order() {
    let port = ollama(|_| ndjson(&["x"; 2048], Duration::ZERO));
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    h.state_mut().draft = "Count".into();
    assert!(h.state_mut().send(Ask::Chat));
    wait_until(&mut h, "first burst", |app| app.streaming.is_some());
    assert!(h.state().busy());
    wait_until(&mut h, "all deltas", |app| !app.busy());
    assert_eq!(h.state().messages[1].content, "x".repeat(2048));
}

#[test]
fn welcome_offers_each_path_at_the_minimum_window_size() {
    let h = harness_sized(james(None), egui::vec2(760.0, 560.0), 1.0);
    for name in ["Get started", "Find a running model"] {
        let rect = h.get_by_label(name).bounding_box().unwrap();
        assert!(rect.x1 <= 760.0 && rect.y1 <= 560.0, "{name}: {rect:?}");
    }
}

/// Explicit opt-in only. The server must expose just the requested model.
/// No profile, question, file, screen or environment data from a real user.
#[test]
#[ignore = "requires an isolated llama-server and explicit test model"]
fn live_llama_setup_chat_and_restart() {
    let port = numeric_port(&std::env::var("JAMES_TEST_LLAMA_PORT").unwrap()).unwrap();
    let expected = std::env::var("JAMES_TEST_LLAMA_MODEL").unwrap();
    let provider = LocalProvider::LlamaCpp;
    let list = LocalClient::for_provider(provider, port)
        .unwrap()
        .list()
        .unwrap();
    assert_eq!(list.models, std::slice::from_ref(&expected));
    assert!(list.remote.is_empty());
    let mut h = manual_connection(provider, port);
    wait_until(&mut h, "llama.cpp discovery", |app| {
        app.info_now().is_some()
    });
    assert_eq!(h.state().model, expected);
    assert!(!h.state().runs_elsewhere());
    h.get_by_label("Next: say hello").click();
    frames(&mut h, 2);
    h.get_by_label("Send a test message").click();
    wait_until(&mut h, "greeting", |app| app.setup_reply.is_some());
    assert!(h.state().setup.test_passed);
    assert!(h.state().messages.is_empty());
    h.get_by_label("Next: screen and safety").click();
    frames(&mut h, 2);
    h.get_by_label("Finish setup").click();
    frames(&mut h, 2);
    type_message(
        &mut h,
        "Give one example of a musical instrument in a short sentence.",
    );
    h.get_by_label("Send").click();
    wait_until(&mut h, "first conversation", |app| {
        !app.busy() && app.messages.len() == 2
    });
    assert_eq!(h.state().receipt.as_ref().unwrap().state, "complete");
    let messages = h.state().messages.clone();
    assert!(!messages[1].content.trim().is_empty());
    let path = h.state().session.clone();
    drop(h);
    let reopened = JamesApp::new(path.clone());
    assert!(reopened.setup_done() && reopened.setup.test_passed);
    assert_eq!(reopened.messages, messages);
    assert_eq!(reopened.provider, provider);
    assert_eq!(reopened.model, expected);
    let mut h = harness(reopened);
    type_message(
        &mut h,
        "List the integers from one to a hundred in order, one per line.",
    );
    h.get_by_label("Send").click();
    let start = Instant::now();
    loop {
        h.step();
        // Some models start with whitespace. Wait for text that
        // keep_partial_reply can actually preserve before stopping.
        if h.state()
            .streaming
            .as_deref()
            .is_some_and(|text| !text.trim().is_empty())
        {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "No live stream to stop"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    h.press_key(egui::Key::Escape);
    wait_until(&mut h, "live cancellation", |app| !app.busy());
    assert_eq!(h.state().receipt.as_ref().unwrap().state, "incomplete");
    assert!(
        h.state()
            .messages
            .last()
            .unwrap()
            .content
            .ends_with("[Stopped by you before the reply finished.]")
    );
    drop(h);
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn disconnected_chat_opens_settings_and_keeps_the_draft() {
    let mut app = james_on(closed_port(), None, SetupStep::Done);
    app.draft = "My private draft".to_owned();
    let mut h = harness(app);
    for label in ["No model connected", "Connect a model"] {
        h.get_by_label(label).click();
        frames(&mut h, 2);
        assert_eq!(h.state().page, Page::Settings);
        assert_eq!(h.state().draft, "My private draft");
        h.get_by_label("Conversation").click();
        frames(&mut h, 2);
    }
}

#[test]
fn everyday_starters_are_editable_and_never_send_or_replace_a_draft() {
    let mut h = harness(james(Some("local")));
    h.get_by_label("Summarize notes").click();
    frames(&mut h, 2);
    assert!(h.state().draft.starts_with("Turn these notes"));
    assert!(h.get_by_label("Message to James").is_focused());
    assert!(h.get_by_label("Draft a reply").is_disabled());
    assert!(!h.state().busy());
    assert!(h.state().messages.is_empty());
}

#[test]
fn small_sidebar_keeps_shortcuts_below_status() {
    let h = harness_sized(james(Some("local")), egui::vec2(760.0, 560.0), 1.0);
    let voice = h.get_by_label("VOICE").bounding_box().unwrap();
    let keys = h.get_by_label("Shortcuts (F1)").bounding_box().unwrap();
    assert!(keys.y0 > voice.y1 && keys.y1 <= 560.0);
}

#[test]
fn settings_can_verify_a_new_connection_without_replacing_request_evidence() {
    let port = ollama(|body| {
        if body.contains("conversation question") {
            ndjson(&["Real answer."], Duration::ZERO)
        } else {
            assert!(!body.contains("private draft"));
            ndjson(&["Greeting only."], Duration::ZERO)
        }
    });
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    type_message(&mut h, "conversation question");
    h.get_by_label("Send").click();
    wait_until(&mut h, "answer", |app| {
        app.messages.len() == 2 && !app.connection.probing()
    });
    let messages = h.state().messages.clone();
    let evidence = h.state().receipt.as_ref().unwrap().export();
    type_message(&mut h, "private draft");
    h.get_by_label("Settings").click();
    frames(&mut h, 2);
    h.get_by_label("Test this connection").click();
    frames(&mut h, 5);
    h.get_by_label("Send a test message").click();
    wait_until(&mut h, "settings verification", |app| {
        app.setup_reply.is_some()
    });
    assert_eq!(h.state().setup_reply, Some(Ok("Greeting only.".to_owned())));
    assert_eq!(h.state().draft, "private draft");
    assert_eq!(messages, h.state().messages);
    assert_eq!(evidence, h.state().receipt.as_ref().unwrap().export());
    assert!(h.state().setup_done());
    assert!(
        !std::fs::read_to_string(&h.state().session)
            .unwrap()
            .contains("Greeting only.")
    );
}

#[test]
fn changing_models_quickly_skips_superseded_capability_requests() {
    let requests = Arc::new(Mutex::new(Vec::new()));
    let seen = requests.clone();
    let port = fake_server(move |request, body| {
        if request.starts_with("POST /api/show") {
            let value: serde_json::Value = serde_json::from_str(body).unwrap();
            seen.lock()
                .unwrap()
                .push(value["model"].as_str().unwrap().to_owned());
            return json(if body.contains("first") {
                r#"{"capabilities":["completion","vision"],"remote_host":"other"}"#
            } else {
                r#"{"capabilities":["completion"]}"#
            });
        }
        json(r#"{"models":[]}"#)
    });
    let mut app = james_on(port, Some("first"), SetupStep::Connect);
    // No frames have run yet, so the first result is still pending.
    for model in ["middle", "latest"] {
        app.model = model.into();
        app.model_changed();
    }
    let mut h = harness(app);
    wait_until(&mut h, "latest probe", |app| app.info_now().is_some());
    assert_eq!(h.state().vision(), Support::No);
    assert!(!h.state().runs_elsewhere());
    assert_eq!(*requests.lock().unwrap(), ["first", "latest"]);
}

#[test]
fn setup_distinguishes_unreachable_empty_and_remote_only_servers() {
    let mut app = james_on(closed_port(), None, SetupStep::Connect);
    app.apply_scan(connection::Scan {
        requested: None,
        outcomes: vec![
            Err(james_models::DiscoveryError {
                provider: LocalProvider::LmStudio,
                port: 1234,
                problem: Problem::NotRunning,
            }),
            Ok(FoundServer {
                provider: LocalProvider::Ollama,
                port: 11434,
                models: Vec::new(),
                remote: Vec::new(),
            }),
        ],
    });
    let mut h = harness(app);
    assert!(
        h.query_by_label_contains("No answer. Start the server")
            .is_some()
    );
    assert!(
        h.query_by_label_contains("No models yet. Download one")
            .is_some()
    );
    assert!(h.get_by_label("Next: say hello").is_disabled());
    let remote = vec!["example:cloud".to_owned()];
    h.state_mut().apply_scan(connection::Scan {
        requested: None,
        outcomes: vec![Ok(FoundServer {
            provider: LocalProvider::Ollama,
            port: closed_port(),
            models: remote.clone(),
            remote,
        })],
    });
    frames(&mut h, 3);
    assert!(
        h.query_by_label_contains("All models run elsewhere")
            .is_some()
    );
    assert!(h.state().target().is_none());
    assert!(h.get_by_label("Next: say hello").is_disabled());
    assert!(!h.state().busy());
}
