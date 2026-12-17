//! Review one frozen attachment at a time. Neither previews nor file switches
//! need filesystem access, even if the original file has since disappeared.
use crate::{JamesApp, attachments, theme};
use eframe::egui::{self, RichText};
use james_models::Support;
use std::path::PathBuf;

pub(super) fn short_name(name: &str) -> String {
    let mut short: String = name.chars().take(28).collect();
    if short.len() < name.len() {
        short.push('…');
    }
    short
}

pub(super) fn show(app: &mut JamesApp, ctx: &egui::Context) {
    let mut open = true;
    let mut attach = false;
    let mut done = false;
    let busy = app.busy();
    let window = ctx.screen_rect().size();
    egui::Window::new("Attachments")
        .open(&mut open)
        .collapsible(false)
        .default_width(510.0)
        .max_size((window - egui::vec2(28.0, 56.0)).max(egui::vec2(120.0, 100.0)))
        .vscroll(true)
        .show(ctx, |ui| {
            ui.label("Drop files into James or enter a file path.");
            ui.small("Up to 8 files per question · PDF text, UTF-8 text, PNG, JPEG or WebP");
            ui.horizontal_wrapped(|ui| {
                let path = ui.add_enabled(
                    !busy,
                    egui::TextEdit::singleline(&mut app.attachment_path)
                        .hint_text("File path")
                        .desired_width((ui.available_width() - 90.0).max(80.0)),
                );
                path.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::TextEdit,
                        !busy,
                        "Attachment file path",
                    )
                });
                let can_attach = !busy && !app.attachment_path.trim().is_empty();
                let enter =
                    path.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                attach = ui
                    .add_enabled(can_attach, egui::Button::new("Attach"))
                    .clicked()
                    || (can_attach && enter);
            });

            if !app.attachment.is_empty() {
                ui.separator();
                ui.label(
                    RichText::new(format!(
                        "With your next question · {} of {} files",
                        app.attachment.len(),
                        attachments::MAX_FILES
                    ))
                    .strong()
                    .color(theme::accent(ui)),
                );
                ui.small(
                    "Review these copies before sending. Your model app may forward requests.",
                );
                review(app, ui, busy);
            }
            done = ui.add(theme::primary(ui, "Done")).clicked();
        });
    app.show_attachment = open && !attach && !done;
    if attach {
        app.attach_files(vec![PathBuf::from(app.attachment_path.trim())]);
    }
    if !app.show_attachment {
        app.focus_composer = true;
    }
}

fn review(app: &mut JamesApp, ui: &mut egui::Ui, busy: bool) {
    if app.attachment.len() > 1
        && let Some(viewed) = app.attachment.viewed()
    {
        let mut active = viewed.id;
        ui.horizontal_wrapped(|ui| {
            for (index, file) in app.attachment.iter().enumerate() {
                ui.selectable_value(
                    &mut active,
                    file.id,
                    format!("{} · {}", index + 1, short_name(&file.name)),
                )
                .on_hover_text(&file.name);
            }
        });
        app.attachment.view(active);
    }

    let Some(file) = app.attachment.viewed() else {
        return;
    };
    let mut remove = false;
    egui::Frame::group(ui.style())
        .fill(ui.visuals().faint_bg_color)
        .corner_radius(8)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(format!("Preview · {}", file.name)).strong());
            ui.horizontal_wrapped(|ui| {
                match &file.content {
                    attachments::Content::Text(text) => {
                        ui.small(format!(
                            "{} · {} bytes",
                            match text.lines().count() {
                                1 => "1 line".into(),
                                n => format!("{n} lines"),
                            },
                            text.len()
                        ));
                    }
                    attachments::Content::Image(png) => {
                        ui.small(format!("PNG · {} bytes", png.len()));
                    }
                }
                remove = ui
                    .add_enabled(!busy, egui::Button::new("Remove"))
                    .on_hover_text(format!("Remove {} from your draft", file.name))
                    .clicked();
            });
            let height = ui.ctx().screen_rect().height() * 0.38;
            match &file.content {
                attachments::Content::Text(text) => {
                    egui::ScrollArea::vertical()
                        .id_salt(("attachment-text", file.id))
                        .max_height(height)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.add(egui::Label::new(RichText::new(text).monospace()).wrap());
                        });
                }
                attachments::Content::Image(_) => {
                    if let Some(texture) = app.attachment.preview(file.id) {
                        ui.add(
                            egui::Image::new(texture)
                                .fit_to_exact_size(egui::vec2(
                                    ui.available_width().max(1.0),
                                    height,
                                ))
                                .alt_text(format!("Image preview of {}", file.name)),
                        );
                    } else {
                        ui.label("Image preview unavailable.");
                    }
                    if app.attach_screen {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            "Choose either images or a screenshot before sending.",
                        );
                    } else if app.vision() == Support::No {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            "Choose a model that can read images before sending.",
                        );
                    }
                }
            }
        });
    if remove {
        app.attachment.remove(file.id);
        app.info("File removed from your draft.");
    }
}
