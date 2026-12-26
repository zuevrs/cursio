//! The sound of a microphone on its way to the recognizer on this computer: the microphone's thread puts blocks in at whatever rate the device has, and the reading thread of the ear takes
//! 16 kHz mono samples out (`ear::Pcm`).
//!
//! Two things matter here. What the microphone gave before it was closed is all handed over before the end is told, so the words that were being said when the key was let go are not cut short
//! (the final drain). And it is bounded: the reader takes the sound out far faster than a microphone gives it, so a queue that fills means the reader has stopped, and that is told as a lost
//! source and not held without end.
//!
//! A block is converted as it comes, by one `Squeeze` that holds what a block leaves over, so the blocks of a long talk join with no gap and no repeat.

use super::audio::{RATE, Squeeze};
use super::ear::{Flow, Lost, Pcm};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// The most sound that waits for the reader, in samples: ten seconds, where the reader looks every twentieth of a second.
const MOST: usize = 10 * RATE as usize;
/// The room that is taken at the start, so that the microphone's thread does not grow a buffer while it gives sound: a second.
const FIRST: usize = RATE as usize;

struct Inner {
    samples: Vec<i16>,
    squeeze: Option<Squeeze>,
    /// The microphone was closed: what is queued is the last of it.
    closed: bool,
    /// The sound cannot go on, and why in the system's words.
    lost: Option<String>,
    /// The reader is gone.
    dropped: bool,
}

struct Shared {
    inner: Mutex<Inner>,
    more: Condvar,
}

impl Shared {
    fn held(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What the microphone's thread holds.
#[derive(Clone)]
pub struct Stream(Arc<Shared>);

/// What the ear's reading thread holds: the sound, as the `Pcm` that the ear reads.
pub struct Reader(Arc<Shared>);

/// A stream and the reader that takes the sound out of it.
pub fn stream() -> (Stream, Reader) {
    let shared = Arc::new(Shared {
        inner: Mutex::new(Inner { samples: Vec::with_capacity(FIRST), squeeze: None, closed: false, lost: None, dropped: false }),
        more: Condvar::new(),
    });
    (Stream(Arc::clone(&shared)), Reader(shared))
}

impl Stream {
    /// A block of the first channel of the microphone, `rate` samples to the second, from -1 to 1. Whether anything still takes the sound: no, once the microphone was closed or the reader is gone.
    pub fn push(&self, rate: f64, block: &[f32]) -> bool {
        let mut inner = self.0.held();
        if inner.closed || inner.dropped || inner.lost.is_some() {
            return false;
        }
        if !rate.is_finite() || rate < 1.0 {
            return true;
        }
        let Inner { samples, squeeze, lost, .. } = &mut *inner;
        // A microphone that changes its rate in the middle of a talk (another one was plugged in) goes on with the new rate.
        if squeeze.as_ref().is_none_or(|held| held.rate() != rate) {
            *squeeze = Some(Squeeze::new(rate));
        }
        let Some(squeeze) = squeeze else { return true };
        squeeze.feed(block, |sample| {
            if samples.len() < MOST {
                samples.push(sample);
            } else if lost.is_none() {
                *lost = Some(tr!("This computer is too slow for the recognizer on it").to_string());
            }
        });
        drop(inner);
        self.0.more.notify_one();
        true
    }

    /// The microphone was closed: what was given is the last of it, and the reader says that the sound has ended once it has all of it.
    pub fn close(&self) {
        self.0.held().closed = true;
        self.0.more.notify_all();
    }

    /// The device went away: the reader is told so, after what was given before it.
    pub fn lose(&self, why: &str) {
        let mut inner = self.0.held();
        if !inner.closed && !inner.dropped && inner.lost.is_none() {
            inner.lost = Some(why.to_string());
        }
        drop(inner);
        self.0.more.notify_all();
    }
}

impl Pcm for Reader {
    fn read(&mut self, into: &mut Vec<i16>, wait: Duration) -> Result<Flow, Lost> {
        let mut inner = self.0.held();
        let nothing = |inner: &mut Inner| inner.samples.is_empty() && inner.lost.is_none() && !inner.closed;
        if nothing(&mut *inner) && !wait.is_zero() {
            inner = self.0.more.wait_timeout_while(inner, wait, nothing).unwrap_or_else(PoisonError::into_inner).0;
        }
        let before = into.len();
        into.append(&mut inner.samples);
        // What came before a loss is handed over first: a failure that comes with words behind it is told after them.
        if into.len() > before {
            return Ok(Flow::More);
        }
        if let Some(why) = &inner.lost {
            return Err(Lost(why.clone()));
        }
        Ok(if inner.closed { Flow::End } else { Flow::More })
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        let mut inner = self.0.held();
        inner.dropped = true;
        // Nothing reads what is left, and it is the person's voice: it is let go of and overwritten.
        inner.samples.fill(0);
        inner.samples.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    /// `seconds` of a tone at `rate`, as a microphone gives it, from -1 to 1.
    fn tone(rate: f64, seconds: f64) -> Vec<f32> {
        (0..(rate * seconds) as usize).map(|n| 0.5 * (2.0 * std::f64::consts::PI * 440.0 * n as f64 / rate).sin() as f32).collect()
    }

    fn drain(reader: &mut Reader) -> (Vec<i16>, Result<Flow, Lost>) {
        let mut all = Vec::new();
        loop {
            let mut got = Vec::new();
            match reader.read(&mut got, Duration::ZERO) {
                Ok(Flow::More) if !got.is_empty() => all.extend(got),
                other => return (all, other),
            }
        }
    }

    #[test]
    fn late_callbacks_cannot_extend_a_lost_capture_or_fault_its_replacement() {
        let (old, mut first) = stream();
        let callback = old.clone();
        let block = tone(16_000.0, 0.1);
        assert!(old.push(16_000.0, &block));
        old.lose("gone");
        let (new, mut second) = stream();
        assert!(!callback.push(16_000.0, &block));
        assert!(new.push(16_000.0, &block));
        new.close();
        callback.lose("late");
        new.lose("after stop");
        let (before, loss) = drain(&mut first);
        assert_eq!(before.len(), 1600);
        assert_eq!(loss, Err(Lost("gone".into())));
        let (samples, end) = drain(&mut second);
        assert_eq!((samples.len(), end), (1600, Ok(Flow::End)));
    }

    #[test]
    fn what_a_microphone_gives_in_blocks_of_any_size_comes_out_as_sixteen_thousand_to_the_second_without_a_gap() {
        for rate in [48_000.0, 44_100.0, 16_000.0, 24_000.0] {
            let sound = tone(rate, 3.0);
            let (stream, mut reader) = stream();
            // The blocks of a microphone are not a round number of samples, and they are not the same size each time.
            let mut at = 0;
            for size in [1, 480, 1024, 333, 4096, 17].into_iter().cycle() {
                if at >= sound.len() {
                    break;
                }
                let end = (at + size).min(sound.len());
                assert!(stream.push(rate, &sound[at..end]));
                at = end;
            }
            stream.close();
            let (got, end) = drain(&mut reader);
            assert_eq!(end.expect("no fault"), Flow::End, "{rate}");
            // Three seconds, and not more than one sample under (the stretch that is not whole is waiting for the rest) or over.
            assert!((got.len() as i64 - 3 * i64::from(RATE)).abs() <= 1, "{rate}: {}", got.len());
            // The tone is not cut by the joins: it is the same tone from the first sample to the last.
            let peak = |part: &[i16]| part.iter().map(|sample| sample.unsigned_abs()).max().unwrap_or(0);
            assert!(peak(&got[..8000]) > 12_000 && peak(&got[got.len() - 8000..]) > 12_000, "{rate}: the sound is whole from end to end");
        }
    }

    #[test]
    fn the_blocks_of_a_talk_make_the_same_sound_whatever_their_size() {
        let sound = tone(48_000.0, 1.0);
        let whole = {
            let (stream, mut reader) = stream();
            stream.push(48_000.0, &sound);
            stream.close();
            drain(&mut reader).0
        };
        for size in [1, 7, 480, 1000, 4800] {
            let (stream, mut reader) = stream();
            for block in sound.chunks(size) {
                stream.push(48_000.0, block);
            }
            stream.close();
            assert_eq!(drain(&mut reader).0, whole, "blocks of {size}");
        }
    }

    #[test]
    fn a_microphone_that_changes_its_rate_goes_on_with_the_new_one() {
        let (stream, mut reader) = stream();
        stream.push(48_000.0, &tone(48_000.0, 1.0));
        stream.push(16_000.0, &tone(16_000.0, 1.0));
        stream.close();
        let (got, _) = drain(&mut reader);
        assert!((got.len() as i64 - 2 * i64::from(RATE)).abs() <= 2, "{}", got.len());
    }

    #[test]
    fn a_rate_that_is_no_rate_gives_nothing_and_is_no_fault() {
        let (stream, mut reader) = stream();
        for rate in [0.0, -48_000.0, f64::NAN, f64::INFINITY, 0.5] {
            assert!(stream.push(rate, &tone(48_000.0, 0.1)));
        }
        assert_eq!(reader.read(&mut Vec::new(), Duration::ZERO).expect("no fault"), Flow::More);
    }

    #[test]
    fn the_last_of_the_sound_is_all_handed_over_before_the_end_is_told() {
        let (stream, mut reader) = stream();
        stream.push(16_000.0, &tone(16_000.0, 0.5));
        stream.close();
        // The key was let go, and the half second that came before it has not been read yet: it is the end of what was being said.
        let mut got = Vec::new();
        assert_eq!(reader.read(&mut got, Duration::ZERO).expect("no fault"), Flow::More);
        assert_eq!(got.len(), 8000, "all of it, and the end is not told with it");
        assert_eq!(reader.read(&mut got, Duration::ZERO).expect("no fault"), Flow::End);
        assert_eq!(got.len(), 8000, "nothing more");
        assert_eq!(reader.read(&mut got, Duration::ZERO).expect("no fault"), Flow::End, "and the end stays");
    }

    #[test]
    fn nothing_is_taken_after_the_microphone_was_closed() {
        let (stream, mut reader) = stream();
        stream.close();
        assert!(!stream.push(16_000.0, &tone(16_000.0, 0.1)), "the microphone is closed: nothing takes the sound");
        assert_eq!(drain(&mut reader).0.len(), 0);
    }

    #[test]
    fn a_reader_that_waits_is_woken_by_the_sound_and_by_the_end() {
        let (stream, mut reader) = stream();
        let started = Instant::now();
        let mut got = Vec::new();
        assert_eq!(reader.read(&mut got, Duration::from_millis(30)).expect("no fault"), Flow::More);
        assert!(got.is_empty() && started.elapsed() >= Duration::from_millis(25), "it waited for the sound that did not come");
        let giver = {
            let stream = stream.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(20));
                stream.push(16_000.0, &tone(16_000.0, 0.1));
                std::thread::sleep(Duration::from_millis(20));
                stream.close();
            })
        };
        assert_eq!(reader.read(&mut got, crate::testkit::slack_for(Duration::from_secs(5))).expect("no fault"), Flow::More);
        assert_eq!(got.len(), 1600, "woken by the sound, long before the time that it was given");
        let mut rest = Vec::new();
        assert_eq!(reader.read(&mut rest, crate::testkit::slack_for(Duration::from_secs(5))).expect("no fault"), Flow::End, "woken by the end");
        giver.join().expect("the giver");
    }

    #[test]
    fn a_device_that_goes_away_is_told_after_the_sound_it_gave_and_in_its_own_words() {
        let (stream, mut reader) = stream();
        stream.push(16_000.0, &tone(16_000.0, 0.2));
        stream.lose("the device was unplugged");
        let mut got = Vec::new();
        assert_eq!(reader.read(&mut got, Duration::ZERO).expect("the sound first"), Flow::More);
        assert_eq!(got.len(), 3200);
        assert_eq!(reader.read(&mut got, Duration::ZERO), Err(Lost("the device was unplugged".into())));
        // The first loss is the one that is told, and it stays: a later one does not say another thing.
        stream.lose("another");
        assert_eq!(reader.read(&mut got, Duration::ZERO), Err(Lost("the device was unplugged".into())));
    }

    #[test]
    fn a_reader_that_does_not_keep_up_is_told_as_too_slow_and_the_queue_does_not_grow() {
        let (stream, mut reader) = stream();
        for _ in 0..12 {
            stream.push(16_000.0, &tone(16_000.0, 1.0));
        }
        let mut got = Vec::new();
        let first = reader.read(&mut got, Duration::ZERO).expect("the sound that fits is handed over first");
        assert_eq!((first, got.len()), (Flow::More, MOST), "no more than the most that is held");
        let Err(Lost(why)) = reader.read(&mut got, Duration::ZERO) else { panic!("the rest is a loss") };
        assert!(!why.is_empty());
    }

    #[test]
    fn a_reader_that_is_gone_is_no_place_for_sound_and_what_was_left_is_not_kept() {
        let (stream, reader) = stream();
        stream.push(16_000.0, &tone(16_000.0, 0.1));
        drop(reader);
        assert!(!stream.push(16_000.0, &tone(16_000.0, 0.1)), "the microphone can tell that nothing listens");
        assert!(stream.0.held().samples.is_empty());
    }
}
