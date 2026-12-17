//! A chat preview owns the frozen inputs. Opening and closing it have no
//! effect on the draft text, receipt or history. The only way out that sends is
//! an explicit click after revalidating the whole selection.
use crate::{Ask, JamesApp, PixelRect, evidence, pages, screen_context, theme};
use eframe::egui::{self, RichText};
use james_models::{ChatMessage, LocalProvider};
use std::ops::Range;

#[derive(PartialEq)]
pub(super) struct Prepared {
    pub mode: Ask,
    pub provider: LocalProvider,
    pub model: String,
    pub port: u16,
    pub remote: Option<String>,
    pub context: Vec<ChatMessage>,
    pub sources: Vec<evidence::Source>,
    pub images: Vec<Vec<u8>>,
    pub image_names: Vec<String>,
    pub screen_image: bool,
    pub sent_image: Option<(u32, u32)>,
    pub region: Option<PixelRect>,
    pub annotations: Vec<screen_context::Stroke>,
    pub history: Range<usize>,
    pub window: Option<u32>,
    pub lab: bool,
    pub question_index: usize,
    pub keep_history: bool,
    pub cloud_speech: bool,
}

impl Prepared {
    pub fn image_description(&self) -> String {
        if self.screen_image {
            let area = match self.region {
                Some(rect) => format!(
                    "selected screenshot region at {}, {} ({} × {})",
                    rect.x, rect.y, rect.width, rect.height
                ),
                None => "full screenshot".into(),
            };
            format!("{area}, with {} annotation(s)", self.annotations.len())
        } else if !self.images.is_empty() {
            format!(
                "{} attached image(s) (pixels excluded from evidence)",
                self.images.len()
            )
        } else {
            "none".into()
        }
    }
}

pub(super) fn button(app: &mut JamesApp, ui: &mut egui::Ui) {
    if ui
        .add_enabled(
            !app.busy() && !app.draft.trim().is_empty(),
            egui::Button::new("Review"),
        )
        .on_hover_text("See what Send will share and choose whether to include earlier messages.")
        .on_disabled_hover_text("Write a question and finish any current task first.")
        .clicked()
    {
        ui.close_menu();
        match app.prepare_request(Ask::Chat, app.draft.trim()) {
            Ok(request) => {
                app.preview = Some(request);
                ui.data_mut(|data| data.insert_temp(egui::Id::new("start-review"), true));
            }
            Err(error) => app.fail(error),
        }
    }
}

impl Prepared {
    fn contents(&self, ui: &mut egui::Ui, app: &mut JamesApp) {
        ui.label(
            RichText::new(&self.model)
                .color(theme::accent(ui))
                .size(19.0),
        );
        ui.small(format!(
            "{}  ·  Local port {}",
            self.provider.label(),
            self.port
        ));
        if let Some(host) = &self.remote {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!("This model runs on {host}. Your request will leave this computer."),
            );
        } else {
            ui.small(
                "The server is on this computer. Its settings determine where your request goes.",
            );
        }
        if self.cloud_speech {
            ui.colored_label(ui.visuals().warn_fg_color, "Automatic reading is on. Google Cloud speech may receive the reply, including quotes from your documents.");
        }
        ui.separator();
        ui.label(RichText::new("Your question").strong());
        if let Some(question) = self.context.last() {
            ui.label(&question.content);
        }
        if self.question_index > 0 {
            ui.separator();
            if !self.history.is_empty() {
                let mut include = !app.omit_draft_history;
                if ui
                    .checkbox(&mut include, "Include earlier messages")
                    .changed()
                {
                    app.omit_draft_history = !include;
                }
            }
            if !app.omit_draft_history {
                ui.small(format!(
                    "Sharing {} of {} earlier messages, starting with the most recent.",
                    self.history.len(),
                    self.question_index
                ));
            } else {
                ui.small("This question and its retries skip earlier messages. New questions can use them again.");
            }
        }
        if !self.sources.is_empty() || !self.images.is_empty() || self.lab {
            ui.separator();
            ui.label(RichText::new("Shared context").strong());
            crate::comparison::sources(ui, &self.sources);
            for source in &self.sources {
                egui::CollapsingHeader::new(format!(
                    "{}  ·  {}  ·  {} lines",
                    source.id,
                    source.name,
                    source.lines.len()
                ))
                .id_salt(("prepared-source", &source.id))
                .show(ui, |ui| {
                    ui.monospace(source.numbered());
                });
            }
            if self.lab {
                ui.label("Latest shared Lab snapshot");
            }
            for (file, name) in app.attachment.images().zip(&self.image_names) {
                ui.label(format!("Image  ·  {name}"));
                if let Some(texture) = app.attachment.preview(file.id) {
                    ui.add(
                        egui::Image::new(texture)
                            .max_size(egui::vec2(ui.available_width(), 160.0))
                            .alt_text(format!("Image preview of {name}")),
                    );
                }
            }
            if self.screen_image
                && let Some(screen) = app.screen.as_ref()
            {
                ui.label(self.image_description());
                let width = screen.capture.width;
                let height = screen.capture.height;
                let area = self.region.unwrap_or(PixelRect {
                    x: 0,
                    y: 0,
                    width,
                    height,
                });
                let uv = egui::Rect::from_min_size(
                    egui::pos2(area.x as f32 / width as f32, area.y as f32 / height as f32),
                    egui::vec2(
                        area.width as f32 / width as f32,
                        area.height as f32 / height as f32,
                    ),
                );
                let size = egui::vec2(area.width as f32, area.height as f32);
                let scale = (ui.available_width() / size.x).min(180.0 / size.y).min(1.0);
                let rect = ui
                    .add(
                        egui::Image::new(&screen.texture)
                            .uv(uv)
                            .fit_to_exact_size(size * scale)
                            .maintain_aspect_ratio(false),
                    )
                    .rect;
                pages::paint_annotations(ui, rect, area, &self.annotations);
            }
        }
        ui.separator();
        let messages = self
            .context
            .iter()
            .enumerate()
            .filter(|(n, _)| !app.omit_draft_history || !self.history.contains(n));
        let bytes = messages
            .clone()
            .map(|(_, m)| m.content.len())
            .sum::<usize>();
        let count = messages.clone().count();
        egui::CollapsingHeader::new(format!("Prepared text  ·  {count} messages  ·  {bytes} bytes"))
            .id_salt("prepared-messages").show(ui, |ui| {
                ui.small("Includes James’s instructions. Servers may combine messages or encode images differently.");
                for (index, m) in messages {
                    let title = match m.role.as_str() {
                        "system" => "System",
                        "assistant" => "James",
                        "user" if self.history.contains(&index) => "You",
                        "user" if index + 1 == self.context.len() => "Your question",
                        _ => "Selected context",
                    };
                    ui.label(RichText::new(title).color(theme::accent(ui)));
                    ui.monospace(&m.content);
                }
            });
        ui.small(if self.keep_history {
            "James saves this conversation on this computer. Replies may quote your files."
        } else {
            "James keeps this conversation in memory until you quit."
        });
    }
}

pub(super) fn dialog(app: &mut JamesApp, ctx: &egui::Context) {
    let Some(preview) = app.preview.take() else {
        return;
    };
    let mut send = false;
    let mut back = false;
    let size = ctx.screen_rect().size();
    let margin = if size.x < 460.0 { 8 } else { 20 };
    let response = egui::Modal::new(egui::Id::new("review-request"))
        .frame(
            egui::Frame::popup(&ctx.style())
                .inner_margin(margin)
                .corner_radius(14),
        )
        .show(ctx, |ui| {
            ui.set_width((size.x - f32::from(margin) * 2.0 - 24.0).clamp(110.0, 580.0));
            if size.x < 280.0 {
                ui.label(RichText::new("Review before sending").strong());
            } else {
                ui.heading("Review before sending");
            }
            let mut scroll = egui::ScrollArea::vertical().id_salt("preview-content");
            // A previous long request must not leave the next destination
            // or cloud disclosure scrolled out of view.
            if ui
                .data_mut(|data| data.remove_temp::<bool>(egui::Id::new("start-review")))
                .is_some()
            {
                scroll = scroll.vertical_scroll_offset(0.0);
            }
            scroll
                .auto_shrink([false, true])
                .min_scrolled_height(0.0)
                .max_height((size.y - 176.0).clamp(42.0, 520.0))
                .show(ui, |ui| preview.contents(ui, app));
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                back = ui.button("Back to draft").clicked();
                send = ui
                    .add_enabled(!app.busy(), theme::primary(ui, "Send this request"))
                    .clicked();
            });
        });
    if back || response.should_close() {
        app.focus_composer = true;
    } else if send {
        app.focus_composer = true;
        // Lab refreshes and model discovery can change a request
        // even while the editor is blocked. Never silently substitute new data.
        match app.prepare_request(Ask::Chat, app.draft.trim()) {
            Ok(current) if current == preview => {
                app.dispatch(current, app.omit_draft_history.then_some(0));
            }
            _ => app.fail(
                "The request changed during review. Nothing was sent. Review the draft again.",
            ),
        }
    } else {
        app.preview = Some(preview);
    }
}
