//! First-run setup: five short steps that end with a real reply from a model
//! on this computer. Progress is saved after every step, so closing James
//! halfway resumes at the same step. James never installs software,
//! downloads models, changes the model app's settings or grants permissions;
//! each step says what the person does and checks that it worked.
use crate::{Ask, JamesApp, Page, connection, copyable, session::SetupStep, theme};
use eframe::egui::{self, RichText};
use james_models::Support;

const LM_STUDIO: &str = "https://lmstudio.ai/";
const OLLAMA: &str = "https://ollama.com/download";

/// Which operating system the instructions are written for.
fn os_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "Mac"
    } else {
        "Linux"
    }
}

fn go(app: &mut JamesApp, step: SetupStep) {
    app.setup.step = step;
    app.save_session();
}

fn progress(ui: &mut egui::Ui, step: SetupStep) {
    let steps = SetupStep::SHOWN;
    let position = steps.iter().position(|s| *s == step).unwrap_or(0) + 1;
    ui.label(
        RichText::new(format!(
            "SETUP    {position} / {}     {}",
            steps.len(),
            step.title()
        ))
        .small()
        .strong()
        .color(theme::accent(ui)),
    );
    let width = ui.available_width().min(754.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 4.0), egui::Sense::hover());
    let pitch = (width + 5.0) / steps.len() as f32;
    for i in 0..steps.len() {
        let bar = egui::Rect::from_min_size(
            rect.min + egui::vec2(i as f32 * pitch, 0.0),
            egui::vec2((pitch - 5.0).max(0.0), 4.0),
        );
        let color = if i < position {
            theme::accent(ui)
        } else {
            ui.visuals().window_stroke.color
        };
        ui.painter().rect_filled(bar, 2, color);
    }
}

fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::group(ui.style())
        .fill(ui.visuals().window_fill)
        .corner_radius(12)
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width().min(720.0));
            add(ui);
        });
}

pub fn ui(app: &mut JamesApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    let width = ui.available_width().min(754.0);
    let gap = ((ui.available_width() - width) / 2.0).max(0.0);
    let top = (ui.clip_rect().height() * 0.08).clamp(10.0, 80.0);
    ui.add_space(if ui.clip_rect().height() >= 640.0 {
        top
    } else {
        8.0
    });
    ui.horizontal_top(|ui| {
        ui.add_space(gap);
        ui.vertical(|ui| {
            ui.set_width(width);
            step_ui(app, ui, ctx);
        });
    });
}

fn step_ui(app: &mut JamesApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    progress(ui, app.setup.step);
    ui.add_space(10.0);
    match app.setup.step {
        SetupStep::Welcome | SetupStep::Done => {
            if crate::investigation::welcome(ui, app.prefs.reduce_motion) {
                return;
            }
            welcome(app, ui);
        }
        SetupStep::ModelApp => model_app(app, ui),
        SetupStep::Connect => connect(app, ui),
        SetupStep::Test => test(app, ui),
        SetupStep::Screen => screen(app, ui, ctx),
    }
    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        ui.small("Stuck?");
        ui.hyperlink_to(
            RichText::new("Read the getting started guide").small(),
            crate::HELP_URL,
        );
        if ui
            .add_enabled(
                !app.busy(),
                egui::Button::new("Skip setup and use Settings").small(),
            )
            .on_hover_text("Leave this guide; you can run it again from Settings.")
            .clicked()
        {
            go(app, SetupStep::Done);
            app.page = Page::Settings;
        }
    });
}

fn welcome(app: &mut JamesApp, ui: &mut egui::Ui) {
    card(ui, |ui| {
        let intro = |ui: &mut egui::Ui| {
            ui.label(RichText::new("Welcome to James").size(29.0).strong());
            ui.add_space(3.0);
            ui.label(
                "Ask a question, read a document together or get help with what's on your screen.",
            );
            ui.add_space(5.0);
            ui.label("You'll need a model app on this computer. James can help you set one up. No James account required.");
        };
        if ui.available_width() >= 570.0 && !app.floating.visible {
            ui.horizontal_wrapped(|ui| {
                let width = ui.available_width() - 236.0;
                ui.vertical(|ui| {
                    ui.set_width(width);
                    intro(ui);
                });
                ui.vertical(|ui| {
                    ui.set_width(224.0);
                    app.floating.welcome(ui, app.prefs.reduce_motion);
                });
            });
        } else {
            intro(ui);
        }
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            if ui.add(theme::primary(ui, "Get started")).clicked() {
                go(app, SetupStep::ModelApp);
            }
            if ui
                .add_enabled(!app.busy(), egui::Button::new("Find a running model"))
                .clicked()
            {
                go(app, SetupStep::Connect);
                app.find_server();
            }
        });
        ui.small("Find checks the usual local ports for LM Studio, Ollama and llama.cpp. It sends no chat messages.");
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(4.0);
        ui.label(
            RichText::new("Your choices")
                .strong()
                .color(theme::accent(ui)),
        );
        ui.label("You choose what to share. Screen capture is on request. On Windows, each proposed click or keystroke needs your approval.");
        ui.label("A model app can forward requests to a cloud service. Choose a local model and leave cloud speech off to work offline.");
        ui.small("Developer preview. Check important answers against the source.");
    });
}

fn model_app(app: &mut JamesApp, ui: &mut egui::Ui) {
    card(ui, |ui| {
        ui.label(RichText::new("Get a model app").size(22.0).strong());
        ui.label("James doesn't include an AI model. A free model app runs the model on this computer, and James talks to it. Pick one:");
        ui.add_space(8.0);
        ui.label(
            RichText::new("LM Studio — easiest, no terminal needed")
                .strong()
                .color(theme::accent(ui)),
        );
        ui.horizontal_wrapped(|ui| {
            ui.label("1. Download it from");
            ui.hyperlink_to("lmstudio.ai", LM_STUDIO);
            ui.label(match os_name() {
                "Windows" => "and run the installer.",
                "Mac" => "and drag it to Applications.",
                _ => "(an AppImage: allow it to run as a program, then open it).",
            });
        });
        ui.label("2. Search for Gemma 3 4B, download it and load it. It is about 3 GB and can also read images, which screen questions need.");
        ui.label("3. Open the Developer tab and switch the server on, so its status says Running.");
        ui.add_space(8.0);
        ui.label(
            RichText::new("Ollama — runs quietly in the background")
                .strong()
                .color(theme::accent(ui)),
        );
        ui.horizontal_wrapped(|ui| {
            ui.label("1. Download it from");
            ui.hyperlink_to("ollama.com", OLLAMA);
            ui.label(match os_name() {
                "Windows" => "and run the installer. Ollama starts in the system tray.",
                "Mac" => "and move it to Applications. Ollama starts in the menu bar.",
                _ => "and follow the Linux instructions there.",
            });
        });
        ui.label(if os_name() == "Linux" {
            "2. Get a model by running this in a terminal:"
        } else {
            "2. Get a model: in the Ollama app, choose gemma3:4b in the model menu and send it a message to download it, or run this in a terminal:"
        });
        copyable(ui, "ollama pull gemma3:4b");
        ui.add_space(8.0);
        ui.small("Already use llama.cpp's llama-server or another OpenAI-compatible server? Start it, then continue. About 8 GB of memory is enough for a 4B model. James never downloads or installs anything for you.");
        ui.small("Some model apps can also forward requests to cloud services. James shows you when a model app says a model runs elsewhere, and never picks such a model for you.");
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Back").clicked() {
                go(app, SetupStep::Welcome);
            }
            if ui
                .add(theme::primary(ui, "My model app is running"))
                .clicked()
            {
                go(app, SetupStep::Connect);
                app.find_server();
            }
        });
    });
}

fn connect(app: &mut JamesApp, ui: &mut egui::Ui) {
    card(ui, |ui| {
        ui.label(RichText::new("Connect to your model").size(22.0).strong());
        connection::picker(app, ui);
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!app.busy(), egui::Button::new("Back"))
                .clicked()
            {
                go(app, SetupStep::ModelApp);
            }
            let chat_ok = app.info_now().is_none_or(|i| i.chat != Support::No);
            if ui
                .add_enabled(
                    app.target().is_some() && chat_ok && !app.busy(),
                    theme::primary(ui, "Next: say hello"),
                )
                .clicked()
            {
                app.setup_reply = None;
                app.setup.test_passed = false;
                go(app, SetupStep::Test);
            }
        });
    });
}

fn test(app: &mut JamesApp, ui: &mut egui::Ui) {
    if app.target().is_none() {
        // Interrupted after the model was removed: connect again first.
        go(app, SetupStep::Connect);
        return;
    }
    card(ui, |ui| {
        ui.label(RichText::new("Say hello").size(22.0).strong());
        connection::test_panel(app, ui);
        let testing = app.asking == Some(Ask::Test);
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(!testing, egui::Button::new("Back")).clicked() {
                app.setup.test_passed = false;
                app.setup_reply = None;
                go(app, SetupStep::Connect);
            }
            if app.setup.test_passed {
                if ui
                    .add_enabled(!testing, theme::primary(ui, "Next: screen and safety"))
                    .clicked()
                {
                    go(app, SetupStep::Screen);
                }
            } else if ui
                .add_enabled(!testing, egui::Button::new("Skip the test"))
                .on_hover_text("Continue without a confirmed reply. Questions may fail until the model answers.")
                .clicked()
            {
                go(app, SetupStep::Screen);
            }
        });
    });
}

fn screen(app: &mut JamesApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    card(ui, |ui| {
        ui.label(
            RichText::new("Screen access and chat history")
                .size(22.0)
                .strong(),
        );
        ui.label("Guide me and screen questions send one picture of your main screen to your model, only when you press the button. James hides for three seconds so you can show the right window, then shows you the picture.");
        match app.vision() {
            Support::Yes => ui.label(format!("{} reports support for images. You can try a screen question.", app.model.trim())),
            Support::No => ui.colored_label(
                ui.visuals().warn_fg_color,
                format!("{} can't read images. For screen questions, choose a vision model such as Gemma 3 later in Settings. You can still try text chat.", app.model.trim()),
            ),
            Support::Unknown => ui.label("Your model app didn't say whether this model can read images. If screen questions fail, choose a vision model such as Gemma 3."),
        };
        ui.add_space(4.0);
        ui.label(
            RichText::new("Permission")
                .strong()
                .color(theme::accent(ui)),
        );
        ui.label(match os_name() {
            "Mac" => "The first capture asks for Screen Recording permission. Allow James in System Settings > Privacy & Security > Screen & System Audio Recording, then quit and reopen James. James can't grant this for you.",
            "Windows" => "Windows doesn't ask for permission to take a screenshot.",
            _ => "Linux needs a screenshot tool: gnome-screenshot, spectacle, grim (Wayland) or ImageMagick (X11). Your desktop may ask you to allow it.",
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!app.busy() && app.screen.is_none(), egui::Button::new("Try a screenshot (optional)"))
                .on_hover_text("James minimizes for three seconds, captures your main screen and shows it here. Nothing is sent to the model.")
                .clicked()
            {
                app.setup_capture = true;
                app.capture(ctx);
            }
            if app.screen.is_some() && ui.button("Discard it").clicked() {
                app.screen = None;
            }
        });
        if let Some(screen) = &app.screen {
            ui.add(
                egui::Image::new(&screen.texture)
                    .max_size(egui::vec2(360.0, 220.0))
                    .maintain_aspect_ratio(true),
            )
            .on_hover_text("Your screenshot. It stays in memory and was not sent anywhere.");
            ui.small("This picture is in memory only. It goes to your model only if you attach it to a question.");
        }
        ui.add_space(4.0);
        ui.label(
            RichText::new("Clicks and keystrokes")
                .strong()
                .color(theme::accent(ui)),
        );
        if james_platform::can_control_input() {
            ui.label("James can press one key, click once or type text, but only after you see exactly what it will do and choose Allow once. Then it waits for you to check the result. Try it in a window where a mistake doesn't matter, because sent input can't be undone.");
        } else {
            ui.label("On this computer James never clicks or types. It explains what to do and you do it.");
        }
        ui.label(
            RichText::new("Chat history")
                .strong()
                .color(theme::accent(ui)),
        );
        crate::pages::history_choice(app, ui);
        ui.small("Turning this off removes saved chats from the active session file. Your open chats stay in memory until you quit. Settings and Team data are separate.");
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(!app.busy(),egui::Button::new("Back")).clicked() {
                go(app, SetupStep::Test);
            }
            if ui.add_enabled(!app.busy(),theme::primary(ui, "Finish setup")).clicked() {
                go(app, SetupStep::Done);
                app.page = Page::Chat;
                app.focus_composer = true;
                if app.setup.test_passed {
                    app.info(format!("You're set up. Ask {} anything.", app.model.trim()));
                } else {
                    app.tell(crate::Tone::Warn, "The connection test was skipped or did not succeed. Run setup again from Settings if you need help connecting.");
                }
            }
        });
    });
}
