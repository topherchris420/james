//! One connection workflow for guided setup and Settings. Discovery lists
//! endpoints. Only a deliberate selection (or an empty first run) changes
//! where a conversation goes. The editor never mutates the active target.
use crate::{
    Ask, JamesApp, TEST_CONTEXT, TEST_QUESTION, Tone, WorkerResult, chat, explain, markdown,
    no_model_hint, numeric_port, theme,
};
use eframe::egui::{self, RichText};
use james_models::{
    ChatMessage, DiscoveryError, FoundServer, LocalClient, LocalProvider, ModelInfo, Problem,
    Support, preferred_chat_model,
};
use std::sync::mpsc::{self, Receiver, TryRecvError};

type Outcome = Result<FoundServer, DiscoveryError>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Target {
    provider: LocalProvider,
    port: u16,
    model: String,
}

pub(super) struct Scan {
    pub(super) requested: Option<Target>,
    pub(super) outcomes: Vec<Outcome>,
}

struct Editor {
    provider: LocalProvider,
    port: String,
    model: String,
}

#[derive(Default)]
pub(super) struct Connection {
    pub(super) facts: Option<(Target, ModelInfo)>,
    probe: Option<(Target, Receiver<ModelInfo>)>,
    pub(super) reported_remote: bool,
    results: Vec<Outcome>,
    editor: Option<Editor>,
    guided: Option<LocalProvider>,
}

impl Connection {
    pub(super) fn new(reported_remote: bool) -> Self {
        Self {
            reported_remote,
            ..Self::default()
        }
    }

    pub(super) fn guide(&mut self, provider: LocalProvider) {
        self.clear_scan();
        self.guided = Some(provider);
        if provider == LocalProvider::OpenAiCompatible {
            self.open_editor(provider);
        }
    }

    fn open_editor(&mut self, provider: LocalProvider) {
        self.editor = Some(Editor {
            provider,
            port: provider.default_port().to_string(),
            model: String::new(),
        });
    }

    pub(super) fn probing(&self) -> bool {
        self.probe.is_some()
    }

    pub(super) fn clear_scan(&mut self) {
        self.results.clear();
        self.guided = None;
        self.editor = None;
    }
}

impl JamesApp {
    pub(super) fn target(&self) -> Option<Target> {
        let model = self.model.trim();
        if model.is_empty() {
            return None;
        }
        Some(Target {
            provider: self.provider,
            port: numeric_port(&self.port).ok()?,
            model: model.into(),
        })
    }

    fn matches_endpoint(&self, server: &FoundServer) -> bool {
        self.provider == server.provider && numeric_port(&self.port) == Ok(server.port)
    }

    fn listed(&self) -> Option<&FoundServer> {
        self.connection
            .results
            .iter()
            .flatten()
            .find(|s| self.matches_endpoint(s))
    }

    pub(super) fn info_now(&self) -> Option<&ModelInfo> {
        self.connection
            .facts
            .as_ref()
            .filter(|(target, _)| {
                self.provider == target.provider
                    && numeric_port(&self.port) == Ok(target.port)
                    && self.model.trim() == target.model
            })
            .map(|(_, info)| info)
    }

    pub(super) fn vision(&self) -> Support {
        self.info_now().map_or(Support::Unknown, |i| i.vision)
    }

    pub(super) fn runs_elsewhere(&self) -> bool {
        !self.model.trim().is_empty()
            && ((self.provider == LocalProvider::Ollama
                && james_models::ollama_cloud_tag(self.model.trim()))
                || self.connection.reported_remote
                || self
                    .listed()
                    .is_some_and(|s| s.remote.iter().any(|id| id == self.model.trim()))
                || self
                    .info_now()
                    .is_some_and(|info| info.remote_host.is_some()))
    }

    pub(super) fn remote_destination(&self) -> Option<String> {
        self.info_now()
            .and_then(|info| info.remote_host.clone())
            .or_else(|| self.runs_elsewhere().then(|| "another computer".into()))
    }

    pub(super) fn probe_model(&mut self) {
        let Some(target) = self.target() else {
            return;
        };
        // Coalesce fast picker changes. A running probe has bounded HTTP
        // timeouts. When it ends, poll_info starts only the latest choice.
        if self.connection.probing() || self.info_now().is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let asked = target.clone();
        std::thread::spawn(move || {
            let info = LocalClient::for_provider(asked.provider, asked.port)
                .map(|client| client.model_info(&asked.model))
                .unwrap_or_default();
            let _ = tx.send(info);
        });
        self.connection.probe = Some((target, rx));
    }

    pub(super) fn poll_info(&mut self) {
        let Some((target, rx)) = self.connection.probe.take() else {
            return;
        };
        match rx.try_recv() {
            Err(TryRecvError::Empty) => self.connection.probe = Some((target, rx)),
            _ if self.target().as_ref() != Some(&target) => self.probe_model(),
            Ok(info) => {
                let newly_remote = info.remote_host.is_some() && !self.runs_elsewhere();
                self.connection.facts = Some((target, info));
                if newly_remote {
                    self.connection.reported_remote = true;
                    self.save_session();
                }
            }
            Err(TryRecvError::Disconnected) => {}
        }
    }

    pub(super) fn model_changed(&mut self) {
        self.pending = None;
        self.settings_proposal = None;
        self.history_note = None;
        self.setup.test_passed = false;
        self.setup_reply = None;
        self.setup_answered_in = None;
        self.setup_sent_at = None;
        self.connection.facts = None;
        self.probe_model();
    }

    fn choose(&mut self, provider: LocalProvider, port: u16, model: String) {
        let same = self.provider == provider
            && numeric_port(&self.port) == Ok(port)
            && self.model == model;
        self.connection.reported_remote = same && self.runs_elsewhere();
        self.provider = provider;
        self.port = port.to_string();
        self.model = model;
        // Snapshot the warning before a later scan or setup restart clears the list.
        self.connection.reported_remote = self.runs_elsewhere();
        self.connection.editor = None;
        self.connection.guided = None;
        self.model_changed();
        if self.save_session() {
            if self.model.is_empty() {
                self.tell(Tone::Warn, "Choose a model before continuing.");
            } else {
                self.info(format!(
                    "Selected {} through {} on port {port}.",
                    self.model,
                    provider.label()
                ));
            }
        }
    }

    /// A greeting has its own input boundary. No context assembly, receipt
    /// replacement, selection consumption, voice follow-up or action plan.
    pub(super) fn test_model(&mut self) -> bool {
        let Some(target) = self.target() else {
            return false;
        };
        self.setup_reply = None;
        self.setup.test_passed = false;
        self.setup_sent_at = Some(std::time::Instant::now());
        self.setup_answered_in = None;
        self.pending = None;
        self.asking = Some(Ask::Test);
        self.streaming = None;
        self.thinking = false;
        self.save_session();
        self.launch_model("Sending a test message...", move |job| {
            let messages = [
                ChatMessage::new("system", TEST_CONTEXT),
                ChatMessage::new("user", TEST_QUESTION),
            ];
            let result = LocalClient::for_provider(target.provider, target.port)
                .and_then(|client| {
                    client.chat_stream(&target.model, &messages, None, |event| job.on_stream(event))
                })
                .map_err(|error| explain(target.provider, target.port, &target.model, error));
            WorkerResult::Chat(result, Ask::Test)
        });
        true
    }

    pub(super) fn find_server(&mut self) {
        self.connection.guided = None;
        self.scan(LocalProvider::detectable());
    }

    pub(super) fn scan(&mut self, candidates: Vec<(LocalProvider, u16)>) {
        if self.busy() {
            return;
        }
        let requested = self.target();
        // Retain the last known warning even if a rescan fails.
        self.connection.reported_remote = self.runs_elsewhere();
        self.connection.results.clear();
        self.launch_model("Checking model servers on this computer...", move |job| {
            let outcomes = james_models::inspect_servers(&candidates, |handle| job.arm(handle));
            WorkerResult::Discovery(Scan {
                requested,
                outcomes,
            })
        });
    }

    pub(super) fn apply_scan(&mut self, scan: Scan) {
        if scan.requested != self.target() {
            return;
        }
        self.connection.results = scan.outcomes;
        if self.target().is_none() {
            if let Some(found) = recommended(&self.connection.results) {
                let model = preferred_chat_model(&found.models, &found.remote)
                    .cloned()
                    .unwrap_or_default();
                self.choose(found.provider, found.port, model);
                return;
            }
        } else if self
            .listed()
            .is_some_and(|s| s.models.contains(&self.model))
        {
            self.connection.reported_remote = self.runs_elsewhere();
            self.connection.facts = None;
            self.probe_model();
            if self.save_session() {
                self.info("Your selected model is still listed. Use the test message to check for a reply.");
            }
            return;
        }
        self.tell(Tone::Warn, if self.model.is_empty() {
            "No chat model was selected. Check the results below and try again."
        } else {
            "The search didn't find your selected model. Your current model settings are unchanged."
        });
    }
}

// Preserve candidate order within each tier. A server offering only an
// embedding model should not hide another server's likely chat model.
fn recommended(results: &[Outcome]) -> Option<&FoundServer> {
    results
        .iter()
        .flatten()
        .filter(|s| !s.models.is_empty())
        .min_by_key(|s| match preferred_chat_model(&s.models, &s.remote) {
            Some(id) if !id.to_ascii_lowercase().contains("embed") => 0,
            Some(_) => 1,
            None => 2,
        })
}

fn reason(problem: Problem) -> &'static str {
    match problem {
        Problem::NotRunning => "No answer. Start the server or check its port.",
        Problem::TooSlow => "Timed out. Wait for the server to finish starting, then retry.",
        Problem::NeedsSignIn => "Access refused. Check the server's access settings.",
        Problem::ModelMissing => "Load a model and try again.",
        _ => "No compatible model list. Check the app and port.",
    }
}

fn results(app: &mut JamesApp, ui: &mut egui::Ui) {
    let mut selected = None;
    let mut found_models = false;
    for server in app.connection.results.iter().flatten() {
        let label = format!("{} · {}", server.provider.label(), server.port);
        if server.models.is_empty() {
            ui.label(format!(
                "{label}   No models yet. {}",
                no_model_hint(server.provider)
            ));
            continue;
        }
        let active = app.matches_endpoint(server);
        let count = server.models.len();
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(active, &label).clicked() && !active {
                let model = preferred_chat_model(&server.models, &server.remote)
                    .cloned()
                    .unwrap_or_default();
                selected = Some((server.provider, server.port, model));
            }
            if count == server.remote.len() {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    "All models run elsewhere. Choose one explicitly or load a local model.",
                );
            } else {
                ui.small(format!(
                    "{count} model{}",
                    if count == 1 { "" } else { "s" }
                ));
            }
        });
        found_models = true;
    }
    let failures = || {
        app.connection
            .results
            .iter()
            .filter_map(|row| row.as_ref().err())
    };
    let explanations = |ui: &mut egui::Ui| {
        for failure in failures() {
            ui.small(format!(
                "{} · {}   {}",
                failure.provider.label(),
                failure.port,
                reason(failure.problem)
            ));
        }
    };
    if !found_models {
        explanations(ui);
    } else if failures().next().is_some() {
        ui.collapsing("Other ports checked", explanations);
    }
    if let Some((provider, port, model)) = selected {
        app.choose(provider, port, model);
    }
    if !app.model.is_empty()
        && !app.connection.results.is_empty()
        && !app.listed().is_some_and(|s| s.models.contains(&app.model))
    {
        ui.colored_label(ui.visuals().warn_fg_color, "Your current model wasn't found in this search. Choose a listed model to switch, or keep your current settings.");
    }
    if let Some(server) = app.listed().filter(|s| !s.models.is_empty()) {
        let mut choice = None;
        ui.horizontal_wrapped(|ui| {
            ui.label("Model");
            egui::ComboBox::from_id_salt("connection-model")
                .selected_text(if app.model.is_empty() {
                    "Choose a model"
                } else {
                    &app.model
                })
                .width(ui.available_width().clamp(100.0, 360.0))
                .truncate()
                .show_ui(ui, |ui| {
                    for id in &server.models {
                        let text = if server.remote.binary_search(id).is_ok() {
                            format!("{id} (runs elsewhere)")
                        } else {
                            id.clone()
                        };
                        if ui.selectable_label(*id == app.model, text).clicked() {
                            choice = Some(id.clone());
                        }
                    }
                })
                .response
                .widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::ComboBox,
                        ui.is_enabled(),
                        "Choose chat model",
                    )
                });
        });
        if let Some(model) = choice {
            app.choose(server.provider, server.port, model);
        }
    }
    if !app.model.is_empty() {
        ui.label(
            RichText::new(format!(
                "{} via {} · 127.0.0.1:{}",
                app.model,
                app.provider.label(),
                app.port
            ))
            .strong(),
        );
        chat::model_facts(app, ui);
    }
}

fn editor(app: &mut JamesApp, ui: &mut egui::Ui) {
    let Some(edit) = app.connection.editor.as_mut() else {
        return;
    };
    ui.group(|ui| {
        let before = edit.provider;
        ui.horizontal_wrapped(|ui| {
            ui.label("Model app");
            egui::ComboBox::from_id_salt("provider")
                .selected_text(edit.provider.label())
                .show_ui(ui, |ui| {
                    for provider in LocalProvider::ALL {
                        ui.selectable_value(&mut edit.provider, provider, provider.label());
                    }
                })
                .response
                .widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::ComboBox,
                        ui.is_enabled(),
                        "Choose model app",
                    )
                });
        });
        if edit.provider != before {
            edit.port = edit.provider.default_port().to_string();
            edit.model.clear();
        }
        ui.horizontal_wrapped(|ui| {
            let label = ui.label("Port on this computer");
            if ui
                .add(
                    egui::TextEdit::singleline(&mut edit.port)
                        .desired_width(80.0)
                        .char_limit(16),
                )
                .labelled_by(label.id)
                .changed()
            {
                edit.model.clear();
            }
        });
    });
    let port = numeric_port(&edit.port);
    if let Err(error) = &port {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    let provider = edit.provider;
    let discover = ui
        .add_enabled(port.is_ok(), theme::primary(ui, "Discover models"))
        .clicked();
    let label = ui.label("Or type a model ID");
    ui.add(egui::TextEdit::singleline(&mut edit.model).desired_width(280.0))
        .labelled_by(label.id);
    let valid = james_models::valid_model_id(&edit.model);
    if !edit.model.is_empty() && !valid {
        ui.colored_label(ui.visuals().error_fg_color, "Use the exact model ID, up to 256 bytes, without control characters or extra spaces at either end.");
    }
    let save = ui
        .add_enabled(port.is_ok() && valid, egui::Button::new("Save"))
        .clicked();
    if let Ok(port) = port {
        if discover {
            app.scan(vec![(provider, port)]);
        } else if save {
            let model = edit.model.clone();
            app.choose(provider, port, model);
        }
    }
}

pub(super) fn picker(app: &mut JamesApp, ui: &mut egui::Ui) {
    ui.label("Check LM Studio (1234), Ollama (11434) and llama.cpp (8080) on this computer. Only model information is requested.");
    ui.add_enabled_ui(!app.busy(), |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui.add(theme::primary(ui, "Find my model server")).clicked() {
                app.find_server();
            }
            if ui
                .button(if app.connection.editor.is_some() {
                    "Hide manual setup"
                } else {
                    "Use a different port"
                })
                .clicked()
            {
                if app.connection.editor.is_some() {
                    app.connection.editor = None;
                } else if let Some(provider) = app.connection.guided {
                    app.connection.open_editor(provider);
                } else {
                    app.connection.editor = Some(Editor {
                        provider: app.provider,
                        port: app.port.clone(),
                        model: app.model.clone(),
                    });
                }
            }
        });
        editor(app, ui);
        results(app, ui);
    });
    if app.busy() && app.page == crate::Page::Chat && !app.setup_done() {
        ui.horizontal_wrapped(|ui| {
            theme::busy(ui, app.prefs.reduce_motion);
            ui.label(&app.status);
            if ui.button("Stop").clicked() {
                app.stop();
            }
        });
    }
}

/// The same isolated greeting is available when reconnecting after setup.
pub(super) fn test_panel(app: &mut JamesApp, ui: &mut egui::Ui) {
    ui.label(format!(
            "James will send a built-in greeting to {} through {}. It won't send your draft, chat history, files or screenshot. The reply isn't kept in your conversation.",
            app.model.trim(),
            app.provider.label()
        ));
    if app.runs_elsewhere() {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "Your model app says this model runs elsewhere. The test will leave this computer.",
        );
    } else {
        ui.small("Your model app controls where this request runs. Check its settings if you want to stay offline.");
    }
    ui.small("The first reply can take a minute while the model app loads the model into memory.");
    ui.add_space(6.0);
    let testing = app.asking == Some(Ask::Test);
    ui.horizontal_wrapped(|ui| {
        if testing {
            if ui.add(theme::danger(ui, "Stop")).clicked() {
                app.stop();
            }
            theme::busy(ui, app.prefs.reduce_motion);
            ui.small(if app.thinking {
                "The model is thinking…"
            } else {
                "Waiting for the reply…"
            });
        } else if app.connection.probing() {
            ui.label("Checking where this model runs…");
        } else if app.info_now().is_some_and(|info| info.chat == Support::No) {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "This model can't chat. Choose a chat model to try the test.",
            );
        } else if ui
            .add_enabled(
                !app.busy(),
                theme::primary(
                    ui,
                    if app.setup_reply.is_some() {
                        "Send it again"
                    } else {
                        "Send a test message"
                    },
                ),
            )
            .clicked()
        {
            app.send(Ask::Test);
        }
    });
    if testing && let Some(partial) = &app.streaming {
        egui::Frame::group(ui.style()).show(ui, |ui| markdown::show(ui, partial, "setup-test"));
    }
    match &app.setup_reply {
        Some(Ok(reply)) => {
            egui::Frame::group(ui.style()).show(ui, |ui| markdown::show(ui, reply, "setup-reply"));
            let seconds = app.setup_answered_in.unwrap_or_default();
            ui.colored_label(
                theme::accent(ui),
                format!(
                    "It works. {} answered in {seconds:.0} seconds.",
                    app.model.trim()
                ),
            );
        }
        Some(Err(error)) => {
            ui.colored_label(ui.visuals().error_fg_color, error);
            ui.hyperlink_to("Troubleshooting help", crate::TROUBLE_URL);
        }
        None => {}
    }
}

pub(super) fn settings(app: &mut JamesApp, ui: &mut egui::Ui) {
    ui.label(RichText::new("Local model").size(18.0).strong());
    picker(app, ui);
    if ui
        .add_enabled(
            !app.busy() && !app.model.trim().is_empty() && !app.connection.probing(),
            egui::Button::new("Check what this model can do"),
        )
        .clicked()
    {
        app.connection.facts = None;
        app.probe_model();
    }
    ui.small("Your model app may forward requests to cloud services. James shows a warning when the app reports this.");
    if app.setup_done() && app.target().is_some() {
        ui.collapsing("Test this connection", |ui| test_panel(app, ui));
    }
}
