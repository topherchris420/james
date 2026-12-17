use super::*;

const FIELD: &str = "Find in conversation";

#[test]
fn find_scrolls_between_messages_without_using_the_draft_or_contacting_a_model() {
    let mut app = james(Some("gemma3:4b"));
    app.messages = (0..34)
        .map(|i| match i {
            1 => ChatMessage::new("user", "Change [3.2] and verify [3.2]."),
            30 => ChatMessage::new("assistant", "Verified [3.2]."),
            _ => ChatMessage::new("assistant", format!("Other message {i}.")),
        })
        .collect();
    app.draft = "Keep my [3.2] draft".into();
    let messages = app.messages.clone();
    let mut h = harness(app);
    h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
    frames(&mut h, 2);
    assert!(h.get_by_label(FIELD).is_focused());
    h.get_by_label(FIELD).type_text("[3.2]");
    frames(&mut h, 32);
    let in_view = |h: &Harness<'static, JamesApp>, name: &str| {
        let label = h.get_by_label(name).bounding_box().unwrap();
        let top = h.get_by_label(FIELD).bounding_box().unwrap().y1;
        let bottom = h
            .get_by_label("Message to James")
            .bounding_box()
            .unwrap()
            .y0;
        assert!(
            label.y0 >= top && label.y1 <= bottom,
            "{name} {label:?} outside {top}..{bottom}"
        );
    };
    in_view(&h, "You · match");
    assert!(h.query_by_label("1 of 2 messages").is_some());
    h.press_key(egui::Key::Enter);
    frames(&mut h, 32);
    in_view(&h, "James · match");
    assert!(h.query_by_label("2 of 2 messages").is_some());
    assert!(h.get_by_label(FIELD).is_focused());
    h.press_key_modifiers(egui::Modifiers::SHIFT, egui::Key::Enter);
    frames(&mut h, 3);
    assert_eq!(h.state().find.selected(), Some(1));
    h.get_by_label("Previous").click();
    frames(&mut h, 3);
    assert_eq!(h.state().find.selected(), Some(30));
    h.get_by_label("Next").click();
    frames(&mut h, 3);
    assert_eq!(h.state().find.selected(), Some(1));
    h.press_key(egui::Key::Escape);
    frames(&mut h, 3);
    assert!(h.query_by_label(FIELD).is_none());
    assert!(h.get_by_label("Message to James").is_focused());
    assert_eq!(h.state().messages, messages);
    assert_eq!(h.state().draft, "Keep my [3.2] draft");
    assert!(h.state().worker.is_none());
    assert!(h.state().receipt.is_none());
}

#[test]
fn find_stays_out_of_saved_chats_and_resets_its_text_and_undo_on_switch() {
    let mut app = james(Some("gemma3:4b"));
    app.messages.push(ChatMessage::new("user", "First note"));
    let id = conversations::archive(
        &mut app.archives,
        &[
            ChatMessage::new("user", "Second note"),
            ChatMessage::new("assistant", "The star is RÉGULUS."),
        ],
    )
    .unwrap();
    let mut h = harness(app);
    h.get_by_label("Find").click();
    frames(&mut h, 2);
    h.get_by_label(FIELD).type_text("only in memory");
    frames(&mut h, 3);
    assert!(h.query_by_label("No matching messages").is_some());
    assert!(h.get_by_label("Next").is_disabled());
    h.state_mut().request_conversation(id);
    frames(&mut h, 3);
    assert!(h.query_by_label(FIELD).is_none());
    let saved = std::fs::read_to_string(&h.state().session).unwrap();
    assert!(!saved.contains("only in memory"));
    h.get_by_label("Find").click();
    frames(&mut h, 2);
    h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    frames(&mut h, 2);
    assert!(h.query_by_label("No matching messages").is_none());
    h.get_by_label(FIELD).type_text("régulus");
    frames(&mut h, 3);
    assert!(h.query_by_label("1 matching message").is_some());
    h.get_by_label("Close find").click();
    frames(&mut h, 3);
    assert!(h.get_by_label("Message to James").is_focused());
}

#[test]
fn history_explains_matches_outside_the_title() {
    let mut app = james(Some("gemma3:4b"));
    conversations::archive(
        &mut app.archives,
        &[
            ChatMessage::new("user", "Whale watching"),
            ChatMessage::new("assistant", "<think>hidden</think>The whale is a mammal."),
        ],
    );
    let mut h = harness(app);
    h.get_by_label("History").click();
    frames(&mut h, 2);
    let snippet = "James · The whale is a mammal.";
    assert!(h.query_by_label(snippet).is_none());
    h.get_by_label("Search conversation history")
        .type_text("whale MAMMAL");
    frames(&mut h, 3);
    assert!(h.query_by_label(snippet).is_some());
    h.get_by_label("Clear search").click();
    frames(&mut h, 3);
    assert!(h.query_by_label(snippet).is_none());
}

#[test]
fn find_does_not_steal_escape_from_a_running_reply() {
    let port = ollama(|_| ndjson(&["Later"], Duration::from_secs(3)));
    let mut app = james_on(port, Some("gemma3:4b"), SetupStep::Done);
    app.draft = "Send this".into();
    let mut h = harness(app);
    h.get_by_label("Send").click();
    frames(&mut h, 3);
    h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
    frames(&mut h, 3);
    assert!(h.get_by_label(FIELD).is_focused());
    assert!(h.state().busy());
    h.press_key(egui::Key::Escape);
    frames(&mut h, 2);
    assert!(
        h.state()
            .worker
            .as_ref()
            .is_none_or(|worker| worker.cancel.is_cancelled())
    );
    assert!(h.query_by_label(FIELD).is_none());
}

#[test]
fn find_in_companion_keeps_the_selected_message_visible() {
    for scale in [1.0, 1.5, 2.0] {
        let mut app = james(Some("local"));
        app.messages = vec![
            ChatMessage::new("user", "Earlier question"),
            ChatMessage::new("assistant", "Earlier answer."),
            ChatMessage::new("user", "Another question"),
            ChatMessage::new("assistant", "Last answer."),
        ];
        app.compact = true;
        app.prefs.text_scale = scale;
        let mut h = harness_sized(app, egui::vec2(380.0, 460.0), 1.0);
        h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
        frames(&mut h, 3);
        h.get_by_label(FIELD).type_text("answer");
        frames(&mut h, 32);
        let top = h.get_by_label("Close find").bounding_box().unwrap().y1;
        let bottom = h
            .query_by_label("Message to James")
            .map_or(460.0, |node| node.bounding_box().unwrap().y0);
        let selected = h.get_by_label("James · match").bounding_box().unwrap();
        let text = h.get_by_label("Earlier answer.").bounding_box().unwrap();
        assert!(
            selected.y0 >= top && selected.y1 <= text.y0 && text.y1 < bottom,
            "at {scale}x, {selected:?} and {text:?} should lie within {top}..{bottom}"
        );
        if scale == 2.0 {
            let actions = h.query_all_by_label("Message actions").next().unwrap();
            assert!(actions.bounding_box().unwrap().x0 > selected.x1);
            actions.click();
            frames(&mut h, 3);
            assert!(h.query_by_label("Read aloud").is_some());
        }
        h.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::L);
        frames(&mut h, 3);
        assert!(h.query_by_label(FIELD).is_none());
        assert!(h.get_by_label("Message to James").is_focused());
    }
}

#[test]
fn saved_search_and_results_fit_the_small_companion_at_high_zoom() {
    let mut app = james(Some("local"));
    app.compact = true;
    app.prefs.text_scale = 2.0;
    app.show_history = true;
    conversations::archive(
        &mut app.archives,
        &[
            ChatMessage::new("user", "Launch"),
            ChatMessage::new("assistant", "Use the north entrance."),
        ],
    );
    let mut h = harness_sized(app, egui::vec2(380.0, 460.0), 1.0);
    let query = "Search conversation history";
    h.get_by_label(query).focus();
    frames(&mut h, 3);
    h.get_by_label(query).type_text("north");
    frames(&mut h, 3);
    for label in [
        query,
        "Clear search",
        "Open conversation",
        "James · Use the north entrance.",
        "Delete",
    ] {
        let bounds = h.get_by_label(label).bounding_box().unwrap();
        assert!(
            bounds.x0 >= 0.0 && bounds.x1 <= 380.0,
            "{label} at {bounds:?}"
        );
        if label == query {
            assert!(bounds.y0 >= 0.0 && bounds.y1 <= 460.0, "{bounds:?}");
        }
    }
    h.get_by_label("Open conversation").focus();
    frames(&mut h, 32);
    let visible = h.get_by_label("Open conversation").bounding_box().unwrap();
    assert!(visible.y0 >= 0.0 && visible.y1 <= 460.0, "{visible:?}");
    h.press_key(egui::Key::Enter);
    frames(&mut h, 3);
    assert!(!h.state().show_history);
    assert_eq!(h.state().messages[1].content, "Use the north entrance.");
}
