//! A picture that is drawn in a box is read, decoded and shrunk to the size of the box in one step in the background, a few at a time.
//!
//! GPUI decodes a whole file as soon as it is asked for it, on as many threads as the machine has, and the cache shrank the decoded picture later, behind the decoding of every picture that had been asked for
//! before it. A Thread that is read fast (a hand on the scroll bar, four hundred screenshots) asked for hundreds of pictures a second, and every one of them was held whole (20 MB for a Retina screenshot, 48 MB for
//! a photograph of twelve megapixels, and the same again once a frame had painted it) until its turn to be shrunk came, behind the decoding of the others. What was held was the sum of what had been asked for, not
//! of what could be shown.
//!
//! Here a picture of a kind that GPUI decodes as one frame (PNG and JPEG) that is drawn in a box is not given to GPUI: it is read by `read_small`, which decodes it and, where its header says that it is worth
//! shrinking for its box (`shrunk_size_of`), shrinks it as soon as it has been decoded; the picture of the whole file is gone when that is over, never drawn, never given to the graphics card and never copied. No more than
//! `most_reads` of them run at once and no more than `READ_BUDGET` bytes of pictures are being decoded at once, and the next to begin is the one that a frame drew last, if a frame drew it lately: what a reader has
//! gone past for long while it waited is not decoded at all, and the rows that a list lays out round its box are read before he comes to them. A row that comes into view waits for the decode of its picture and then
//! for its shrink, and the shrink is the part that cores which the reads leave idle can share: a big picture is shrunk by up to `MOST_STRIPES` threads (`Helpers`), in the very bytes, and never by more threads than
//! all the reads may use together. A file that the reading does not take (another kind of picture, one that cannot be decoded here) is loaded by GPUI as it always was, and says its own error.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use gpui_kit::RenderImage;
use image::{DynamicImage, Frame, ImageDecoder as _, ImageFormat, RgbaImage};

use super::lean::{self, Layout};

/// How many reads run at once at the most, on a machine that has cores to give them. A list that is moved fast asks for pictures faster than three reads can make them, so that the picture of a row came after the
/// row had gone by (the load of GPUI, which held every picture whole, ran as many decodes as there were cores); what the reads hold is still bound by `READ_BUDGET`.
pub(super) const MOST_READS: usize = 6;

/// How many reads run at once at the fewest, on a machine with few cores: the reads must not take the cores that the window is drawn with.
pub(super) const FEWEST_READS: usize = 3;

/// How many reads may run at once on a machine of `cores` cores: all but two of them, which the window and the rest of the program keep, and between `FEWEST_READS` and `MOST_READS`.
pub(super) fn reads_for(cores: usize) -> usize {
    cores.saturating_sub(2).clamp(FEWEST_READS, MOST_READS)
}

/// How many reads run at once on this machine (`reads_for` its cores).
pub(super) fn most_reads() -> usize {
    static MOST: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *MOST.get_or_init(|| reads_for(std::thread::available_parallelism().map_or(1, |cores| cores.get())))
}

/// How many bytes of decoded pictures the reads that run at once may come to between them (`cost_of`): one read that costs more than that runs alone.
pub(super) const READ_BUDGET: usize = 160 << 20;

/// How long a read may run before it is taken for one that will not end (a file on a disk that stopped answering after its header was looked at): it no longer keeps another read from beginning.
pub(super) const LOST_AFTER: Duration = Duration::from_secs(30);

/// What a read of a picture of `size` holds while it runs: the pixels as they are decoded, which is the most of what it makes.
pub(super) fn cost_of(size: (u32, u32)) -> usize {
    (size.0 as usize).saturating_mul(size.1 as usize).saturating_mul(4)
}

/// Whether a read that costs `cost` may begin while the reads that cost `running` are running: the first one always may, and the others while there are not `most_reads` and the pictures that they and this one decode
/// together are within the `READ_BUDGET`.
pub(super) fn may_begin(running: &[usize], cost: usize) -> bool {
    may_begin_with(most_reads(), running, cost)
}

/// `may_begin` where `most` reads may run at once.
pub(super) fn may_begin_with(most: usize, running: &[usize], cost: usize) -> bool {
    running.is_empty() || (running.len() < most && running.iter().fold(cost, |sum, held| sum.saturating_add(*held)) <= READ_BUDGET)
}

/// Which of the pictures that wait to be read begins next: the one that was drawn last, of those that are wanted. `waiting` is one entry for each picture, the one drawn longest ago first, and says whether it is
/// waiting for its read and whether it is still wanted (`Pictures::is_wanted`). None where none is.
pub(super) fn next_to_begin(waiting: &[(bool, bool)]) -> Option<usize> {
    waiting.iter().rposition(|&(waits, wanted)| waits && wanted)
}

/// How many threads shrink one picture at the most, the read's own and those that it takes beside it (`Helpers`). The shrink of a Retina screenshot takes about two thirds as long as its decode, which is the work of
/// one thread, and the row that waits for the picture waits for both.
pub(super) const MOST_STRIPES: usize = 4;

/// How many pixels each thread of a shrink has at the least: a thread is not worth its start and its wait for a shrink of a millisecond or two.
const PIXELS_PER_STRIPE: usize = 1 << 20;

/// How many threads beside its own a shrink of a picture of `size` would like to have: a thread for each megapixel that it has (`PIXELS_PER_STRIPE`), its own among them, so none for a picture of less than two
/// megapixels, and no more than `MOST_STRIPES` threads all together.
pub(super) fn helpers_wanted(size: (u32, u32)) -> usize {
    let stripes = (size.0 as usize).saturating_mul(size.1 as usize) / PIXELS_PER_STRIPE;
    stripes.clamp(1, MOST_STRIPES) - 1
}

/// How many threads all the reads may use together on a machine of `cores` cores: all but two of them, which the window and the rest of the program keep, and no more than `MOST_READS`.
fn threads_for(cores: usize) -> usize {
    cores.saturating_sub(2).min(MOST_READS)
}

/// How many threads all the reads may use together on this machine (`threads_for` its cores).
fn most_threads() -> usize {
    static MOST: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *MOST.get_or_init(|| threads_for(std::thread::available_parallelism().map_or(1, |cores| cores.get())))
}

/// How many threads are at work for the reads now: each read that runs is one (`Busy`), and each thread that a shrink has taken beside its own is one more (`Helpers`).
static BUSY: AtomicUsize = AtomicUsize::new(0);

/// How many of the `want` threads that a shrink would like beside its own it may have, where `busy` threads are at work and all the reads may use `most`: those that are idle, and no more than it wants. A thread is
/// never taken from a read that runs: where the reads are as many as they may be (a Thread that is read fast), every shrink is its own read's, as it was, and what the reads use never comes to more than `most`.
pub(super) fn helpers_free(most: usize, busy: usize, want: usize) -> usize {
    most.saturating_sub(busy).min(want)
}

/// A read that runs, counted in `BUSY` for as long as it lives.
struct Busy;

impl Busy {
    fn begin() -> Busy {
        BUSY.fetch_add(1, Ordering::AcqRel);
        Busy
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        BUSY.fetch_sub(1, Ordering::AcqRel);
    }
}

/// The threads that a shrink has taken beside its own, counted in `BUSY` for as long as they are held.
struct Helpers(usize);

impl Helpers {
    /// Takes up to `want` of the threads that the reads leave idle, and none where they leave none.
    fn take(want: usize) -> Helpers {
        let most = most_threads();
        let taken = BUSY.fetch_update(Ordering::AcqRel, Ordering::Acquire, |busy| {
            let free = helpers_free(most, busy, want);
            (free > 0).then_some(busy + free)
        });
        Helpers(taken.map_or(0, |busy| helpers_free(most, busy, want)))
    }
}

impl Drop for Helpers {
    fn drop(&mut self) {
        if self.0 > 0 {
            BUSY.fetch_sub(self.0, Ordering::AcqRel);
        }
    }
}

/// The kinds of picture that GPUI decodes as one frame, one pixel after another, and that are read in one step.
fn is_read_whole(format: ImageFormat) -> bool {
    matches!(format, ImageFormat::Png | ImageFormat::Jpeg)
}

/// What the file at `path` is before any pixel is decoded: whether its header says more than is decoded (`file_is_too_big`), and its size where it is a kind of picture that is read in one step.
pub(super) struct Look {
    pub refused: bool,
    pub size: Option<(u32, u32)>,
}

/// The size that the header of the file says, for a kind of picture that is read in one step (`is_read_whole`). A file that is no plain file of a size that is drawn is not opened (a pipe is not: its open waits
/// for a writer that may never come). A reader that panics on a header is one that the decoder panics on: that picture is none that is read in one step.
fn size_of_header(path: &Path) -> Option<(u32, u32)> {
    if !std::fs::metadata(path).is_ok_and(|meta| super::is_drawn_from(&meta)) {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    crate::window_log::catch_quietly(std::panic::AssertUnwindSafe(move || {
        let reader = image::ImageReader::new(std::io::BufReader::new(file)).with_guessed_format().ok()?;
        reader.format().filter(|format| is_read_whole(*format))?;
        reader.into_dimensions().ok()
    }))
    .ok()
    .flatten()
}

/// What is asked of the header of the file at `path`, on a thread of the disk's own and waited for a blink (`stuck_disk`), as `is_refused` asks it: a file on a disk that does not answer is let be, and GPUI loads it on a
/// thread of its own. The size is asked only when `fitted`: a picture that is drawn whole is never read in one step.
pub(super) fn looked_at(path: &Path, fitted: bool) -> Look {
    let asked = path.to_path_buf();
    crate::stuck_disk::looked_in("picture", path, move || {
        let refused = super::file_is_too_big(&asked);
        (refused, if refused || !fitted { None } else { size_of_header(&asked) })
    })
    .map_or(Look { refused: false, size: None }, |(refused, size)| Look { refused, size })
}

#[cfg(test)]
thread_local! {
    /// Whether the reads that are asked for on this thread are left to GPUI, as they were before the reads in one step, so that a test can measure the two. The window's tests run their background work on their own
    /// thread, so the word is the thread's and no other test hears it.
    static AS_IT_WAS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// For the tests that measure what a Thread holds: the pictures are loaded by GPUI and shrunk after on a copy, and not read in one step.
#[cfg(test)]
pub(super) fn as_it_was(on: bool) {
    AS_IT_WAS.with(|slot| slot.set(on));
}

/// Whether the test of this thread has asked for the pictures as they were held before the reads in one step (`as_it_was`).
#[cfg(test)]
pub(super) fn is_as_it_was() -> bool {
    AS_IT_WAS.with(std::cell::Cell::get)
}

/// What a read of a picture of `size` drawn in `room` costs while it runs, or none where it is not read in one step: it is a kind that is not, or it is drawn whole (no `room`). A picture that is not worth
/// shrinking for its box is read too, and held at the size of its file: what is bounded is how many are decoded at once and which, and not only how large they are.
pub(super) fn read_cost(size: Option<(u32, u32)>, room: Option<(u32, u32)>) -> Option<usize> {
    #[cfg(test)]
    if is_as_it_was() {
        return None;
    }
    let (size, _) = size.zip(room)?;
    Some(cost_of(size))
}

/// The picture in the file at `path` at the size that a box of `room` pixels shows it at, made by reading the file, decoding it as GPUI decodes a file of its kind (the orientation that it says, the colours of every
/// kind of picture as four bytes) and shrinking it as it is (`lean::shrunk_across`): the very pixels that GPUI's load and the shrink that followed it made. A picture that is not worth shrinking for its box (`shrunk_size_of`)
/// is made at the size of its file, in the very pixels that GPUI's load made. None where it cannot be read, is not a kind that is read in one step or cannot be decoded: the picture is loaded by GPUI, which says what is
/// the matter with it.
pub(super) fn read_small(path: &Path, room: (u32, u32)) -> Option<RenderImage> {
    let _busy = Busy::begin();
    if !std::fs::metadata(path).is_ok_and(|meta| super::is_drawn_from(&meta)) {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let format = image::guess_format(&bytes).ok().filter(|format| is_read_whole(*format))?;
    crate::window_log::catch_quietly(std::panic::AssertUnwindSafe(move || decode_and_shrink(bytes, format, room))).ok().flatten()
}

/// `read_small` for the bytes of a file: the file is let go as soon as it is decoded, and the picture as soon as it is shrunk.
fn decode_and_shrink(bytes: Vec<u8>, format: ImageFormat, room: (u32, u32)) -> Option<RenderImage> {
    let mut decoder = image::ImageReader::with_format(std::io::Cursor::new(&bytes[..]), format).into_decoder().ok()?;
    let orientation = decoder.orientation().ok()?;
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    drop(bytes);
    picture.apply_orientation(orientation);
    let size = (picture.width(), picture.height());
    let to = super::shrunk_size_of(size, room).unwrap_or(size);
    // A big picture is shrunk by the threads that the reads leave idle as well as this one, and the row that waits for it waits less: the bytes are the same.
    let helpers = Helpers::take(if to == size { 0 } else { helpers_wanted(size) });
    let stripes = 1 + helpers.0;
    let small = match picture {
        DynamicImage::ImageRgba8(rgba) => lean::shrunk_across(rgba.as_raw(), Layout::Rgba, size, to, stripes),
        DynamicImage::ImageRgb8(rgb) => lean::shrunk_across(rgb.as_raw(), Layout::Rgb, size, to, stripes),
        other => {
            let rgba = other.into_rgba8();
            lean::shrunk_across(rgba.as_raw(), Layout::Rgba, size, to, stripes)
        }
    };
    drop(helpers);
    Some(RenderImage::new(vec![Frame::new(RgbaImage::from_raw(to.0, to.1, small?)?)]))
}
