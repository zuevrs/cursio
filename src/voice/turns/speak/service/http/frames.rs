//! Only the undecided prefix and a split sample survive a read. A WAV reply
//! must declare a single, exactly sized PCM data chunk before playback.
use super::{MAX_PCM, container};

pub(super) const BLOCK: usize = 4096;
const HEADER: usize = 44;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Format { Raw, Wave, Detect }

pub(super) struct Frames {
    format: Format,
    length: Option<usize>,
    prefix: Vec<u8>,
    checked: bool,
    remaining: usize,
    low: Option<u8>,
    started: bool,
}

impl Frames {
    pub(super) fn new(format: Format, length: Option<usize>) -> Option<Self> {
        let frames = Self {
            format, length, prefix: Vec::new(), checked: false, remaining: MAX_PCM, low: None, started: false,
        };
        if let Some(size) = length && (size == 0 || size % 2 != 0 || size > frames.limit()
            || format == Format::Wave && size <= HEADER) { return None }
        Some(frames)
    }

    pub(super) fn limit(&self) -> usize {
        if self.format == Format::Raw { MAX_PCM } else { MAX_PCM + HEADER }
    }

    pub(super) fn push(&mut self, mut bytes: &[u8], emit: &mut impl FnMut(&[u8]) -> bool) -> Option<()> {
        if !self.checked {
            let take = (4usize.saturating_sub(self.prefix.len())).min(bytes.len());
            self.prefix.extend_from_slice(&bytes[..take]);
            bytes = &bytes[take..];
            // The first complete pair can play immediately unless it may
            // still be a split signature of a container we must recognize.
            if self.prefix.len() < 4 && (self.format == Format::Wave || self.prefix.len() < 2
                || matches!(&self.prefix[..2], b"RI" | b"RF" | b"Og" | b"fL" | b"FO" | b"ca" | b".s" | b"ID")) {
                return Some(());
            }
            if self.format == Format::Detect {
                self.format = if self.prefix.starts_with(b"RIFF") { Format::Wave } else { Format::Raw };
            }
            if self.format == Format::Wave {
                let more = (HEADER - self.prefix.len()).min(bytes.len());
                self.prefix.extend_from_slice(&bytes[..more]);
                bytes = &bytes[more..];
                if self.prefix.len() < HEADER { return Some(()) }
                let h = &self.prefix;
                let size = u32::from_le_bytes(h[40..44].try_into().ok()?) as usize;
                if !h.starts_with(b"RIFF") || !h[8..].starts_with(b"WAVEfmt ") || &h[36..40] != b"data"
                    || h[16..20] != 16u32.to_le_bytes() || h[20..24] != [1, 0, 1, 0]
                    || h[24..28] != 24_000u32.to_le_bytes() || h[28..32] != 48_000u32.to_le_bytes()
                    || h[32..36] != [2, 0, 16, 0] || size == 0 || size > MAX_PCM || size % 2 != 0
                    || h[4..8] != ((size + 36) as u32).to_le_bytes()
                    || self.length.is_some_and(|n| n != HEADER + size) { return None }
                self.remaining = size;
                self.prefix.clear();
            } else {
                if container(&self.prefix) || self.length.is_some_and(|n| n > MAX_PCM) { return None }
                self.prefix.extend_from_slice(bytes);
                let pcm = std::mem::take(&mut self.prefix);
                self.checked = true;
                return self.pcm(&pcm, emit);
            }
            self.checked = true;
        }
        self.pcm(bytes, emit)
    }

    fn pcm(&mut self, mut bytes: &[u8], emit: &mut impl FnMut(&[u8]) -> bool) -> Option<()> {
        self.remaining = self.remaining.checked_sub(bytes.len())?;
        if let Some(low) = self.low.take() {
            self.send(&[low, bytes[0]], emit)?;
            bytes = &bytes[1..];
        }
        if bytes.len() % 2 != 0 {
            self.low = bytes.last().copied();
            bytes = &bytes[..bytes.len()-1];
        }
        self.send(bytes, emit)
    }

    // Do not open the device for digital silence. Preserve pauses after onset.
    fn send(&mut self, mut bytes: &[u8], emit: &mut impl FnMut(&[u8]) -> bool) -> Option<()> {
        if !self.started {
            let Some(first) = bytes.iter().position(|&b| b != 0) else { return Some(()) };
            bytes = &bytes[first & !1..];
            self.started = true;
        }
        (bytes.is_empty() || emit(bytes)).then_some(())
    }

    pub(super) fn finish(mut self, emit: &mut impl FnMut(&[u8]) -> bool) -> Option<()> {
        if !self.checked && self.format != Format::Wave && self.prefix.len() == 2 {
            let pcm = std::mem::take(&mut self.prefix);
            self.pcm(&pcm, emit)?;
        }
        (self.started && self.low.is_none() && (self.format != Format::Wave || self.remaining == 0)).then_some(())
    }
}
