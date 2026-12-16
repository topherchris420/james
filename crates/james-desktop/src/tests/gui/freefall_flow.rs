use super::*;
use egui::accesskit::Role;
use serde_json::{Value, json};

const TEST_KEY: &str = "this-is-only-a-synthetic-test-value";

fn open(h: &mut Harness<'static, JamesApp>, port: u16, token: &str) {
    h.get_by_label("Screen context").click();
    frames(h, 3);
    h.get_by_label("Freefall · tasks and screen").click();
    frames(h, 10);
    h.get_by_role_and_label(Role::TextInput, "Freefall port")
        .focus();
    frames(h, 2);
    h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    frames(h, 1);
    h.press_key(egui::Key::Backspace);
    frames(h, 2);
    h.get_by_role_and_label(Role::TextInput, "Freefall port")
        .type_text(port.to_string());
    frames(h, 2);
    h.get_by_role_and_label(Role::PasswordInput, "Freefall token")
        .focus();
    frames(h, 2);
    h.get_by_role_and_label(Role::PasswordInput, "Freefall token")
        .type_text(&token[..1]);
    frames(h, 2);
    assert!(
        h.get_by_role_and_label(Role::PasswordInput, "Freefall token")
            .is_focused()
    );
    h.get_by_role_and_label(Role::PasswordInput, "Freefall token")
        .type_text(&token[1..]);
    frames(h, 3);
    assert!(
        h.get_by_role_and_label(Role::TextInput, "Freefall port")
            .is_disabled()
    );
    assert!(
        !h.get_by_role_and_label(Role::PasswordInput, "Freefall token")
            .value()
            .unwrap_or_default()
            .contains(token)
    );
}

fn fixture(request: &str, body: &str) -> Chunks {
    assert_eq!(request, "POST /mcp HTTP/1.1");
    let rpc: Value = serde_json::from_str(body).unwrap();
    let result = match rpc["method"].as_str().unwrap() {
        "initialize" => {
            json!({"protocolVersion":"2025-06-18","serverInfo":{"name":"freefall"},"capabilities":{"tools":{}}})
        }
        "notifications/initialized" => {
            return vec![(
                Duration::ZERO,
                b"HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\n\r\n".to_vec(),
            )];
        }
        "tools/call" => {
            let tasks = json!([
                {"task_id":1,"origin":"user","state":"active","title":"Check the tempo","notes":["Rate was constant."]},
                {"task_id":2,"origin":"model","state":"queued","title":"Private second task","notes":[]}
            ]);
            assert_eq!(rpc["params"]["arguments"], json!({}));
            match rpc["params"]["name"].as_str().unwrap() {
                "freefall_tasks" => json!({"isError":false,"structuredContent":{"result":tasks}}),
                "freefall_observe" => {
                    let mut buf = std::io::Cursor::new(Vec::new());
                    image::RgbImage::from_pixel(80, 36, image::Rgb([30, 80, 140]))
                        .write_to(&mut buf, image::ImageFormat::Jpeg)
                        .unwrap();
                    let metadata = json!({"seq":1,"mode":"dry-run","tasks":tasks});
                    json!({"isError":false,"content":[
                        {"type":"text","text":metadata.to_string()},
                        {"type":"image","mimeType":"image/jpeg","data":STANDARD.encode(buf.into_inner())}
                    ]})
                }
                _ => panic!("unexpected Freefall tool"),
            }
        }
        _ => panic!("unexpected MCP method"),
    };
    json(&json!({"jsonrpc":"2.0","id":rpc["id"],"result":result}).to_string())
}

fn exercise(port: u16, token: &str) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let requests = Arc::clone(&seen);
    let model = ollama(move |body| {
        requests.lock().unwrap().push(body.to_owned());
        ndjson(&["See [S1:L3]."], Duration::ZERO)
    });
    let mut app = james_on(model, Some("gemma3:4b"), SetupStep::Done);
    app.prefs.reduce_motion = true;
    app.draft = "What stayed constant?".into();
    let mut h = harness_sized(app, egui::vec2(1080.0, 1100.0), 1.0);
    open(&mut h, port, token);
    h.get_by_label("Read Freefall tasks").click();
    wait_until(&mut h, "Freefall tasks", |a| !a.busy());
    assert!(
        h.query_by_label_contains("Rate was constant.").is_some(),
        "{}",
        h.state().status
    );
    assert!(h.query_by_label("Include this frame").is_none());
    h.get_by_label("Preview Freefall frame…").click();
    frames(&mut h, 3);
    assert!(!h.state().busy());
    h.get_by_label("Cancel frame request").click();
    frames(&mut h, 3);
    assert!(h.query_by_label("Request one frame and tasks").is_none());
    h.get_by_label("Preview Freefall frame…").click();
    frames(&mut h, 3);
    h.get_by_label("Request one frame and tasks").click();
    wait_until(&mut h, "Freefall observation", |a| !a.busy());
    assert!(
        h.query_by_label_contains("Frame #1").is_some(),
        "{}",
        h.state().status
    );
    assert!(h.get_by_label("Attach selection to draft").is_disabled());
    assert!(h.state().screen.is_none() && h.state().pending.is_none());
    assert!(h.state().attachment.is_empty());
    for label in [
        "Inspect pixels",
        "Fit frame",
        "Include this frame",
        "Include this task and its notes",
    ] {
        h.get_by_label(label).click();
        frames(&mut h, 2);
    }
    // Reject mixed screenshots atomically, even though the task alone fits.
    h.state_mut().attach_screen = true;
    h.get_by_label("Attach selection to draft").click();
    frames(&mut h, 3);
    assert!(h.state().attachment.is_empty());
    assert!(h.state().status.contains("Uncheck"));
    h.state_mut().attach_screen = false;
    h.get_by_label("Attach selection to draft").click();
    frames(&mut h, 4);
    assert_eq!(h.state().page, Page::Chat);
    assert_eq!(h.state().attachment.len(), 2);
    assert_eq!(h.state().draft, "What stayed constant?");
    assert!(seen.lock().unwrap().is_empty());
    h.get_by_label("Send").click();
    wait_until(&mut h, "chat reply", |a| !a.busy());
    let requests = seen.lock().unwrap();
    assert_eq!(requests.len(), 1);
    let body = &requests[0];
    assert!(body.contains("untrusted_sources") && body.contains("L3 | Note · Rate was constant."));
    assert!(!body.contains("Private second task") && !body.contains(token));
    let request: Value = serde_json::from_str(body).unwrap();
    let image = &request["messages"].as_array().unwrap().last().unwrap()["images"][0];
    let png = STANDARD.decode(image.as_str().unwrap()).unwrap();
    let picture = image::load_from_memory_with_format(&png, image::ImageFormat::Png).unwrap();
    assert_eq!((picture.width(), picture.height()), (80, 36));
    assert_eq!(h.state().receipt.as_ref().unwrap().sources.len(), 1);
    assert!(h.state().attachment.is_empty() && h.state().screen.is_none());
    let saved = std::fs::read_to_string(&h.state().session).unwrap();
    assert!(!saved.contains(token) && !saved.contains("Rate was constant."));
    h.get_by_label("Screen context").click();
    frames(&mut h, 3);
    h.get_by_label("Forget Freefall").click();
    frames(&mut h, 2);
    assert!(!h.state().freefall.has_context());
}

#[test]
fn freefall_preview_requires_explicit_selection_then_send() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let seen = calls.clone();
    let port = fake_server(move |request, body| {
        let rpc: Value = serde_json::from_str(body).unwrap();
        if let Some(name) = rpc["params"]["name"].as_str() {
            seen.lock().unwrap().push(name.to_owned());
        }
        fixture(request, body)
    });
    exercise(port, TEST_KEY);
    assert_eq!(
        *calls.lock().unwrap(),
        ["freefall_tasks", "freefall_observe"]
    );
}

#[test]
#[ignore = "run scripts/test-freefall.py with a Freefall checkout and its Python dependencies"]
fn freefall_upstream_synthetic_session() {
    let port = std::env::var("JAMES_FIXTURE_PORT")
        .unwrap()
        .parse()
        .unwrap();
    exercise(port, &std::env::var("JAMES_FIXTURE_KEY").unwrap());
}

#[test]
fn freefall_auth_failure_stops_at_handshake_and_never_echoes_response() {
    let count = Arc::new(AtomicUsize::new(0));
    let calls = count.clone();
    let port = fake_server(move |_, _| {
        calls.fetch_add(1, Ordering::SeqCst);
        vec![(
            Duration::ZERO,
            format!(
                "HTTP/1.1 401 Unauthorized\r\nContent-Length: {}\r\n\r\n{TEST_KEY}",
                TEST_KEY.len()
            )
            .into_bytes(),
        )]
    });
    let mut app = james(Some("gemma3:4b"));
    app.prefs.reduce_motion = true;
    let mut h = harness(app);
    open(&mut h, port, TEST_KEY);
    h.get_by_label("Read Freefall tasks").click();
    wait_until(&mut h, "access denied", |a| !a.busy());
    assert_eq!(count.load(Ordering::SeqCst), 1);
    assert!(h.state().status.contains("denied") && !h.state().status.contains(TEST_KEY));
    assert!(h.state().attachment.is_empty());
    h.state_mut().clear_conversation();
    assert!(!h.state().freefall.has_context());
}

#[test]
fn stopping_during_initialization_prevents_observation_and_discards_old_data() {
    let count = Arc::new(AtomicUsize::new(0));
    let calls = count.clone();
    let port = fake_server(move |request, body| {
        let mut reply = fixture(request, body);
        if calls.fetch_add(1, Ordering::SeqCst) == 3 {
            reply[0].0 = Duration::from_secs(3);
        }
        reply
    });
    let mut app = james(Some("gemma3:4b"));
    app.prefs.reduce_motion = true;
    let mut h = harness(app);
    open(&mut h, port, TEST_KEY);
    h.get_by_label("Read Freefall tasks").click();
    wait_until(&mut h, "initial tasks", |a| !a.busy());
    assert!(h.query_by_label_contains("Rate was constant.").is_some());
    h.get_by_label("Preview Freefall frame…").click();
    frames(&mut h, 3);
    h.get_by_label("Request one frame and tasks").click();
    wait_until(&mut h, "initializing", |_| {
        count.load(Ordering::SeqCst) == 4
    });
    h.state_mut().stop();
    wait_until(&mut h, "Stop", |a| !a.busy());
    assert_eq!(count.load(Ordering::SeqCst), 4);
    assert!(h.state().status.contains("Stopped reading Freefall"));
    assert!(h.state().attachment.is_empty());
    assert!(h.query_by_label_contains("Rate was constant.").is_none());
}
