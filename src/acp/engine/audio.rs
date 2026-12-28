//! A single bounded upload per connection. Never put microphone bytes into
//! the persistent queue, a file path, a transcript or a replacement session.
use super::*;

pub(super) struct Upload {
    owner: chat::AudioOwner,
    data: String,
}

impl Upload {
    fn append(&mut self, owner: &chat::AudioOwner, offset: usize, part: &str) -> bool {
        if owner != &self.owner || offset != self.data.len() || part.is_empty() || part.len() > chat::AUDIO_PART
            || offset + part.len() > (10 * 1024 * 1024usize).div_ceil(3) * 4 || !part.is_ascii() {
            return false;
        }
        self.data.push_str(part);
        true
    }

    fn finish(self, owner: &chat::AudioOwner, length: usize) -> Option<String> {
        if self.owner != *owner || length != self.data.len() { return None }
        let wav = crate::term_images::decode_base64(self.data.as_bytes())?;
        // Canonical 16 kHz mono PCM only. The session server also runs without GUI speech modules.
        if !(46..=44 + 300 * 32000).contains(&wav.len()) || wav.len() % 2 != 0
            || &wav[..4] != b"RIFF" || wav[4..8] != ((wav.len() - 8) as u32).to_le_bytes()
            || &wav[8..40] != b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x80\x3e\0\0\0\x7d\0\0\x02\0\x10\0data"
            || wav[40..44] != ((wav.len() - 44) as u32).to_le_bytes() || crate::mcp::base64(&wav) != self.data {
            return None;
        }
        Some(self.data)
    }
}

impl Engine {
    fn accepts_audio(&self, owner: &chat::AudioOwner) -> bool {
        matches!(&self.chat.declared, Some(chat::Event::Declared { said }) if owner.accepts(self.session.as_deref(), said))
            && self.phase == Phase::Idle && self.switching.is_none()
    }

    pub(super) fn audio_part(&mut self, owner: chat::AudioOwner, offset: usize, data: String) {
        if offset == 0 {
            self.chat.audio = Some(Upload { owner: owner.clone(), data: String::new() });
        }
        if !self.accepts_audio(&owner) || !self.chat.audio.as_mut().is_some_and(|upload| upload.append(&owner, offset, &data)) {
            self.chat.audio = None;
        }
    }

    pub(super) fn audio_refused(&mut self, text: String, files: Vec<String>, out: &mut Vec<Out>) {
        self.window(out, chat::Event::Note { text: tr!("Recording was not sent. Record again when the Thread is ready.").into(), bad: true });
        self.window(out, dropped_event(vec![text], vec![files]));
    }

    pub(super) fn say_audio(&mut self, owner: chat::AudioOwner, length: usize, text: String, files: Vec<String>, out: &mut Vec<Out>) {
        let upload = self.chat.audio.take();
        if self.accepts_audio(&owner) {
            self.scope_judges_first(out);
        }
        if !self.accepts_audio(&owner) || !self.queue.is_empty() || self.waits_for_compaction() || self.keep_waits()
            || self.scope_waits() || self.side_wait || self.model_wait.is_some() || !self.asks.is_empty()
            || self.replacement().is_some() || self.folder_removed().is_some() || files.len() > chat::MOST_FILES_WITH_A_MESSAGE
            || self.sendable_at(files.clone()).0 != files {
            return self.audio_refused(text, files, out);
        }
        let Some(data) = upload.and_then(|upload| upload.finish(&owner, length)) else {
            return self.audio_refused(text, files, out);
        };
        self.stop_waiting_for_message(out);
        self.recheck_folders(out);
        self.start_turn(Saying { text, files, audio: Some(data), ..Default::default() }, true, true, out);
    }
}

#[cfg(all(test, feature = "gui"))]
mod tests;
