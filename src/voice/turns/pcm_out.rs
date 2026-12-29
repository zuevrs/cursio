//! One reply on the Mac. Chunks go directly from memory to the default output device.
//! The queue owns the audio buffers. The callback only hands a buffer back for reuse.
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::Arc;
use std::ffi::c_void;
use std::ptr::{self, null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

const BLOCK: usize = 12_288;
const LIMIT: usize = 256;
const GRACE: Duration = Duration::from_secs(2);

// Producers can continue scheduling buffers on a route whose clock has
// stopped. A later enqueue is never evidence of playback progress.
#[derive(Default)]
struct Progress(Cell<Option<(Option<f64>, Instant)>>);

impl Progress {
    fn expired(&self, sample: Option<f64>, now: Instant) -> bool {
        if let Some((last, since)) = self.0.get() {
            if sample.is_none() || sample <= last { return now.duration_since(since) >= GRACE }
        }
        self.0.set(Some((sample, now)));
        false
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum QueueState {
    Quiet,
    Pending,
    Lost,
}

/// A reply's rendered mono samples. A caller can retain this across synchronous disposal.
#[derive(Clone, Default)]
pub(super) struct PlaybackPosition(Arc<AtomicU64>);

impl PlaybackPosition {
    pub(super) fn samples(&self) -> u64 {
        self.0.load(Ordering::Acquire)
    }
}

#[derive(Default)]
struct RenderClock {
    position: PlaybackPosition,
    // Queue time can advance between packets during an underrun. Count only PCM spans.
    spans: VecDeque<(f64, u64)>,
}

impl RenderClock {
    fn enqueue(&mut self, start: f64, samples: u64) {
        if let Some((at, len)) = self.spans.back_mut()
            && *at + *len as f64 == start
        {
            *len += samples;
        } else {
            self.spans.push_back((start, samples));
        }
    }

    fn observe(&mut self, now: f64) {
        let mut rendered = self.position.samples();
        while let Some((start, len)) = self.spans.front_mut() {
            let count = ((now - *start) as u64).min(*len);
            rendered += count;
            if count < *len {
                *start += count as f64;
                *len -= count;
                break;
            }
            self.spans.pop_front();
        }
        self.position.0.store(rendered, Ordering::Release);
    }
}

pub(super) struct Output {
    rate: u32,
    queue: Queue,
    buffers: Vec<*mut Buffer>,
    free: Box<[AtomicBool]>,
    low: Option<u8>,
    end_sample: Option<f64>,
    expected: Option<Instant>,
    progress: Progress,
    clock: RefCell<RenderClock>,
    drained_since: Cell<Option<Instant>>,
    state: Cell<QueueState>,
}

/// The transport thread owns this queue until the last rendered sample or a cut.
#[derive(Default)]
pub(super) struct Reply(Option<Output>);

impl super::realtime::Playback for Reply {
    fn play(&mut self, pcm: &[u8]) -> bool {
        if self.0.is_none() { self.0 = Output::at_rate(24_000); }
        self.0.as_mut().is_some_and(|out| out.push(pcm))
    }

    fn drained(&self) -> Option<bool> {
        let Some(out) = self.0.as_ref() else { return Some(false) };
        if out.busy() { return Some(false) }
        (!out.failed()).then_some(true)
    }
}

impl Output {
    pub(super) fn at_rate(rate: u32) -> Option<Self> {
        if !(8_000..=48_000).contains(&rate) { return None; }
        let format = Format {
            rate: rate as f64,
            id: u32::from_be_bytes(*b"lpcm"),
            flags: (1 << 2) | (1 << 3), // Signed integer, packed, little endian.
            packet_bytes: 2, packet_frames: 1, frame_bytes: 2, channels: 1, bits: 16, reserved: 0,
        };
        let mut queue = null_mut();
        // Null run loop asks AudioToolbox to use its own thread, independent of the window.
        let status = unsafe { AudioQueueNewOutput(&format, returned, null_mut(), null(), null(), 0, &mut queue) };
        if status != 0 || queue.is_null() {
            return None;
        }
        let free = (0..LIMIT).map(|_| AtomicBool::new(true)).collect();
        Some(Self { rate, queue, buffers: Vec::new(), free, clock: RefCell::default(), low: None, end_sample: None, expected: None,
            drained_since: Cell::new(None), progress: Progress::default(), state: Cell::new(QueueState::Quiet) })
    }

    fn take(&mut self) -> Option<*mut Buffer> {
        let slot = self.free.iter().position(|f| f.load(Ordering::Acquire))?;
        if slot == self.buffers.len() {
            let mut buffer = null_mut();
            // The address in user_data stays fixed until synchronous disposal in Drop.
            unsafe {
                if AudioQueueAllocateBuffer(self.queue, BLOCK as u32, &mut buffer) != 0 || buffer.is_null() {
                    return None;
                }
                (*buffer).user_data = ptr::from_ref(&self.free[slot]);
            }
            self.buffers.push(buffer);
        }
        self.free[slot].store(false, Ordering::Relaxed);
        Some(self.buffers[slot])
    }

    /// HTTP blocks fit one slot. Keep a small playback lead even on a fast connection.
    pub(super) fn has_room(&self) -> bool {
        self.free[..self.buffers.len()].iter().filter(|slot| !slot.load(Ordering::Acquire)).count() < 8
    }

    /// The caller drops this reply on any failure, including when a producer outruns the pool.
    pub(super) fn push(&mut self, pcm: &[u8]) -> bool {
        if self.state.get() == QueueState::Lost { return false }
        let mut low = self.low.take();
        let ok = frames(&mut low, pcm, |first, rest| {
            let Some(buffer) = self.take() else { return false };
            let size = usize::from(first.is_some()) + rest.len();
            let mut stamp = Stamp::default();
            // The callback has returned this buffer or it is new. The queue reads it only after
            // enqueue, and frames supplies at most BLOCK bytes, always in whole mono frames.
            unsafe {
                let data = (*buffer).data;
                if let Some(byte) = first {
                    data.write(byte);
                }
                ptr::copy_nonoverlapping(rest.as_ptr(), data.add(size - rest.len()), rest.len());
                (*buffer).size = size as u32;
                if AudioQueueEnqueueBufferWithParameters(self.queue, buffer, 0, null(), 0, 0, 0, null(), null(), &mut stamp) != 0 {
                    return false;
                }
                if self.expected.is_none() && AudioQueueStart(self.queue, null()) != 0 {
                    return false;
                }
            }
            let samples = (size / 2) as f64;
            self.end_sample = stamp.sample().map(|start| {
                self.clock.get_mut().enqueue(start, (size / 2) as u64);
                start + samples
            });
            let now = Instant::now();
            self.drained_since.set(None);
            self.state.set(QueueState::Pending);
            self.expected = Some(self.expected.unwrap_or(now).max(now) + Duration::from_secs_f64(samples / self.rate as f64));
            true
        });
        self.low = low;
        ok
    }

    pub(super) fn stop_with_progress(self) -> Option<(u64, u32)> {
        let position = self.playback_position();
        let rate = self.rate;
        drop(self);
        Some((position.samples(), rate))
    }

    /// Keep this handle when interrupting a reply. Drop takes the final reading.
    pub(super) fn playback_position(&self) -> PlaybackPosition {
        self.clock.borrow().position.clone()
    }

    // Poll even while the producer is open. An empty queue between
    // packets or the first half of a split frame has no outstanding work.
    pub(super) fn stalled(&self) -> bool {
        self.busy();
        self.state.get() == QueueState::Lost
    }

    pub(super) fn busy(&self) -> bool {
        if self.state.get() != QueueState::Pending { return false }
        let Some(expected) = self.expected else { return false };
        let returned = self.free[..self.buffers.len()].iter().all(|f| f.load(Ordering::Acquire));
        let mut stamp = Stamp::default();
        let mut discontinuity = 0;
        // SAFETY: the queue is live and both output pointers refer to writable storage.
        let status = unsafe { AudioQueueGetCurrentTime(self.queue, null(), &mut stamp, &mut discontinuity) };
        if discontinuity != 0 {
            self.state.set(QueueState::Lost);
            return false
        }
        let sample = (status == 0).then(|| stamp.sample()).flatten();
        if let Some(now) = sample {
            self.clock.borrow_mut().observe(now);
        }
        let position = sample.zip(self.end_sample).map(|(now, end)| now >= end);
        let now = Instant::now();
        let expired = now >= expected + GRACE || self.progress.expired(sample, now);
        match drain(returned, position, expired) {
            None => true,
            Some(delivered) => {
                // A returned buffer and the render clock describe the queue.
                // Keep the device alive through the final output interval.
                if delivered {
                    let end = self.drained_since.get().unwrap_or(now);
                    self.drained_since.set(Some(end));
                    if now.duration_since(end) < Duration::from_millis(120) { return true }
                }
                self.progress.0.set(None);
                self.state.set(if delivered { QueueState::Quiet } else { QueueState::Lost });
                false
            }
        }
    }

    /// Check only once the producer has ended and the queue is quiet.
    pub(super) fn failed(&self) -> bool {
        self.state.get() == QueueState::Lost || self.low.is_some() || self.expected.is_none()
    }
}

// Buffer reuse can precede audible playback. A deadline releases the turn but cannot confirm delivery.
fn drain(returned: bool, at_end: Option<bool>, expired: bool) -> Option<bool> {
    if returned && at_end == Some(true) { return Some(true); }
    expired.then_some(false)
}

impl Drop for Output {
    fn drop(&mut self) {
        // Read the render cursor before disposal invalidates it, even between polls.
        self.busy();
        // Synchronous disposal interrupts playback, frees every buffer and joins the callbacks.
        // If disposal itself fails, don't free memory a callback could still reference.
        if unsafe { AudioQueueDispose(self.queue, 1) } != 0 {
            Box::leak(std::mem::take(&mut self.free));
        }
    }
}

unsafe extern "C" fn returned(_: *mut c_void, _: Queue, buffer: *mut Buffer) {
    // One stable atomic per buffer, installed before that buffer can be returned.
    if let Some(slot) = unsafe { (*buffer).user_data.as_ref() } {
        slot.store(true, Ordering::Release);
    }
}

/// A network boundary may fall between the low and high byte of a sample.
fn frames(low: &mut Option<u8>, mut bytes: &[u8], mut emit: impl FnMut(Option<u8>, &[u8]) -> bool) -> bool {
    while !bytes.is_empty() {
        let prefix = usize::from(low.is_some());
        if bytes.len() == 1 && prefix == 0 {
            *low = Some(bytes[0]);
            break;
        }
        let n = bytes.len().min(BLOCK - prefix);
        let (part, rest) = bytes.split_at(n - ((n + prefix) % 2));
        if !emit(low.take(), part) {
            return false;
        }
        bytes = rest;
    }
    true
}

// AudioToolbox/AudioQueue.h and CoreAudioTypes/CoreAudioBaseTypes.h.
type Queue = *mut c_void;

#[repr(C)]
struct Format {
    rate: f64, id: u32, flags: u32, packet_bytes: u32, packet_frames: u32,
    frame_bytes: u32, channels: u32, bits: u32, reserved: u32,
}

#[repr(C)]
struct Buffer {
    capacity: u32, data: *mut u8, size: u32, user_data: *const AtomicBool,
    packet_capacity: u32, packets: *mut c_void, packet_count: u32,
}

#[repr(C)]
#[derive(Default)]
struct Stamp {
    sample_time: f64, host_time: u64, rate_scalar: f64, word_clock: u64, smpte: [u32; 6], flags: u32, reserved: u32,
}

impl Stamp {
    fn sample(&self) -> Option<f64> {
        (self.flags & 1 != 0 && self.sample_time.is_finite()).then_some(self.sample_time)
    }
}

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioQueueNewOutput(format: *const Format, callback: unsafe extern "C" fn(*mut c_void, Queue, *mut Buffer),
                           user: *mut c_void, run_loop: *const c_void, mode: *const c_void, flags: u32, out: *mut Queue) -> i32;
    #[link_name = "AudioQueueAllocateBuffer"]
    fn allocate_buffer(queue: Queue, bytes: u32, out: *mut *mut c_void) -> i32;
    fn AudioQueueEnqueueBufferWithParameters(queue: Queue, buffer: *mut Buffer, packets: u32, descriptions: *const c_void,
                                           trim_start: u32, trim_end: u32, count: u32, events: *const c_void,
                                           start: *const Stamp, actual: *mut Stamp) -> i32;
    fn AudioQueueStart(queue: Queue, start: *const c_void) -> i32;
    fn AudioQueueGetCurrentTime(queue: Queue, timeline: *const c_void, now: *mut Stamp, discontinuity: *mut u8) -> i32;
    fn AudioQueueDispose(queue: Queue, immediate: u8) -> i32;
}

#[allow(non_snake_case)]
unsafe fn AudioQueueAllocateBuffer(queue: Queue, bytes: u32, out: &mut *mut Buffer) -> i32 {
    // AudioToolbox writes one queue-owned buffer pointer into the output slot.
    unsafe { allocate_buffer(queue, bytes, ptr::from_mut(out).cast()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rendered_prefix_survives_flush_without_queue_gaps_or_pending_audio() {
        let mut clock = RenderClock::default();
        let position = clock.position.clone();
        clock.enqueue(100.0, 100);
        clock.enqueue(200.0, 60);
        clock.enqueue(500.0, 100);
        clock.observe(121.9);
        assert_eq!(position.samples(), 21);
        clock.observe(110.0);
        assert_eq!(position.samples(), 21);
        clock.observe(490.0);
        assert_eq!(position.samples(), 160);
        clock.observe(525.0);
        drop(clock);
        assert_eq!(position.samples(), 185);
    }

    #[test]
    fn only_whole_samples_reach_the_queue_across_arbitrary_boundaries() {
        let data = (0..(2 * BLOCK + 4)).map(|n| n as u8).collect::<Vec<_>>();
        let mut low = None;
        let mut got = Vec::new();
        for slice in [&data[..1], &[], &data[1..BLOCK + 2], &data[BLOCK + 2..data.len() - 1], &data[data.len() - 1..]] {
            assert!(frames(&mut low, slice, |first, rest| {
                let before = got.len();
                got.extend(first);
                got.extend_from_slice(rest);
                assert!((2..=BLOCK).contains(&(got.len() - before)));
                assert_eq!(got.len() % 2, 0);
                true
            }));
        }
        assert_eq!(got, data);
        assert!(low.is_none());
    }

    #[test]
    fn a_rejected_buffer_stops_the_rest_of_the_packet() {
        let mut count = 0;
        assert!(!frames(&mut None, &vec![0; BLOCK * 3], |_, _| {
            count += 1;
            count < 2
        }));
        assert_eq!(count, 2);
    }
}

#[cfg(test)]
mod final_audio;
