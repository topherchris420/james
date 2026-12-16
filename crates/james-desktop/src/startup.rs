//! The session, recovery record and Team store share one writer. Lock a
//! stable, empty sibling before loading anything. The session itself is
//! atomically replaced, so locking that file would lose protection on save.
use crate::{JamesApp, record_panics, session, theme};
use eframe::egui;
use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct ProfileLock {
    _file: File,
}

#[cfg(unix)]
impl Drop for ProfileLock {
    fn drop(&mut self) {
        // A concurrently spawning helper can briefly inherit the descriptor
        // between fork and exec. Unlock now for an immediate clean restart.
        let _ = rustix::fs::flock(&self._file, rustix::fs::FlockOperation::Unlock);
    }
}

fn acquire(session: &Path) -> io::Result<ProfileLock> {
    let parent = session.parent().unwrap_or(Path::new(""));
    session::create_private_dir(parent)?;
    let path = session.with_file_name("profile.lock");
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use rustix::fs::{FlockOperation, OFlags, flock};
        use std::os::unix::fs::OpenOptionsExt;
        options
            .mode(0o600)
            .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32);
        let file = options.open(path)?;
        if !file.metadata()?.is_file() {
            return Err(io::Error::other("Expected a regular profile lock file"));
        }
        flock(&file, FlockOperation::NonBlockingLockExclusive)?;
        Ok(ProfileLock { _file: file })
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options
            .share_mode(0)
            .open(path)
            .map(|file| ProfileLock { _file: file })
            .map_err(|error| {
                if error.raw_os_error() == Some(32) {
                    // ERROR_SHARING_VIOLATION
                    io::ErrorKind::WouldBlock.into()
                } else {
                    error
                }
            })
    }
    #[cfg(not(any(unix, windows)))]
    Err(io::ErrorKind::Unsupported.into())
}

pub enum Desktop {
    // Drop the application (including worker cleanup) before the handle.
    // Never unlink the lock, even during Delete all. The OS releases it on exit.
    Running {
        app: Box<JamesApp>,
        _lock: ProfileLock,
    },
    Blocked {
        path: PathBuf,
        error: io::Error,
    },
}

impl Desktop {
    pub fn open(path: PathBuf) -> Self {
        match acquire(&path) {
            Ok(lock) => {
                record_panics(session::crash_report_path(&path));
                Self::Running {
                    app: Box::new(JamesApp::new(path)),
                    _lock: lock,
                }
            }
            Err(error) => Self::Blocked { path, error },
        }
    }
}

impl eframe::App for Desktop {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        match self {
            Self::Running { app, .. } => app.update(ctx, frame),
            Self::Blocked { path, error } => {
                let mut retry = false;
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.add_space(32.0);
                    if error.kind() == io::ErrorKind::WouldBlock {
                        ui.heading("James is already open");
                        ui.label("Switch to the other James window, or close it and try again here. Only one window can save to this profile at a time.");
                    } else {
                        ui.heading("James couldn't open your profile");
                        ui.label("Check that your account can write to the James folder, then try again.");
                        ui.label(format!("{} ({error})", path.display()));
                    }
                    ui.add_space(12.0);
                    ui.horizontal_wrapped(|ui| {
                        retry = ui.add(theme::primary(ui, "Try again")).clicked();
                        if ui.button("Close this window").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                });
                if retry {
                    *self = Self::open(path.clone());
                    ctx.request_repaint();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_excludes_other_writers_across_save_and_delete() {
        let dir = session::scratch_dir("one-writer");
        let path = dir.join("session.json");
        let owner = acquire(&path).unwrap();
        session::save(&path, &session::SavedSession::default()).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert!(
            matches!(Desktop::open(path.clone()), Desktop::Blocked { error, .. } if error.kind() == io::ErrorKind::WouldBlock)
        );
        assert_eq!(bytes, std::fs::read(&path).unwrap());
        let _other = acquire(&dir.join("other/session.json")).unwrap();
        session::delete_all(&path).unwrap();
        assert_eq!(
            acquire(&path).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        drop(owner);
        drop(acquire(&path).unwrap());
        drop(_other);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn process_exit_releases_the_lock_without_cleanup() {
        const CHILD: &str = "JAMES_TEST_LOCK_CHILD";
        if let Some(path) = std::env::var_os(CHILD) {
            let _owner = acquire(Path::new(&path)).unwrap();
            // Skip destructors, like an interrupted desktop session.
            std::process::exit(0);
        }
        let dir = session::scratch_dir("lock-release");
        let path = dir.join("session.json");
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "startup::tests::process_exit_releases_the_lock_without_cleanup",
            ])
            .env(CHILD, &path)
            .status()
            .unwrap();
        assert!(status.success());
        assert_eq!(
            std::fs::metadata(dir.join("profile.lock")).unwrap().len(),
            0
        );
        drop(acquire(&path).unwrap());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
