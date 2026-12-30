//! What the engine hears: sound as 16 kHz mono 16-bit samples, a WAV file made of them, how loud it is, and where it falls silent.
//!
//! The engine takes a file and answers once for the whole of it, so what is heard is cut into pieces at the pauses of speech (`Segmenter`) and each piece is answered as it is complete: the words
//! come while the person is still speaking, and what is left to wait for when the key is let go is the last piece and not the whole. Every length here is bounded: a piece, and the sound that is
//! kept for it, can never grow past what the numbers below say, whatever the microphone gives.

/// The rate the engine is given, and the only one this takes in: a source that has another is made to convert before it hands the sound over.
pub const RATE: u32 = 16_000;

/// Samples in a thousandth of a second times `ms`.
const fn ms(ms: usize) -> usize {
    RATE as usize / 1000 * ms
}

/// The least of speech that makes a piece worth sending: a click or a knock is not.
const MIN_SPEECH: usize = ms(160);
/// The sound that is kept from before the first word is heard, so that the start of it is not cut.
const PRE_ROLL: usize = ms(500);
/// The size of what is judged at once.
const FRAME: usize = ms(20);
/// Keep a slow correction after a 1.4 second hesitation in the original piece.
pub(crate) const PAUSE_MS: usize = 1600;

/// How a piece is cut: the quiet that ends it, and the longest it may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    /// A quiet this long, after speech, ends a piece.
    pub pause: usize,
    /// A piece that goes on this long is ended wherever it is.
    pub longest: usize,
    /// The loudness (root mean square, of the 32768 that a sample may be) from which a frame is speech.
    pub speech_from: u32,
}

impl Default for Cut {
    fn default() -> Cut {
        Cut { pause: ms(PAUSE_MS), longest: ms(12_000), speech_from: 300 }
    }
}

impl Cut {
    /// Calls decode early. The conversation owns continuation grace. Dictation
    /// keeps its longer cut because there is no turn controller behind the key.
    pub(super) fn call() -> Self { Self::new(300, 12_000) }

    pub fn new(pause_ms: usize, longest_ms: usize) -> Cut {
        Cut { pause: ms(pause_ms), longest: ms(longest_ms), ..Cut::default() }
    }
}

/// How loud `samples` are, from 0 to 1: speech is somewhere in the middle, and a shout is the top.
pub fn level(samples: &[i16]) -> f32 {
    (rms(samples) / 8000.0).clamp(0.0, 1.0)
}

fn rms(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples.iter().map(|&sample| f64::from(sample) * f64::from(sample)).sum();
    (sum / samples.len() as f64).sqrt() as f32
}

/// What turns sound of any rate into samples of `RATE`: each sample that is kept is the mean of the stretch of the input that it stands for, which is a plain low-pass, so that what lies above
/// half of the new rate is not folded back into the voice. It holds what a block leaves over, so that the blocks of a long talk join with no gap and no repeat (a stretch is never cut at the end
/// of a block).
pub(crate) struct Squeeze {
    rate: f64,
    /// How many input samples one output sample stands for.
    step: f64,
    /// How much of the sample that is being made has been taken in, in input samples, and the sum of it.
    taken: f64,
    sum: f64,
}

impl Squeeze {
    pub(crate) fn new(rate: f64) -> Squeeze {
        Squeeze { rate, step: rate / f64::from(RATE), taken: 0.0, sum: 0.0 }
    }

    /// The rate of the input that this was made for.
    pub(crate) fn rate(&self) -> f64 {
        self.rate
    }

    /// Takes in `block` (the first channel of a microphone, from -1 to 1) and puts out the samples that it completes.
    pub(crate) fn feed(&mut self, block: &[f32], mut put: impl FnMut(i16)) {
        for sample in block {
            let sample = f64::from(*sample);
            // How much of this input sample is not yet in an output sample.
            let mut left = 1.0;
            while left > 0.0 {
                let room = self.step - self.taken;
                if left < room {
                    self.sum += sample * left;
                    self.taken += left;
                    break;
                }
                self.sum += sample * room;
                left -= room;
                put(((self.sum / self.step).clamp(-1.0, 1.0) * f64::from(i16::MAX)).round() as i16);
                self.sum = 0.0;
                self.taken = 0.0;
            }
        }
    }
}

/// Cuts sound into the pieces of speech between its pauses.
#[derive(Debug)]
pub struct Segmenter {
    cut: Cut,
    /// The part of a frame that has come and is not a whole one yet.
    rest: Vec<i16>,
    /// The last frames before the speech began (the pre-roll).
    before: std::collections::VecDeque<i16>,
    /// The piece that is being made, once speech has begun.
    piece: Vec<i16>,
    speaking: bool,
    /// Samples of speech in the piece, and of quiet since the last speech.
    speech: usize,
    quiet: usize,
    heard: bool,
    /// Absolute frame positions, including silence, independent of decoder latency.
    through: u64,
    voiced: u64,
}

impl Segmenter {
    pub fn new(cut: Cut) -> Segmenter {
        Segmenter { cut, rest: Vec::new(), before: std::collections::VecDeque::with_capacity(PRE_ROLL), piece: Vec::new(), speaking: false, speech: 0, quiet: 0, heard: false, through: 0, voiced: 0 }
    }

    /// Whether any speech was heard at all, long enough to count.
    pub fn heard_speech(&self) -> bool {
        self.heard
    }

    /// Takes in more sound and gives back the pieces that are complete, in order.
    pub fn push(&mut self, samples: &[i16]) -> Vec<Vec<i16>> {
        self.push_timed(samples).into_iter().map(|(_, piece)| piece).collect()
    }

    pub(super) fn position(&self) -> (u64, u64, bool) {
        (self.through, self.voiced, self.speaking)
    }

    pub(super) fn push_timed(&mut self, samples: &[i16]) -> Vec<(u64, Vec<i16>)> {
        let mut done = Vec::new();
        self.rest.extend_from_slice(samples);
        let whole = self.rest.len() / FRAME * FRAME;
        let frames: Vec<i16> = self.rest.drain(..whole).collect();
        for frame in frames.chunks(FRAME) {
            self.through += frame.len() as u64;
            if let Some(piece) = self.frame(frame) {
                done.push((self.through, piece));
            }
        }
        done
    }

    fn frame(&mut self, frame: &[i16]) -> Option<Vec<i16>> {
        let loud = rms(frame) >= self.cut.speech_from as f32;
        if !self.speaking {
            if !loud {
                self.remember(frame);
                return None;
            }
            self.speaking = true;
            self.piece.extend(self.before.drain(..));
            self.speech = 0;
            self.quiet = 0;
        }
        self.piece.extend_from_slice(frame);
        if loud {
            self.voiced = self.through;
            self.speech += frame.len();
            self.quiet = 0;
            if self.speech >= MIN_SPEECH {
                self.heard = true;
            }
        } else {
            self.quiet += frame.len();
        }
        if self.quiet >= self.cut.pause || self.piece.len() >= self.cut.longest {
            return self.close();
        }
        None
    }

    fn remember(&mut self, samples: &[i16]) {
        let tail = &samples[samples.len().saturating_sub(PRE_ROLL)..];
        let discard = (self.before.len() + tail.len()).saturating_sub(PRE_ROLL);
        self.before.drain(..discard);
        self.before.extend(tail);
    }

    /// Ends the piece that is being made: it goes out if it holds speech, and what follows begins from nothing.
    fn close(&mut self) -> Option<Vec<i16>> {
        let piece = std::mem::take(&mut self.piece);
        let speech = std::mem::take(&mut self.speech);
        self.speaking = false;
        self.quiet = 0;
        if speech < MIN_SPEECH {
            // A rejected onset did not advance the last delivered boundary.
            self.remember(&piece);
            return None;
        }
        // The ring was drained at onset. Only samples after this end can enter it again.
        Some(piece)
    }

    /// The sound has ended: the piece that was being made goes out if it holds speech. A part of a frame that was not whole is left out: it is under twenty thousandths of a second.
    pub fn finish(&mut self) -> Option<Vec<i16>> {
        self.rest.clear();
        if self.speaking { self.close() } else { None }
    }
}

/// A WAV file of 16 kHz mono 16-bit samples, which is what the engine opens.
pub mod wav {
    use super::RATE;

    /// The marks of the file as the bytes they are: `RIFF`, `WAVE` and `WAVEfmt `.
    const RIFF: [u8; 4] = [b'R', b'I', b'F', b'F'];
    const WAVE: [u8; 4] = [b'W', b'A', b'V', b'E'];
    const WAVE_FMT: [u8; 8] = [b'W', b'A', b'V', b'E', b'f', b'm', b't', b' '];

    /// What is wrong with a file that was meant to be the sound of a test.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Bad {
        NotWav,
        /// It is not 16-bit samples of one channel at 16 kHz.
        NotMono16k,
        Cut,
    }

    /// The file for `samples`.
    pub fn encode(samples: &[i16]) -> Vec<u8> {
        let data = (samples.len() * 2) as u32;
        let mut bytes = Vec::with_capacity(44 + samples.len() * 2);
        bytes.extend_from_slice(&RIFF);
        bytes.extend_from_slice(&(36 + data).to_le_bytes());
        bytes.extend_from_slice(&WAVE_FMT);
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&RATE.to_le_bytes());
        bytes.extend_from_slice(&(RATE * 2).to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data.to_le_bytes());
        for sample in samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        bytes
    }

    /// The samples of a file of the kind that `encode` makes (other chunks before the data are skipped).
    pub fn decode(bytes: &[u8]) -> Result<Vec<i16>, Bad> {
        if bytes.len() < 12 || bytes[..4] != RIFF || bytes[8..12] != WAVE {
            return Err(Bad::NotWav);
        }
        let mut at = 12;
        let mut format_ok = false;
        while at + 8 <= bytes.len() {
            let id = &bytes[at..at + 4];
            let size = bytes.get(at + 4..at + 8).and_then(|four| <[u8; 4]>::try_from(four).ok()).ok_or(Bad::Cut)?;
            let len = u32::from_le_bytes(size) as usize;
            let body = at + 8;
            if id == b"fmt " {
                let fmt = bytes.get(body..body + 16).ok_or(Bad::Cut)?;
                let (tag, channels) = (u16::from_le_bytes([fmt[0], fmt[1]]), u16::from_le_bytes([fmt[2], fmt[3]]));
                let rate = u32::from_le_bytes([fmt[4], fmt[5], fmt[6], fmt[7]]);
                let bits = u16::from_le_bytes([fmt[14], fmt[15]]);
                format_ok = tag == 1 && channels == 1 && rate == RATE && bits == 16;
            } else if id == b"data" {
                if !format_ok {
                    return Err(Bad::NotMono16k);
                }
                let end = body.checked_add(len).filter(|end| *end <= bytes.len()).ok_or(Bad::Cut)?;
                return Ok(bytes[body..end].chunks_exact(2).map(|pair| i16::from_le_bytes([pair[0], pair[1]])).collect());
            }
            at = body.saturating_add(len).saturating_add(len % 2);
        }
        Err(Bad::Cut)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::local::fake_tests::{quiet, tone};

    fn all(cut: Cut, parts: &[Vec<i16>], step: usize) -> (Vec<Vec<i16>>, bool) {
        let mut segmenter = Segmenter::new(cut);
        let mut made = Vec::new();
        let sound: Vec<i16> = parts.iter().flatten().copied().collect();
        for piece in sound.chunks(step) {
            made.extend(segmenter.push(piece));
        }
        made.extend(segmenter.finish());
        (made, segmenter.heard_speech())
    }

    #[test]
    fn quiet_is_no_speech_and_makes_no_piece() {
        let (pieces, heard) = all(Cut::default(), &[quiet(3000), tone(3000, 40.0)], 1600);
        assert!(pieces.is_empty());
        assert!(!heard, "a hiss under the line is not speech");
    }

    #[test]
    fn a_phrase_and_the_pause_after_it_are_one_piece() {
        let (pieces, heard) = all(Cut::default(), &[tone(1000, 3000.0), quiet(1800)], 1600);
        assert_eq!(pieces.len(), 1);
        assert!(heard);
        // The entire new local silence interval belongs to the piece.
        assert_eq!(pieces[0].len(), ms(1000 + PAUSE_MS));
    }

    #[test]
    fn two_phrases_with_a_pause_between_are_two_pieces_in_order() {
        let (pieces, _) = all(Cut::default(), &[tone(800, 3000.0), quiet(2500), tone(1200, 5000.0), quiet(1000)], 1600);
        assert_eq!(pieces.len(), 2);
        assert!(pieces[0].iter().map(|s| s.unsigned_abs()).max().unwrap() < 4000, "the first piece is the first phrase");
        assert!(pieces[1].iter().map(|s| s.unsigned_abs()).max().unwrap() > 4000, "the second piece is the second");
    }

    #[test]
    fn a_pause_shorter_than_the_cut_does_not_split_a_phrase() {
        let (pieces, _) = all(Cut::default(), &[tone(800, 3000.0), quiet(400), tone(800, 3000.0), quiet(1000)], 1600);
        assert_eq!(pieces.len(), 1);
    }

    #[test]
    fn the_start_of_a_word_is_kept_by_the_pre_roll() {
        let (pieces, _) = all(Cut::default(), &[quiet(2000), tone(600, 3000.0), quiet(1000)], 1600);
        let first_loud = pieces[0].iter().position(|sample| sample.unsigned_abs() > 300).unwrap();
        // The lead-in now keeps half a second before the first voiced frame.
        assert_eq!(first_loud, 8001);
    }

    #[test]
    fn pre_roll_wraps_without_repeating_the_previous_piece() {
        let idle: Vec<i16> = (0..ms(920)).map(|n| (n % 199) as i16).collect();
        let voice = tone(400, 3000.0);
        let (pieces, _) = all(Cut::default(), &[idle.clone(), voice.clone(), quiet(PAUSE_MS + 120), voice.clone()], 317);
        assert_eq!(pieces.len(), 2);
        assert_eq!(&pieces[0][..8000], &idle[idle.len() - 8000..]);
        assert_eq!(pieces[1], [quiet(120), voice].concat());
    }

    #[test]
    fn rejected_click_does_not_consume_the_next_lead_in() {
        let parts = [quiet(300), tone(20, 4000.0), quiet(180), tone(400, 3000.0)];
        let (pieces, _) = all(Cut::new(120, 5000), &parts, 73);
        assert_eq!(pieces, vec![parts.concat()]);
    }

    #[test]
    fn a_click_is_not_a_piece() {
        let (pieces, heard) = all(Cut::default(), &[quiet(500), tone(40, 8000.0), quiet(1800)], 1600);
        assert!(pieces.is_empty());
        assert!(!heard);
    }

    #[test]
    fn a_piece_never_grows_past_its_longest_whatever_is_said() {
        let cut = Cut::new(700, 5000);
        let (pieces, _) = all(cut, &[tone(14_000, 3000.0), quiet(1000)], 1600);
        assert!(pieces.len() >= 3, "{}", pieces.len());
        for piece in &pieces {
            assert!(piece.len() <= cut.longest, "{}", piece.len());
        }
        let total: usize = pieces.iter().map(Vec::len).sum();
        assert!(total >= ms(14_000), "nothing of what was said is lost to the cut: {total}");
    }

    #[test]
    fn what_is_being_said_when_the_sound_ends_is_not_lost() {
        let (pieces, heard) = all(Cut::default(), &[tone(1000, 3000.0)], 1600);
        assert_eq!(pieces.len(), 1);
        assert!(heard);
    }

    #[test]
    fn the_cuts_do_not_depend_on_how_the_sound_comes_in_pieces() {
        // Both separators exceed the slower local cut, regardless of read size.
        let parts = [quiet(700), tone(900, 3000.0), quiet(2000), tone(500, 4000.0), quiet(1800), tone(300, 3500.0)];
        let (whole, _) = all(Cut::default(), &parts, 1_000_000);
        for step in [1, 7, 160, 321, 1600] {
            assert_eq!(all(Cut::default(), &parts, step).0, whole, "step {step}");
        }
        assert_eq!(whole.len(), 3);
    }

    #[test]
    fn loudness_is_between_nothing_and_everything() {
        assert_eq!(level(&[]), 0.0);
        assert_eq!(level(&quiet(100)), 0.0);
        assert!(level(&tone(100, 2000.0)) > 0.1 && level(&tone(100, 2000.0)) < 0.5);
        assert_eq!(level(&tone(100, 32000.0)), 1.0);
    }

    #[test]
    fn a_wav_file_comes_back_as_the_samples_it_was_made_of() {
        let samples = tone(250, 6000.0);
        let file = wav::encode(&samples);
        assert_eq!(file.len(), 44 + samples.len() * 2);
        assert_eq!(&file[..4], b"RIFF");
        assert_eq!(wav::decode(&file), Ok(samples));
        assert_eq!(wav::decode(&wav::encode(&[])), Ok(Vec::new()));
    }

    #[test]
    fn a_file_that_is_not_the_kind_the_engine_opens_is_told() {
        assert_eq!(wav::decode(b"not a wav file at all"), Err(wav::Bad::NotWav));
        assert_eq!(wav::decode(b""), Err(wav::Bad::NotWav));
        let mut stereo = wav::encode(&tone(50, 1000.0));
        stereo[22] = 2;
        assert_eq!(wav::decode(&stereo), Err(wav::Bad::NotMono16k));
        let mut other_rate = wav::encode(&tone(50, 1000.0));
        other_rate[24..28].copy_from_slice(&44_100u32.to_le_bytes());
        assert_eq!(wav::decode(&other_rate), Err(wav::Bad::NotMono16k));
        let whole = wav::encode(&tone(50, 1000.0));
        assert_eq!(wav::decode(&whole[..whole.len() - 3]), Err(wav::Bad::Cut));
    }
}
