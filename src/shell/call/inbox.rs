//! One private spool per call. The lease is pane-scoped, but a delayed
//! writer still addresses the old random directory after a reconnect.
use crate::atomic_file::{PRIVATE, write_quick};
use crate::voice::turns::{Call, Speaker, SpeechId, Spoke};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub(super) struct Inbox {
    lease: PathBuf,
    id: String,
    dir: PathBuf,
    renewed: Instant,
    playing: Option<(Box<dyn Speaker>, SpeechId, PathBuf)>,
}

impl Inbox {
    pub(super) fn open(pane: u32) -> Option<Self> {
        use crate::os_fs::DirBuilderExt as _;
        let root = crate::config::data_dir().join("voice_speak").join(pane.to_string());
        let mut bytes = [0; 16];
        crate::os_fs::random_bytes(&mut bytes)?;
        let id = format!("{:032x}", u128::from_be_bytes(bytes));
        let dir = root.join(&id);
        fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir).ok()?;
        let lease = root.join("active");
        write_quick(&lease, id.as_bytes(), PRIVATE).ok()?;
        Some(Self { lease, id, dir, renewed: Instant::now(), playing: None })
    }

    fn pending(&self) -> Vec<PathBuf> {
        let Ok(entries) = fs::read_dir(&self.dir) else { return Vec::new() };
        let mut paths: Vec<_> = entries.flatten().map(|entry| entry.path())
            .filter(|p| p.extension().is_some_and(|s| s == "say") && p.is_file() && !p.is_symlink())
            .filter(|p| self.playing.as_ref().is_none_or(|(_, _, current)| current != p)).take(64).collect();
        paths.sort_by_key(|p| (!urgent(p), p.clone()));
        paths
    }

    fn stop(&mut self) {
        if let Some((mut speaker, id, path)) = self.playing.take() {
            let cut = "cut";
            let status = speaker.stop_with_progress(id).map(|(samples, rate)| format!("{cut} {samples} {rate}"));
            finish(&path, status.as_deref().unwrap_or(cut));
        }
    }

    pub(super) fn interrupt(&mut self) {
        self.stop();
        for path in self.pending() { finish(&path, "cut"); }
    }

    pub(super) fn tick(&mut self, config: &crate::config::VoiceConfig) {
        if self.renewed.elapsed() >= Duration::from_secs(3) {
            if fs::read_to_string(&self.lease).ok().as_ref() != Some(&self.id) {
                self.interrupt();
                return;
            }
            let _ = write_quick(&self.lease, self.id.as_bytes(), PRIVATE);
            self.renewed = Instant::now();
        }
        if let Some((speaker, id, path)) = &mut self.playing {
            if !path.exists() {
                self.stop();
            } else if let Some((_, result)) = speaker.poll().into_iter().find(|(which, _)| which == id) {
                finish(path, if matches!(result, Spoke::Finished) { "done" } else { "failed" });
                self.playing = None;
            }
        }
        let Some(path) = self.pending().into_iter().next() else { return };
        if let Some((_, _, current)) = &self.playing {
            if !urgent(&path) || urgent(current) { return }
            self.stop();
        }
        let Some(text) = fs::metadata(&path).ok().filter(|m| m.len() <= 4800)
            .and_then(|_| fs::read_to_string(&path).ok())
            .filter(|s| !s.trim().is_empty() && s.chars().count() <= 1200) else {
            finish(&path, "failed");
            return;
        };
        let mut speaker = crate::voice::turns::system_voice();
        #[cfg(any(target_os = "macos", windows))]
        speaker.call_voice(config);
        speaker.prepare();
        let id = SpeechId::in_reading(Call::next(), 1);
        if speaker.speak(id, &text, &config.language).is_ok() {
            self.playing = Some((speaker, id, path));
        } else {
            finish(&path, "failed");
        }
    }
}

fn urgent(path: &Path) -> bool {
    path.file_name().and_then(|s| s.to_str()).is_some_and(|s| s.starts_with("urgent-"))
}

fn finish(path: &Path, status: &str) {
    let _ = write_quick(&path.with_extension("reply"), status.as_bytes(), PRIVATE);
    let _ = fs::remove_file(path);
}

impl Drop for Inbox {
    fn drop(&mut self) {
        self.stop();
        if fs::read_to_string(&self.lease).ok().as_ref() == Some(&self.id) {
            let _ = fs::remove_file(&self.lease);
        }
        let _ = fs::remove_dir_all(&self.dir);
    }
}
