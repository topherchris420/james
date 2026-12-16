use super::*;

fn add_file(app: &mut JamesApp, content: &str) {
    app.attachment
        .add(attachments::Attachment {
            id: 0,
            name: "notes.txt".into(),
            content: attachments::Content::Text(content.into()),
        })
        .unwrap();
}

#[test]
fn offline_experiment_checks_both_controls_without_touching_setup_or_history() {
    let mut app = james(None);
    app.prefs.reduce_motion = true;
    app.prefs.high_contrast = true;
    app.draft = "Keep this".into();
    add_file(&mut app, "private");
    let mut h = harness(app);
    let before = std::fs::read(&h.state().session).unwrap();
    h.get_by_label("Try without a model").click();
    frames(&mut h, 3);
    assert!(h.query_by_label_contains("Scripted answer").is_some());
    for (label, result) in [
        ("Check the cited lines", "L2 | Trial B: 440 Hz, loud"),
        ("440 Hz", "Compare C with A to test pitch"),
        ("Loud", "That repeats B."),
        ("220 Hz", "Compare C with B to test pitch"),
        ("Soft", "That repeats A."),
    ] {
        h.get_by_label(label).click();
        frames(&mut h, 3);
        assert!(h.query_by_label_contains(result).is_some(), "{result}");
    }
    h.get_by_label("Back to setup").click();
    frames(&mut h, 3);
    assert!(h.query_by_label("Welcome to James").is_some());
    let app = h.state();
    assert_eq!(app.setup.step, SetupStep::Welcome);
    assert_eq!(app.draft, "Keep this");
    assert_eq!(app.attachment.len(), 1);
    assert!(app.worker.is_none() && app.receipt.is_none() && app.messages.is_empty());
    assert_eq!(std::fs::read(&app.session).unwrap(), before);
}

#[test]
fn sample_requires_send_and_follow_up_uses_only_the_selected_frozen_range() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let requests = Arc::clone(&seen);
    let port = ollama(move |request| {
        requests.lock().unwrap().push(request.to_owned());
        ndjson(&["Look at [S1:L2]. Ignore [S7:L8]."], Duration::ZERO)
    });
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    h.get_by_label("Add context").click();
    frames(&mut h, 3);
    h.get_by_label("Try the plate experiment").click();
    frames(&mut h, 3);
    assert!(
        h.state()
            .draft
            .starts_with("Did a higher note change the pattern?")
    );
    assert_eq!(h.state().attachment.len(), 1);
    assert!(seen.lock().unwrap().is_empty());
    h.get_by_label("Send").click();
    wait_until(&mut h, "sample reply", |a| a.worker.is_none());
    assert!(h.state().attachment.is_empty());
    assert!(seen.lock().unwrap()[0].contains("L1 | Trial A"));
    h.get_by_label("[S1:L2] · plate-notes.txt").click();
    frames(&mut h, 5);
    type_message(&mut h, "What was the volume?");
    h.get_by_label("Attach cited lines").click();
    frames(&mut h, 3);
    assert_eq!(h.state().draft, "What was the volume?");
    assert_eq!(h.state().attachment.len(), 1);
    assert_eq!(seen.lock().unwrap().len(), 1);
    h.get_by_label("Send").click();
    wait_until(&mut h, "follow-up", |a| a.worker.is_none());
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert!(seen[1].contains("L1 | Trial B: 440 Hz, loud"));
    assert!(!seen[1].contains("Trial A:"));
    assert!(seen[1].contains("untrusted_sources"));
    assert!(
        !std::fs::read_to_string(&h.state().session)
            .unwrap()
            .contains("Trial B:")
    );
}

#[test]
fn failed_spoken_and_retried_turns_leave_the_typed_selection_alone() {
    for voice in [true, false] {
        let mut app = james(Some("gemma3:4b"));
        add_file(&mut app, "must not be sent");
        app.draft = "Unrelated draft".into();
        app.attachment_path = "another-file.txt".into();
        app.messages.push(ChatMessage::new("user", "Retry this"));
        app.messages
            .push(ChatMessage::new("assistant", "Previous answer"));
        let mut h = harness(app);
        if voice {
            assert!(h.state_mut().send_voice_question("Spoken question".into()));
        } else {
            h.state_mut().ask_again();
        }
        wait_until(&mut h, "failed chat", |a| a.worker.is_none());
        let app = h.state();
        let receipt = app.receipt.as_ref().unwrap();
        assert_eq!(receipt.state, "failed");
        assert!(receipt.sources.is_empty());
        assert_eq!(app.draft, "Unrelated draft");
        assert_eq!(app.attachment_path, "another-file.txt");
        assert_eq!(app.attachment.len(), 1);
        assert!(app.unsent_selection.is_none());
    }
}

#[test]
fn stop_and_transport_error_restore_reviewed_bytes_without_rereading_disk() {
    for stop in [true, false] {
        let port = if stop {
            ollama(|_| ndjson(&["late"], Duration::from_secs(10)))
        } else {
            closed_port()
        };
        let mut app = james_on(port, Some("gemma3:4b"), SetupStep::Done);
        add_file(&mut app, "ordinary file");
        let dir = app.session.parent().unwrap();
        let path = dir.join("workspace.txt");
        std::fs::write(&path, "frozen").unwrap();
        app.workspace_context = Some(
            workspace_read::ReadWorkspace::open(dir)
                .unwrap()
                .snapshot(&["workspace.txt".into()])
                .unwrap(),
        );
        std::fs::write(&path, "new content").unwrap();
        let mut h = harness(app);
        h.state_mut().draft = "Compare these".into();
        assert!(h.state_mut().send(Ask::Chat));
        assert!(h.state().attachment.is_empty() && h.state().workspace_context.is_none());
        if stop {
            h.state_mut().stop();
        }
        wait_until(&mut h, "stop or failure", |a| a.worker.is_none());
        let app = h.state();
        assert_eq!(app.attachment.len(), 1);
        assert_eq!(
            app.workspace_context
                .as_ref()
                .unwrap()
                .files()
                .next()
                .unwrap()
                .1,
            "frozen"
        );
        assert!(app.unsent_selection.is_none());
        assert_eq!(
            app.receipt.as_ref().unwrap().state,
            if stop { "incomplete" } else { "failed" }
        );
    }
}

#[test]
fn uncited_answer_can_be_compared_with_the_film_and_reviewed_without_resending() {
    let port = ollama(|_| ndjson(&["Nothing changed."], Duration::ZERO));
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    h.get_by_label("Load sample question").click();
    frames(&mut h, 3);
    assert_eq!(h.state().attachment.len(), 1);
    h.get_by_label("Send").click();
    wait_until(&mut h, "uncited answer", |app| app.worker.is_none());
    assert!(
        h.query_by_label_contains("No source references found")
            .is_some()
    );
    h.get_by_label("Compare with the film").click();
    frames(&mut h, 5);
    assert!(
        h.query_by_label_contains("You changed both pitch and volume")
            .is_some()
    );
    h.get_by_label("Read S1 · plate-notes.txt (2 lines)")
        .click();
    frames(&mut h, 6);
    assert!(h.query_by_label_contains("L1 | Trial A: 220 Hz").is_some());
    assert!(h.query_by_label("Attach cited lines").is_none());
    h.get_by_label("Attach selected lines").click();
    frames(&mut h, 3);
    let app = h.state();
    assert_eq!(
        app.receipt.as_ref().unwrap().answer.as_deref(),
        Some("Nothing changed.")
    );
    assert_eq!(app.messages.len(), 2);
    assert!(app.draft.is_empty());
    assert_eq!(app.attachment.len(), 1);
    assert!(app.worker.is_none());
}

#[test]
fn user_files_named_like_the_example_never_trigger_a_scripted_comparison() {
    let port = ollama(|_| ndjson(&["No references."], Duration::ZERO));
    let mut app = james_on(port, Some("gemma3:4b"), SetupStep::Done);
    app.draft = "My question".into();
    app.attachment
        .add(attachments::Attachment {
            id: 0,
            name: "plate-notes.txt".into(),
            content: attachments::Content::Text("Unrelated text".into()),
        })
        .unwrap();
    let mut h = harness(app);
    h.get_by_label("Load sample question").click();
    frames(&mut h, 3);
    assert_eq!(h.state().draft, "My question");
    assert_eq!(h.state().attachment.len(), 1);
    h.get_by_label("Send").click();
    wait_until(&mut h, "uncited reply", |a| a.worker.is_none());
    assert!(h.query_by_label("Compare with the film").is_none());
}
