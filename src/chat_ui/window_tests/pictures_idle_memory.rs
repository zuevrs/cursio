//! What a Thread of screenshots holds in memory once the reader has scrolled up through it and the window is at rest: a measure to read, made on request.
//!
//! The Thread is forty turns, each with a Retina screenshot (2,880 by 1,800 pixels, 20.7 MB decoded, as much again as a texture on the card) sent with the question. The reader goes up through all of it by a
//! trackpad's hand, then lets it be. The numbers are printed and not asserted: the pictures that the cache holds and which turns they are of, the bytes that its bound counts for them (pixels and
//! texture), the bytes that this thread holds, and the resident size of the program, which is what a person sees. A test window has no graphics card, so the texture is the cache's own count
//! (`COPIES`), and what the program holds is the pixels.
//!
//! Each test is a measure (`testkit::measure`): in an ordinary run it says `SKIPPED` and ends at once, and with `CURSIO_MEASURE_SCREENSHOTS=1` it makes its work in a program of its own, so that the
//! program holds only what that test made it hold, and says the numbers. Two of them are the Thread as it is, at two paces of the hand; the other two are the same with the cache that knows nothing of the
//! Thread, which is how a Thread held its pictures before it told the cache where its frames begin.

use super::scroll_scan::{Opened, Scene, Wheel, done, said};
use super::*;
use crate::picture_cache::held_figures;
use crate::testkit::alloc::held_now;
#[cfg(unix)]
use crate::testkit::measure;

/// Where the measuring kit is not built (it starts programs in the way of Unix, so `testkit.rs` has it for a Unix only) a measure of this file is its line that says it is skipped and the end of its test, as it is
/// in an ordinary run that does not ask for it. The file is built on every system all the same: `pictures_far.rs` uses its helpers.
#[cfg(not(unix))]
mod measure {
    pub fn alone(asked: &str, _within: std::time::Duration) -> bool {
        eprintln!("SKIPPED: {} is a measurement that only a Unix program makes: {asked} asks for nothing here", std::thread::current().name().unwrap_or("this test"));
        false
    }
}

/// The variable that asks for the measures of this file.
const ASKED: &str = "CURSIO_MEASURE_SCREENSHOTS";

/// How long the program of one measure is given on a quiet machine: it takes a few seconds.
const WITHIN: Duration = Duration::from_secs(120);

/// A Retina screen of 1,440 by 900 points, in pixels.
const SIDE: (u32, u32) = (2880, 1800);

/// The turns of the Thread, a screenshot in each.
const TURNS: usize = 40;

/// The box of the Thread's pane, in points: what a window of a person's gives it, with the list taking most of it.
const PANE: (f32, f32) = (860.0, 760.0);

/// A smaller screen, 960 by 600 pixels (2.3 MB decoded), for the tests that say what is let go of, where what a picture weighs is no matter.
pub(super) const SMALL: (u32, u32) = (960, 600);

/// The Retina screenshots of the measure: `count` of them (`screenshots_in`), in a folder that goes when the thread of the test ends.
pub(super) fn screenshots(count: usize) -> Vec<PathBuf> {
    screenshots_in(crate::testkit::scratch::dir("screenshot-retention"), SIDE, count)
}

/// A generated picture of a screen of `side` pixels (flat blocks over a gradient: it is a PNG of a few hundred KB at Retina size, as a real screenshot is, and 20.7 MB when decoded), and `count` files
/// that are copies of it under other names, in `folder`: the cache holds a picture by its path, so each is an entry of its own.
pub(super) fn screenshots_in(folder: PathBuf, side: (u32, u32), count: usize) -> Vec<PathBuf> {
    let first = folder.join("shot-0.png");
    if !first.exists() {
        let screen = image::RgbaImage::from_fn(side.0, side.1, |x, y| {
            let block = ((x / 96 + y / 96) % 3) as u8;
            image::Rgba([(x * 200 / side.0) as u8 + block * 18, (y * 200 / side.1) as u8 + block * 9, 90 + block * 40, 255])
        });
        screen.save_with_format(&first, image::ImageFormat::Png).expect("a picture of a screen is written");
    }
    (0..count)
        .map(|n| {
            let path = folder.join(format!("shot-{n}.png"));
            if !path.exists() {
                std::fs::copy(&first, &path).expect("a copy of the picture is made");
            }
            path
        })
        .collect()
}

/// The turn that a file was sent in: `shot-7.png` is the turn 7.
pub(super) fn turn_of(path: &Path) -> usize {
    path.file_stem().and_then(|name| name.to_str()).and_then(|name| name.strip_prefix("shot-")).and_then(|number| number.parse().ok()).expect("a file of the screenshots")
}

/// A Thread of `paths.len()` turns that are over: a question that carries the file, and a short answer.
pub(super) fn thread_of_screens(paths: &[PathBuf]) -> Vec<Event> {
    let mut told = Vec::new();
    for (n, path) in paths.iter().enumerate() {
        told.push(Event::User { text: format!("Screen {n}: what is wrong with the spacing in this one?"), queued: false, files: vec![path.to_string_lossy().into_owned()] });
        told.push(Event::Started);
        told.push(said(format!("Answer {n}: {}", "word ".repeat(30)), true));
        told.push(done());
    }
    told
}

/// The window of that Thread, at its end.
pub(super) fn open_screens(cx: &mut TestAppContext, paths: &[PathBuf]) -> Opened {
    Scene { name: "screens", history: thread_of_screens(paths), later: Vec::new(), front: true, find: false }.open(cx, PANE)
}

/// The reader goes up by `by` points of a hand, with `frames` drawn after each, until the top of the Thread is at the top of the list: `each_frame` is told after every frame.
pub(super) fn read_up_to_the_top(opened: &Opened, cx: &mut TestAppContext, by: f32, frames: usize, mut each_frame: impl FnMut(&mut TestAppContext)) {
    let mut last = opened.draw(cx);
    let mut still = 0;
    for _ in 0..2000 {
        opened.wheel(cx, Wheel::Pixels(by));
        let mut now = last.clone();
        for _ in 0..frames {
            now = opened.frame(cx);
            each_frame(cx);
        }
        still = if last.step_to(&now).scroll.abs() < 0.5 { still + 1 } else { 0 };
        last = now;
        if still >= 3 {
            return;
        }
    }
    panic!("the Thread has no top");
}

/// What this program holds in memory now, in bytes, as the system tells it (the resident size); 0 where it cannot be told.
fn resident() -> i128 {
    crate::project::proc_stat_of(std::process::id(), 0).map_or(0, |stat| stat.rss_bytes as i128)
}

fn mb(bytes: impl Into<i128>) -> f64 {
    let bytes: i128 = bytes.into();
    bytes as f64 / (1024.0 * 1024.0)
}

/// What the program held when the window had been opened and nothing was drawn of the pictures yet, and the most that was held since.
struct Meter {
    heap: isize,
    resident: i128,
    most_counted: usize,
    most_heap: isize,
    most_resident: i128,
}

impl Meter {
    fn start() -> Meter {
        Meter { heap: held_now(), resident: resident(), most_counted: 0, most_heap: 0, most_resident: 0 }
    }

    /// Notes what is held now against the most so far: the cache's count, the thread's bytes and the resident size.
    fn note(&mut self, cx: &mut TestAppContext) {
        self.most_counted = self.most_counted.max(cx.update(|cx| held_figures(cx).counted));
        self.most_heap = self.most_heap.max(held_now() - self.heap);
        self.most_resident = self.most_resident.max(resident() - self.resident);
    }

    /// One line for a state: which turns the cache holds a picture of, what its bound counts for them, what the thread holds above what it held at the start, and the resident size above that of the start.
    fn say(&self, label: &str, cx: &mut TestAppContext) {
        let held = cx.update(|cx| held_figures(cx));
        let mut turns: Vec<usize> = held.files.iter().map(|path| turn_of(path)).collect();
        turns.sort_unstable();
        eprintln!(
            "MEASURE screenshots | {label:<44} | {:>2} pictures, turns {turns:?} | counted {:>6.1} MB | pixels {:>6.1} MB | thread +{:>6.1} MB | resident +{:>6.1} MB",
            held.files.len(),
            mb(held.counted as i128),
            mb(held.pixels as i128),
            mb((held_now() - self.heap) as i128),
            mb(resident() - self.resident),
        );
    }
}

/// The reader goes up through the whole Thread at `frames` frames to each move of his hand (2 is a flick of the pad, 10 is a reader who looks as he goes), then lets it be. With `told` the cache knows the
/// Thread as it does in the program; without, it is told after the scroll that the Thread is gone, and knows of no picture that is far from the reader, which is how it held what a Thread drew before it
/// knew Threads (a picture goes only when a later one is drawn, and the last twelve never go).
fn measured(cx: &mut TestAppContext, frames: usize, told: bool) {
    let paths = screenshots(TURNS);
    let opened = open_screens(cx, &paths);
    let mut meter = Meter::start();
    meter.say("at the end of the Thread", cx);
    let at_the_end = cx.update(|cx| held_figures(cx)).files.len();
    assert!(at_the_end > 0, "the pictures of the turns in view are drawn");

    // The reader goes up through the whole Thread.
    read_up_to_the_top(&opened, cx, 240.0, frames, |cx| meter.note(cx));
    meter.say("at the top, as the scroll stops", cx);
    if !told {
        cx.update(|cx| crate::picture_cache::thread_closed(opened.view.entity_id(), cx));
    }
    opened.settle(cx, 600);
    meter.note(cx);
    meter.say("at the top, 0.6 s after", cx);
    eprintln!(
        "MEASURE screenshots | the most while the reader went up | counted {:.1} MB | thread +{:.1} MB | resident +{:.1} MB",
        mb(meter.most_counted as i128),
        mb(meter.most_heap as i128),
        mb(meter.most_resident),
    );

    // The window is at rest: no frame is drawn, and the clocks go on.
    for (seconds, label) in [(3, "at rest for 3 s"), (7, "at rest for 10 s"), (50, "at rest for 60 s")] {
        opened.pass(cx, Duration::from_secs(seconds));
        meter.say(label, cx);
    }
    crate::memory::give_back();
    meter.say("at rest for 60 s, the allocator asked", cx);

    // A window that is at rest and draws a frame every half second (a caret that blinks): what is not in view is let go all the same.
    for _ in 0..20 {
        opened.pass(cx, Duration::from_millis(500));
        opened.draw(cx);
    }
    meter.say("a frame every 0.5 s for 10 s more", cx);
    crate::memory::give_back();
    meter.say("the same, the allocator asked", cx);
}

#[gpui_kit::test]
fn what_a_thread_of_screenshots_holds_after_a_fast_scroll_and_when_it_is_idle(cx: &mut TestAppContext) {
    if !measure::alone(ASKED, WITHIN) {
        return;
    }
    measured(cx, 2, true);
}

#[gpui_kit::test]
fn what_a_thread_of_screenshots_holds_after_a_slow_scroll_and_when_it_is_idle(cx: &mut TestAppContext) {
    if !measure::alone(ASKED, WITHIN) {
        return;
    }
    measured(cx, 10, true);
}

#[gpui_kit::test]
fn what_a_thread_of_screenshots_holds_after_a_fast_scroll_when_the_cache_knows_nothing_of_the_thread(cx: &mut TestAppContext) {
    if !measure::alone(ASKED, WITHIN) {
        return;
    }
    measured(cx, 2, false);
}

#[gpui_kit::test]
fn what_a_thread_of_screenshots_holds_after_a_slow_scroll_when_the_cache_knows_nothing_of_the_thread(cx: &mut TestAppContext) {
    if !measure::alone(ASKED, WITHIN) {
        return;
    }
    measured(cx, 10, false);
}
