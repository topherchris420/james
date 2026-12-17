//! Find in the current transcript. Only the query and a message index live
//! between frames. They never enter saved sessions, evidence or model input.
use crate::{JamesApp, conversations, theme};
use eframe::egui::{self, Key, Modifiers};

pub const QUERY_CHARS: usize = 160;

#[derive(Default)]
pub struct Find {
    pub visible: bool,
    focus: bool,
    query: String,
    selected: Option<usize>,
    jump: bool,
}

impl Find {
    pub fn open(&mut self) {
        self.visible = true;
        self.focus = true;
    }

    pub fn close(&mut self) -> bool {
        std::mem::take(self).visible
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn take_jump(&mut self) -> bool {
        std::mem::take(&mut self.jump)
    }

    pub fn excerpt(&self, message: &james_models::ChatMessage) -> Option<conversations::Snippet> {
        let text = conversations::answer_text(message);
        // A hit far down a long answer may be several screens below its header.
        text.chars().nth(160)?;
        conversations::snippet(text, &self.query.trim().to_lowercase())
    }

    fn field(&mut self, ui: &mut egui::Ui, width: f32) -> egui::Response {
        let id = egui::Id::new("find-in-chat");
        if self.focus && self.query.is_empty() {
            // Undo must not bring a closed search back into another chat.
            ui.data_mut(|data| data.remove::<egui::text_edit::TextEditState>(id));
        }
        let mut field = egui::TextEdit::singleline(&mut self.query)
            .id(id)
            .return_key(None)
            .hint_text("Find in conversation")
            .desired_width(width)
            .char_limit(QUERY_CHARS)
            .show(ui);
        let response = field.response;
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Find in conversation")
        });
        if std::mem::take(&mut self.focus) {
            response.request_focus();
            field
                .state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    egui::text::CCursor::new(self.query.chars().count()),
                )));
            field.state.store(ui.ctx(), id);
        }
        response
    }
}

pub fn show_excerpt(ui: &mut egui::Ui, excerpt: &conversations::Snippet) {
    let mut job = egui::text::LayoutJob::default();
    let font = egui::TextStyle::Small.resolve(ui.style());
    let normal = egui::TextFormat::simple(font.clone(), ui.visuals().text_color());
    let mut highlight = egui::TextFormat::simple(font, theme::on_accent(ui));
    highlight.background = theme::accent(ui);
    job.append(&excerpt.before, 0.0, normal.clone());
    job.append(&excerpt.hit, 0.0, highlight);
    job.append(&excerpt.after, 0.0, normal);
    ui.add(egui::Label::new(job).wrap());
}

/// Fixed above the transcript, so page-length jumps keep the controls visible.
pub fn bar(app: &mut JamesApp, ui: &mut egui::Ui, small_find: bool) {
    if small_find {
        let stop = if app.busy() {
            Some("Stop (Esc)")
        } else if app.pending.is_some() {
            Some("Cancel action")
        } else {
            None
        };
        if let Some(label) = stop
            && ui.add(theme::danger(ui, label)).clicked()
        {
            app.stop();
        }
    }
    let find = &mut app.find;
    if !find.visible {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        let width = ui.available_width();
        let narrow = width < 340.0;
        if narrow {
            ui.spacing_mut().button_padding.x = 4.0;
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 2.0);
        }
        let response = find.field(
            ui,
            if narrow {
                (width - 68.0).max(60.0)
            } else {
                width.min(240.0)
            },
        );
        let query = find.query.trim().to_lowercase();
        // Recompute on the bounded transcript. A retry, retention or a just
        // completed reply can change the set while the field stays open.
        let hits: Vec<_> = app
            .messages
            .iter()
            .enumerate()
            .filter(|(_, message)| {
                !query.is_empty()
                    && conversations::answer_text(message)
                        .to_lowercase()
                        .contains(&query)
            })
            .map(|(index, _)| index)
            .collect();
        let count = hits.len();
        let key = |ui: &egui::Ui, modifiers| {
            response.has_focus() && ui.input_mut(|i| i.consume_key(modifiers, Key::Enter))
        };
        let mut cursor = hits
            .iter()
            .position(|index| Some(*index) == find.selected)
            .unwrap_or_default();
        if response.changed() {
            cursor = 0;
        }
        let control = |label| {
            if narrow {
                egui::Button::new(egui::RichText::new(label).small())
            } else {
                egui::Button::new(label)
            }
        };
        if narrow {
            ui.small(if count > 0 {
                format!("{} / {count}", cursor + 1)
            } else {
                "0 / 0".to_owned()
            });
        }
        let previous = ui
            .add_enabled(count > 0, control("Previous"))
            .on_hover_text("Previous matching message (Shift+Enter)")
            .clicked()
            || key(ui, Modifiers::SHIFT);
        let next = ui
            .add_enabled(count > 0, control("Next"))
            .on_hover_text("Next matching message (Enter)")
            .clicked()
            || key(ui, Modifiers::NONE);
        if count > 0 && (previous || next) {
            cursor = if previous {
                (cursor + count - 1) % count
            } else {
                (cursor + 1) % count
            };
            response.request_focus();
        }
        let selected = hits.get(cursor).copied();
        find.jump = selected.is_some()
            && (response.changed() || selected != find.selected || previous || next);
        find.selected = selected;
        if ui.add(control("Close find")).clicked() {
            find.close();
            app.focus_composer = true;
        } else if !narrow && !query.is_empty() {
            ui.small(match count {
                0 => "No matching messages".to_owned(),
                1 => "1 matching message".to_owned(),
                _ => format!("{} of {count} messages", cursor + 1),
            });
        }
    });
    ui.separator();
}
