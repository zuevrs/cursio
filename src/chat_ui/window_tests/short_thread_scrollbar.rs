//! A short Thread does not look as if it scrolled (`fix463`, the owner's A979k: in an empty Thread a short first message and a short answer, then a second message
//! that goes to the top of the list, which is right, and now and then a scrollbar comes up at the side as well, as if the window did not yet know how to lay everything
//! out). The library draws a thumb only where the content of its list is taller than its box (`scroll_area_size <= scroll_viewport_size` hides it), and in its default mode
//! it brings the thumb up for two seconds whenever the list's place changes. The page puts a message that was sent at the top of the list by keeping a BLANK under the end
//! (`page::room_for`, `RESERVE` more than the box needs, inside the last row: `rest::under`), so that the list has something to scroll into; counted as content, the blank
//! made a Thread that fits in its box taller than the box, and the second message, which moves the list by the rows above it, brought the thumb up in a Thread with
//! nothing to scroll. No clock is late: the blank is the same from frame to frame. The scrollbar reads the list through `scroller::Thumb`, which leaves the blank out.
//!
//! The window is the empty Thread of an agent that is up, at a pane that is `PANES` points. One short message is sent, a two-line answer comes and the turn ends, a second
//! short message is sent, and from the send of each the clock is stepped by hand in frames of 16 ms for 1.5 s. In EVERY frame the test reads how tall the content is that
//! the scrollbar measures, whether the library would draw a thumb in it, and whether the Thread's own rows fit the box. The page's move of the message to its line is on, as
//! it is in a window that shows motion (`page::glides`). A Thread whose rows are taller than its box keeps its thumb (the last test).

use super::menus_and_slash::slash_window;
use super::*;
use crate::chat::How;
use crate::chat_ui::foot_chips::STRIP;
use crate::probe;
use crate::widgets;
use std::time::Duration;

/// A frame of a screen of 60 Hz, in whole milliseconds of the stepped clock.
const FRAME_MS: u64 = 16;

/// How long the window is looked at after each send.
const WATCH_MS: u64 = 1500;

/// The two panes of the report: wide and tall, and a small one.
const PANES: [(f32, f32); 2] = [(900.0, 640.0), (700.0, 450.0)];

/// How long the reader reads before the second message, in the steps of `settle`: what eases in has come, and the library's thumb has had its two seconds.
const READ_MS: u64 = 3200;

/// The two lines of a short answer.
const SHORT: &str = "The build is green now.\n\nNothing else needed a change.";

/// The page's move of the message to its line is on for the test, as it is in a window with motion, and is given back when the test ends, also when it fails.
struct Gliding;

impl Gliding {
    fn on() -> Self {
        crate::chat_ui::page::glide_in_test(true);
        Self
    }
}

impl Drop for Gliding {
    fn drop(&mut self) {
        crate::chat_ui::page::glide_in_test(false);
    }
}

/// What one frame drew of the list.
#[derive(Clone, Copy, Debug)]
struct Look {
    /// Milliseconds of the stepped clock since the message was sent.
    ms: u64,
    /// The box of the list, and how tall the content is that its scrollbar measures (`MessageScrollerState::thumb`): the library draws a thumb where it is the taller.
    viewport: f32,
    content: f32,
    /// How tall the list's rows are with the blank that a page keeps under them (`MessageScrollerState::extent`): what the page reads. The box itself where they fit in it.
    raw: f32,
    /// How far the list is scrolled, and whether that is not where it was in the frame before.
    place: f32,
    moved: bool,
    /// The blank under the end that a page holds (`chat-send-room`) when it is drawn, and whether a page holds at all.
    room: Option<f32>,
    held: bool,
    /// A line stands over the field and reaches up over the foot of the list (the pill of the way back, the chips): `foot_chips::STRIP` of the box is taken.
    strip: bool,
}

impl Look {
    /// How far the content that the scrollbar measures is taller than the box.
    fn extent(&self) -> f32 {
        self.content - self.viewport
    }

    /// Whether the library draws a thumb in this frame: its content is taller than its box, by however little.
    fn thumb(&self) -> bool {
        self.content > self.viewport
    }

    /// How tall the rows of the Thread are, with no blank: what the list holds less what the page keeps under the end.
    fn rows(&self) -> f32 {
        (self.raw - self.room.unwrap_or(0.0)).max(0.0)
    }

    /// How tall everything is that the list has to hold when the rows are alone in it: the rows, the `S4` that the list keeps over the first and the air under the last,
    /// which is the `END` of the list or, where a strip lies over it, the strip's reach.
    fn needs(&self) -> f32 {
        self.rows() + S4 + END.max(if self.strip { STRIP } else { 0.0 })
    }

    /// Whether the rows, the air and the strip fit the box: nothing is to scroll.
    fn fits(&self) -> bool {
        self.needs() <= self.viewport
    }

    /// Whether the rows alone are taller than the box and the list scrolls over them: the list is not clamped to its box (`raw`) and the rows are taller than it.
    fn scrolls(&self) -> bool {
        self.raw > self.viewport + 0.5 && self.rows() > self.viewport
    }
}

/// What the stand-in agent says after a message, and when (milliseconds after it was told): the echo and the start at once, the working line, an answer and the end of the
/// turn.
fn turn(words: &str, answer: &str, answer_at: u64, done_at: u64) -> Vec<(u64, Event)> {
    vec![
        (0, Event::User { text: words.into(), queued: false, files: Vec::new() }),
        (0, Event::Started),
        (0, Event::Working { doing: None, secs: 0 }),
        (answer_at, Event::Said { text: answer.into(), fresh: true }),
        (done_at, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }),
    ]
}

/// The clocks of the window go on by `ms`, and the tasks that were waiting for it run.
fn pass(cx: &mut TestAppContext, ms: u64) {
    let by = Duration::from_millis(ms);
    widgets::advance_clock(by);
    cx.executor().advance_clock(by);
    cx.run_until_parked();
}

/// One frame of the window at the clock as it stands.
fn draw(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        probe::forget();
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// What the last frame drew, `ms` after the send; `was` is where the list stood in the frame before.
fn look_at(view: &Entity<ChatView>, cx: &mut TestAppContext, ms: u64, was: f32) -> Look {
    cx.update(|cx| {
        let this = view.read(cx);
        let list = this.list.read(cx);
        let (viewport, content) = list.thumb();
        let (_, raw) = list.extent();
        let place = list.place();
        Look {
            ms,
            viewport,
            content,
            raw,
            place,
            moved: (place - was).abs() > 0.01,
            room: probe::drawn_of("chat-send-room").map(|(_, _, _, height, ..)| height),
            held: this.rest.page.holds(),
            strip: probe::drawn_of("chat-foot-row").is_some(),
        }
    })
}

/// The window at `pane`, drawn until it has settled.
fn open(cx: &mut TestAppContext, (width, height): (f32, f32)) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = slash_window(cx, Vec::new());
    cx.update_window(handle, |_, window, _| window.resize(gpui_kit::size(px(width), px(height)))).unwrap();
    cx.update_window(handle, |_, window, cx| window.bounds_changed(cx)).unwrap();
    for _ in 0..4 {
        draw(cx, handle, &view);
    }
    for _ in 0..(READ_MS / 50) {
        pass(cx, 50);
        draw(cx, handle, &view);
    }
    (guard, handle, terminal, view)
}

/// The reader writes `words` and sends them: the Thread tells the agent and takes the message in as the page's rule asks, before the message comes into the conversation.
fn send(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
            view.empty = false;
            view.send(window, cx);
        });
        assert_eq!(view.read(cx).draft(cx), "", "the words were sent");
    })
    .unwrap();
}

/// The stand-in agent hears the message and works through `turn`, and the window is drawn every `FRAME_MS` of the stepped clock for `WATCH_MS` from the send: the
/// first look is the moment of the send. Every look is kept.
fn watch(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, turn: &[(u64, Event)], was: &mut f32) -> Vec<Look> {
    let (mut looks, mut told, mut ms) = (Vec::new(), 0, 0);
    loop {
        let due: Vec<Event> = turn[told..].iter().take_while(|(at, _)| *at <= ms).map(|(_, event)| event.clone()).collect();
        told += due.len();
        if !due.is_empty() {
            cx.update(|cx| {
                terminal.update(cx, |terminal, cx| terminal.hears(&due, cx));
                view.update(cx, |view, cx| view.sync(cx));
            });
        }
        draw(cx, handle, view);
        let seen = look_at(view, cx, ms, *was);
        *was = seen.place;
        looks.push(seen);
        if ms >= WATCH_MS {
            return looks;
        }
        pass(cx, FRAME_MS);
        ms += FRAME_MS;
    }
}

/// The looks that break the rule: the rows, the air and the strip fit the box, and the library would still draw a thumb.
fn faults(looks: &[Look]) -> Vec<&Look> {
    looks.iter().filter(|seen| seen.fits() && seen.thumb()).collect()
}

/// A table of what the looks said, for the one who reads the output of a run: in one line the largest extent of the scrollbar's content and the first frame it was seen in, the
/// frames in which a thumb is drawn (and how many of them the list had just moved in, which is what keeps it up for two seconds), the frames that were faults, and then each
/// frame in which something changed.
fn say(what: &str, pane: (f32, f32), looks: &[Look]) {
    let widest = looks.iter().fold(None::<&Look>, |best, seen| if best.is_none_or(|best| seen.extent() > best.extent()) { Some(seen) } else { best });
    let bad = faults(looks);
    eprintln!(
        "short_thread\t{what}\t{}x{}\tmost extent {:.1} at {} ms\tthumb in {} of {} frames (first {:?} ms, list moved in {})\tfaults {} (first {:?} ms)\tpage held in {}\troom drawn in {}\tstrip in {}\tfits in {}",
        pane.0,
        pane.1,
        widest.map_or(0.0, |seen| seen.extent()),
        widest.map_or(0, |seen| seen.ms),
        looks.iter().filter(|seen| seen.thumb()).count(),
        looks.len(),
        looks.iter().find(|seen| seen.thumb()).map(|seen| seen.ms),
        looks.iter().filter(|seen| seen.thumb() && seen.moved).count(),
        bad.len(),
        bad.first().map(|seen| seen.ms),
        looks.iter().filter(|seen| seen.held).count(),
        looks.iter().filter(|seen| seen.room.is_some()).count(),
        looks.iter().filter(|seen| seen.strip).count(),
        looks.iter().filter(|seen| seen.fits()).count(),
    );
    let mut last = None;
    for seen in looks {
        let key = (seen.thumb(), seen.extent().round() as i64, seen.raw.round() as i64, seen.held, seen.room.map(|room| room.round() as i64), seen.strip, seen.moved);
        if last != Some(key) {
            eprintln!(
                "\t{what}\t{:>4} ms\tbox {:.1}\tscrollbar {:.1}\tlist {:.1}\tplace {:.1}{}\trows {:.1} needs {:.1}\troom {:?}\tpage {}\tstrip {}",
                seen.ms,
                seen.viewport,
                seen.content,
                seen.raw,
                seen.place,
                if seen.moved { " (moved)" } else { "" },
                seen.rows(),
                seen.needs(),
                seen.room.map(|room| room.round()),
                seen.held,
                seen.strip,
            );
            last = Some(key);
        }
    }
}

/// The whole run at one pane: the first message with its answer `first`, `answer_at` ms after it is sent, and its turn ends `done_at` ms after it; then the second with the
/// answer `second`, in the same times. The looks of the first send and of the second.
fn run(cx: &mut TestAppContext, pane: (f32, f32), (first, second): (&str, &str), answer_at: u64, done_at: u64) -> (Vec<Look>, Vec<Look>) {
    let _glide = Gliding::on();
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = open(cx, pane);
    let mut was = 0.0;
    send(cx, handle, &view, "fix the build");
    let one = watch(cx, handle, &terminal, &view, &turn("fix the build", first, answer_at, done_at), &mut was);
    for _ in 0..(READ_MS / 50) {
        pass(cx, 50);
        draw(cx, handle, &view);
    }
    was = look_at(&view, cx, 0, was).place;
    send(cx, handle, &view, "and run the tests");
    let two = watch(cx, handle, &terminal, &view, &turn("and run the tests", second, answer_at, done_at), &mut was);
    (one, two)
}

/// The rule: while the rows and the air under them and the strip fit the box of the list, no frame has a thumb to draw and the extent of what the scrollbar measures is nothing.
fn nothing_scrolls_while_everything_fits(cx: &mut TestAppContext, pane: (f32, f32), answer_at: u64, done_at: u64) {
    let (first, second) = run(cx, pane, (SHORT, SHORT), answer_at, done_at);
    let what = format!("answer {answer_at} ms, end {done_at} ms");
    say(&format!("{what}, first send"), pane, &first);
    say(&format!("{what}, second send"), pane, &second);
    for (send, looks) in [("first", &first), ("second", &second)] {
        assert!(looks.iter().any(|seen| seen.fits()), "{send} send at {pane:?}: the rows fit the box in some frame: {:?}", looks.last());
        let bad = faults(looks);
        assert!(
            bad.is_empty(),
            "{send} send at {}x{} ({what}): {} of {} frames have the rows, the air and the strip within the box and a thumb to draw; the first is {:?}, the tallest has an extent of {:.1}",
            pane.0,
            pane.1,
            bad.len(),
            looks.len(),
            bad[0],
            bad.iter().fold(0.0_f32, |most, seen| most.max(seen.extent())),
        );
    }
    // The list itself is still the page's: the message of the second send goes to the top of it, by the blank that the scrollbar does not count.
    assert!(second[0].moved && second[0].place > 0.0, "the second message is moved to the top of the list, which is right: {:?}", second[0]);
}

#[gpui_kit::test]
fn a_short_thread_in_a_pane_of_900_by_640_has_no_scrollbar_while_it_fits_after_a_quick_answer(cx: &mut TestAppContext) {
    nothing_scrolls_while_everything_fits(cx, PANES[0], 250, 450);
}

#[gpui_kit::test]
fn a_short_thread_in_a_pane_of_700_by_450_has_no_scrollbar_while_it_fits_after_a_quick_answer(cx: &mut TestAppContext) {
    nothing_scrolls_while_everything_fits(cx, PANES[1], 250, 450);
}

#[gpui_kit::test]
fn a_short_thread_in_a_pane_of_900_by_640_has_no_scrollbar_while_it_fits_when_the_answer_is_slow(cx: &mut TestAppContext) {
    nothing_scrolls_while_everything_fits(cx, PANES[0], 1100, 1400);
}

#[gpui_kit::test]
fn a_short_thread_in_a_pane_of_700_by_450_has_no_scrollbar_while_it_fits_when_the_answer_is_slow(cx: &mut TestAppContext) {
    nothing_scrolls_while_everything_fits(cx, PANES[1], 1100, 1400);
}

/// The other way: a Thread whose rows are taller than its box keeps its thumb, with the page's blank under its end or without it.
#[gpui_kit::test]
fn a_thread_whose_rows_are_taller_than_its_box_keeps_its_scrollbar(cx: &mut TestAppContext) {
    let long = "A line of a long answer.\n\n".repeat(30);
    let pane = PANES[0];
    let (first, second) = run(cx, pane, (&long, SHORT), 250, 450);
    say("long first answer, first send", pane, &first);
    say("long first answer, second send", pane, &second);
    for (send, looks) in [("first", &first), ("second", &second)] {
        let tall: Vec<&Look> = looks.iter().filter(|seen| seen.scrolls()).collect();
        assert!(!tall.is_empty(), "{send} send: the rows are taller than the box in some frame: {:?}", looks.last());
        let bare: Vec<&&Look> = tall.iter().filter(|seen| !seen.thumb()).collect();
        assert!(bare.is_empty(), "{send} send: {} of {} frames with rows taller than the box have no thumb to draw; the first is {:?}", bare.len(), tall.len(), bare[0]);
    }
}
