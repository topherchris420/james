use super::*;

const COMPARE: &str = "Compare text locally";
const BEFORE: &str = "We meet in room 402 on Friday at 11.";
const AFTER: &str = "We meet in room 407 on Friday at 11.";
const SHARED: &str = "Bring your visitor badge to reception.";
const OLD_END: &str = "Lunch starts at noon.";
const NEW_END: &str = "Lunch starts at one.";

fn attach_revisions(app: &mut JamesApp) {
    // File names deliberately sort in the opposite order from the selection.
    for (name, room, lunch) in [
        ("original.txt", BEFORE, OLD_END),
        ("amended.txt", AFTER, NEW_END),
    ] {
        app.attachment
            .add(attachments::Attachment {
                id: 0,
                name: name.into(),
                content: attachments::Content::Text(format!("{room}\n{SHARED}\n{lunch}")),
            })
            .unwrap();
    }
}

fn check_room_change(h: &Harness<'static, JamesApp>) {
    let before = h.get_by_label_contains(BEFORE).bounding_box().unwrap();
    let after = h.get_by_label_contains(AFTER).bounding_box().unwrap();
    assert!(
        before.y0 < after.y0 || before.x0 < after.x0,
        "show the original before the amendment"
    );
    for text in [SHARED, OLD_END, NEW_END] {
        assert!(h.query_by_label_contains(text).is_none(), "{text}");
    }
}

fn expand(h: &mut Harness<'static, JamesApp>) {
    assert!(h.query_by_label_contains(BEFORE).is_none());
    assert!(h.query_by_label_contains(AFTER).is_none());
    h.get_by_label_contains(COMPARE).click();
    frames(h, 5);
    check_room_change(h);
}

fn check_forgotten(h: &Harness<'static, JamesApp>) {
    let saved = std::fs::read_to_string(&h.state().session).unwrap();
    for text in [COMPARE, BEFORE, AFTER, SHARED, OLD_END, NEW_END] {
        assert!(h.query_by_label_contains(text).is_none(), "{text}");
        assert!(!saved.contains(text), "{text} leaked into saved history");
    }
}

#[test]
fn compare_without_a_model_pages_through_changes_and_clears_with_the_draft() {
    let mut app = james_on(closed_port(), None, SetupStep::Done);
    app.prefs.reduce_motion = true;
    attach_revisions(&mut app);
    let mut h = harness(app);
    expand(&mut h);
    h.get_by_label("Next change").click();
    frames(&mut h, 3);
    for text in [OLD_END, NEW_END] {
        assert!(h.query_by_label_contains(text).is_some(), "{text}");
    }
    for text in [BEFORE, AFTER, SHARED] {
        assert!(h.query_by_label_contains(text).is_none(), "{text}");
    }
    h.get_by_label("Previous change").click();
    frames(&mut h, 3);
    check_room_change(&h);
    assert_eq!(h.state().attachment.len(), 2);
    assert!(h.state().draft.is_empty() && h.state().messages.is_empty());
    assert!(h.state().receipt.is_none() && !h.state().busy());
    h.get_by_label("New conversation").click();
    frames(&mut h, 3);
    h.get_by_label("Start new conversation").click();
    frames(&mut h, 3);
    assert!(h.state().attachment.is_empty());
    check_forgotten(&h);
}

#[test]
fn compare_in_review_and_under_the_answer_never_sends_an_extra_request() {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&calls);
    let port = ollama(move |_| {
        seen.fetch_add(1, Ordering::SeqCst);
        ndjson(&["The room changed."], Duration::ZERO)
    });
    let mut app = james_on(port, Some("gemma3:4b"), SetupStep::Done);
    app.prefs.reduce_motion = true;
    // An existing chat makes this a test of the review dialog alone, with
    // no empty-chat comparison control behind it.
    app.messages
        .push(ChatMessage::new("user", "Earlier question"));
    app.messages
        .push(ChatMessage::new("assistant", "Earlier answer."));
    app.draft = "What changed?".into();
    attach_revisions(&mut app);
    let mut h = harness_sized(app, egui::vec2(1120.0, 1040.0), 1.0);
    wait_until(&mut h, "model details", |app| app.info_now().is_some());
    h.get_by_label("Review").click();
    frames(&mut h, 4);
    expand(&mut h);
    assert!(h.state().preview.is_some() && h.state().receipt.is_none());
    assert_eq!(h.state().draft, "What changed?");
    assert_eq!(calls.load(Ordering::SeqCst), 0);

    h.get_by_label("Send this request").click();
    wait_until(&mut h, "answer", |app| {
        app.messages.len() == 4 && !app.busy()
    });
    assert!(h.state().attachment.is_empty());
    let sources = &h.state().receipt.as_ref().unwrap().sources;
    assert_eq!(sources[0].lines[0], BEFORE);
    assert_eq!(sources[1].lines[0], AFTER);
    expand(&mut h);
    h.get_by_label("Request evidence").click();
    frames(&mut h, 3);
    h.get_by_label("Forget request evidence").click();
    frames(&mut h, 3);
    assert!(h.state().receipt.is_none());
    assert_eq!(h.state().messages.len(), 4);
    check_forgotten(&h);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}
