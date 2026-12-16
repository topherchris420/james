use super::{Hint, MAX_TURNS, Session, WINDOW};
use crate::{JamesApp, PixelRect, guide, pixel_rect_from_drag, pixel_rect_to_screen, theme};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke, Ui, vec2};

impl Session {
    pub(super) fn panel(&mut self, app: &mut JamesApp, ctx: &egui::Context) -> Option<String> {
        let mut handoff = None;
        egui::TopBottomPanel::top("guide-status").show(ctx, |ui| {
            ui.add_space(7.0);
            ui.spacing_mut().button_padding = vec2(10.0, 6.0);
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(theme::accent(ui), RichText::new("JAMES").size(18.0));
                ui.separator();
                let state = if self.mic.is_some() {
                    "Listening"
                } else if self.started.is_none() {
                    "Set up live guide"
                } else if self.run.is_none() {
                    "Paused"
                } else if self.turns == MAX_TURNS {
                    "Last hint"
                } else {
                    "Live guide"
                };
                ui.strong(state);
                if let Some(at) = self.started {
                    let s = WINDOW.saturating_sub(at.elapsed()).as_secs();
                    ui.monospace(format!("{}:{:02}", s / 60, s % 60));
                }
                if self.run.is_some() && ui.button("Pause").clicked() {
                    self.pause();
                }
                if ui.add(theme::danger(ui, "Stop guide")).clicked() {
                    self.stop = true;
                }
            });
            ui.add_space(7.0);
        });
        egui::TopBottomPanel::bottom("guide-privacy").show(ctx, |ui| {
            if self.started.is_some() && !self.confirm_plan {
                ui.add_space(6.0);
                self.controls(ui, app);
                ui.add_space(6.0);
            }
            ui.small("Esc stops James here. Stop Freefall capture separately.");
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical()
            .id_salt(("live", self.started.is_some()))
            .show(ui, |ui| {
                ui.add_space(6.0);
                if self.started.is_none() {
                    ui.heading("What should James watch?");
                    ui.label("Drag over the part of the picture you want to share. Keep James outside this area while you work.");
                    if let Some(frame) = app.freefall.preview.as_ref().and_then(|p| p.frame.as_ref()) {
                        self.select(ui, &frame.texture);
                    }
                    ui.separator();
                    ui.label(format!("{}  ·  {}  ·  port {}", app.provider.label(), app.model.trim(), self.model_port));
                    ui.label("For up to 3 minutes, James will read new Freefall frames and send your goal and changing pixels in this area to the model automatically, up to 40 times. No live history is saved by James.");
                    ui.colored_label(ui.visuals().warn_fg_color, "Anything that moves into this area can be shared. The server may store or forward images. Freefall still sees the full source.");
                } else {
                    self.status(ui, app);
                }
                ui.add_space(6.0);
                if self.confirm_plan {
                    ui.strong("Switch to Computer control?");
                    ui.label("James will end the guide, minimize for 3 seconds and capture the whole primary display. Switch to your Windows app now.");
                    ui.label("A simple command is read locally. Otherwise the full new screenshot and the goal go to your model and this request can enter chat history. Each action needs Allow once.");
                    ui.label(&self.goal);
                    if ui.button("Capture primary and propose one action").clicked() {
                        handoff = Some(self.goal.trim().to_owned());
                    }
                    if ui.button("Back to paused guide").clicked() {
                        self.confirm_plan = false;
                    }
                } else if self.started.is_none() {
                    self.controls(ui, app);
                }
            });
        });
        handoff
    }

    fn select(&mut self, ui: &mut Ui, texture: &egui::TextureHandle) {
        let [w, h] = texture.size().map(|x| x as u32);
        let height = (ui.ctx().screen_rect().height() * 0.42).clamp(160.0, 520.0);
        let response = ui.add(
            egui::Image::new(texture)
                .max_size(vec2(ui.available_width(), height))
                .sense(egui::Sense::drag()),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Image, true, "Select live area")
        });
        let rect = response.rect;
        if response.drag_started() {
            self.drag = ui.input(|i| i.pointer.press_origin());
            self.selection = None;
        }
        if let (Some(start), Some(end)) = (self.drag, response.interact_pointer_pos()) {
            self.selection = pixel_rect_from_drag(rect, start, end, w, h);
        }
        if response.drag_stopped() {
            self.drag = None;
        }
        if let Some(area) = self.selection {
            let crop = pixel_rect_to_screen(rect, area, w, h);
            let painter = ui.painter().with_clip_rect(rect);
            for outside in [
                Rect::from_min_max(rect.min, Pos2::new(rect.right(), crop.top())),
                Rect::from_min_max(Pos2::new(rect.left(), crop.bottom()), rect.max),
                Rect::from_min_max(Pos2::new(rect.left(), crop.top()), crop.left_bottom()),
                Rect::from_min_max(crop.right_top(), Pos2::new(rect.right(), crop.bottom())),
            ] {
                painter.rect_filled(outside, 0.0, Color32::from_black_alpha(165));
            }
            crate::outline_rect(
                &painter,
                crop.shrink(1.0),
                Stroke::new(2.0_f32, theme::accent(ui)),
            );
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Use whole frame").clicked() {
                self.selection = Some(PixelRect {
                    x: 0,
                    y: 0,
                    width: w,
                    height: h,
                });
            }
            if let Some(area) = self.selection {
                if ui.button("Clear area").clicked() {
                    self.selection = None;
                }
                ui.strong(format!("{} × {} pixels", area.width, area.height));
            } else {
                ui.label("No area selected");
            }
        });
    }

    fn status(&mut self, ui: &mut Ui, app: &mut JamesApp) {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(theme::accent(ui), "FREEFALL");
            ui.small(format!(
                "{}   ·   {} / {MAX_TURNS} requests",
                app.model.trim(),
                self.turns
            ));
        });
        let Some(run) = &self.run else {
            ui.heading("Sharing paused");
            ui.label("James is waiting for you. The session clock keeps running.");
            return;
        };
        if run.goal != self.goal.trim() {
            ui.add(egui::Label::new(format!("Current goal · {}", run.goal)).wrap());
        }
        ui.add_space(8.0);
        if let Some(hint) = &run.hint {
            let mut next = hint
                .show(ui, &mut self.drag, self.turns < MAX_TURNS)
                .map(|mut r| {
                    r.x += run.scope.area.x;
                    r.y += run.scope.area.y;
                    r
                });
            if self.turns < MAX_TURNS {
                ui.horizontal_wrapped(|ui| {
                    ui.small("Drag on the image to focus on a detail.");
                    if self.selection != self.initial_area
                        && ui.small_button("Restore original area").clicked()
                    {
                        next = self.initial_area;
                    }
                });
            }
            if run.latest.is_some() {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    "The view changed. This hint refers to the picture above.",
                );
            } else if self.turns == MAX_TURNS {
                ui.label("Request limit reached. Stop and preview again for a new session.");
            }
            if let Some(area) = next {
                // Rescoping must never submit an edit still in the text box.
                self.watch(app, ui.ctx(), area, run.goal.clone());
            }
        } else {
            ui.label("Waiting for a new Freefall frame…");
        }
    }

    fn controls(&mut self, ui: &mut Ui, app: &mut JamesApp) {
        ui.spacing_mut().button_padding = vec2(11.0, 6.0);
        let active = self.run.is_some();
        let label = ui.label(if active {
            "Change direction"
        } else {
            "Your goal"
        });
        let input = ui
            .add_enabled(
                self.mic.is_none(),
                egui::TextEdit::singleline(&mut self.goal)
                    .id_salt(("guide-goal", self.started))
                    .hint_text("Show me how to…")
                    .margin(egui::Margin::symmetric(8, 6))
                    .desired_width(f32::INFINITY)
                    .char_limit(1024),
            )
            .labelled_by(label.id);
        // Live goals are intentionally transient, including across sessions.
        if let Some(mut edit) = egui::TextEdit::load_state(ui.ctx(), input.id) {
            edit.clear_undoer();
            edit.store(ui.ctx(), input.id);
        }
        let blocked = self.goal.contains(&app.freefall.token)
            || self.goal.chars().any(james_platform::is_unreviewable);
        if blocked {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "Remove credentials and invisible characters from your goal.",
            );
        }
        let readable = !blocked && !self.goal.trim().is_empty();
        let valid =
            self.selection.is_some() && readable && self.mic.is_none() && self.turns < MAX_TURNS;
        let mut apply =
            active && valid && input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.horizontal_wrapped(|ui| {
            let label = if self.started.is_none() {
                "Start live guide"
            } else if active {
                "Update goal"
            } else {
                "Resume guide"
            };
            apply |= ui.add_enabled(valid, theme::primary(ui, label)).clicked();
            if self.mic.is_some() {
                if ui.button("Cancel listening").clicked() {
                    self.pause();
                }
            } else if ui
                .add_enabled(app.listening.is_ready(), egui::Button::new("Dictate goal"))
                .on_hover_text(
                    "Pause sharing and speak a new goal. Review the transcript before using it.",
                )
                .on_disabled_hover_text(app.listening.describe())
                .clicked()
            {
                self.dictate = true;
            }
        });
        if !self.notice.is_empty() {
            ui.label(&self.notice);
        }
        if self.started.is_some()
            && james_platform::can_control_input()
            && self.mic.is_none()
            && ui
                .add_enabled(readable, egui::Button::new("Review one action…"))
                .clicked()
        {
            self.pause();
            self.confirm_plan = true;
        } else if apply {
            self.start(app, ui.ctx());
        }
    }
}

impl Hint {
    fn show(&self, ui: &mut Ui, drag: &mut Option<Pos2>, can_focus: bool) -> Option<PixelRect> {
        let size = self.texture.size_vec2();
        let max = vec2(
            ui.available_width(),
            (ui.ctx().screen_rect().height() * 0.36).max(120.0),
        );
        let fit = size * (max.x / size.x).min(max.y / size.y);
        let response = ui
            .vertical_centered(|ui| {
                ui.add(
                    egui::Image::new(&self.texture)
                        .fit_to_exact_size(fit)
                        .sense(egui::Sense::drag()),
                )
            })
            .inner;
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Image, true, "Live guide image")
        });
        let mut next = None;
        if can_focus && response.drag_started() {
            *drag = ui.input(|i| i.pointer.press_origin());
        }
        if let (Some(start), Some(pos)) = (*drag, response.interact_pointer_pos()) {
            let [w, h] = self.pixels.size.map(|i| i as u32);
            if let Some(area) = pixel_rect_from_drag(response.rect, start, pos, w, h) {
                let selected = pixel_rect_to_screen(response.rect, area, w, h);
                crate::outline_rect(
                    ui.painter(),
                    selected,
                    Stroke::new(2.0_f32, theme::accent(ui)),
                );
                if response.drag_stopped() {
                    next = Some(area);
                }
            }
        }
        if response.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
            *drag = None;
        }
        if let Some(mark) = self.point {
            let pos = response.rect.min
                + vec2(
                    (mark.x as f32 + 0.5) / size.x,
                    (mark.y as f32 + 0.5) / size.y,
                ) * fit;
            let painter = ui.painter().with_clip_rect(response.rect);
            for (width, color) in [(5.0, Color32::BLACK), (2.5_f32, theme::TEAL)] {
                painter.circle_stroke(pos, 18.0, Stroke::new(width, color));
            }
        }
        ui.add_space(5.0);
        ui.horizontal_wrapped(|ui| {
            ui.small(format!(
                "Frame #{}  ·  received {}s ago",
                self.seq,
                self.at.elapsed().as_secs()
            ));
            if let Some(mark) = self.point {
                ui.small(format!("Target ({}, {})", mark.x, mark.y));
            }
        });
        ui.add_space(5.0);
        let text = if self.ready.is_none() {
            guide::hide_partial_marks(&self.text)
        } else {
            &self.text
        };
        if text.trim().is_empty() {
            ui.label("Reading the selected area…");
        } else {
            let bg = ui.visuals().faint_bg_color;
            egui::Frame::group(ui.style())
                .fill(bg)
                .inner_margin(12)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(RichText::new(text).size(17.0)).wrap());
                });
        }
        next
    }
}
