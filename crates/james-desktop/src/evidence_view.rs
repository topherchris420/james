//! Read-only UI over the latest in-memory request record.
use crate::{JamesApp, evidence};
use eframe::egui::{self, RichText};

pub fn answer(app: &mut JamesApp, ui: &mut egui::Ui, index: usize) {
    let Some(receipt) = &app.receipt else {
        return;
    };
    if receipt.question_index + 1 != index || receipt.sources.is_empty() {
        return;
    }
    let mut selected = None;
    let busy = app.busy();
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Check the sources").strong());
            if ui.small_button("Inspect request and sources").clicked() {
                app.show_evidence = true;
            }
        });
        let (references, limited) = evidence::scan(
            receipt.answer.as_deref().unwrap_or_default(),
            &receipt.sources,
        );
        if limited {
            ui.colored_label(ui.visuals().warn_fg_color, format!(
                "Only the first {} [S… candidates were checked. Later references may be missing.",
                evidence::MAX_CITATION_ATTEMPTS
            ));
        }
        if references.is_empty() {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "No source references found in the inspected text. Compare the answer with the original lines below.",
            );
            if !receipt.copied.is_empty() {
                ui.label(RichText::new("Exact text matches").strong());
                ui.small("James found these lines in the reply. The model gave no citation for them. Check whether they support its conclusion.");
                for &(index, line) in &receipt.copied {
                    let source = &receipt.sources[index];
                    egui::CollapsingHeader::new(format!("{} · {} · Line {line}", source.id, source.name))
                        .id_salt(("copied-line", receipt.question_index, index, line))
                        .show(ui, |ui| {
                            if lines(ui, source, line, line, busy, "Attach matching line") {
                                selected = Some((source, line, line));
                            }
                        });
                }
            }
        } else {
            let unresolved = references.iter().filter(|r| r.source.is_none()).count();
            egui::CollapsingHeader::new(format!(
                "{} located · {unresolved} unresolved",
                references.len() - unresolved
            ))
            .id_salt(("references", index))
            .default_open(references.len() <= 3)
            .show(ui, |ui| {
                ui.small("Check whether the cited lines support the answer.");
                for (n, reference) in references.iter().enumerate() {
                    if let Some(source) = reference.source {
                        let source = &receipt.sources[source];
                        egui::CollapsingHeader::new(format!(
                            "{} · {}",
                            reference.reference, source.name
                        ))
                        .id_salt(("citation", index, n))
                        .show(ui, |ui| {
                            if lines(ui, source, reference.start, reference.end, busy, "Attach cited lines") {
                                selected = Some((source, reference.start, reference.end));
                            }
                        });
                    } else {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            format!("{} · Source or line range unavailable", reference.reference),
                        );
                    }
                }
            });
        }
        crate::comparison::sources(ui, &receipt.sources);
        crate::investigation::comparison(ui, &receipt.sources);
        // Keep the snapshot accessible even if the model ignored the citation
        // instructions. The user's range is separate from model references.
        for source in &receipt.sources {
            if source.lines.is_empty() {
                continue;
            }
            egui::CollapsingHeader::new(format!("Read {} · {} ({} lines)", source.id, source.name, source.lines.len()))
                .id_salt(("read-source", index, &source.id))
                .show(ui, |ui| {
                    let id = ui.make_persistent_id("range");
                    let count = source.lines.len();
                    let (mut start, mut end) = ui.data(|d| d.get_temp::<(usize, usize)>(id))
                        .unwrap_or((1, count.min(8)));
                    start = start.clamp(1, count);
                    end = end.clamp(start, count);
                    ui.horizontal_wrapped(|ui| {
                        let from = ui.label("From line");
                        ui.add(egui::DragValue::new(&mut start).range(1..=count)).labelled_by(from.id);
                        end = end.max(start);
                        let to = ui.label("Through line");
                        ui.add(egui::DragValue::new(&mut end).range(start..=count)).labelled_by(to.id);
                    });
                    ui.data_mut(|d| d.insert_temp(id, (start, end)));
                    if lines(ui, source, start, end, busy, "Attach selected lines") {
                        selected = Some((source, start, end));
                    }
                });
        }
    });
    if let Some((source, start, end)) = selected {
        let Some(excerpt) = source.excerpt(start, end) else {
            app.fail("No text in this range. Choose a citation with readable lines.");
            return;
        };
        match app.attachment.add(excerpt) {
            Ok(()) => {
                app.focus_composer = true;
                app.info(
                    "Excerpt attached. Its lines start at 1. Review all context before sending.",
                );
            }
            Err(error) => app.fail(error),
        }
    }
}

fn lines(
    ui: &mut egui::Ui,
    source: &evidence::Source,
    start: usize,
    end: usize,
    busy: bool,
    action: &str,
) -> bool {
    egui::ScrollArea::vertical()
        .id_salt(("excerpt", start, end))
        .max_height(180.0)
        .show(ui, |ui| {
            for line in start..=end {
                ui.monospace(format!("L{line} | {}", source.lines[line - 1]));
            }
        });
    ui.horizontal_wrapped(|ui| {
        let clicked = ui.add_enabled(!busy, egui::Button::new(action))
            .on_hover_text("Adds an excerpt to the next question. Lines are renumbered from 1. Nothing is sent yet.")
            .clicked();
        ui.small(if start == end {
            format!("Adds line {start} to your next question.")
        } else {
            format!("Adds lines {start} to {end} to your next question.")
        });
        clicked
    }).inner
}

pub fn window(app: &mut JamesApp, ctx: &egui::Context) {
    if !app.show_evidence {
        return;
    }
    let mut open = true;
    let mut forget = false;
    egui::Window::new("Request evidence")
        .open(&mut open)
        .default_width(600.0)
        .show(ctx, |ui| {
            let Some(receipt) = &app.receipt else {
                ui.label("Send a chat question to inspect its request here.");
                return;
            };
            ui.label(format!("{} · {} · 127.0.0.1:{}", receipt.model, receipt.provider, receipt.port));
            let timing = receipt.elapsed_ms.map(|ms| format!(" · {:.1} s", ms as f64 / 1000.0)).unwrap_or_default();
            ui.label(format!("Request: {}{timing}", receipt.state));
            if let Some(note) = &receipt.outcome_note { ui.label(note); }
            ui.small(format!("{} text messages · {} text bytes · {} document(s) · {} older messages omitted", receipt.context.len(), receipt.context.iter().map(|m| m.content.len()).sum::<usize>(), receipt.sources.len(), receipt.omitted_messages));
            ui.small(format!("Image: {}", receipt.image));
            ui.small("Kept in memory for the latest request. The local model server may relay requests elsewhere.");
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                for source in &receipt.sources {
                    egui::CollapsingHeader::new(format!("{} · {} · {} lines", source.id, source.name, source.lines.len()))
                        .id_salt(("source", &source.id))
                        .show(ui, |ui| { ui.monospace(source.numbered()); });
                }
                egui::CollapsingHeader::new("Exact prepared text messages")
                    .show(ui, |ui| {
                        ui.small("Text prepared before provider encoding. Image pixels are excluded.");
                        for (i, message) in receipt.context.iter().enumerate() {
                            ui.push_id(i, |ui| {
                                ui.label(RichText::new(format!("{} · {}", i + 1, message.role)).strong());
                                // Render source data literally, never as clickable Markdown.
                                ui.monospace(&message.content);
                                ui.separator();
                            });
                        }
                    });
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui.button("Copy evidence JSON").on_hover_text("Copies document text, prompts and the answer to your clipboard.").clicked() {
                    ctx.copy_text(receipt.export());
                }
                forget = ui.add_enabled(!app.busy(), egui::Button::new("Forget request evidence")).clicked();
            });
            ui.small("Copy includes document text and prompts. Review before sharing.");
        });
    app.show_evidence = open && !forget;
    if forget {
        app.receipt = None;
    }
}
