//! The lines of a plugin's output that stand waiting for the supervisor (b4903). The reader of a plugin's output put every line on the supervisor's queue as it came, and nothing bounded that queue: a
//! plugin that wrote faster than the host read left two million lines there (485 MiB), and the host did not answer a request for 21 s. A reader now waits for room when `MAX_WAITING_LINES` lines
//! (or `MAX_WAITING_BYTES` bytes) are waiting for the supervisor and goes on when it has taken some, so that the plugin is stopped by the pipe it writes to, as a program is that writes to a
//! slow reader, and the host holds a few megabytes of a plugin's output however much it writes.

use std::io::BufRead;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

/// The most lines of one plugin's output that wait for the supervisor at once. A plugin that speaks at its own pace has a few waiting at the most.
pub const MAX_WAITING_LINES: usize = 1024;

/// The most bytes of one plugin's output that wait for the supervisor at once: a line may be 256 KiB, and a thousand of them are a quarter of a GiB. A line that is more than this by itself is let
/// through when nothing else waits.
pub const MAX_WAITING_BYTES: usize = 8 * 1024 * 1024;

/// How long a reader that has no room looks again for some. The supervisor takes a line in microseconds, so the look is short, and a reader that waits at all costs the host nothing while it does.
const LOOK: Duration = Duration::from_millis(2);

/// What one plugin's reader has put on the supervisor's queue and the supervisor has not taken yet, with the word that the plugin is gone.
pub struct Waiting {
    lines: AtomicUsize,
    bytes: AtomicUsize,
    closed: AtomicBool,
    most_lines: usize,
    most_bytes: usize,
}

impl Default for Waiting {
    fn default() -> Self {
        Self::within(MAX_WAITING_LINES, MAX_WAITING_BYTES)
    }
}

impl Waiting {
    /// With bounds of the caller's own (a test that cannot wait for a thousand lines).
    pub fn within(most_lines: usize, most_bytes: usize) -> Self {
        Self { lines: AtomicUsize::new(0), bytes: AtomicUsize::new(0), closed: AtomicBool::new(false), most_lines, most_bytes }
    }

    /// The reader's turn, with a line of `size` bytes in hand: waits while the lines that are waiting are as many as may wait (or the bytes are, and some line is waiting), counts the line in and
    /// says true; says false, and counts nothing, when the plugin is gone and nothing more is to be read. There is one reader to a plugin, so what it saw to be room is room when it counts the line in.
    pub fn admit(&self, size: usize) -> bool {
        loop {
            if self.closed.load(Ordering::Acquire) {
                return false;
            }
            if self.has_room(size) {
                break;
            }
            std::thread::sleep(LOOK);
        }
        self.lines.fetch_add(1, Ordering::AcqRel);
        self.bytes.fetch_add(size, Ordering::AcqRel);
        #[cfg(test)]
        most_seen::note(self.lines.load(Ordering::Acquire));
        true
    }

    /// Whether a line of `size` bytes may be put on the queue now: fewer lines wait than may, and the bytes that wait with this one are no more than may, unless nothing waits (a line is let through that is
    /// more than the bytes by itself, or the plugin that writes one would never be heard).
    pub fn has_room(&self, size: usize) -> bool {
        let (lines, bytes) = (self.lines.load(Ordering::Acquire), self.bytes.load(Ordering::Acquire));
        lines < self.most_lines && (lines == 0 || bytes.saturating_add(size) <= self.most_bytes)
    }

    /// The supervisor has taken a line of `size` bytes off its queue.
    pub fn taken(&self, size: usize) {
        take_off(&self.lines, 1);
        take_off(&self.bytes, size);
    }

    /// The plugin is gone (killed, replaced, or the host is ending): a reader that waits for room stops waiting and ends.
    pub fn close(&self) {
        self.closed.store(true, Ordering::Release);
    }

    /// The lines that wait now.
    #[cfg(test)]
    pub fn lines(&self) -> usize {
        self.lines.load(Ordering::Acquire)
    }
}

/// Takes `by` off a count that other threads add to and take from, never below nothing.
fn take_off(count: &AtomicUsize, by: usize) {
    let mut seen = count.load(Ordering::Acquire);
    loop {
        match count.compare_exchange_weak(seen, seen.saturating_sub(by), Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return,
            Err(now) => seen = now,
        }
    }
}

/// Reads the lines of a plugin's output, a line at a time and none longer than `max_line` bytes, and hands each to `send` once there is room for it. True when the output ended (the plugin closed it, or
/// what was read was no text any more), which the supervisor is told; false when the reader was told to stop (the plugin is gone) or `send` has nowhere to put a line (the supervisor has ended).
pub fn pump<R: BufRead>(reader: &mut R, max_line: usize, room: &Waiting, mut send: impl FnMut(String) -> bool) -> bool {
    while let Ok(Some(line)) = super::read_bounded_line(reader, max_line) {
        if !room.admit(line.len()) || !send(line) {
            return false;
        }
    }
    true
}

/// The supervisor's hold on a plugin's `Waiting`: the plugin's reader is told that it is gone when the hold is let go of, whichever way the process came to be forgotten (killed, replaced by a start,
/// failed, or the host ending), so that no reader waits for room that nothing will make.
pub struct Gate(pub std::sync::Arc<Waiting>);

impl Drop for Gate {
    fn drop(&mut self) {
        self.0.close();
    }
}

/// The most lines that ever waited together in this test binary, for a test that runs a real stand-in plugin through the real reader and asks that the bound held.
#[cfg(test)]
pub mod most_seen {
    use std::sync::atomic::{AtomicUsize, Ordering};

    static MOST: AtomicUsize = AtomicUsize::new(0);

    pub fn note(lines: usize) {
        MOST.fetch_max(lines, Ordering::AcqRel);
    }

    // Only the test of a plugin that floods the host reads it, and that one is a shell script (`cfg(unix)`).
    #[cfg(unix)]
    pub fn most() -> usize {
        MOST.load(Ordering::Acquire)
    }
}
