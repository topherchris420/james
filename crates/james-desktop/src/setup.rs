//! First-run setup: five short steps that end with a real reply from a model
//! on this computer. Progress is saved after every step, so closing James
//! halfway resumes at the same step. James never installs software,
//! downloads models, changes the model app's settings or grants permissions;
//! each step says what the person does and checks that it worked.
use crate::{Ask, JamesApp, Page, connection, copyable, session::SetupStep, theme};
use eframe::egui::{self, RichText};
use james_models::{LocalProvider, Support};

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
            ui.add_space(6.0);
            crate::investigation::invitation(ui);
        }
        SetupStep::ModelApp => model_app(app, ui),
        SetupStep::Connect => connect(app, ui),
        SetupStep::Test => test(app, ui),
        SetupStep::Screen => screen(app, ui, ctx),
    }
    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        ui.hyperlink_to(RichText::new("Setup guide").small(), crate::HELP_URL);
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
        let intro = |app: &mut JamesApp, ui: &mut egui::Ui| {
            ui.label(RichText::new("Welcome to James").size(33.0).strong());
            ui.add_space(3.0);
            ui.label("Ask about your screen, compare documents or talk through a problem with a model you choose.");
            ui.add_space(3.0);
            ui.label("Start with a model app on this computer. James can walk you through it. No James account needed.");
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().button_padding = egui::vec2(16.0, 10.0);
                if ui.add(theme::primary(ui, "Get started")).clicked() {
                    go(app, SetupStep::ModelApp);
                }
                if ui.add_enabled(!app.busy(), egui::Button::new("Find a running model"))
                    .on_hover_text("Check LM Studio, Ollama and llama.cpp on this computer. Only model information is requested.")
                    .clicked()
                {
                    go(app, SetupStep::Connect);
                    app.find_server();
                }
            });
        };
        if ui.available_width() >= 600.0 && !app.floating.visible {
            ui.horizontal_top(|ui| {
                let art = ui.available_width() * 0.39;
                let width = ui.available_width() - art - 16.0;
                ui.vertical(|ui| {
                    ui.set_width(width);
                    intro(app, ui);
                });
                ui.vertical(|ui| {
                    ui.set_width(art);
                    app.floating.welcome(ui, app.prefs.reduce_motion);
                });
            });
        } else {
            intro(app, ui);
        }
        ui.add_space(6.0);
        ui.small("Find checks LM Studio, Ollama and llama.cpp on this computer. It sends no chat messages.");
        ui.separator();
        ui.label(
            RichText::new("What stays private?")
                .strong()
                .color(theme::accent(ui)),
        );
        ui.label("You choose files and screen captures. Use Review before sending to check exactly which messages go with them. Your model app can forward requests to the cloud.");
        if james_platform::can_control_input() {
            ui.small("Each proposed click or keystroke needs your approval.");
        }
        ui.small("Developer preview  ·  Verify important answers against your sources.");
    });
}

fn model_app(app: &mut JamesApp, ui: &mut egui::Ui) {
    // A guide selection is not a provider change. Only Connect can change
    // the destination of a conversation, even when repeating setup.
    let id = ui.make_persistent_id("setup-instructions");
    let mut guide = ui
        .data(|d| d.get_temp::<LocalProvider>(id))
        .unwrap_or(app.provider);
    card(ui, |ui| {
        ui.label(RichText::new("Get a model app").size(26.0).strong());
        ui.label("Choose one app to run your model. James connects to it and never downloads software or models for you.");
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding = egui::vec2(14.0, 8.0);
            ui.selectable_value(&mut guide, LocalProvider::LmStudio, "LM Studio");
            ui.selectable_value(&mut guide, LocalProvider::Ollama, "Ollama");
            ui.selectable_value(&mut guide, LocalProvider::LlamaCpp, "llama.cpp");
            ui.selectable_value(&mut guide, LocalProvider::OpenAiCompatible, "Other server");
        });
        ui.separator();
        match guide {
            LocalProvider::LmStudio => {
                ui.label(
                    RichText::new("Graphical setup · No terminal needed").color(theme::accent(ui)),
                );
                ui.horizontal_wrapped(|ui| {
                    ui.label("1. Download");
                    ui.hyperlink_to("LM Studio", LM_STUDIO);
                    ui.label(match os_name() {
                        "Windows" => "and run the installer.",
                        "Mac" => "and drag it to Applications.",
                        _ => "and open the AppImage after allowing it to run as a program.",
                    });
                });
                ui.label("2. Search for Gemma 3 4B. Download a 4-bit version (about 3 GB), then load it. It supports questions about images.");
                ui.label("3. Open Developer and start the server. Leave LM Studio open with the status set to Running.");
            }
            LocalProvider::Ollama => {
                ui.label(RichText::new("Runs in the background").color(theme::accent(ui)));
                ui.horizontal_wrapped(|ui| {
                    ui.label("1. Download");
                    ui.hyperlink_to("Ollama", OLLAMA);
                    ui.label(match os_name() {
                        "Windows" => "and run the installer. Look for Ollama in the system tray.",
                        "Mac" => "and move it to Applications. Look for Ollama in the menu bar.",
                        _ => "and follow the Linux instructions there.",
                    });
                });
                ui.label(if os_name() == "Linux" {
                    "2. Download a model that reads images (about 3 GB). Run this in a terminal."
                } else {
                    "2. Choose gemma3:4b in Ollama and send it a message to download it (about 3 GB). You can also run this in a terminal."
                });
                copyable(ui, "ollama pull gemma3:4b");
                ui.label("3. Wait for the download to finish. Keep Ollama running.");
            }
            LocalProvider::LlamaCpp => {
                ui.label(RichText::new("Use an existing GGUF model").color(theme::accent(ui)));
                ui.hyperlink_to(
                    "Get llama.cpp",
                    "https://github.com/ggml-org/llama.cpp/releases",
                );
                ui.label("Start llama-server with the path to your model. Keep the terminal open. Replace model.gguf with the real file name.");
                copyable(
                    ui,
                    "llama-server -m model.gguf --host 127.0.0.1 --port 8080",
                );
                ui.label("Using another port? Choose Use a different port on the next screen.");
            }
            LocalProvider::OpenAiCompatible => {
                ui.label(RichText::new("OpenAI-compatible server").color(theme::accent(ui)));
                ui.label("Start a local chat server with a loaded model. It must accept requests on this computer without a sign-in or API key.");
                ui.label("Enter the port on the next screen and choose Discover models.");
            }
        }
        ui.add_space(8.0);
        ui.small("To stay offline, choose a local model and check the server settings. Some apps can forward requests to the cloud.");
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Back").clicked() {
                go(app, SetupStep::Welcome);
            }
            if ui
                .add(theme::primary(ui, "My model app is running"))
                .clicked()
            {
                go(app, SetupStep::Connect);
                app.connection.guide(guide);
                if guide != LocalProvider::OpenAiCompatible {
                    app.scan(vec![(guide, guide.default_port())]);
                }
            }
        });
    });
    ui.data_mut(|d| d.insert_temp(id, guide));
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
