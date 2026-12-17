//! Tests only: stand-ins for the model and for the road that it comes by, so that the lifecycle is shown on bytes that a test makes and with no network.

use super::cancel::Cancel;
use super::fetch::{Fault, Transport};
use super::pins::Model;
use sha2::{Digest as _, Sha256};
use std::collections::VecDeque;
use std::io::Write as _;
use std::path::Path;

/// The bytes of a model of the shape of the real one, small enough for a test: they begin with the head of a GGUF file, and the rest is a pattern that does not repeat within a piece.
pub fn model_bytes(len: usize) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(len);
    bytes.extend_from_slice(b"GGUF");
    bytes.extend_from_slice(&3u32.to_le_bytes());
    bytes.extend_from_slice(&9u64.to_le_bytes());
    bytes.extend_from_slice(&2u64.to_le_bytes());
    while bytes.len() < len {
        bytes.push((bytes.len() * 7 % 251) as u8);
    }
    bytes
}

/// The sound that the engine is given is 16 kHz: sixteen samples in a thousandth of a second.
const SAMPLES_PER_MILLI: usize = 16;

/// A tone of `millis` thousandths of a second at the loudness `amp`: a stand-in for speech, which the segmenter judges by loudness alone.
pub fn tone(millis: usize, amp: f32) -> Vec<i16> {
    (0..millis * SAMPLES_PER_MILLI).map(|at| ((at as f32 * 0.35).sin() * amp) as i16).collect()
}

/// `millis` thousandths of a second of nothing.
pub fn quiet(millis: usize) -> Vec<i16> {
    vec![0; millis * SAMPLES_PER_MILLI]
}

/// The hexadecimal SHA-256 of `bytes`.
pub fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A model whose size and digest are those of `bytes`.
pub fn model_of(bytes: &[u8]) -> Model {
    Model {
        id: "fake-model",
        name: "Fake",
        file: "fake.gguf",
        url: "https://huggingface.co/x/y/resolve/0000000000000000000000000000000000000000/fake.gguf",
        revision: "0000000000000000000000000000000000000000",
        bytes: bytes.len() as u64,
        sha256: Box::leak(digest(bytes).into_boxed_str()),
        licence: "CC BY 4.0",
        credit: "Nobody",
        source: "x/y",
        languages: &["ru", "en"],
    }
}

/// What the fake road does at one call of `get`.
#[derive(Clone, Debug)]
pub enum Act {
    /// Serves what is asked for: the rest of the model (from where the part ends, when it is asked to resume).
    Whole,
    /// Serves this many bytes of what is asked for, and then fails with the fault.
    Cut(usize, Fault),
    /// Fails before a byte.
    Fail(Fault),
    /// Serves bytes that are not the model's, of the model's size, with the head of a model on them (so that only the digest can tell).
    Garbage,
    /// Serves fewer bytes than the model is and says that all went well.
    Short(usize),
    /// Serves the whole model from its first byte even when it was asked to go on, and appends it to what the part holds: a server that ignores the range.
    IgnoresRange,
}

/// A road that serves one model and does what its script says, one act for each call (and `Whole` when the script has run out).
pub struct Fake {
    pub body: Vec<u8>,
    pub script: VecDeque<Act>,
    /// Each call: whether it was asked to resume, and how many bytes the part held.
    pub calls: Vec<(bool, u64)>,
    /// How many bytes go at once between two looks at the stop.
    pub piece: usize,
}

impl Fake {
    pub fn new(body: Vec<u8>, script: impl IntoIterator<Item = Act>) -> Fake {
        Fake { body, script: script.into_iter().collect(), calls: Vec::new(), piece: 512 }
    }

    fn write(&self, part: &Path, append: bool, bytes: &[u8], progress: &mut dyn FnMut(u64), stop: &Cancel) -> Result<(), Fault> {
        let mut file = std::fs::OpenOptions::new().create(true).write(true).append(append).truncate(!append).open(part).map_err(|error| Fault::Disk(crate::io_words::why(&error)))?;
        for piece in bytes.chunks(self.piece) {
            if stop.is_cancelled() {
                return Err(Fault::Stopped);
            }
            file.write_all(piece).map_err(|error| Fault::Disk(crate::io_words::why(&error)))?;
            file.flush().map_err(|error| Fault::Disk(crate::io_words::why(&error)))?;
            progress(std::fs::metadata(part).map_or(0, |meta| meta.len()));
        }
        Ok(())
    }
}

impl Transport for Fake {
    fn get(&mut self, _url: &str, _bytes: u64, part: &Path, resume: bool, progress: &mut dyn FnMut(u64), stop: &Cancel) -> Result<(), Fault> {
        let held = std::fs::metadata(part).map_or(0, |meta| meta.len());
        self.calls.push((resume, held));
        if stop.is_cancelled() {
            return Err(Fault::Stopped);
        }
        let from = if resume { held as usize } else { 0 };
        let rest = self.body.get(from..).unwrap_or_default().to_vec();
        match self.script.pop_front().unwrap_or(Act::Whole) {
            Act::Whole => self.write(part, resume, &rest, progress, stop),
            Act::Cut(after, fault) => {
                self.write(part, resume, &rest[..after.min(rest.len())], progress, stop)?;
                Err(fault)
            }
            Act::Fail(fault) => Err(fault),
            Act::Garbage => {
                let other: Vec<u8> = rest.iter().enumerate().map(|(at, byte)| if from + at >= 24 { byte.wrapping_add(1) } else { *byte }).collect();
                self.write(part, resume, &other, progress, stop)
            }
            Act::Short(count) => self.write(part, resume, &rest[..count.min(rest.len())], progress, stop),
            Act::IgnoresRange => {
                let whole = self.body.clone();
                self.write(part, true, &whole, progress, stop)
            }
        }
    }
}
