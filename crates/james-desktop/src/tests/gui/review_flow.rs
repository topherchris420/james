use super::*;

fn review(h: &mut Harness<'static, JamesApp>) {
    h.get_by_label("Review").click();
    frames(h, 4);
    assert!(h.query_by_label("Review before sending").is_some());
}

#[test]
fn reviewing_a_draft_is_local_and_retries_cannot_expand_the_scope() {
    let sent = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen = sent.clone();
    let port = ollama(move |body| {
        seen.lock().unwrap().push(body.into());
        ndjson(&["Understood."], Duration::ZERO)
    });
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    type_message(&mut h, "Private marker");
    h.get_by_label("Send").click();
    wait_until(&mut h, "first reply and model information", |a| {
        !a.busy() && a.info_now().is_some()
    });
    let prior = h.state().receipt.as_ref().unwrap().export();
    h.state_mut()
        .attachment
        .add(attachments::Attachment {
            id: 0,
            name: "data.txt".into(),
            content: attachments::Content::Text("Chosen passage".into()),
        })
        .unwrap();
    type_message(&mut h, "My question");
    review(&mut h);
    h.get_by_label_contains("Prepared text").click();
    frames(&mut h, 4);
    assert!(h.query_by_label_contains("L1 | Chosen passage").is_some());
    h.get_by_label("Include earlier messages").click();
    frames(&mut h, 3);
    assert!(
        h.query_by_label("Include again")
            .is_none_or(|button| button.is_disabled())
    );
    h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    frames(&mut h, 2);
    h.press_key(egui::Key::Escape);
    frames(&mut h, 3);
    assert_eq!(sent.lock().unwrap().len(), 1);
    assert_eq!(h.state().receipt.as_ref().unwrap().export(), prior);
    assert_eq!(h.state().draft, "My question");
    assert!(h.query_by_label("Earlier messages excluded").is_some());
    assert_eq!(h.state().attachment.len(), 1);
    review(&mut h);
    h.get_by_label("Send this request").click();
    wait_until(&mut h, "reviewed reply", |a| {
        a.messages.len() == 4 && !a.busy()
    });
    let record = h.state().receipt.as_ref().unwrap();
    assert_eq!(record.omitted_messages, 2);
    assert!(!record.export().contains("Private marker"));
    assert!(record.export().contains("Chosen passage"));
    assert_eq!(h.state().messages[0].content, "Private marker");
    assert!(!h.state().omit_draft_history);
    h.get_by_label("Ask again").click();
    wait_until(&mut h, "retry", |a| !a.busy());
    h.state_mut().receipt = None;
    h.state_mut().ask_again();
    wait_until(&mut h, "retry after forgetting evidence", |a| !a.busy());
    type_message(&mut h, "A new turn");
    h.get_by_label("Send").click();
    wait_until(&mut h, "next reply", |a| a.messages.len() == 6 && !a.busy());
    let requests = sent.lock().unwrap();
    assert_eq!(requests.len(), 5);
    assert!(requests[1].contains("Chosen passage"));
    for request in &requests[1..4] {
        assert!(request.contains("My question"));
        assert!(!request.contains("Private marker"));
    }
    assert!(requests[4].contains("Private marker"));
}

#[test]
fn changing_destination_or_image_invalidates_review_without_sending() {
    let count = Arc::new(AtomicUsize::new(0));
    let seen = count.clone();
    let port = ollama(move |_| {
        seen.fetch_add(1, Ordering::SeqCst);
        ndjson(&["Unexpected"], Duration::ZERO)
    });
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    wait_until(&mut h, "model information", |a| a.info_now().is_some());
    with_image(&mut h, image::RgbaImage::new(32, 24));
    h.state_mut().attach_screen = true;
    type_message(&mut h, "What is this?");
    review(&mut h);
    h.state_mut().screen.as_mut().unwrap().selection = Some(PixelRect {
        x: 1,
        y: 1,
        width: 7,
        height: 12,
    });
    h.get_by_label("Send this request").click();
    frames(&mut h, 3);
    assert!(h.state().status.contains("changed during review"));
    review(&mut h);
    assert!(
        h.query_by_label_contains("selected screenshot region")
            .is_some()
    );
    h.state_mut().connection.reported_remote = true;
    h.get_by_label("Send this request").click();
    frames(&mut h, 3);
    review(&mut h);
    assert!(
        h.query_by_label_contains("Your request will leave this computer.")
            .is_some()
    );
    h.get_by_label("Back to draft").click();
    frames(&mut h, 3);
    assert!(h.state().preview.is_none() && h.state().receipt.is_none());
    assert!(h.state().attach_screen && h.state().messages.is_empty());
    assert_eq!(count.load(Ordering::SeqCst), 0);
}

#[test]
fn review_bounds_long_content_and_keeps_the_exit_and_submit_visible() {
    let mut app = james(Some("gemma3:4b"));
    app.draft = "A long review.\n".repeat(500);
    app.prefs.reduce_motion = true;
    app.prefs.high_contrast = true;
    let mut h = harness_sized(app, egui::vec2(760.0, 560.0), 1.0);
    review(&mut h);
    for control in ["Back to draft", "Send this request"] {
        let bounds = h.get_by_label(control).bounding_box().unwrap();
        assert!(
            bounds.y0 >= 0. && bounds.y1 <= 560. && bounds.x0 >= 0. && bounds.x1 <= 760.,
            "{bounds:?}"
        );
    }
}

#[test]
fn copied_lines_make_uncited_text_traceable_without_inventing_citations() {
    let port = ollama(|_| {
        ndjson(
            &["L2 | Trial B: 440 Hz, loud. Sand formed a more intricate pattern."],
            Duration::ZERO,
        )
    });
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    h.get_by_label("Load sample question").click();
    frames(&mut h, 3);
    h.get_by_label("Send").click();
    wait_until(&mut h, "uncited reply", |a| !a.busy());
    assert!(
        h.query_by_label_contains("No source references found")
            .is_some()
    );
    assert!(h.query_by_label("Exact text matches").is_some());
    let exported: serde_json::Value =
        serde_json::from_str(&h.state().receipt.as_ref().unwrap().export()).unwrap();
    assert_eq!(exported["references"], serde_json::json!([]));
    assert!(exported["request"].get("copied").is_none());
    h.get_by_label("S1 · plate-notes.txt · Line 2").click();
    frames(&mut h, 5);
    h.get_by_label("Attach matching line").click();
    frames(&mut h, 3);
    let text = &h.state().attachment.texts().next().unwrap().content;
    assert!(
        matches!(text, attachments::Content::Text(t) if t.starts_with("Trial B:") && !t.contains("Trial A"))
    );
    assert!(!h.state().busy());
}

#[test]
fn starter_prompts_follow_the_current_selection_and_never_send_it() {
    let mut app = james(Some("local"));
    for name in ["east.txt", "west.txt"] {
        app.attachment
            .add(attachments::Attachment {
                id: 0,
                name: name.into(),
                content: attachments::Content::Text("Private data".into()),
            })
            .unwrap();
    }
    let mut h = harness(app);
    h.get_by_label("Compare sources").click();
    frames(&mut h, 3);
    assert!(h.state().draft.starts_with("Compare the attached sources"));
    assert!(h.get_by_label("Find action items").is_disabled());
    assert!(h.state().messages.is_empty() && !h.state().busy());
    assert_eq!(h.state().attachment.len(), 2);
}

#[test]
fn installation_guides_keep_the_current_target_until_a_real_selection() {
    let mut app = james_on(closed_port(), Some("local"), SetupStep::ModelApp);
    let old = app.target();
    app.prefs.reduce_motion = true;
    let mut h = harness(app);
    for (tab, words) in [
        ("LM Studio", "Graphical setup"),
        ("Ollama", "Runs in the background"),
        ("llama.cpp", "Use an existing GGUF"),
        ("Other server", "Enter the port on the next screen"),
    ] {
        h.get_by_label(tab).click();
        frames(&mut h, 3);
        assert!(h.query_by_label_contains(words).is_some());
        assert_eq!(h.state().target(), old);
        assert!(!h.state().busy());
    }
    h.get_by_label("My model app is running").click();
    frames(&mut h, 3);
    assert_eq!(h.state().setup.step, SetupStep::Connect);
    assert_eq!(h.state().target(), old);
    assert!(h.query_by_label("Discover models").is_some());
    h.state_mut().connection.guide(LocalProvider::LlamaCpp);
    frames(&mut h, 3);
    h.get_by_label("Use a different port").click();
    frames(&mut h, 3);
    assert_eq!(
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Port on this computer")
            .value()
            .as_deref(),
        Some("8080")
    );
    assert_eq!(h.state().target(), old);
}
