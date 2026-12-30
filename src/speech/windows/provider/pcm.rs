//! One 16 kHz mono input. Only the producer touches WASAPI. Adoption changes the
//! rolling history to a FIFO before the recognizer starts, even on a slow PC.
use super::{Provider, Trouble};
use super::super::facts::{Policy, decide};
use super::super::tag::Tag;
use crate::speech::local::audio::{RATE, level};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

// Silence still produces packets. Both the producer and a blocked reader must
// retire the input when the device stops delivering them.
pub const PACKET_TIMEOUT: Duration = Duration::from_secs(2);
const FRAME: usize = RATE as usize * 66 / 1000;
const HISTORY: usize = RATE as usize * 2;
const BACKLOG: usize = RATE as usize * 10;

#[derive(Default)]
struct Buffer {
    bytes: VecDeque<u8>,
    frame: Vec<i16>,
    levels: VecDeque<f32>,
    adopted: bool,
    closed: bool,
    failure: Option<Trouble>,
}

#[derive(Default)]
pub(crate) struct Call {
    #[cfg(windows)]
    pub(crate) source: Mutex<Option<super::super::system::wasapi::Source>>,
}

#[derive(Default)]
pub struct Pcm {
    pub(crate) call: Option<std::sync::Weak<Call>>,
    #[cfg(windows)]
    pub(crate) endpoint: Option<crate::speech::mic_priority::WindowsEndpoint>,
    pub(crate) watch: bool,
    buffer: Mutex<Buffer>,
    ready: Condvar,
}

impl Pcm {
    pub(crate) fn prepare(provider: &dyn Provider, watch: bool) -> Result<Arc<Self>, String> {
        Self::for_call(provider, watch, None)
    }

    pub(crate) fn for_call(provider: &dyn Provider, watch: bool, call: Option<&Arc<Call>>) -> Result<Arc<Self>, String> {
        #[cfg(windows)]
        let endpoint = if provider.native_input() {
            Some(crate::speech::mic_priority::WindowsEndpoint::saved().ok_or_else(|| Trouble::NoDevice.say())?)
        } else { None };
        #[cfg(not(windows))]
        let _ = provider;
        Ok(Arc::new(Self {
            #[cfg(windows)]
            endpoint,
            call: call.map(Arc::downgrade),
            watch,
            ..Self::default()
        }))
    }

    fn lock(&self) -> MutexGuard<'_, Buffer> {
        self.buffer.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn closed(&self) -> bool {
        self.lock().closed
    }

    pub fn close(&self) {
        self.lock().closed = true;
        self.ready.notify_all();
    }

    pub fn discard(&self) {
        let mut b = self.lock();
        b.closed = true;
        b.bytes.clear();
        b.frame.clear();
        b.levels.clear();
        self.ready.notify_all();
    }

    fn fail(&self, trouble: Trouble) {
        let mut b = self.lock();
        if !b.closed {
            b.failure = Some(trouble);
            b.closed = true;
            self.ready.notify_all();
        }
    }

    pub fn push(&self, mut samples: &[i16]) {
        let mut b = self.lock();
        if b.closed { return }
        if b.adopted {
            // Never drop a syllable to make room for a stalled recognizer.
            if samples.len() * 2 > BACKLOG * 2 - b.bytes.len() {
                drop(b);
                self.fail(Trouble::Unavailable);
                return;
            }
        } else {
            samples = &samples[samples.len().saturating_sub(HISTORY)..];
            let skip = (b.bytes.len() + samples.len() * 2).saturating_sub(HISTORY * 2);
            b.bytes.drain(..skip);
        }
        b.bytes.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
        // Keep the cadence of the conversation's level detector regardless of packet size.
        while !samples.is_empty() {
            let count = samples.len().min(FRAME - b.frame.len());
            b.frame.extend_from_slice(&samples[..count]);
            samples = &samples[count..];
            if b.frame.len() == FRAME {
                let loudness = level(&b.frame);
                b.frame.clear();
                if b.levels.len() == HISTORY / FRAME { b.levels.pop_front(); }
                b.levels.push_back(loudness);
            }
        }
        self.ready.notify_one();
    }

    pub fn levels(&self) -> Result<VecDeque<f32>, Trouble> {
        let mut b = self.lock();
        if let Some(why) = &b.failure { return Err(why.clone()) }
        Ok(std::mem::take(&mut b.levels))
    }

    pub fn adopt(&self, preroll: Duration) -> Result<(), Trouble> {
        let mut b = self.lock();
        if b.closed || b.adopted { return Err(b.failure.clone().unwrap_or(Trouble::Unavailable)) }
        let keep = (preroll.as_nanos() * u128::from(RATE) / 1_000_000_000).min(HISTORY as u128) as usize;
        let skip = b.bytes.len().saturating_sub(keep * 2);
        b.bytes.drain(..skip);
        b.levels.clear();
        b.frame.clear();
        b.adopted = true;
        Ok(())
    }

    /// SAPI pulls on its own thread. A short read means EOF, so wait for a full
    /// request or a close. Cancellation wakes even a read waiting on silence.
    pub fn read(&self, bytes: &mut [u8]) -> usize {
        let mut b = self.lock();
        let mut written = 0;
        while written < bytes.len() && b.adopted && b.failure.is_none() {
            if !b.bytes.is_empty() {
                let take = b.bytes.len().min(bytes.len() - written);
                for (out, byte) in bytes[written..].iter_mut().zip(b.bytes.drain(..take)) {
                    *out = byte;
                }
                written += take;
            } else if b.closed {
                break;
            } else {
                // A failed producer must not strand a COM reader during teardown.
                let (buffer, timeout) = self.ready.wait_timeout(b, PACKET_TIMEOUT).unwrap_or_else(|e| e.into_inner());
                b = buffer;
                if timeout.timed_out() && b.bytes.is_empty() && !b.closed {
                    b.failure = Some(Trouble::DeviceLost);
                    b.closed = true;
                }
            }
        }
        written
    }
}

/// The watch hands ownership to the capture. Closing either end stops the producer.
pub struct Input(pub Arc<Pcm>);

impl Input {
    pub fn start(provider: Arc<dyn Provider>, language: Option<Tag>) -> Result<Self, String> {
        let pcm = Pcm::prepare(provider.as_ref(), true)?;
        Self::produce(provider, pcm, language)
    }

    pub(crate) fn produce(provider: Arc<dyn Provider>, pcm: Arc<Pcm>, language: Option<Tag>) -> Result<Self, String> {
        let input = Self(pcm.clone());
        std::thread::Builder::new().name("speech-windows-input".into()).spawn(move || {
            // Refuse an online-only language before a level could interrupt playback.
            let local = Policy { local_only: true, consent: None };
            if pcm.watch && let Err(missing) = decide(&provider.facts(), language.as_ref(), &local) {
                pcm.fail(Trouble::Start(missing.say()));
            } else if !pcm.closed() {
                let result = provider.record(pcm.clone());
                pcm.fail(result.err().unwrap_or(Trouble::DeviceLost));
            }
        }).map_err(|error| tr_f!("The microphone would not open: {why}", why = crate::io_words::why(&error)))?;
        Ok(input)
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        self.0.discard();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_two_seconds_survive_wraparound_and_reads_may_split_samples() {
        let input = Pcm::default();
        input.push(&vec![1; HISTORY]);
        input.push(&[2, -3]);
        assert_eq!(input.read(&mut [0; 2]), 0);
        input.adopt(Duration::MAX).unwrap();
        input.push(&[4]);
        input.close();
        let mut bytes = vec![0; 2 * HISTORY + 4];
        assert_eq!(input.read(&mut bytes[..3]), 3);
        assert_eq!(input.read(&mut bytes[3..]), 2 * HISTORY - 1);
        assert_eq!(&bytes[2 * HISTORY - 6..2 * HISTORY + 2], &[1, 0, 2, 0, 253, 255, 4, 0]);
        assert_eq!(input.read(&mut bytes), 0);
    }

    #[test]
    fn retiring_the_input_wakes_a_reader_that_is_waiting_for_more_pcm() {
        let input = Input(Arc::default());
        input.0.adopt(Duration::ZERO).unwrap();
        input.0.push(&[20]);
        let pcm = input.0.clone();
        let read = std::thread::spawn(move || pcm.read(&mut [0; 4]));
        crate::speech::windows::tests::fake::wait_until("read consumed a partial packet", || input.0.lock().bytes.is_empty());
        drop(input);
        assert_eq!(read.join().unwrap(), 2);
    }

    #[test]
    fn a_stalled_recognizer_cannot_overwrite_the_onset_or_grow_the_queue() {
        let input = Pcm::default();
        input.adopt(Duration::ZERO).unwrap();
        input.push(&vec![1; BACKLOG]);
        input.push(&[2]);
        assert_eq!(input.levels(), Err(Trouble::Unavailable));
        assert!(input.closed());
        assert_eq!(input.read(&mut [0; 2]), 0);
    }
}
