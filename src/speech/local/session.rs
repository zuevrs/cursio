//! A call owns the tap. A segment owns only a cursor, a decoder ticket and a
//! private sink. Dictation keeps its separate press-to-record lifetime.
use super::audio::{Cut, Squeeze, level};
use super::ear::{Flow, Listen, LocalEar, Lost, Pcm};
use super::engine::Host;
use super::live::{self, Mic};
use crate::speech::{Ear, Heard, Sink};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

// Ten seconds at 48 kHz. The tap never allocates, waits, or calls the decoder.
// Position and gate generation change atomically. An in-flight callback cannot
// publish across a mute, even when unmute precedes its return.
const CAPACITY: usize = 480_000;
const EPOCH: u64 = 1 << 48;
const INDEX: u64 = EPOCH - 1;

// WASAPI packet dates and the unmute fence share QPC's 100 ns units.
// A new Stream has no previous packet, including after a device replacement.
#[cfg(any(windows, test))]
#[derive(Clone, Copy, Default)]
pub(crate) struct PacketClock {
    next: Option<u64>,
    last: Option<u64>,
}

#[cfg(any(windows, test))]
impl PacketClock {
    pub(crate) fn advance(&mut self, position: u64, frames: u32, stamp: Option<u64>, gap: bool) -> bool {
        if self.next.is_some_and(|next| gap || next != position)
            || stamp.zip(self.last).is_some_and(|(current, last)| current < last) { return false }
        self.next = position.checked_add(u64::from(frames));
        self.last = stamp.or(self.last);
        self.next.is_some()
    }
}

#[cfg(windows)]
fn capture_time() -> Option<u64> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn QueryPerformanceCounter(value: *mut i64) -> i32;
        fn QueryPerformanceFrequency(value: *mut i64) -> i32;
    }
    let (mut value, mut frequency) = (0, 0);
    // SAFETY: Each out pointer targets one writable LARGE_INTEGER.
    unsafe {
        if QueryPerformanceFrequency(&mut frequency) == 0 || frequency <= 0
            || QueryPerformanceCounter(&mut value) == 0 { return None }
    }
    u64::try_from(i128::from(value) * 10_000_000 / i128::from(frequency)).ok()
}

pub(crate) struct Ring {
    #[cfg(any(windows, test))]
    unmuted: AtomicU64,
    head: AtomicU64,
    rate: AtomicU64,
    lost: AtomicBool,
    samples: Box<[AtomicU64]>,
}

impl Ring {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self {
            #[cfg(any(windows, test))]
            unmuted: AtomicU64::new(0),
            head: AtomicU64::new(0), rate: AtomicU64::new(0), lost: AtomicBool::new(false),
            samples: (0..CAPACITY).map(|_| AtomicU64::new(0)).collect(),
        })
    }

    fn head(&self) -> u64 { self.head.load(Ordering::Acquire) }

    pub(crate) fn gate(&self, mute: bool) {
        #[cfg(windows)]
        if !mute && self.head() & EPOCH != 0 {
            let Some(time) = capture_time() else { self.lost.store(true, Ordering::Release); return };
            self.unmuted.store(time, Ordering::Release);
        }
        let _ = self.head.try_update(Ordering::AcqRel, Ordering::Acquire, |head| {
            ((head & EPOCH != 0) != mute).then(|| head.wrapping_add(EPOCH))
        });
    }

    /// The one native input callback is serial. Each slot contains both its
    /// absolute position (low 32 bits) and sample, so even a concurrent wrap
    /// is detected before any part of the block leaves the reader.
    pub(crate) fn push(&self, rate: f64, samples: impl Iterator<Item = f32>) {
        self.publish(self.head(), rate, samples)
    }

    #[cfg(any(windows, test))]
    pub(crate) fn packet(&self, stamp: Option<u64>, samples: &[i16]) {
        let start = self.head();
        let fence = self.unmuted.load(Ordering::Acquire);
        // GetBuffer can return a packet queued while muted. Discard its
        // entire overlap, even when the OS marked the timestamp unreliable.
        if fence != 0 && stamp.is_none_or(|stamp| stamp < fence) { return }
        self.publish(start, 16000., samples.iter().map(|&s| f32::from(s) / 32767.0));
    }

    fn publish(&self, start: u64, rate: f64, samples: impl Iterator<Item = f32>) {
        if start & EPOCH != 0 { return }
        if !rate.is_finite() || !(8000.0..=384000.0).contains(&rate)
            || self.rate.compare_exchange(0, rate.to_bits(), Ordering::AcqRel, Ordering::Acquire)
                .is_err_and(|old| old != rate.to_bits())
        {
            self.lost.store(true, Ordering::Release);
            return;
        }
        let mut next = start;
        for value in samples {
            let slot = (next & INDEX) as usize % CAPACITY;
            self.samples[slot].store((next << 32) | u64::from(value.to_bits()), Ordering::Relaxed);
            next += 1;
        }
        let _ = self.head.compare_exchange(start, next, Ordering::Release, Ordering::Relaxed);
    }

    #[cfg(windows)]
    pub(crate) fn reader(self: &Arc<Self>) -> impl Pcm {
        self.cursor(self.head(), Arc::new(AtomicU64::new(u64::MAX)))
    }

    fn cursor(self: &Arc<Self>, at: u64, end: Arc<AtomicU64>) -> Cursor {
        Cursor { ring: self.clone(), at, end, converter: None, raw: Vec::new() }
    }
}

struct Cursor {
    ring: Arc<Ring>,
    at: u64,
    end: Arc<AtomicU64>,
    converter: Option<Squeeze>,
    raw: Vec<f32>,
}

impl Pcm for Cursor {
    fn meter_separate(&self) -> bool { true }

    fn read(&mut self, into: &mut Vec<i16>, wait: Duration) -> Result<Flow, Lost> {
        if self.at == self.ring.head() && self.end.load(Ordering::Acquire) == u64::MAX && !wait.is_zero() {
            std::thread::sleep(wait.min(Duration::from_millis(8)));
        }
        let head = self.ring.head();
        let end = self.end.load(Ordering::Acquire);
        if head / EPOCH != self.at / EPOCH || self.ring.lost.load(Ordering::Acquire) {
            return Err(Lost(tr!(crate::speech::MIC_GONE).to_string()));
        }
        let until = head.min(end);
        let gap = || Lost(tr!("This computer is too slow for the recognizer on it").to_string());
        if head.saturating_sub(self.at) > CAPACITY as u64 { return Err(gap()) }
        self.raw.clear();
        while self.at < until {
            let stamp = self.ring.samples[(self.at & INDEX) as usize % CAPACITY].load(Ordering::Relaxed);
            if stamp >> 32 != self.at as u32 as u64 { return Err(gap()) }
            self.raw.push(f32::from_bits(stamp as u32));
            self.at += 1;
        }
        if !self.raw.is_empty() {
            let rate = f64::from_bits(self.ring.rate.load(Ordering::Acquire));
            self.converter.get_or_insert_with(|| Squeeze::new(rate)).feed(&self.raw, |sample| into.push(sample));
        }
        Ok(if self.at >= end { Flow::End } else { Flow::More })
    }
}

/// The meter can skip old levels. The decoder must instead report any gap.
struct Meter {
    cursor: Cursor,
    block: Vec<i16>,
    sink: Sink,
}

pub(crate) struct Session {
    mic: Rc<dyn Mic>,
    ring: Arc<Ring>,
    host: Arc<Host>,
    meter: Option<Meter>,
    resume: Rc<Cell<Option<u64>>>,
}

impl Session {
    pub(crate) fn open(host: Arc<Host>, open: impl FnOnce(Arc<Ring>) -> Result<Box<dyn Mic>, String>) -> Result<Self, String> {
        let ring = Ring::new();
        let mic = open(ring.clone())?;
        Ok(Self { mic: mic.into(), ring, host, meter: None, resume: Rc::default() })
    }

    pub(crate) fn processing(&self) -> Option<bool> { self.mic.processing() }

    pub(crate) fn mute(&mut self, mute: bool) {
        if (self.ring.head() & EPOCH != 0) == mute { return }
        self.ring.gate(mute);
        self.meter = None;
        self.resume.set(None);
    }

    pub(crate) fn playback(&self) { self.resume.set(None); }

    pub(crate) fn poll(&mut self) {
        let Some(meter) = &mut self.meter else { return };
        let mut pcm = Vec::new();
        if meter.cursor.read(&mut pcm, Duration::ZERO).is_err() {
            self.meter = None;
            return;
        }
        meter.block.extend(pcm);
        let mut frames = meter.block.chunks_exact(640);
        for frame in &mut frames {
            if meter.sink.unbounded_send(Heard::Level(level(frame))).is_err() {
                self.meter = None;
                return;
            }
        }
        let used = meter.block.len() - frames.remainder().len();
        meter.block.drain(..used);
    }

    pub(crate) fn listen(&mut self, language: &str, sink: Sink, watch: bool) -> Result<Box<dyn Ear>, String> {
        if let Some(why) = self.mic.lost() { return Err(why) }
        let mut start = self.ring.head();
        if let Some(previous) = self.resume.take() && !watch && previous / EPOCH == start / EPOCH {
            // Bridge a short final-to-next-listen handoff, never replay a reply.
            let rate = f64::from_bits(self.ring.rate.load(Ordering::Acquire));
            start = previous.max(start.saturating_sub((rate * 0.5) as u64));
        }
        let end = Arc::new(AtomicU64::new(u64::MAX));
        let input = self.ring.cursor(start, end.clone());
        let spoken = language.to_string();
        let listen = Listen { language: spoken.clone(), cut: Cut::call(), say: Box::new(move |fault| live::told(fault, &spoken)) };
        let ear = LocalEar::start(self.host.clone(), Box::new(input), listen, sink.clone())
            .map_err(|why| live::told(&why, language))?;
        self.meter = Some(Meter { cursor: self.ring.cursor(start, end.clone()), block: Vec::new(), sink });
        Ok(Box::new(Segment { ear, mic: self.mic.clone(), ring: self.ring.clone(), end, resume: self.resume.clone() }))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.ring.gate(true);
        self.mic.close();
    }
}

struct Segment {
    ear: LocalEar,
    mic: Rc<dyn Mic>,
    ring: Arc<Ring>,
    end: Arc<AtomicU64>,
    resume: Rc<Cell<Option<u64>>>,
}

impl Ear for Segment {
    fn voice_processing(&self) -> Option<bool> { self.mic.processing() }

    fn lost(&self) -> Option<String> { self.mic.lost() }

    fn sample_clock(&self) -> Option<Arc<super::ear::SampleClock>> { self.ear.clock().upgrade() }

    fn stop(&self) {
        let end = self.ring.head();
        if self.end.compare_exchange(u64::MAX, end, Ordering::AcqRel, Ordering::Acquire).is_ok() {
            self.resume.set(Some(end));
            self.ear.stop();
        }
    }

    fn cancel(&self) { self.ear.cancel(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::audio::Segmenter;

    #[test]
    fn wasapi_discards_delayed_packets_and_resets_the_clock_on_replacement() {
        let mut clock = PacketClock::default();
        assert!(clock.advance(600, 160, Some(100), true));
        assert!(clock.advance(760, 160, Some(100100), false));
        assert!(!clock.advance(920, 160, Some(99), false));
        assert!(!clock.advance(1100, 160, Some(200100), false));
        assert!(!clock.advance(920, 160, None, true));
        assert!(PacketClock::default().advance(0, 160, Some(200100), true));
        let ring = Ring::new();
        ring.unmuted.store(123, Ordering::Release);
        ring.packet(None, &[320; 160]);
        ring.packet(Some(122), &[320; 160]);
        assert_eq!(ring.head(), 0);
        ring.packet(Some(123), &[320; 160]);
        assert_eq!(ring.head(), 160);
    }

    #[test]
    fn mute_during_callback_discards_its_tail_and_all_muted_samples() {
        let ring = Ring::new();
        let mut old = ring.cursor(0, Arc::new(AtomicU64::new(u64::MAX)));
        ring.push(16000., [0.4; 320].into_iter());
        let mut callback = [0.6; 320].into_iter();
        ring.push(16000., std::iter::from_fn(|| {
            if callback.len() == 160 {
                ring.gate(true);
                ring.push(16000., [0.8; 320].into_iter());
                ring.gate(false);
            }
            callback.next()
        }));
        let mut pcm = Vec::new();
        assert!(old.read(&mut pcm, Duration::ZERO).is_err());
        assert_eq!(ring.head() & INDEX, 320);
        let mut fresh = ring.cursor(ring.head(), Arc::new(AtomicU64::new(u64::MAX)));
        ring.push(16000., [0.1; 16].into_iter());
        fresh.read(&mut pcm, Duration::ZERO).unwrap();
        assert_eq!(pcm, vec![3277; 16]);
    }

    #[test]
    fn overflow_rejects_the_whole_segment_and_a_fresh_cursor_recovers() {
        let ring = Ring::new();
        let end = Arc::new(AtomicU64::new(u64::MAX));
        let mut stalled = ring.cursor(0, end.clone());
        ring.push(16000., std::iter::repeat_n(0.5, CAPACITY + 1));
        let mut pcm = Vec::new();
        assert!(stalled.read(&mut pcm, Duration::ZERO).is_err());
        assert!(pcm.is_empty());
        let mut fresh = ring.cursor(ring.head(), end);
        ring.push(16000., [0.25; 320].into_iter());
        fresh.read(&mut pcm, Duration::ZERO).unwrap();
        assert_eq!(pcm.len(), 320);
    }

    #[test]
    fn two_phrases_in_one_callback_keep_the_second_onset_and_disjoint_preroll() {
        let mut vad = Segmenter::new(Cut::call());
        let mut first = vec![12; 9600];
        first.extend([750; 3200]);
        first.extend([0; 4800]);
        first.extend([24; 1600]);
        first.extend([900; 3200]);
        let pieces = vad.push_timed(&first);
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].0, 17600);
        assert_eq!(pieces[0].1.len(), 8000 + 3200 + 4800);
        let second = vad.push_timed(&[0; 4800]);
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].0, 27200);
        assert_eq!(&second[0].1[..4800], &first[17600..]);
    }

    #[cfg(unix)]
    #[test]
    fn twenty_turns_share_one_device_and_one_pcm_worker() {
        use super::super::{engine::Setup, store::Store, fake_tests::{model_bytes, model_of}};
        use crate::{atomic_file, testkit::{scratch::Scratch, slack_for}};
        use futures::channel::mpsc::unbounded;
        use std::time::Instant;

        struct Device(Rc<Cell<usize>>);
        impl Mic for Device {
            fn close(&self) { self.0.set(self.0.get() + 1); }
        }
        let scratch = Scratch::new("one-speech-call");
        let root = scratch.create();
        let script = root.join("worker.sh");
        let bytes = model_bytes(2048);
        let model = model_of(&bytes);
        let store = Store::new(root.join("store"));
        store.make_dir(&model).unwrap();
        atomic_file::write(&store.path(&model), &bytes, atomic_file::PRIVATE).unwrap();
        atomic_file::write(&script, br#"
[ "$1" = --resident-stdio-v1 ] || exit 2
echo load >> "$(dirname "$0")/loads"
echo '{"type":"ready","version":1,"audio":"pcm_s16le","rate":16000,"channels":1}'
while read -r id lang size; do
    [ "$(head -c "$size" | wc -c)" -eq "$size" ] || exit 3
    printf '{"id":%s,"text":"%s %s"}\n' "$id" "$lang" "$id"
done
"#, atomic_file::PRIVATE).unwrap();
        let mut setup = Setup::standing_in(&script, model, store, root.join("work"));
        setup.resident();
        let host = Arc::new(Host::new(setup));
        let closed = Rc::new(Cell::new(0));
        let mut opens = 0;
        let mut session = Session::open(host, |_| {
            opens += 1;
            Ok(Box::new(Device(closed.clone())))
        }).unwrap();
        for index in 1..=20 {
            let language = if index % 3 == 2 { "en" } else { "ru" };
            let (sink, mut rx) = unbounded();
            let ear = session.listen(language, sink, false).unwrap();
            session.ring.push(16000., [0.05; 3200].into_iter().chain([0.; 4800]));
            session.poll();
            ear.stop();
            let mut finals = Vec::new();
            let deadline = Instant::now() + slack_for(Duration::from_secs(5));
            while finals.is_empty() {
                while let Ok(event) = rx.try_recv() {
                    match event {
                        Heard::Said(words) => finals.push(words),
                        Heard::Failed(why) => panic!("{why}"),
                        _ => {}
                    }
                }
                assert!(Instant::now() < deadline);
                std::thread::yield_now();
            }
            assert_eq!(finals, [format!("{language} {index}")]);
            assert_eq!(closed.get(), 0);
        }
        drop(session);
        assert_eq!((opens, closed.get()), (1, 1));
        assert_eq!(std::fs::read_to_string(root.join("loads")).unwrap().lines().count(), 1);
        assert!(!root.join("work").exists());
    }
}
