use super::*;

fn drop_files(h: &mut Harness<'static, JamesApp>, paths: &[PathBuf]) {
    h.input_mut().dropped_files = paths
        .iter()
        .map(|path| egui::DroppedFile {
            path: Some(path.clone()),
            ..Default::default()
        })
        .collect();
    wait_until(h, "attachment batch", |app| app.worker.is_none());
}

#[test]
fn drop_review_remove_and_send_use_only_the_frozen_selection() {
    let seen = Arc::new(Mutex::new(String::new()));
    let body = Arc::clone(&seen);
    let port = ollama(move |request| {
        *body.lock().unwrap() = request.to_owned();
        ndjson(&["Received."], Duration::ZERO)
    });
    let mut h = harness(james_on(port, Some("gemma3:4b"), SetupStep::Done));
    let dir = h.state().session.parent().unwrap();
    let notes = dir.join("notes.txt");
    let image = dir.join("graph.png");
    let private = dir.join("private.txt");
    std::fs::write(&notes, "Frozen text").unwrap();
    std::fs::write(&private, "Do not send this").unwrap();
    image::RgbaImage::from_pixel(8, 4, image::Rgba([10, 20, 30, 255]))
        .save(&image)
        .unwrap();
    type_message(&mut h, "Compare the text and graph");
    drop_files(&mut h, &[notes.clone(), image.clone(), private]);
    assert_eq!(h.state().attachment.len(), 3);
    std::fs::remove_file(image).unwrap();
    std::fs::write(&notes, "Other text").unwrap();
    h.get_by_label("graph.png").click();
    frames(&mut h, 3);
    assert!(h.query_by_label("Image preview of graph.png").is_some());
    h.get_by_label("1 · notes.txt").click();
    frames(&mut h, 2);
    assert!(h.query_by_label("Frozen text").is_some());
    h.get_by_label("3 · private.txt").click();
    frames(&mut h, 2);
    assert!(h.query_by_label("Do not send this").is_some());
    h.get_by_label("Remove").click();
    frames(&mut h, 2);
    assert_eq!(h.state().attachment.len(), 2);
    h.get_by_label("Done").click();
    frames(&mut h, 2);
    assert!(!h.state().show_attachment);
    assert_eq!(h.state().draft, "Compare the text and graph");
    assert!(seen.lock().unwrap().is_empty());
    h.get_by_label("Send").click();
    wait_until(&mut h, "mixed attachment reply", |app| app.worker.is_none());
    let request = seen.lock().unwrap();
    assert!(request.contains("Frozen text"));
    assert!(!request.contains("Other text") && !request.contains("Do not send this"));
    let wire: serde_json::Value = serde_json::from_str(&request).unwrap();
    let images = wire["messages"].as_array().unwrap().last().unwrap()["images"]
        .as_array()
        .unwrap();
    assert_eq!(images.len(), 1);
    let png = STANDARD.decode(images[0].as_str().unwrap()).unwrap();
    let pixels = image::load_from_memory(&png).unwrap().to_rgba8();
    assert_eq!(pixels.dimensions(), (8, 4));
    assert_eq!(pixels.get_pixel(0, 0).0, [10, 20, 30, 255]);
    assert!(h.state().attachment.is_empty());
}

#[test]
fn rejected_or_cancelled_drop_leaves_the_original_draft_intact() {
    let mut h = harness(james(Some("gemma3:4b")));
    let dir = h.state().session.parent().unwrap();
    let kept = dir.join("kept.md");
    let other = dir.join("other.txt");
    let invalid = dir.join("empty.txt");
    std::fs::write(&kept, "Keep me").unwrap();
    std::fs::write(&other, "Later").unwrap();
    std::fs::write(&invalid, "").unwrap();
    type_message(&mut h, "Keep my draft");
    drop_files(&mut h, &[kept]);
    drop_files(&mut h, &[other.clone(), invalid]);
    assert_eq!(h.state().tone, Tone::Error);
    assert!(h.state().status.contains("No files added. empty.txt"));
    assert_eq!(h.state().attachment.len(), 1);
    drop_files(&mut h, &vec![other.clone(); attachments::MAX_FILES]);
    assert!(h.state().status.contains("up to 8"));
    h.input_mut().dropped_files = vec![
        egui::DroppedFile {
            path: Some(other.clone()),
            ..Default::default()
        },
        egui::DroppedFile::default(),
    ];
    frames(&mut h, 2);
    assert!(h.state().status.contains("local path"));
    h.state_mut().attach_files(vec![other]);
    h.state_mut().stop();
    wait_until(&mut h, "cancelled load", |app| app.worker.is_none());
    assert_eq!(h.state().attachment.len(), 1);
    assert_eq!(h.state().attachment.iter().next().unwrap().name, "kept.md");
    assert_eq!(h.state().draft, "Keep my draft");
    assert!(h.state().messages.is_empty());
}

#[test]
fn compact_attachment_review_stays_inside_the_window() {
    for scale in [1.0, 2.0] {
        let mut app = james(Some("gemma3:4b"));
        app.compact = true;
        app.show_attachment = true;
        app.prefs.text_scale = scale;
        let mut h = harness_sized(app, egui::vec2(310.0, 470.0), 1.0);
        let path = h
            .state()
            .session
            .parent()
            .unwrap()
            .join(format!("{}.txt", "wide".repeat(18)));
        std::fs::write(&path, "One short line").unwrap();
        drop_files(&mut h, &[path.clone(), path]);
        frames(&mut h, 3);
        let width = f64::from(h.ctx.screen_rect().width() * h.ctx.pixels_per_point());
        let first_tab = format!("1 · {}…", "wide".repeat(7));
        for label in [
            "Attachment file path",
            "Attach",
            &first_tab,
            "Remove",
            "Done",
        ] {
            let rect = h.get_by_label(label).bounding_box().unwrap();
            assert!(
                rect.x0 >= 0.0 && rect.x1 <= width,
                "{label}: {rect:?} {width}"
            );
        }
    }
}

#[test]
fn drops_need_a_visible_composer_and_identical_names_open_the_right_copy() {
    let mut h = harness(james(None));
    let root = h.state().session.parent().unwrap().to_path_buf();
    let a = root.join("notes.md");
    let b = root.join("sub/notes.md");
    std::fs::create_dir(root.join("sub")).unwrap();
    std::fs::write(&a, "First").unwrap();
    std::fs::write(&b, "Second").unwrap();
    h.input_mut().hovered_files.push(egui::HoveredFile {
        path: Some(a.clone()),
        ..Default::default()
    });
    frames(&mut h, 3);
    h.get_by_label("Finish setup before attaching files.");
    h.input_mut().hovered_files.clear();
    drop_files(&mut h, &[a.clone(), b.clone()]);
    assert!(h.state().attachment.is_empty());
    h.state_mut().setup.step = SetupStep::Done;
    frames(&mut h, 2);
    drop_files(&mut h, &[a, b]);
    h.get_by_label("notes.md (2)").click();
    frames(&mut h, 3);
    h.get_by_label("Second");
    h.get_by_label("Remove").click();
    frames(&mut h, 2);
    h.get_by_label("First");
    h.get_by_label("Remove").click();
    frames(&mut h, 2);
    h.get_by_label("Done").click();
    frames(&mut h, 2);
    assert!(!h.state().show_attachment);
    assert!(h.state().attachment.is_empty());
}
