//! The way back to the latest while a reader scrolls a Thread whose agent is writing (the owner's third report of the pill over the field that goes away and comes back while he
//! scrolls). The pill is asked in every frame, and what it asks is the numbers of the list: how far the end of the list is below its box, whether the list follows it, and whether a
//! hand has moved the list (`latest::pill`). It is not asked which row was drawn in the frame before, and the end of a row that streams is a row that is not drawn in some frames.
//!
//! The run: a Thread whose rows reach far beyond its box (the list measures the rows round its box, some two and a half times as tall as the box and no more, whatever the Thread
//! has before them), a message sent from its end, and an answer that grows in nearly every frame. The reader turns the
//! wheel up one step, holds for forty frames, reads along the end of the answer (up and down across the places where its end crosses the foot of the box), turns it up in a run, holds
//! for forty, goes down to the end, up again, and reads along the end once more; a second run does it with the notches of a mouse wheel. In each frame the window says what the kit was
//! told (`jump_button`): from the frame that sees the hand's move until the end of the list is within `RETAKE` points, the pill is offered in EVERY frame, and it never flips in a frame in
//! which neither the box, nor the rows, nor the place of the list changed; within `RETAKE` points of the end, and while no hand has moved the list, it is not offered.
//!
//! The same run holds one thing more that Cursor does: the follow of the end is let go of by the reader's hand and by nothing that the window does.

use super::scroll_scan::*;
use super::*;
use crate::chat_ui::scroller::RETAKE;

/// How many finished turns the Thread has before the run: more rows than the list measures, which are the ones round its box.
const TURNS: usize = 18;

/// What one frame of a run says: what the frame read of the list before it was drawn (what the pill is asked from), what the kit was told, and how the list stood after it.
#[derive(Clone, Copy, Debug)]
struct Beat {
    /// What the reader was doing.
    phase: &'static str,
    /// What the kit was told in this frame: the way back is up.
    told: bool,
    /// How far the end of the list was below its box, whether the list followed it, and how many times a hand had moved the list.
    below: f32,
    following: bool,
    hands: u32,
    /// How tall the box and the rows were, and where the list stood, when the frame was drawn.
    extent: (f32, f32),
    place: f32,
}

/// The window of a run, and the frames that it has had.
struct Run<'a> {
    opened: &'a Opened,
    beats: Vec<Beat>,
    tick: usize,
}

/// The agent's side tells the window `told`, by hand.
fn hears(cx: &mut TestAppContext, opened: &Opened, told: Vec<Event>) {
    cx.update(|cx| {
        opened.terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        opened.view.update(cx, |view, cx| view.sync(cx));
    });
}

impl<'a> Run<'a> {
    fn new(opened: &'a Opened) -> Run<'a> {
        Run { opened, beats: Vec::new(), tick: 0 }
    }

    /// One frame of a screen: the agent says two words more in two frames of three while it `grows` (a row grows by a few points in the frames that have words, and stands in the
    /// others), the clocks go on, and the window draws.
    fn frame(&mut self, cx: &mut TestAppContext, phase: &'static str, grows: bool) -> Beat {
        self.tick += 1;
        if grows && !self.tick.is_multiple_of(3) {
            hears(cx, self.opened, vec![said("word ".repeat(2), false)]);
        }
        self.opened.pass(cx, FRAME);
        cx.update(|cx| self.opened.view.read(cx).rest.latest.forget_told());
        self.opened.draw(cx);
        // What the frame was told and what it was told it by (the numbers that the pill read of the list in the frame itself), and how the list stood when it was drawn.
        let (told, extent, place) = cx.update(|cx| {
            let view = self.opened.view.read(cx);
            let list = view.list.read(cx);
            (view.rest.latest.told(), list.extent(), list.place())
        });
        let told = *told.last().expect("the frame asked the way back");
        let beat = Beat { phase, told: told.offered, below: told.look.below, following: told.look.following, hands: told.look.hands, extent, place };
        self.beats.push(beat);
        beat
    }

    /// `frames` frames in which the reader does nothing and the agent goes on writing.
    fn hold(&mut self, cx: &mut TestAppContext, phase: &'static str, frames: usize) {
        for _ in 0..frames {
            self.frame(cx, phase, true);
        }
    }

    /// The hand turns the wheel by `by` points (positive takes the reader up), and the frame after it is drawn.
    fn wheel(&mut self, cx: &mut TestAppContext, phase: &'static str, by: f32) -> Beat {
        self.opened.wheel(cx, Wheel::Pixels(by));
        self.frame(cx, phase, true)
    }

    /// The last frame that was drawn.
    fn last(&self) -> Beat {
        *self.beats.last().expect("frames were drawn")
    }

    /// The reader reads along the end of the Thread while the agent writes: in each frame his hand goes `step` points up until the end of the list is `far` points below
    /// its box, and then down until it is `near` below it (never to the end itself), `cycles` times over. The end of the words crosses the foot of the box in it, and so
    /// does every row that comes under the box.
    fn reads(&mut self, cx: &mut TestAppContext, phase: &'static str, cycles: usize, step: f32, near: f32, far: f32) {
        for _ in 0..cycles {
            for _ in 0..200 {
                if self.last().below >= far {
                    break;
                }
                self.wheel(cx, phase, step);
            }
            for _ in 0..200 {
                if self.last().below <= near {
                    break;
                }
                self.wheel(cx, phase, -step);
            }
        }
    }
}

/// A Thread of rows that reach far beyond its box, with a message just sent from its end: the list follows its end, and the agent has begun to write.
fn start(cx: &mut TestAppContext) -> Opened {
    let scene = Scene { name: "pill_scroll", history: finished(TURNS), later: Vec::new(), front: true, find: false };
    let opened = scene.open(cx, BIG);
    opened.send(cx, "Please go through the rows of the list, one by one");
    opened.settle(cx, 600);
    hears(cx, &opened, vec![said(format!("Here is what I found in the rows. {}", "word ".repeat(30)), true)]);
    opened.settle(cx, 300);
    opened
}

/// What the run says of the way back to the latest.
#[derive(Default, Debug)]
struct Verdict {
    /// The frames in which a hand had moved the list, the end was further than `RETAKE` below the box and the kit was not told to offer the way back.
    missing: Vec<usize>,
    /// The frames in which it was told to offer it where none was due: no hand had moved the list, or the list followed its end, or the end was within `RETAKE`.
    extra: Vec<usize>,
    /// The frames in which the word was not the word of the frame before although the box, the rows and the place of the list were as they were.
    flips: Vec<usize>,
}

impl Verdict {
    fn clean(&self) -> bool {
        self.missing.is_empty() && self.extra.is_empty() && self.flips.is_empty()
    }
}

fn judge(beats: &[Beat]) -> Verdict {
    let mut verdict = Verdict::default();
    let first = beats.first().map_or(0, |beat| beat.hands);
    for (at, beat) in beats.iter().enumerate() {
        let moved = beat.hands != first;
        let due = moved && !beat.following && beat.below > RETAKE;
        if due && !beat.told {
            verdict.missing.push(at);
        }
        if !due && beat.told {
            verdict.extra.push(at);
        }
        if let Some(before) = at.checked_sub(1).map(|at| &beats[at])
            && before.extent == beat.extent
            && before.place == beat.place
            && before.told != beat.told
        {
            verdict.flips.push(at);
        }
    }
    verdict
}

/// How many of `frames` are in each phase, in the order in which the phases came: what a run that fails says of where.
fn by_phase(beats: &[Beat], frames: &[usize]) -> String {
    let mut told: Vec<(&'static str, usize)> = Vec::new();
    for at in frames {
        let phase = beats[*at].phase;
        match told.iter_mut().find(|(name, _)| *name == phase) {
            Some((_, count)) => *count += 1,
            None => told.push((phase, 1)),
        }
    }
    told.iter().map(|(phase, count)| format!("{phase}: {count}")).collect::<Vec<_>>().join(", ")
}

#[gpui_kit::test]
fn the_pill_is_offered_in_every_frame_while_a_reader_is_above_the_end_of_a_thread_that_streams_and_in_none_within_four_points_of_it(cx: &mut TestAppContext) {
    let opened = start(cx);
    let mut run = Run::new(&opened);
    // The list follows its end and nobody has touched it: the answer grows at the end, and there is nothing to go back to.
    run.hold(cx, "writing", 20);
    let (box_height, rows) = run.beats.last().expect("frames were drawn").extent;
    // Mended to the new fact: a sent message is a row like the others and no blank room is kept under it, so the list measures the rows near its box and not a box more under them.
    assert!(rows >= 1.5 * box_height, "the rows reach well beyond the box: {rows} points of rows in a box of {box_height}");

    // One step up, and forty frames in which the reader holds still and the answer grows.
    run.wheel(cx, "one step", 40.0);
    run.hold(cx, "held after one step", 40);
    // He reads along the end of the answer, up and down across the places where its end crosses the foot of the box.
    run.reads(cx, "reading early", 2, 24.0, 20.0, 320.0);
    // Up in a run, and forty frames of holding.
    for _ in 0..10 {
        run.wheel(cx, "up in a run", 80.0);
    }
    run.hold(cx, "held after the run", 40);
    // Down to the end: the hand goes on until the list follows again (it comes within `RETAKE` points of the end, or reaches it).
    for _ in 0..80 {
        if run.beats.last().is_some_and(|beat| beat.following) {
            break;
        }
        run.wheel(cx, "down to the end", -120.0);
    }
    assert!(run.beats.last().is_some_and(|beat| beat.following), "the hand that goes down reached the end, and the list follows it again");
    run.hold(cx, "at the end", 20);
    // And up again by one step, and he reads along the end again, the answer being longer by now.
    run.wheel(cx, "up again", 40.0);
    run.hold(cx, "held after up again", 40);
    run.reads(cx, "reading late", 3, 24.0, 20.0, 320.0);
    run.hold(cx, "held at the last", 40);

    let verdict = judge(&run.beats);
    let due = run.beats.iter().filter(|beat| beat.hands != run.beats[0].hands && !beat.following && beat.below > RETAKE).count();
    eprintln!(
        "the way back in {} frames, {due} of them due: {} without it where it was due ({}), {} with it where none was due ({}), {} flips in frames that changed nothing ({})",
        run.beats.len(),
        verdict.missing.len(),
        by_phase(&run.beats, &verdict.missing),
        verdict.extra.len(),
        by_phase(&run.beats, &verdict.extra),
        verdict.flips.len(),
        by_phase(&run.beats, &verdict.flips),
    );
    assert!(due >= 200, "the run has frames in which the way back is due, and not a few: {due} of {}", run.beats.len());
    assert!(
        verdict.clean(),
        "the way back to the latest while a reader scrolls a streaming Thread: {} frames without it where it was due ({}), {} frames with it where none was due ({}), {} flips in frames that \
         changed nothing ({})",
        verdict.missing.len(),
        by_phase(&run.beats, &verdict.missing),
        verdict.extra.len(),
        by_phase(&run.beats, &verdict.extra),
        verdict.flips.len(),
        by_phase(&run.beats, &verdict.flips),
    );
}

/// One notch of the wheel of a mouse, down or up: a delta of one line at the middle of the box, as a mouse sends it.
fn notch(opened: &Opened, cx: &mut TestAppContext, down: bool) {
    let at = opened.read(cx);
    let at = (at.left + at.width / 2.0, at.top + (at.bottom - at.top) / 2.0);
    let event = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
        position: gpui_kit::point(px(at.0), px(at.1)),
        delta: gpui_kit::ScrollDelta::Lines(gpui_kit::point(0.0, if down { -1.0 } else { 1.0 })),
        modifiers: gpui_kit::Modifiers::none(),
        touch_phase: gpui_kit::TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    cx.update_window(opened.handle, |_, window, cx| window.dispatch_event(event, cx)).expect("the window is open");
}

// The same run with the wheel of a mouse, which the window moves the list by in steps of its own, one in each frame (`wheel`): the first move of a notch is made when the list is drawn, after
// the way back was asked in that frame, so the notch is seen by the next frame. The way back is up in that frame and in every one after it until the reader is within RETAKE points of the end.
#[gpui_kit::test]
fn the_pill_is_offered_in_every_frame_while_the_notches_of_a_mouse_wheel_take_a_reader_up_and_down_a_thread_that_streams(cx: &mut TestAppContext) {
    let opened = start(cx);
    let mut run = Run::new(&opened);
    run.hold(cx, "writing", 20);
    notch(&opened, cx, false);
    run.hold(cx, "held after one notch", 40);
    for _ in 0..6 {
        notch(&opened, cx, false);
        run.hold(cx, "notches up", 4);
    }
    run.hold(cx, "held after the notches", 40);
    for _ in 0..200 {
        if run.last().following {
            break;
        }
        notch(&opened, cx, true);
        run.hold(cx, "notches down", 4);
    }
    assert!(run.last().following, "the notches that go down reached the end, and the list follows it again");
    run.hold(cx, "at the end", 20);

    let verdict = judge(&run.beats);
    let due = run.beats.iter().filter(|beat| beat.hands != run.beats[0].hands && !beat.following && beat.below > RETAKE).count();
    eprintln!(
        "the way back by a wheel in {} frames, {due} of them due: {} without it where it was due ({}), {} with it where none was due ({}), {} flips in frames that changed nothing ({})",
        run.beats.len(),
        verdict.missing.len(),
        by_phase(&run.beats, &verdict.missing),
        verdict.extra.len(),
        by_phase(&run.beats, &verdict.extra),
        verdict.flips.len(),
        by_phase(&run.beats, &verdict.flips),
    );
    assert!(due >= 100, "the run has frames in which the way back is due, and not a few: {due} of {}", run.beats.len());
    assert!(
        verdict.clean(),
        "the way back while the notches of a wheel move the list of a streaming Thread: {} frames without it where it was due ({}), {} frames with it where none was due ({}), {} flips in \
         frames that changed nothing ({})",
        verdict.missing.len(),
        by_phase(&run.beats, &verdict.missing),
        verdict.extra.len(),
        by_phase(&run.beats, &verdict.extra),
        verdict.flips.len(),
        by_phase(&run.beats, &verdict.flips),
    );
}

/// Where the list is anchored: the row at its top and how far into it.
fn anchor_of(opened: &Opened, cx: &mut TestAppContext) -> (usize, f32) {
    cx.update(|cx| {
        let at = opened.view.read(cx).list.read(cx).logical_scroll_top();
        (at.item_ix, f32::from(at.offset_in_item))
    })
}

#[gpui_kit::test]
fn the_follow_is_let_go_of_by_the_hand_and_taken_again_by_the_hand_that_comes_down_to_the_end(cx: &mut TestAppContext) {
    let opened = start(cx);
    let mut run = Run::new(&opened);
    // Mended to the new fact (the message that was sent stands at the top of the Thread, and the list follows its end only once the answer fills the box, `send_top`): the answer is told long
    // enough to fill the box first, which gives the page up, and the hand then has a list that follows its end, which is what this test is about.
    hears(cx, &opened, vec![said("word ".repeat(900), false)]);
    opened.settle(cx, 600);
    run.hold(cx, "writing", 12);
    assert!(run.beats.last().is_some_and(|beat| !beat.told && beat.following), "no hand has moved the list: it follows its end, and no way back");
    // One step of the wheel takes the list from its end; the row at its top stays there while the answer grows for forty frames, and the way back is up in all of them.
    run.wheel(cx, "one step", 40.0);
    let anchor = anchor_of(&opened, cx);
    for k in 0..40 {
        let beat = run.frame(cx, "held", true);
        let now = anchor_of(&opened, cx);
        assert!(!beat.following, "frame {k}: the list does not follow the answer that grows under a reader who went up");
        assert!(beat.told, "frame {k}: the way back is up");
        assert!(now.0 == anchor.0 && (now.1 - anchor.1).abs() <= 1.0, "frame {k}: the first row in view is where it was: {anchor:?} then {now:?}");
    }
    // The hand goes down to the end: the list follows again, and the way back is gone.
    for _ in 0..40 {
        if run.beats.last().is_some_and(|beat| beat.following) {
            break;
        }
        run.wheel(cx, "down", -60.0);
    }
    for k in 0..10 {
        let beat = run.frame(cx, "followed", true);
        assert!(beat.following, "frame {k} at the end: the list follows again: {:?}", &run.beats[run.beats.len().saturating_sub(16)..]);
        assert!(!beat.told, "frame {k} at the end: the way back is gone");
    }
}

/// The box of the window is `by` points taller (shorter where it is negative), and nothing is drawn: the dock over the field that comes or goes does that to the box of the list.
fn box_changes(opened: &Opened, cx: &mut TestAppContext, by: f32) {
    cx.update_window(opened.handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(BIG.0), px(BIG.1 + by)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn what_the_window_does_to_the_list_neither_lets_go_of_the_follow_nor_takes_it_again(cx: &mut TestAppContext) {
    // A turn at work whose answer the list follows: nobody sent the message from here.
    let scene = Scene { name: "pill_follow", history: finished(TURNS), later: Vec::new(), front: true, find: false };
    let opened = scene.open(cx, BIG);
    hears(cx, &opened, vec![user("Go through the rows"), Event::Started, said(format!("It begins here. {}", "word ".repeat(30)), true)]);
    opened.settle(cx, 600);
    let mut run = Run::new(&opened);
    // Rows that grow under a list that follows its end do not let it go, and a box that is taller or shorter for a few frames does not either.
    run.hold(cx, "grows while it follows", 40);
    for (k, by) in [120.0, -120.0, -60.0, 60.0, 0.0].into_iter().enumerate() {
        box_changes(&opened, cx, by);
        let beat = run.frame(cx, "box changes while it follows", true);
        assert!(beat.following && !beat.told, "box {k} ({by:+}): the list follows its end still and no way back is offered");
        run.hold(cx, "settles while it follows", 6);
    }
    assert!(run.beats.iter().all(|beat| beat.following && !beat.told), "nothing that the window did took the list from its end, or offered the way back");
    // A reader who went far up stands where he is under rows that grow and a box that changes: the list does not take the end again, and the row at its top stays.
    for _ in 0..8 {
        run.wheel(cx, "up in a run", 100.0);
    }
    run.hold(cx, "far above the end", 10);
    let anchor = anchor_of(&opened, cx);
    run.hold(cx, "grows while he is up", 40);
    for (k, by) in [120.0, -120.0, 0.0].into_iter().enumerate() {
        box_changes(&opened, cx, by);
        let beat = run.frame(cx, "box changes while he is up", true);
        let now = anchor_of(&opened, cx);
        assert!(!beat.following && beat.told, "box {k} ({by:+}): the list does not follow, and the way back is offered");
        assert!(now.0 == anchor.0 && (now.1 - anchor.1).abs() <= 1.0, "box {k} ({by:+}): the first row in view is where it was: {anchor:?} then {now:?}");
    }
}
