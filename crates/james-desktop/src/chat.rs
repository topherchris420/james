//! The conversation: who James is talking to, the messages, and the composer.
use crate::{Ask, JamesApp, Page, Tone, attachments, guide, markdown, pages, theme, voice};
use eframe::egui::{self, RichText};
use james_models::{ChatMessage, Support};

const EXAMPLES: [(&str, &str); 3] = [
    (
        "Check a claim",
        "Help me check a claim. What evidence would support it, and what would change my mind?",
    ),
    (
        "Plan an experiment",
        "Help me design a small experiment with a control and a measurable outcome.",
    ),
    (
        "Interpret a result",
        "What should I check before trusting a result from a simulation?",
    ),
];
const HISTORY_SEARCH: &str = "history-search";

/// A compact line in the title bar: which model, through which app, and
/// whether its server says it runs somewhere else.
pub fn connection_badge(app: &mut JamesApp, ui: &mut egui::Ui) {
    let model = app.model.trim().to_owned();
    if model.is_empty() {
        if ui
            .button("No model connected")
            .on_hover_text("Connect a model on this computer")
            .clicked()
        {
            app.page = if app.setup_done() {
                Page::Settings
            } else {
                Page::Chat
            };
            ui.close_menu();
        }
        return;
    }
    let remote = app.remote_destination();
    let (text, color) = match &remote {
        Some(_) => (
            format!("{model} · runs elsewhere"),
            ui.visuals().warn_fg_color,
        ),
        None => (
            format!("{model} · {}", app.provider.label()),
            theme::accent(ui),
        ),
    };
    let hover = match remote {
        Some(host) => format!(
            "{} on this computer (port {}) says this model runs on {host}. Your messages leave this computer through it.",
            app.provider.label(),
            app.port.trim()
        ),
        None => format!(
            "James talks only to {} on this computer (127.0.0.1, port {}). That app decides where the model runs; LM Studio, Ollama and llama.cpp run models on this computer unless you set them up otherwise.",
            app.provider.label(),
            app.port.trim()
        ),
    };
    if ui
        .add(
            egui::Button::new(RichText::new(text).color(color))
                .frame(false)
                .truncate(),
        )
        .on_hover_text(hover)
        .clicked()
    {
        app.page = Page::Settings;
        ui.close_menu();
    }
}

/// What the server says about the current model, in one or two short lines.
pub fn model_facts(app: &JamesApp, ui: &mut egui::Ui) {
    if let Some(host) = app.remote_destination() {
        ui.colored_label(ui.visuals().warn_fg_color, format!(
            "{} says this model runs on {host}, not on this computer. What you send it leaves this computer.",
            app.provider.label()));
    }
    let Some(info) = app.info_now() else {
        if app.connection.probing() {
            ui.small("Asking the model server what this model can do…");
        }
        return;
    };
    if info.is_unknown() {
        ui.small("The model server didn't say what this model can do. Screen questions may or may not work.");
        return;
    }
    let mut facts = Vec::new();
    facts.push(match info.vision {
        Support::Yes => "can read images".to_owned(),
        Support::No => "can't read images".to_owned(),
        Support::Unknown => "image support not stated".to_owned(),
    });
    if info.chat == Support::No {
        facts.push("not a chat model".to_owned());
    }
    if let Some(tokens) = info.context_tokens {
        facts.push(format!("{tokens}-token context window"));
    }
    match info.loaded {
        Some(true) => facts.push("loaded".to_owned()),
        Some(false) => facts.push("loads on first use".to_owned()),
        None => {}
    }
    ui.small(format!(
        "{}: {} (according to {}).",
        app.model.trim(),
        facts.join(", "),
        app.provider.label()
    ))
    .on_hover_text(format!(
        "James asked {} on this computer ({}). It never guesses from a model's name.",
        app.provider.label(),
        info.source.unwrap_or("its model list")
    ));
    if info.chat == Support::No {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "This model can't chat (it is probably an embedding model). Choose another model in Settings.",
        );
    }
}

/// The checklist for a Guide me answer, beside its screenshot with the steps
/// marked while that answer and that screenshot are both current. The list
/// itself shows even when the model gave no numbers to point with. Returns
/// whether the desktop overlay needs synchronizing, and whether an advisory
/// check of the last ticked-off step was requested.
fn guide_screenshot(
    shown: Option<&mut guide::GuidePlan>,
    screen: Option<&crate::Screen>,
    ui: &mut egui::Ui,
    answer: &str,
) -> (bool, bool) {
    let (Some(shown), Some(screen)) = (shown, screen) else {
        return (false, false);
    };
    if shown.answer != answer || shown.screenshot != screen.at {
        return (false, false);
    }
    ui.add_space(4.0);
    if shown.marks.is_empty() {
        ui.small(
            "No numbers for this Guide me answer; the steps below are all there is to follow.",
        );
    } else {
        let response = ui.add(
            egui::Image::new(&screen.texture)
                .max_size(egui::vec2(ui.available_width(), 260.0))
                .maintain_aspect_ratio(true),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Image,
                true,
                "Your screenshot with the steps marked",
            )
        });
        let size = (screen.capture.width, screen.capture.height);
        pages::mark_steps(ui, response.rect, &shown.visible_marks(), size);
        ui.small("Your model placed these numbers, and they may be off: find the label each step names before you click.");
    }
    let choices = guide::checklist_ui(shown, ui);
    let sync = guide::apply_choices(shown, choices, true);
    (sync, choices.check)
}

fn message_ui(app: &mut JamesApp, ui: &mut egui::Ui, index: usize, last_answer: bool) {
    let busy = app.busy();
    let selected = app.find.selected() == Some(index);
    let message = &app.messages[index];
    let user = message.role == "user";
    let accent = theme::accent(ui);
    let frame = egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(12, 8))
        .corner_radius(6.0)
        .fill(if user {
            ui.visuals().faint_bg_color
        } else {
            ui.visuals().panel_fill
        });
    let mut copy = false;
    let mut again = false;
    let mut read = false;
    let mut visibility_changed = false;
    let mut check_step = false;
    let shown = frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            let speaker = match (user, selected) {
                (true, true) => "You · match",
                (false, true) => "James · match",
                (true, false) => "You",
                (false, false) => "James",
            };
            ui.label(RichText::new(speaker).strong().color(accent));
            let mut actions = |ui: &mut egui::Ui| {
                copy = ui
                    .small_button("Copy")
                    .on_hover_text("Copy this message")
                    .clicked();
                if !user && last_answer {
                    again = ui
                        .add_enabled(!busy, egui::Button::new("Ask again").small())
                        .on_hover_text("Send your last question again and replace this answer. No files or screenshots. Earlier messages require the original request evidence. Ongoing Lab sharing still applies.")
                        .clicked();
                }
                if !user {
                    read = ui
                        .add_enabled(!busy, egui::Button::new("Read aloud").small())
                        .clicked();
                }
                copy || again || read
            };
            let compact = !user && ui.available_width() < 226.0;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if compact {
                    let menu = ui.menu_button("…", |ui| {
                        if actions(ui) {
                            ui.close_menu();
                        }
                    });
                    menu.response.on_hover_text("Message actions").widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Message actions")
                    });
                } else {
                    actions(ui);
                }
            });
        });
        if selected && let Some(excerpt) = app.find.excerpt(message) {
            crate::find::show_excerpt(ui, &excerpt);
        }
        if user {
            ui.label(&message.content);
        } else {
            markdown::show(ui, &message.content, ("message", index));
            if last_answer {
                (visibility_changed, check_step) = guide_screenshot(
                    app.guide_marks.as_mut(),
                    app.screen.as_ref(),
                    ui,
                    &message.content,
                );
            }
        }
    });
    if selected {
        ui.painter().rect_stroke(
            shown.response.rect,
            6,
            egui::Stroke::new(2.0_f32, accent),
            egui::StrokeKind::Inside,
        );
        if app.find.take_jump() {
            shown.response.scroll_to_me(Some(egui::Align::TOP));
        }
    }
    if visibility_changed {
        app.sync_guide_visibility();
    }
    if check_step {
        app.check_guide_step(ui.ctx());
    }
    if copy {
        ui.ctx().copy_text(app.messages[index].content.clone());
        app.info("Copied.");
    }
    if again {
        app.ask_again();
    }
    if read {
        let text = voice::speakable(&app.messages[index].content);
        app.speak(text);
    }
    if index < app.messages.len() && app.messages[index].role == "assistant" {
        crate::evidence_view::answer(app, ui, index);
    }
}

/// A notice about an internal error in an earlier run, with the saved
/// report so the user can choose to include it in a bug report.
fn crash_notice(app: &mut JamesApp, ui: &mut egui::Ui) {
    let Some(path) = &app.crash_report else {
        return;
    };
    let mut dismiss = false;
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "James ran into an internal error in an earlier session.",
        );
        ui.label("A short report was saved on this computer. It contains the James version, your operating system and where the error happened, not your conversations. Nothing was sent anywhere.");
        ui.small(format!("Report: {}", path.display()));
        ui.horizontal(|ui| {
            ui.hyperlink_to("Report the problem", crate::ISSUES_URL);
            if ui.button("Dismiss and delete the report").clicked() {
                dismiss = true;
            }
        });
    });
    if dismiss && let Some(path) = app.crash_report.take() {
        let _ = std::fs::remove_file(path);
    }
    ui.add_space(8.0);
}

/// A portable Markdown transcript of the visible conversation. Screenshots,
/// unsent drafts, system prompts and action records are never included.
pub fn transcript(messages: &[ChatMessage]) -> String {
    let mut out = String::from("# Conversation with James\n");
    for message in messages {
        let name = match message.role.as_str() {
            "user" => "You",
            "assistant" => "James",
            _ => continue,
        };
        out.push_str(&format!("\n## {name}\n\n{}\n", message.content));
    }
    out
}

/// Stays above the scroll area so conversation controls remain reachable
/// even after a long reply.
pub fn header(app: &mut JamesApp, ui: &mut egui::Ui) {
    let narrow = app.uses_compact_menus(ui.ctx());
    if narrow && ui.ctx().screen_rect().height() < 310.0 {
        ui.spacing_mut().item_spacing.y = 3.0;
    }
    ui.horizontal_wrapped(|ui| {
        if app.narrow_workspace(ui.ctx()) {
            ui.spacing_mut().button_padding.x = 5.0;
            ui.spacing_mut().item_spacing.x = 4.0;
        } else if !narrow {
            ui.heading("Conversation");
        }
        if ui
            .add_enabled(!app.busy(), egui::Button::new("History"))
            .clicked()
        {
            app.show_history = true;
            ui.data_mut(|data| data.insert_temp(egui::Id::new(HISTORY_SEARCH).with("focus"), true));
        }
        if narrow {
            ui.menu_button("Options", |ui| conversation_actions(app, ui));
        } else {
            conversation_actions(app, ui);
        }
    });
    if !narrow && !app.narrow_workspace(ui.ctx()) {
        model_facts(app, ui);
    }
    if !app.keep_history {
        ui.small("This conversation isn't saved: it disappears when you close James (Settings > Privacy).");
    }
    ui.separator();
}

fn conversation_actions(app: &mut JamesApp, ui: &mut egui::Ui) {
    if ui
        .add_enabled(!app.messages.is_empty(), egui::Button::new("Find"))
        .on_hover_text("Find text in this conversation (Ctrl+F, or ⌘F on Mac)")
        .clicked()
    {
        app.find.open();
        ui.close_menu();
    }
    if ui
        .add_enabled(
            !app.busy() && !app.messages.is_empty(),
            egui::Button::new("Copy conversation"),
        )
        .on_hover_text("Copy every message as Markdown, without screenshots or your unsent draft")
        .clicked()
    {
        ui.ctx().copy_text(transcript(&app.messages));
        app.info("Conversation copied as Markdown.");
        ui.close_menu();
    }
    if ui
        .add_enabled(
            !app.busy() && app.has_conversation_context(),
            egui::Button::new("New conversation"),
        )
        .on_hover_text("Start fresh and keep these messages in History (Ctrl+N, or ⌘N on Mac)")
        .clicked()
    {
        app.request_new_conversation();
        ui.close_menu();
    }
    if ui
        .add_enabled(app.receipt.is_some(), egui::Button::new("Request evidence"))
        .clicked()
    {
        app.show_evidence = true;
        ui.close_menu();
    }
}

pub fn history(app: &mut JamesApp, ctx: &egui::Context) {
    if !app.show_history {
        return;
    }
    let mut open = true;
    let mut resume = None;
    let mut remove = None;
    let window = ctx.screen_rect().size();
    let small = window.x < 470.0 || window.y < 520.0;
    let title = if window.x < 300.0 {
        "Chats"
    } else {
        "Conversation history"
    };
    egui::Window::new(title)
        .id(egui::Id::new("Conversation history"))
        .open(&mut open)
        .default_width(440.0)
        .max_size((window - egui::vec2(28.0, 56.0)).max(egui::vec2(120.0, 100.0)))
        .vscroll(small)
        .show(ctx, |ui| {
            if small {
                ui.small(if app.keep_history { "Saved on this computer" } else { "In memory until James closes" });
            } else {
                ui.label(if app.keep_history {
                    "Previous conversations saved on this computer."
                } else {
                    "History is kept in memory until James closes."
                });
                ui.small("Up to 20 previous conversations within the shared history limit. Screenshots, drafts and approvals are not saved in history.");
            }
            ui.horizontal_wrapped(|ui| {
                let id = egui::Id::new(HISTORY_SEARCH);
                let focus = !ui.is_sizing_pass() && ui.data_mut(|data| data.remove_temp::<bool>(id.with("focus"))).unwrap_or_default();
                if focus && app.history_query.is_empty() {
                    // Undo must not restore a previous conversation's search.
                    ui.data_mut(|data| data.remove::<egui::text_edit::TextEditState>(id));
                }
                let search = ui.add(egui::TextEdit::singleline(&mut app.history_query)
                    .id(id)
                    .char_limit(crate::find::QUERY_CHARS)
                    .hint_text("Search saved titles and messages…")
                    .desired_width((ui.available_width() - 8.0).clamp(60.0, 260.0)));
                search.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Search conversation history"));
                if focus {
                    search.request_focus();
                }
                if !app.history_query.is_empty() && ui.button("Clear search").clicked() {
                    app.history_query.clear();
                    search.request_focus();
                }
            });
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default().as_millis().try_into().unwrap_or(u64::MAX);
            let rows = crate::conversations::history_rows(&app.archives, &app.history_query, now);
            if !app.archives.is_empty() && rows.is_empty() {
                ui.label("No saved conversations match. Try a different word.");
            }
            if let Some(id) = app.history_delete.clone() {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    if let Some(conversation) = app.archives.iter().find(|conversation| conversation.id == id) {
                        ui.label(format!("Saved conversation: {}", conversation.title));
                    }
                    ui.label("Delete this saved conversation? This cannot be undone.");
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(!app.busy(), theme::danger(ui, "Delete saved conversation").wrap()).clicked() {
                            remove = Some(id);
                        }
                        if ui.button("Keep conversation").clicked() {
                            app.history_delete = None;
                        }
                    });
                });
            }
            if app.archives.is_empty() {
                ui.add_space(10.0);
                ui.label("No previous conversations yet. Start a New conversation to keep this one here.");
            }
            let mut results = |ui: &mut egui::Ui| {
                if app.has_conversation_context() {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.label(RichText::new("Current conversation").strong());
                        ui.label(crate::conversations::current_title(&app.messages));
                        ui.small(format!("{} messages · your draft stays here", app.messages.len()));
                        if ui.button("Return to current conversation").clicked() {
                            app.show_history = false;
                            app.page = Page::Chat;
                            app.focus_composer = true;
                        }
                    });
                }
                // Rows arrive sorted by group, so each nonempty group is one
                // heading and nothing is grouped or sorted a second time.
                for group in crate::conversations::HistoryGroup::ORDER {
                    let mut grouped = rows.iter().filter(|row| row.group == group).peekable();
                    if grouped.peek().is_none() { continue; }
                    ui.label(RichText::new(group.label()).strong());
                    for row in grouped {
                        ui.push_id(&row.id, |ui| {
                            egui::Frame::group(ui.style()).show(ui, |ui| {
                                ui.label(RichText::new(&row.title).strong());
                                if let Some(excerpt) = &row.excerpt {
                                    crate::find::show_excerpt(ui, excerpt);
                                }
                                ui.small(format!("{} messages · {}", row.message_count, crate::conversations::age_label(row.updated_at, now)));
                                ui.horizontal_wrapped(|ui| {
                                    let open = ui.add_enabled(!app.busy(), egui::Button::new("Open conversation").wrap());
                                    let delete = ui.add_enabled(!app.busy(), egui::Button::new("Delete"));
                                    for control in [&open, &delete] {
                                        if control.gained_focus() {
                                            control.scroll_to_me(None);
                                        }
                                    }
                                    if open.clicked() {
                                        resume = Some(row.id.clone());
                                    }
                                    if delete.clicked() {
                                        app.history_delete = Some(row.id.clone());
                                    }
                                });
                            });
                        });
                    }
                }
            };
            if small {
                results(ui);
            } else {
                egui::ScrollArea::vertical().max_height(420.0).show(ui, results);
            }
        });
    app.show_history &= open;
    if let Some(id) = remove {
        crate::conversations::remove(&mut app.archives, &id);
        app.history_delete = None;
        if app.save_session() {
            app.info("Saved conversation deleted.");
        }
    }
    if let Some(id) = resume {
        app.request_conversation(id);
    }
}

fn starters(app: &mut JamesApp, ui: &mut egui::Ui) {
    ui.label(
        RichText::new("Ask James")
            .strong()
            .size(if app.compact { 20.0 } else { 26.0 }),
    );
    if app.model.is_empty() {
        ui.label(
            "Connect a model to get your first reply. Your draft stays here while you choose one.",
        );
        if ui.add(theme::primary(ui, "Connect a model")).clicked() {
            app.page = Page::Settings;
        }
        crate::comparison::draft(ui, app);
        return;
    }
    let documents = app.draft_documents().count();
    let visual = app.attach_screen || app.attachment.has_images();
    if documents > 0 || visual {
        ui.label("Your selection is ready. Choose a question to edit, then review what goes to your model.");
        let mut prompts = Vec::new();
        if documents == 2 {
            prompts.push(("Compare sources", "Compare the attached sources line by line. Quote each changed line exactly, with a citation like [S1:L1]. Then explain in one short sentence what changed from the first source to the second."));
        } else if documents > 2 {
            prompts.push(("Compare sources", "Compare the attached sources. List agreements, contradictions and gaps. Cite the exact lines from each source for every comparison."));
        }
        if documents > 0 {
            prompts.push(("Summarize with citations", "Summarize the attached material in plain language. Cite the exact lines for each key point and flag anything the sources leave unclear."));
            prompts.push(("Find action items", "List the actions, owners and deadlines explicitly stated in the attached material. Cite each one and mark missing details as unknown."));
        }
        if visual {
            prompts.push(("Describe the image", "Describe what is visible in the attached image or images. Quote legible labels and flag anything too small or unclear to read."));
            prompts.push(("What should I try?", "Look at the attached image. Explain what might be happening, then suggest one safe next step I can take and how to check the result."));
        }
        prompt_buttons(app, ui, &prompts);
        crate::comparison::draft(ui, app);
        return;
    }
    ui.label("Write a question below, drop files here or choose a prompt to edit.");
    let everyday = [
        (
            "Explain a topic",
            "Explain this topic in plain language, then give me one everyday example. The topic is ",
        ),
        (
            "Summarize notes",
            "Turn these notes into a short summary, decisions and open questions. Use only the notes I provide.\n\n",
        ),
        (
            "Draft a reply",
            "Help me write a concise and friendly reply to this message. Ask about any missing details first.\n\n",
        ),
    ];
    for (section, examples) in [("Everyday", everyday), ("Research", EXAMPLES)] {
        if !app.compact {
            ui.add_space(10.0);
            ui.label(
                RichText::new(section)
                    .small()
                    .color(theme::accent(ui))
                    .strong(),
            );
        }
        prompt_buttons(app, ui, &examples);
    }
}

fn prompt_buttons(app: &mut JamesApp, ui: &mut egui::Ui, examples: &[(&str, &str)]) {
    ui.horizontal_wrapped(|ui| {
        if !app.compact {
            ui.spacing_mut().button_padding = egui::vec2(14.0, 8.0);
        }
        for &(label, prompt) in examples {
            if ui
                .add_enabled(
                    app.draft.is_empty() && !app.busy(),
                    egui::Button::new(label),
                )
                .on_hover_text(prompt)
                .on_disabled_hover_text("Finish your current draft or task first.")
                .clicked()
            {
                app.draft = prompt.to_owned();
                app.focus_composer = true;
            }
        }
    });
}

pub fn conversation(app: &mut JamesApp, ui: &mut egui::Ui) {
    crash_notice(app, ui);
    if app.recovery.needs_check() {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "An approved action hasn't been checked yet.",
            );
            if ui.button("Review it on Computer control").clicked() {
                app.page = Page::Actions;
            }
        });
    }
    if app.messages.is_empty() && app.streaming.is_none() && !app.thinking {
        if app.compact {
            starters(app, ui);
        } else {
            ui.add_space(10.0);
            let width = ui.available_width().min(754.0);
            let left = ((ui.available_width() - width) / 2.0).max(0.0);
            ui.horizontal_top(|ui| {
                ui.add_space(left);
                ui.vertical(|ui| {
                    ui.set_width(width);
                    egui::Frame::group(ui.style())
                        .inner_margin(16)
                        .corner_radius(12)
                        .fill(ui.visuals().window_fill)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width().min(720.0));
                            starters(app, ui);
                        });
                    crate::investigation::starter(app, ui);
                });
            });
        }
        return;
    }
    let last_answer = app.messages.iter().rposition(|m| m.role == "assistant");
    for index in 0..app.messages.len() {
        // Ask again can remove messages while the list is being drawn.
        if index >= app.messages.len() {
            break;
        }
        ui.add_space(8.0);
        message_ui(
            app,
            ui,
            index,
            Some(index) == last_answer && index + 1 == app.messages.len(),
        );
    }
    if app.asking == Some(Ask::Test) {
        ui.small("Testing the connection. View the greeting in Settings.");
    } else if app.thinking || app.streaming.is_some() {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("James").strong().color(theme::accent(ui)));
            theme::busy(ui, app.prefs.reduce_motion);
            ui.small(if app.streaming.is_some() {
                "replying as the model writes"
            } else {
                "the model is thinking before it answers"
            });
        });
        if let Some(partial) = &app.streaming {
            let partial = if app.asking == Some(Ask::Guide) {
                guide::hide_partial_marks(partial)
            } else {
                partial
            };
            markdown::show(ui, partial, "streaming");
        }
    }
    if let Some(note) = &app.history_note {
        ui.add_space(6.0);
        ui.small(note);
    }
    // The last question got no answer (an error, or James closed mid-reply).
    if app.worker.is_none()
        && app.messages.last().is_some_and(|m| m.role == "user")
        && ui
            .add(egui::Button::new("Try again"))
            .on_hover_text("Retry without files or screenshots. Earlier messages require the original request evidence. Ongoing Lab sharing still applies.")
            .clicked()
    {
        app.ask_again();
    }
}

fn context_menu(app: &mut JamesApp, ui: &mut egui::Ui, hidden_context: usize) {
    let label = if hidden_context == 0 {
        "Add context".into()
    } else {
        format!("Context ({hidden_context})")
    };
    ui.menu_button(label, |ui| {
        if hidden_context > 0 {
            ui.small("With this question");
            ui.horizontal_wrapped(|ui| context_items(app, ui));
            ui.separator();
        }
        if ui.button("Attach file…").clicked() {
            app.show_attachment = true;
            ui.close_menu();
        }
        if ui.button("Workspace files…").clicked() {
            app.show_workspace = true;
            ui.close_menu();
        }
        if ui.button("Screen context…").clicked() {
            app.page = Page::Screen;
            ui.close_menu();
        }
        crate::investigation::sample_action(app, ui, true);
        if ui.button("R.A.I.N. Lab…").clicked() {
            app.page = Page::Lab;
            ui.close_menu();
        }
    });
}

/// Show what the Send button will include, with a way to detach each item.
fn attached_context(app: &mut JamesApp, ui: &mut egui::Ui) {
    egui::ScrollArea::vertical()
        .id_salt("attached-context")
        .max_height(72.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.add_enabled_ui(!app.busy(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.small("With this question");
                    context_items(app, ui);
                });
            });
        });
}

mod attachment_review;

fn context_items(app: &mut JamesApp, ui: &mut egui::Ui) {
    if !app.attachment.is_empty() {
        let mut view = None;
        let labels: Vec<_> = app
            .attachment
            .iter()
            .map(|file| attachment_review::short_name(&file.name))
            .collect();
        for (index, file) in app.attachment.iter().enumerate() {
            // Distinguish equal basenames and names with the same visible prefix.
            let label = &labels[index];
            let title = if labels.iter().filter(|name| *name == label).count() > 1 {
                format!("{label} ({})", index + 1)
            } else {
                label.clone()
            };
            if ui
                .small_button(title)
                .on_hover_text(format!("Review {}", file.name))
                .clicked()
            {
                view = Some(file.id);
                ui.close_menu();
            }
        }
        if let Some(id) = view {
            app.attachment.view(id);
            app.show_attachment = true;
        }
        if ui.small_button("Remove files").clicked() {
            app.attachment = attachments::Selection::default();
            app.attachment_path.clear();
            app.info("Files removed from your draft.");
        }
    }
    if let Some(snapshot) = &app.workspace_context {
        let count = snapshot.files().count();
        if ui.small_button(format!("Workspace ({count})")).clicked() {
            app.show_workspace = true;
            ui.close_menu();
        }
        if ui.small_button("Remove workspace files").clicked() {
            app.workspace_context = None;
        }
    }
    if app.attach_screen {
        let label = if app.screen.as_ref().is_some_and(|s| s.selection.is_some()) {
            "Screen selection"
        } else {
            "Screenshot"
        };
        if ui.small_button(label).clicked() {
            app.page = Page::Screen;
            ui.close_menu();
        }
        if ui.small_button("Detach screenshot").clicked() {
            app.attach_screen = false;
        }
    }
    if app.lab.include {
        if ui.small_button("Lab snapshot").clicked() {
            app.page = Page::Lab;
            ui.close_menu();
        }
        if ui.small_button("Stop sharing Lab").clicked() {
            app.lab.include = false;
        }
    }
}

fn guide_button(app: &mut JamesApp, ui: &mut egui::Ui, ctx: &egui::Context, busy: bool) {
    let sees = app.vision() != Support::No;
    let image_hint = format!(
        "“{}” can't read images, according to its server. Choose a vision model, such as Gemma 3, in Settings.",
        app.model.trim()
    );
    if ui
        .add_enabled(!busy && sees, egui::Button::new("Guide me"))
        .on_hover_text("James takes one snapshot of your screen and explains what to do next. It never clicks or types for you.")
        .on_disabled_hover_text(if sees { "Finish the current task first." } else { image_hint.as_str() })
        .clicked()
    {
        app.guide(ctx);
        ui.close_menu();
    }
}

fn input_actions(app: &mut JamesApp, ui: &mut egui::Ui, ctx: &egui::Context, busy: bool) {
    let can_listen = app.listening.is_ready();
    let listen_hint = if can_listen {
        "Finish the current task first.".to_owned()
    } else {
        format!("{} Set up listening in Settings.", app.listening.describe())
    };
    if app.voice == voice::Phase::Off {
        if ui
            .add_enabled(!busy && can_listen, egui::Button::new("Talk"))
            .on_hover_text("Hands-free conversation: speak, hear the answer, keep going. Say \"stop\" or press Esc to end.")
            .on_disabled_hover_text(&listen_hint)
            .clicked()
        {
            app.talk();
            ui.close_menu();
        }
    } else if ui.button("End conversation").clicked() {
        app.stop();
        app.info("Conversation ended.");
        ui.close_menu();
    }
    if !app.narrow_workspace(ctx) {
        guide_button(app, ui, ctx, busy);
    }
    let sees = app.vision() != Support::No;
    let image_hint = "Choose a model that supports images in Settings.";
    let can_act = james_platform::can_control_input();
    let instant = instant_view(app);
    let hover = match &instant {
        Some(InstantView::Ready(action) | InstantView::NeedsScreen(action)) => format!(
            "James understands this itself: {}. No model is asked. You still review it and choose Allow once.",
            crate::review::describe_short(action)
        ),
        Some(InstantView::Refused(why)) => why.clone(),
        None => "The model proposes one click, key or text for you to review. Nothing happens until you choose Allow once.".to_owned(),
    };
    // A request James reads itself needs no model, so no vision model either.
    let needs_vision = instant.is_none();
    if ui
        .add_enabled(
            !busy
                && app.screen.is_some()
                && can_act
                && (sees || !needs_vision)
                && !app.recovery.needs_check(),
            egui::Button::new("Suggest one action"),
        )
        .on_hover_text(hover)
        .on_disabled_hover_text(if !can_act {
            "Computer input is Windows-only for now. Use Guide me instead."
        } else if needs_vision && !sees {
            image_hint
        } else if app.recovery.needs_check() {
            "Check the last action on Computer control first."
        } else {
            "Capture a screen first (Screen context)."
        })
        .clicked()
    {
        app.send(Ask::Plan);
        ui.close_menu();
    }
    if ui
        .add_enabled(!busy && can_listen, egui::Button::new("Dictate"))
        .on_hover_text("Speak once; the words go into the message box for you to check.")
        .on_disabled_hover_text(&listen_hint)
        .clicked()
    {
        app.dictate_once();
        ui.close_menu();
    }
}

/// What James can say about the message box as an instant request, after
/// the same checks the proposal itself will face, so the hint never promises
/// a review that the next click refuses.
enum InstantView {
    /// Ready to put up for review now.
    Ready(james_platform::Action),
    /// Understood, but a fresh screenshot is needed first.
    NeedsScreen(james_platform::Action),
    /// Clearly an instant request that James can't send, and why.
    Refused(String),
}

fn instant_view(app: &JamesApp) -> Option<InstantView> {
    let action = match james_gate::instant::read(&app.draft)? {
        james_gate::instant::Reading::Action(action) => action,
        james_gate::instant::Reading::Unsupported(why) => return Some(InstantView::Refused(why)),
    };
    // Without a screenshot, only what doesn't depend on its size is checked
    // here; the review checks the click's point against the real capture.
    let (width, height) = app
        .screen
        .as_ref()
        .map_or((32768, 32768), |s| (s.capture.width, s.capture.height));
    if let Err(e) = action.validate(width, height) {
        return Some(InstantView::Refused(e.to_string()));
    }
    let screen = app.screen.as_ref();
    if matches!(action, james_platform::Action::Click { .. })
        && screen.is_some_and(|s| !s.from_primary)
    {
        return Some(InstantView::Refused(
            "Clicks work on your primary monitor. Capture the primary display first.".into(),
        ));
    }
    if screen.is_some_and(|s| s.at.elapsed() <= crate::SCREEN_MAX_AGE) {
        Some(InstantView::Ready(action))
    } else {
        Some(InstantView::NeedsScreen(action))
    }
}

/// One line under the message box while it holds an instant request: what
/// James understood, before anything is asked for, or why James can't send
/// it.
fn instant_hint(app: &JamesApp, ui: &mut egui::Ui) {
    if !james_platform::can_control_input() || app.busy() {
        return;
    }
    let (text, color) = match instant_view(app) {
        Some(InstantView::Ready(action)) => (
            format!(
                "Instant: {}. James understands this without a model. Suggest one action puts it up for review.",
                crate::review::describe_short(&action)
            ),
            theme::accent(ui),
        ),
        // The review needs a fresh screenshot to name the target window,
        // so say so rather than point at a disabled button.
        Some(InstantView::NeedsScreen(action)) => (
            format!(
                "Instant: {}. James understands this without a model. Capture a screen first, so James knows which window it is for; then Suggest one action puts it up for review.",
                crate::review::describe_short(&action)
            ),
            theme::accent(ui),
        ),
        Some(InstantView::Refused(why)) => (why, ui.visuals().warn_fg_color),
        None => return,
    };
    ui.label(RichText::new(text).small().color(color));
}

/// The message box and the buttons under it. Stop is first and prominent
/// whenever something is running.
pub fn composer(app: &mut JamesApp, ctx: &egui::Context) {
    egui::TopBottomPanel::bottom("composer").show(ctx, |ui| {
        let tiny = ctx.screen_rect().height() < 310.0;
        if tiny {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 3.0);
            ui.spacing_mut().button_padding.x = 5.0;
        } else {
            ui.add_space(6.0);
        }
        let send_keys = if cfg!(target_os = "macos") { "⌘ Return" } else { "Ctrl+Enter" };
        let slim = app.narrow_workspace(ctx);
        let narrow = app.uses_compact_menus(ctx) || slim;
        let context_count = [!app.attachment.is_empty(), app.workspace_context.is_some(), app.attach_screen, app.lab.include]
            .into_iter().filter(|included| *included).count();
        if !narrow && context_count > 0 {
            attached_context(app, ui);
        }
        if app.omit_draft_history {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Earlier messages excluded").small().color(theme::accent(ui)));
                if ui.add_enabled(app.preview.is_none(), egui::Button::new("Include again").small()).clicked() {
                    app.omit_draft_history = false;
                }
            });
        }
        let draft_height = if tiny { 32.0 } else { (ctx.screen_rect().height() * 0.23).clamp(38.0, 150.0) };
        let compose = egui::ScrollArea::vertical()
            .id_salt("draft-scroll")
            .max_height(draft_height)
            .min_scrolled_height(0.0)
            .auto_shrink([false, true])
            .show(ui, |ui| ui.add(
                egui::TextEdit::multiline(&mut app.draft)
                    .id(egui::Id::new("message-box"))
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .hint_text(format!("Ask James… ({send_keys} sends)")),
            )).inner;
        compose.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Message to James")
        });
        if std::mem::take(&mut app.focus_composer) {
            compose.request_focus();
        }
        let shortcut = compose.has_focus()
            && ui.input(|i| i.key_pressed(egui::Key::Enter) && i.modifiers.command);
        instant_hint(app, ui);
        ui.horizontal_wrapped(|ui| {
            let busy = app.busy();
            if busy && app.preview.is_none() {
                if ui
                    .add(theme::danger(ui, "Stop (Esc)"))
                    .on_hover_text("Stops the reply, listening, speaking, capture or the countdown. Input that was already sent cannot be undone.")
                    .clicked()
                {
                    app.stop();
                }
            } else if app.pending.is_some()
                && ui
                    .add(theme::danger(ui, "Cancel action"))
                    .clicked()
            {
                app.stop();
            }
            let can_send = !busy && !app.draft.trim().is_empty();
            if ui
                .add_enabled(can_send, theme::primary(ui, "Send"))
                .on_hover_text(format!("Send ({send_keys})"))
                .clicked()
                || (can_send && shortcut)
            {
                app.send(Ask::Chat);
                app.focus_composer = true;
            }
            if !narrow {
                crate::request::button(app, ui);
            }
            ui.add_enabled_ui(!busy, |ui| context_menu(app, ui, if narrow { context_count } else { 0 }));
            if slim {
                guide_button(app, ui, ctx, busy);
            }
            if narrow {
                ui.menu_button("Tools", |ui| {crate::request::button(app, ui); input_actions(app, ui, ctx, busy)});
            } else {
                input_actions(app, ui, ctx, busy);
            }
        });
        let color = match app.tone {
            Tone::Info => ui.visuals().text_color(),
            Tone::Warn => ui.visuals().warn_fg_color,
            Tone::Error => ui.visuals().error_fg_color,
        };
        ui.horizontal_wrapped(|ui| {
            if app.worker.is_some() {
                theme::busy(ui, app.prefs.reduce_motion);
            }
            let status = egui::Label::new(RichText::new(&app.status).small().color(color));
            if narrow && app.tone == Tone::Info {
                ui.add(status.truncate()).on_hover_text(&app.status);
            } else {
                ui.add(status.wrap());
            }
            if app.tone == Tone::Error {
                ui.hyperlink_to(RichText::new("Troubleshooting").small(), crate::TROUBLE_URL);
            }
        });
        ui.add_space(6.0);
    });
    if app.show_attachment {
        attachment_review::show(app, ctx);
    }
    if app.show_workspace {
        let mut open = true;
        let mut list = false;
        let mut preview = false;
        let mut attach = false;
        egui::Window::new("Workspace files").open(&mut open).resizable(true).vscroll(true).show(ctx, |ui| {
            ui.label("Choose a directory and up to three relative UTF-8 text files (4 KiB each).");
            ui.label("Directory");
            if ui.add_enabled(!app.busy() && app.workspace_pending.is_none(), egui::TextEdit::singleline(&mut app.workspace_directory).desired_width(350.0)).changed() { app.workspace_entries.clear(); }
            if ui.add_enabled(!app.busy() && app.workspace_pending.is_none(), egui::Button::new("List directory")).clicked() { list = true; }
            egui::ScrollArea::vertical().id_salt("workspace_entries").max_height(100.0).show(ui, |ui| {
                for entry in &app.workspace_entries {
                    if entry.is_directory { ui.small(format!("{}/ (enter a relative file path below)", entry.name)); }
                    else if ui.small_button(&entry.name).clicked() {
                        if !app.workspace_paths.is_empty() { app.workspace_paths.push('\n'); }
                        app.workspace_paths.push_str(&entry.name);
                    }
                }
            });
            ui.label("Relative file paths, one per line");
            ui.add_enabled(!app.busy() && app.workspace_pending.is_none(), egui::TextEdit::multiline(&mut app.workspace_paths).desired_rows(3).desired_width(350.0));
            if ui.add_enabled(!app.busy() && app.workspace_pending.is_none(), egui::Button::new("Preview selected files")).clicked() { preview = true; }
            if let Some(snapshot) = &app.workspace_pending {
                ui.separator();
                ui.label(format!("Selected directory: {}", snapshot.root().display()));
                egui::ScrollArea::vertical().id_salt("workspace_preview").max_height(240.0).show(ui, |ui| {
                    for (path, content) in snapshot.files() {
                        ui.label(RichText::new(path).strong());
                        ui.add(egui::Label::new(RichText::new(content).monospace()).wrap());
                    }
                });
                ui.small("These exact contents will be sent to the model service with your next chat question. The service may relay them elsewhere.");
                if ui.add_enabled(!app.busy(), egui::Button::new("Attach selected files")).clicked() { attach = true; }
                if ui.button("Discard workspace preview").clicked() { app.workspace_pending = None; }
            }
            if let Some(snapshot) = &app.workspace_context {
                ui.separator();
                ui.label(format!("Currently attached from: {}", snapshot.root().display()));
                egui::ScrollArea::vertical().id_salt("workspace_attached").max_height(150.0).show(ui, |ui| {
                    for (path, content) in snapshot.files() {
                        ui.label(RichText::new(path).strong());
                        ui.add(egui::Label::new(RichText::new(content).monospace()).wrap());
                    }
                });
                if ui.button("Remove attached workspace files").clicked() { app.workspace_context = None; }
            }
        });
        app.show_workspace = open && !attach;
        if attach {
            app.workspace_context = app.workspace_pending.take();
            app.info("Workspace files attached to the next chat question.");
        }
        if list {
            app.list_workspace();
        }
        if preview {
            app.preview_workspace();
        }
    }
}
