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
    frame_fixture(request, body, 1, 80, 30)
}

fn frame_fixture(request: &str, body: &str, seq: usize, width: u32, red: u8) -> Chunks {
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
                    image::RgbImage::from_pixel(width, 36, image::Rgb([red, 80, 140]))
                        .write_to(&mut buf, image::ImageFormat::Jpeg)
                        .unwrap();
                    let metadata = json!({"seq":seq,"mode":"dry-run","tasks":tasks});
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
    let key = std::env::var("JAMES_FIXTURE_KEY").unwrap();
    exercise(port, &key);
    exercise_live(port, &key);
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

fn preview(h: &mut Harness<'static, JamesApp>, port: u16, key: &str) {
    open(h, port, key);
    h.get_by_label("Preview Freefall frame…").click();
    frames(h, 2);
    h.get_by_label("Request one frame and tasks").click();
    wait_until(h, "preview", |a| !a.busy());
    h.get_by_label("Set up live guide…").click();
    frames(h, 3);
}

fn enter_goal(h: &mut Harness<'static, JamesApp>, label: &str, goal: &str) {
    h.get_by_role_and_label(Role::TextInput, label).focus();
    frames(h, 2);
    h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    frames(h, 1);
    h.get_by_role_and_label(Role::TextInput, label)
        .type_text(goal);
    frames(h, 3);
}

fn drag_area(h: &mut Harness<'static, JamesApp>) {
    let bounds = h.get_by_label("Select live area").raw_bounds().unwrap();
    let origin = egui::pos2(bounds.x0 as f32, bounds.y0 as f32);
    drag(
        h,
        origin + egui::vec2(8.0, 8.0),
        origin + egui::vec2(48.0, 28.0),
    );
}

fn drag(h: &mut Harness<'static, JamesApp>, start: egui::Pos2, end: egui::Pos2) {
    let button = |pressed, pos| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    for event in [
        egui::Event::PointerMoved(start),
        button(true, start),
        egui::Event::PointerMoved(end),
        button(false, end),
    ] {
        h.input_mut().events.push(event);
        frames(h, 2);
    }
}

fn exercise_live(port: u16, key: &str) {
    let requests = Arc::new(Mutex::new(Vec::new()));
    let seen = requests.clone();
    let model = ollama(move |body| {
        let mut seen = seen.lock().unwrap();
        seen.push(body.to_string());
        match seen.len() {
            1 => ndjson(&["First observation.\nMarks: 1 (8, 4)"], Duration::ZERO),
            2 => ndjson(&["Changed pixels.\nMarks: 1 (-3, 4)"], Duration::ZERO),
            3 => ndjson(&["Focused."], Duration::ZERO),
            4 => ndjson(&["Restored."], Duration::ZERO),
            _ => ndjson(&["New direction.\nMarks: none"], Duration::ZERO),
        }
    });
    let mut app = james_on(model, Some("gemma3:4b"), SetupStep::Done);
    app.draft = "Keep this unrelated draft.".into();
    app.prefs.reduce_motion = true;
    let mut h = harness_sized(app, egui::vec2(1080.0, 1100.0), 1.0);
    preview(&mut h, port, key);
    enter_goal(&mut h, "Your goal", "Help me find tempo");
    assert!(h.get_by_label("Start live guide").is_disabled());
    drag_area(&mut h);
    enter_goal(&mut h, "Your goal", key);
    assert!(h.get_by_label("Start live guide").is_disabled());
    enter_goal(&mut h, "Your goal", "Help me find tempo");
    assert!(!h.get_by_label("Start live guide").is_disabled());
    assert!(requests.lock().unwrap().is_empty());
    h.get_by_label("Start live guide").click();
    wait_until(&mut h, "first hint", |_| {
        !requests.lock().unwrap().is_empty()
    });
    wait_label(&mut h, "First observation.");
    h.get_by_label("Target (8, 4)");
    wait_label(&mut h, "Changed pixels.");
    assert!(h.query_by_label_contains("Target (").is_none());
    assert_eq!(requests.lock().unwrap().len(), 2);
    // A drag should narrow the model image, never submit the draft edit.
    enter_goal(&mut h, "Change direction", "Unsent edit");
    let bounds = h.get_by_label("Live guide image").raw_bounds().unwrap();
    let center = egui::pos2(
        (bounds.x0 + bounds.x1) as f32 * 0.5,
        (bounds.y0 + bounds.y1) as f32 * 0.5,
    );
    let quarter = egui::vec2(bounds.width() as f32, bounds.height() as f32) * 0.25;
    drag(&mut h, center - quarter, center + quarter);
    wait_label(&mut h, "Focused.");
    h.get_by_label("Restore original area").click();
    wait_label(&mut h, "Restored.");
    h.get_by_label("Pause").click();
    frames(&mut h, 3);
    assert!(h.query_by_label("Live guide image").is_none());
    enter_goal(&mut h, "Your goal", "Find volume instead");
    h.get_by_label("Resume guide").click();
    wait_label(&mut h, "New direction.");
    h.get_by_label("Stop guide").click();
    frames(&mut h, 3);
    let app = h.state();
    assert!(!app.busy() && !app.compact);
    assert!(app.messages.is_empty() && app.receipt.is_none() && app.pending.is_none());
    assert!(app.screen.is_none() && app.attachment.is_empty());
    assert_eq!(app.draft, "Keep this unrelated draft.");
    let saved = std::fs::read_to_string(&app.session).unwrap();
    assert!(
        !saved.contains("Find volume")
            && !saved.contains("First observation")
            && !saved.contains(key)
    );
    let requests = requests.lock().unwrap();
    assert_eq!(requests.len(), 5);
    for (index, body) in requests.iter().enumerate() {
        for private in [
            key,
            "Unsent edit",
            "unrelated draft",
            "Rate was constant",
            "Private second task",
            "First observation",
        ] {
            assert!(!body.contains(private));
        }
        let req: Value = serde_json::from_str(body).unwrap();
        let messages = req["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 2);
        let image = STANDARD
            .decode(messages[1]["images"][0].as_str().unwrap())
            .unwrap();
        let crop = image::load_from_memory(&image).unwrap();
        assert_eq!(
            (crop.width(), crop.height()),
            if index == 2 { (20, 10) } else { (40, 20) }
        );
    }
    assert!(requests[4].contains("Find volume") && !requests[4].contains("find tempo"));
}

fn wait_label(h: &mut Harness<'static, JamesApp>, label: &str) {
    for _ in 0..250 {
        frames(h, 1);
        if h.query_by_label(label).is_some() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("missing {label} in guide, status {}", h.state().status);
}

fn live_server(counter: Arc<AtomicUsize>, resize: bool) -> u16 {
    fake_server(move |request, body| {
        let seq = if body.contains("freefall_observe") {
            counter.fetch_add(1, Ordering::SeqCst) + 1
        } else {
            0
        };
        let width = if resize && seq >= 2 { 81 } else { 80 };
        frame_fixture(request, body, seq, width, if seq >= 4 { 210 } else { 30 })
    })
}

#[test]
fn live_guide_shares_only_the_selected_crop_and_goal() {
    exercise_live(live_server(Arc::default(), false), TEST_KEY);
}

#[test]
fn live_guide_rejects_resized_source_before_sending() {
    let model = ollama(|_| panic!("resized source must not reach the model"));
    let mut h = harness_sized(
        james_on(model, Some("gemma3:4b"), SetupStep::Done),
        egui::vec2(1080.0, 1100.0),
        1.0,
    );
    preview(&mut h, live_server(Arc::default(), true), TEST_KEY);
    enter_goal(&mut h, "Your goal", "Check tempo");
    h.get_by_label("Use whole frame").click();
    frames(&mut h, 3);
    h.get_by_label("Start live guide").click();
    wait_until(&mut h, "geometry refused", |app| !app.busy());
    assert!(
        h.state().status.contains("image size changed"),
        "{}",
        h.state().status
    );
}

#[test]
fn live_guide_redirect_drops_a_slow_stream_and_escape_stops_polling() {
    let server = Arc::new(AtomicUsize::new(0));
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let model = ollama(move |body| {
        seen.fetch_add(1, Ordering::SeqCst);
        if body.contains("First goal") {
            let mut chunks = ndjson(&["Partial output", "should be dropped"], Duration::ZERO);
            chunks[2].0 = Duration::from_secs(2);
            chunks
        } else {
            ndjson(&["Updated hint.\nMarks: none"], Duration::ZERO)
        }
    });
    let mut h = harness_sized(
        james_on(model, Some("gemma3:4b"), SetupStep::Done),
        egui::vec2(1080.0, 1100.0),
        1.0,
    );
    preview(&mut h, live_server(server.clone(), false), TEST_KEY);
    h.get_by_label("Use whole frame").click();
    frames(&mut h, 3);
    enter_goal(&mut h, "Your goal", "First goal");
    h.get_by_label("Start live guide").click();
    wait_label(&mut h, "Partial output");
    enter_goal(&mut h, "Change direction", "Different goal");
    h.get_by_label("Update goal").click();
    wait_label(&mut h, "Updated hint.");
    // Several newer sequences with the same pixels must not re-run inference.
    wait_until(&mut h, "heartbeat", |_| server.load(Ordering::SeqCst) >= 8);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert!(h.query_by_label_contains("should be dropped").is_none());
    h.press_key(egui::Key::Escape);
    frames(&mut h, 3);
    assert!(!h.state().busy() && h.state().messages.is_empty());
    let stopped = server.load(Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(840));
    frames(&mut h, 4);
    assert_eq!(server.load(Ordering::SeqCst), stopped);
}

#[test]
fn live_action_handoff_needs_a_hidden_primary_capture_and_still_requires_review() {
    let mut app = james(Some("gemma3:4b"));
    let ctx = egui::Context::default();
    app.draft = "Unrelated draft".into();
    for (primary, hidden, allowed) in [
        (true, None, false),
        (true, Some(false), false),
        (false, Some(true), false),
        (true, Some(true), true),
    ] {
        finish_handoff(&mut app, &ctx, primary, hidden, "press enter");
        assert_eq!(app.draft, "Unrelated draft");
        assert!(app.scheduled.is_none());
        assert_eq!(app.pending.is_some(), allowed);
    }
    let pending = app.pending.as_ref().unwrap();
    assert!(!pending.checked && !pending.from_model);
    assert!(matches!(
        pending.proposal.action,
        Action::Key { key: Key::Enter }
    ));
}

fn finish_handoff(
    app: &mut JamesApp,
    ctx: &egui::Context,
    primary: bool,
    hidden: Option<bool>,
    goal: &str,
) {
    app.capture_from_primary = primary;
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(80, 36)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let capture = Screenshot {
        png: png.into_inner(),
        width: 80,
        height: 36,
        target: None,
        james_hidden: hidden,
    };
    let goal = goal.to_owned();
    app.launch("Test capture", move |_| {
        WorkerResult::Screen(Ok(capture), Some(goal))
    });
    let mut worker = app.worker.take().unwrap();
    worker.join.take().unwrap().join().unwrap();
    app.finish(ctx, &worker, worker.rx.recv().unwrap());
}

#[test]
fn a_model_planned_handoff_preserves_the_unrelated_drafts_privacy_choice() {
    let mut app = james(Some("gemma3:4b"));
    app.draft = "Unrelated draft".into();
    app.omit_draft_history = true;
    finish_handoff(
        &mut app,
        &egui::Context::default(),
        true,
        Some(true),
        "Where should I click?",
    );
    assert!(
        app.asking == Some(Ask::Plan),
        "must go through model dispatch"
    );
    assert_eq!(app.draft, "Unrelated draft");
    assert!(app.omit_draft_history);
    app.stop();
}
