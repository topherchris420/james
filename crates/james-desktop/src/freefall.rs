//! A read-only source on Screen context. Never installs a capture as
//! James's own screen or sets a desktop target. Live model requests are
//! explicitly enabled in a separate, time-limited session.
mod client;
pub mod live;
use client::Task;
pub use client::{Read, Snapshot};

use crate::{
    JamesApp, Page, WorkerResult,
    attachments::{Attachment, Content},
    numeric_port, theme,
};
use eframe::egui;
use james_models::Support;
use std::time::Instant;

pub struct State {
    port: String,
    token: String,
    confirm_frame: bool,
    preview: Option<Preview>,
    pub live: Option<Box<live::Session>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            port: "8766".into(),
            token: String::new(),
            confirm_frame: false,
            preview: None,
            live: None,
        }
    }
}

struct Preview {
    received: Instant,
    tasks: Vec<Task>,
    selected: usize,
    frame: Option<Frame>,
    include_task: bool,
    include_frame: bool,
    enlarged: bool,
}

struct Frame {
    original: [u32; 2],
    seq: u64,
    mode: String,
    texture: egui::TextureHandle,
    png: Vec<u8>,
}

impl State {
    pub fn has_context(&self) -> bool {
        self.preview.is_some() || !self.token.is_empty()
    }

    pub fn show(&mut self, ctx: &egui::Context, snapshot: Snapshot) {
        self.preview = Some(Preview {
            received: Instant::now(),
            selected: snapshot.tasks.iter().position(Task::active).unwrap_or(0),
            tasks: snapshot.tasks,
            frame: snapshot.frame.map(|f| Frame {
                original: f.original,
                seq: f.seq,
                mode: f.mode,
                texture: ctx.load_texture(
                    "freefall-preview",
                    f.preview,
                    egui::TextureOptions::LINEAR,
                ),
                png: f.png,
            }),
            include_task: false,
            include_frame: false,
            enlarged: false,
        });
    }
}

fn start(app: &mut JamesApp, ctx: &egui::Context, read: Read) {
    if app.busy() {
        return;
    }
    let state = &mut app.freefall;
    if matches!(read, Read::Frame) && !state.confirm_frame {
        return;
    }
    state.confirm_frame = false;
    state.preview = None;
    let Ok(port) = numeric_port(&state.port) else {
        app.fail("Enter a Freefall port between 1 and 65535.");
        return;
    };
    let token = state.token.clone();
    let label = match read {
        Read::Tasks => "Reading Freefall tasks…",
        Read::Frame => {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            "Capturing the screen with Freefall after a 3-second delay…"
        }
    };
    app.launch_model(label, move |job| {
        let ready = match read {
            Read::Tasks => Ok(()),
            Read::Frame => job.wait_for_screen(),
        };
        WorkerResult::Freefall(
            read,
            ready.and_then(|_| client::fetch(port, &token, read, job)),
        )
    });
}

fn attach(app: &mut JamesApp) -> Result<(), String> {
    let Some(preview) = &app.freefall.preview else {
        return Ok(());
    };
    if app.busy() || !(preview.include_task || preview.include_frame) {
        return Ok(());
    }
    // Stage both items together so a full selection never leaves half a pair.
    let mut selection = app.attachment.clone();
    if preview.include_task
        && let Some(task) = preview.tasks.get(preview.selected)
    {
        selection.add(Attachment {
            id: 0,
            name: format!("Freefall task #{}", task.task_id),
            content: Content::Text(task.source()),
        })?;
    }
    if preview.include_frame
        && let Some(frame) = &preview.frame
    {
        if app.attach_screen {
            return Err("Uncheck the James screenshot before attaching a Freefall frame.".into());
        }
        if app.vision() == Support::No {
            return Err("Choose a vision model or attach only the task.".into());
        }
        selection.add_with_preview(
            Attachment {
                id: 0,
                name: format!("Freefall frame #{}", frame.seq),
                content: Content::Image(frame.png.clone()),
            },
            Some(frame.texture.clone()),
        )?;
    }
    app.attachment = selection;
    app.freefall.preview = None;
    app.page = Page::Chat;
    app.focus_composer = true;
    app.info("Freefall selection attached. Review your draft before sending.");
    Ok(())
}

pub fn panel(app: &mut JamesApp, ui: &mut egui::Ui) {
    let mut setup = false;
    let header = ui.collapsing("Freefall · tasks and screen", |ui| {
        ui.add_enabled_ui(!app.busy(), |ui| {
            let state = &mut app.freefall;
            ui.label("Read tasks or preview a frame to set up live guidance. You choose what to share.");
            ui.small("Start a trusted local MCP server first. Its token allows control. James only reads and keeps the token in memory for this conversation.");
            if credentials(ui, state) {
                *state = State::default();
                app.info("Freefall token and preview cleared. Draft attachments and Freefall itself are unchanged.");
                return;
            }
            let valid = client::valid_token(&state.token) && numeric_port(&state.port).is_ok();
            if !valid && !state.token.is_empty() {
                ui.small("Use a valid port and 32 to 512 visible ASCII characters without spaces. Forget Freefall to change the port.");
            }
            let read = ui.add_enabled_ui(valid, |ui| requests(ui, state)).inner;
            if let Some(read) = read {
                start(app, ui.ctx(), read);
            } else if !state.confirm_frame && let Some(preview) = &mut state.preview
            {
                if preview.frame.is_some() {
                    setup = ui.add(theme::primary(ui, "Set up live guide…")).clicked();
                }
                if review(ui, preview) && let Err(error) = attach(app) {
                    app.fail(error);
                }
            }
        });
    });
    if setup {
        live::setup(app);
    }
    if header.fully_open() {
        ui.separator();
    }
}

fn credentials(ui: &mut egui::Ui, state: &mut State) -> bool {
    ui.horizontal_wrapped(|ui| {
        let label = ui.label("Freefall port");
        ui.add_enabled(
            state.token.is_empty(),
            egui::TextEdit::singleline(&mut state.port)
                .desired_width(62.0)
                .char_limit(5),
        )
        .labelled_by(label.id);
        let label = ui.label("Freefall token");
        let input = ui
            .add(
                egui::TextEdit::singleline(&mut state.token)
                    .id_salt("freefall-token")
                    .password(true)
                    .desired_width(210.0)
                    .hint_text("FREEFALL_MCP_TOKEN"),
            )
            .labelled_by(label.id);
        // Don't let Undo recover credentials after forgetting them.
        if let Some(mut edit) = egui::TextEdit::load_state(ui.ctx(), input.id) {
            edit.clear_undoer();
            edit.store(ui.ctx(), input.id);
        }
        if input.changed() {
            state.preview = None;
            state.confirm_frame = false;
        }
        ui.button("Forget Freefall").clicked()
    })
    .inner
}

fn requests(ui: &mut egui::Ui, state: &mut State) -> Option<Read> {
    let mut request = None;
    ui.horizontal_wrapped(|ui| {
        if ui.add(theme::primary(ui, "Read Freefall tasks")).clicked() {
            request = Some(Read::Tasks);
        }
        if ui.button("Preview Freefall frame…").clicked() {
            state.confirm_frame = true;
        }
        if state.preview.is_some() && ui.button("Discard Freefall preview").clicked() {
            state.preview = None;
        }
    });
    if state.confirm_frame {
        ui.colored_label(ui.visuals().warn_fg_color,
            "Freefall may start capturing your whole screen and keep capturing after James disconnects. Stop capture in Freefall or stop its server.");
        ui.label("Hide sensitive information first. James will try to minimize and wait 3 seconds for you to switch windows. Check the returned picture before attaching it.");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Request one frame and tasks").clicked() {
                request = Some(Read::Frame);
            }
            if ui.button("Cancel frame request").clicked() {
                state.confirm_frame = false;
            }
        });
    }
    request
}

fn review(ui: &mut egui::Ui, preview: &mut Preview) -> bool {
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs(1));
    ui.separator();
    ui.small(format!(
        "Received {}s ago · Freefall reports may be stale. Check the contents before sharing.",
        preview.received.elapsed().as_secs()
    ));
    if preview.frame.is_some()
        && !preview.tasks.is_empty()
        && !preview.enlarged
        && ui.available_width() >= 720.0
    {
        ui.columns(2, |columns| {
            frame_ui(&mut columns[0], preview);
            task_ui(&mut columns[1], preview);
        });
    } else {
        frame_ui(ui, preview);
        task_ui(ui, preview);
    }
    if preview.frame.is_none() && preview.tasks.is_empty() {
        return false;
    }
    ui.horizontal_wrapped(|ui| {
        let attach = ui
            .add_enabled(
                preview.include_task || preview.include_frame,
                theme::primary(ui, "Attach selection to draft"),
            )
            .clicked();
        ui.small(
            "Send shares your attachments with your model. Task text appears in request evidence.",
        );
        attach
    })
    .inner
}

fn frame_ui(ui: &mut egui::Ui, preview: &mut Preview) {
    let Some(frame) = &preview.frame else { return };
    let enlarged = preview.enlarged;
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("Frame #{} · {} mode", frame.seq, frame.mode));
        if ui
            .small_button(if enlarged {
                "Fit frame"
            } else {
                "Inspect pixels"
            })
            .clicked()
        {
            preview.enlarged = !enlarged;
        }
    });
    let image = egui::Image::new(&frame.texture);
    let response = if enlarged {
        egui::ScrollArea::both()
            .max_height(430.0)
            .show(ui, |ui| ui.add(image.fit_to_original_size(1.0)))
            .inner
    } else {
        ui.add(
            image
                .max_size(egui::vec2(ui.available_width(), 225.0))
                .maintain_aspect_ratio(true),
        )
    };
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Image, true, "Freefall frame preview")
    });
    ui.checkbox(&mut preview.include_frame, "Include this frame");
}

fn task_ui(ui: &mut egui::Ui, preview: &mut Preview) {
    if preview.tasks.is_empty() {
        ui.label("Freefall reported no tasks.");
        return;
    }
    let selected = preview.selected;
    egui::ComboBox::from_label("Freefall task")
        .width((ui.available_width() - 113.0).clamp(80.0, 360.0))
        .truncate()
        .show_index(ui, &mut preview.selected, preview.tasks.len(), |i| {
            let task = &preview.tasks[i];
            format!(
                "#{} · {}",
                task.task_id,
                task.title.chars().take(36).collect::<String>()
            )
        });
    if selected != preview.selected {
        preview.include_task = false;
    }
    ui.group(|ui| {
        egui::ScrollArea::vertical()
            .max_height(155.0)
            .id_salt(("freefall-task", preview.selected))
            .show(ui, |ui| {
                ui.add(egui::Label::new(preview.tasks[preview.selected].source()).wrap());
            });
    });
    ui.checkbox(&mut preview.include_task, "Include this task and its notes");
}
