//! The film's two observations, usable before setup and as an ordinary
//! single-question attachment afterwards. The offline exercise has no app,
//! file, network, transcript or session handle.
use crate::{JamesApp, attachments, evidence, theme};
use eframe::egui::{self, Color32, RichText, Stroke, vec2};

const FILE: &str = "plate-notes.txt";
const NOTES: &str = "Trial A: 220 Hz, soft. Sand formed a simple pattern.\nTrial B: 440 Hz, loud. Sand formed a more intricate pattern.";
const QUESTION: &str = "Did a higher note change the pattern?";
const ANSWER: &str = "You changed both pitch and volume [S1:L1-L2]. Try the higher note again at the original volume.";

/// Match the actual supplied notes, never a filename alone. This teaching
/// prompt is local UI only. It never changes the reply or the receipt.
pub fn comparison(ui: &mut egui::Ui, sources: &[evidence::Source]) {
    if let [source] = sources
        && source.name == FILE
        && source.lines.iter().map(String::as_str).eq(NOTES.lines())
    {
        egui::CollapsingHeader::new("Compare with the film")
            .show(ui, |ui| {
                ui.label("The film's scripted answer");
                ui.label(ANSWER);
                ui.small("Did your model notice both changes? The notes alone cannot establish which one caused the new pattern.");
            });
    }
}

pub fn starter(app: &mut JamesApp, ui: &mut egui::Ui) {
    if app.compact
        || app.model.is_empty()
        || !app.messages.is_empty()
        || app.thinking
        || app.streaming.is_some()
        || ui.clip_rect().height() < 380.0
    {
        return;
    }
    ui.add_space(12.0);
    egui::Frame::group(ui.style())
        .corner_radius(12)
        .fill(ui.visuals().window_fill)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_width(ui.available_width().min(720.0));
            ui.label(RichText::new("Can you see a sound?").strong().size(21.0));
            plates(ui, None, app.prefs.reduce_motion);
            ui.horizontal_wrapped(|ui| {
                sample_action(app, ui, false);
                ui.small("Load the film's fictional notes and question. You choose when to send.");
            });
        });
}

pub fn sample_action(app: &mut JamesApp, ui: &mut egui::Ui, menu: bool) {
    let clear = !app.busy()
        && app.draft.is_empty()
        && app.attachment.is_empty()
        && app.workspace_context.is_none()
        && !app.attach_screen
        && !app.lab.include;
    if ui
        .add_enabled(
            clear,
            egui::Button::new(if menu {
                "Try the plate experiment"
            } else {
                "Load sample question"
            }),
        )
        .on_hover_text("Add the film's notes and an editable question. Review before sending.")
        .on_disabled_hover_text("Start with an empty draft and remove other context first.")
        .clicked()
    {
        if menu {
            ui.close_menu();
        }
        match app.attachment.add(attachments::Attachment {
            id: 0,
            name: FILE.into(),
            content: attachments::Content::Text(NOTES.into()),
        }) {
            Ok(()) => {
                app.draft = format!(
                    "{QUESTION} Compare trials A and B in the attached notes. Cite both lines and explain what we can and cannot conclude."
                );
                app.focus_composer = true;
                app.info("Example notes attached. Review the question and notes before sending.");
            }
            Err(error) => app.fail(error),
        }
    }
}

#[derive(Default, Clone, Copy)]
struct Exercise {
    inspect: bool,
    high: bool,
    loud: bool,
}

impl Exercise {
    fn feedback(self) -> &'static str {
        match (self.high, self.loud) {
            (true, false) => {
                "Compare C with A to test pitch at the same soft volume. Compare C with B to test volume at 440 Hz."
            }
            (false, true) => {
                "Compare C with B to test pitch at the same loud volume. Compare C with A to test volume at 220 Hz."
            }
            (true, true) => {
                "That repeats B. A repeat checks consistency. Change one setting to separate pitch from volume."
            }
            (false, false) => {
                "That repeats A. A repeat checks consistency. Change one setting to separate pitch from volume."
            }
        }
    }
}

/// Offer the example after the main setup choices. Keep it independent of
/// the profile, the selected model and any existing draft.
pub fn invitation(ui: &mut egui::Ui) {
    let id = ui.make_persistent_id("plate-exercise");
    egui::Frame::group(ui.style())
        .fill(ui.visuals().window_fill)
        .corner_radius(14)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_width(ui.available_width().min(720.0));
            let intro = |ui: &mut egui::Ui| {
                ui.label(RichText::new("Can you see a sound?").strong().size(19.0));
                ui.label("Check two observations against a sample answer. Then design your own experiment.");
                if ui.button("Try without a model").clicked() {
                    ui.data_mut(|d| d.insert_temp(id, Exercise::default()));
                }
            };
            if ui.available_width() >= 560.0 {
                ui.horizontal_top(|ui| {
                    let width = ui.available_width();
                    ui.vertical(|ui| {
                        ui.set_width(width - 260.0);
                        intro(ui);
                    });
                    ui.vertical(|ui| {
                        ui.set_width(248.0);
                        plates(ui, None, true);
                    });
                });
            } else {
                intro(ui);
            }
        });
}

/// Return true while the exercise replaces the welcome card.
pub fn welcome(ui: &mut egui::Ui, reduce_motion: bool) -> bool {
    let id = ui.make_persistent_id("plate-exercise");
    let Some(mut exercise) = ui.data(|d| d.get_temp::<Exercise>(id)) else {
        return false;
    };
    let mut back = false;
    egui::Frame::group(ui.style()).fill(ui.visuals().window_fill)
        .inner_margin(16).corner_radius(12).show(ui, |ui| {
        ui.set_width(ui.available_width().min(720.0));
        ui.horizontal_wrapped(|ui| {
            back = ui.button("Back to setup").clicked();
            ui.label(RichText::new("OFFLINE EXAMPLE").color(theme::accent(ui)).small());
            ui.small("Scripted answer · Nothing sent or saved");
        });
        ui.add_space(4.0);
        ui.label(RichText::new("Can you see a sound?").size(26.0).strong());
        ui.label("Sand settled into a different shape on a vibrating plate. What else changed?");
        plates(ui, Some(exercise), reduce_motion);
        ui.small("Illustrative patterns only. The notes describe two fictional trials.");
        ui.label(RichText::new(QUESTION).strong());
        ui.label(ANSWER);
        ui.checkbox(&mut exercise.inspect, "Check the cited lines");
        if exercise.inspect {
            let source = evidence::Source::new(0, FILE, NOTES);
            if let Some(citation) = evidence::citations(ANSWER, std::slice::from_ref(&source)).first()
                && citation.source == Some(0) {
                ui.label(RichText::new(format!("{} · {FILE}", citation.reference)).color(theme::accent(ui)));
                for line in citation.start..=citation.end {
                    ui.monospace(format!("L{line} | {}", source.lines[line - 1]));
                }
                ui.small("The lines show what changed. They cannot tell us which change caused the pattern.");
            }
        }
        ui.separator();
        ui.label(RichText::new("Design trial C").strong().size(18.0));
        ui.label("Which settings would let you test pitch alone?");
        ui.horizontal_wrapped(|ui| {
            ui.label("Pitch");
            ui.selectable_value(&mut exercise.high, false, "220 Hz");
            ui.selectable_value(&mut exercise.high, true, "440 Hz");
            ui.add_space(8.0);
            ui.label("Volume");
            ui.selectable_value(&mut exercise.loud, false, "Soft");
            ui.selectable_value(&mut exercise.loud, true, "Loud");
        });
        ui.label(RichText::new(exercise.feedback()).color(theme::accent(ui)));
        ui.add_space(4.0);
        ui.small("After setup, choose Add context › Try the plate experiment to ask your own model.");
    });
    ui.data_mut(|d| {
        if back {
            d.remove::<Exercise>(id);
        } else {
            d.insert_temp(id, exercise);
        }
    });
    true
}

// Draw two illustrative nodal patterns once per egui context. The geometry is
// an artistic choice, not a mapping from the notes' frequencies to real modes.
fn plate(order: i32, tint: [u8; 3]) -> egui::ColorImage {
    const N: usize = 320;
    let mut image = egui::ColorImage::new([N, N], Color32::BLACK);
    let mut seed = 19_u32;
    let mut noise = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / 16777216.0
    };
    for y in 0..N {
        for x in 0..N {
            let u = (x as f32 + 0.5) / N as f32 - 0.5;
            let v = (y as f32 + 0.5) / N as f32 - 0.5;
            let r = u.hypot(v);
            let wave = |p: f32, k: i32| (p * std::f32::consts::TAU * k as f32).cos();
            let node = wave(u, order) * wave(v, 1) - wave(v, order) * wave(u, 1);
            let dust = noise().powi(3);
            let sparkle = (-(node * 9.0).powi(2)).exp() * (0.36 + 1.3 * dust)
                + 0.22 * (-node.abs() * 2.8).exp()
                + 0.10 * dust;
            let base = 0.06 * (1.0 - r) + 0.025 * noise();
            let [red, green, blue] = tint.map(|channel| (channel as f32 * (sparkle + base)) as u8);
            image[(x, y)] = Color32::from_rgb(
                red.saturating_add(11),
                green.saturating_add(15),
                blue.saturating_add(25),
            );
        }
    }
    image
}

fn plates(ui: &mut egui::Ui, exercise: Option<Exercise>, reduce_motion: bool) {
    let id = egui::Id::new("plate-illustrations");
    let textures = ui
        .data(|d| d.get_temp::<[egui::TextureHandle; 2]>(id))
        .unwrap_or_else(|| {
            let pair = [(2, [255, 196, 101]), (4, [192, 152, 255])].map(|(order, tint)| {
                ui.ctx().load_texture(
                    format!("plate-{order}"),
                    plate(order, tint),
                    egui::TextureOptions::LINEAR,
                )
            });
            ui.data_mut(|d| d.insert_temp(id, pair.clone()));
            pair
        });
    let width = ui.available_width();
    let side = (width * 0.32).min(if exercise.is_some() { 148.0 } else { 112.0 });
    let (rect, _) = ui.allocate_exact_size(vec2(width, side + 24.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 10, Color32::from_rgb(11, 16, 26));
    // Interpolate only on a change of setting. No perpetual repaint loop.
    let smooth = |key: &str, value: bool| {
        if reduce_motion {
            f32::from(value)
        } else {
            ui.ctx().animate_bool_with_time(id.with(key), value, 0.28)
        }
    };
    let gap = width * 0.5 - side - 26.0;
    if gap > 52.0 {
        let (pitch, volume) = if let Some(trial) = exercise {
            (smooth("pitch", trial.high), smooth("volume", trial.loud))
        } else {
            (0.5, 0.5)
        };
        let wave = (0..=128)
            .map(|i| {
                let t = i as f32 / 128.0;
                let phase = t * std::f32::consts::TAU * (3.0 + 3.0 * pitch);
                let envelope = (t * std::f32::consts::PI).sin();
                rect.center()
                    + vec2(
                        (t - 0.5) * gap,
                        phase.sin() * envelope * (9.0 + volume * 16.0),
                    )
            })
            .collect();
        painter.add(egui::Shape::line(wave, Stroke::new(1.6_f32, theme::TEAL)));
        if exercise.is_some() {
            painter.text(
                rect.center() + vec2(0.0, 39.0),
                egui::Align2::CENTER_CENTER,
                "C",
                egui::FontId::monospace(13.0),
                Color32::WHITE,
            );
        }
    }
    for (i, texture) in textures.iter().enumerate() {
        let center = rect.center() + vec2((i as f32 - 0.5) * width * 0.5, 0.0);
        let area = egui::Rect::from_center_size(center, vec2(side, side));
        painter.image(
            texture.id(),
            area,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        painter.rect_stroke(
            area,
            2,
            Stroke::new(1.0_f32, Color32::from_gray(110)),
            egui::StrokeKind::Outside,
        );
    }
    if width < 280.0 && exercise.is_none() {
        return;
    }
    ui.columns(2, |cols| {
        for (col, text) in cols
            .iter_mut()
            .zip(["A   ·   220 Hz   /   Soft", "B   ·   440 Hz   /   Loud"])
        {
            col.vertical_centered(|ui| {
                ui.label(RichText::new(text).strong());
            });
        }
    });
}
