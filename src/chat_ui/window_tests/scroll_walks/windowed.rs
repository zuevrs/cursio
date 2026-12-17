//! The reader's place in a Thread that is LONGER than the rows its list is built from. A Thread of more than `chat_msgs::FIRST` items is built from its last items, with a row of its own
//! over the first message (`Show 300 earlier`), so that the rows of the list are numbered from that row on, and everything that holds a reader in place has to hold him there too. The walks
//! of the file above read a Thread of about two hundred items, which is built whole; here the same walks are run on one of about four hundred and forty (`Longer`), and the rest of the
//! file says what is done under a reader of such a Thread by the agent and by the window: a question comes over the field and is answered (its room comes at once, and by degrees where a
//! card may bring it so), an ask for leave to run a call comes and is allowed with a press on the card and by the agent, an answer is written under him while the pane is made narrower and
//! wide again.
//!
//! A reader stands where he reads: far over the end of what is built, in the middle of it, or at its first message under the line of the earlier ones. In every frame no row in sight moves
//! (the hand gives nothing: `PAD_RULES`), the rows that were painted do not move either, and the message at the top of the list is the same message, the same distance into it, in the
//! last frame as in the first. A walk says in a line of the table (`CURSIO_SCAN_TSV`) the message and the distance in the first frame and in the last, and how far a painted row moved at
//! most.

use super::super::mentions_and_drafts::{click_on, permission};
use super::super::prompt_walk::messages;
use super::*;
use crate::chat_ui::motion::room_by_degrees_in_test;

/// The turns of the long Thread: a turn of `one_turn` is four to eight items, so this is more than the 300 that are built, and the first of them are not.
const LONG: usize = 72;

/// A pane tall enough for the card that asks to stand over a field with rows to spare over it (b6454).
const TALL: (f32, f32) = (840.0, 900.0);

/// How far the row at the top of the list may be from where it was and still be where it was: the list works in fractions of a point.
const SAME: f32 = 0.5;

/// Where the reader stands in what is built.
#[derive(Clone, Copy, Debug)]
enum Stand {
    /// This many points over the end, as a reader who came up from it by hand is.
    Above(f32),
    /// At the message in the middle of the built rows, a little way into it.
    Middle,
    /// At the first message that is built, under the line that offers the earlier ones.
    First,
    /// At the second message of the person, which is far before the rows that are built: the list was taken there by a jump (the strip of the history, a step of the Find), and the rows
    /// before it were built to take it.
    Jumped,
}

impl Stand {
    fn label(self) -> String {
        match self {
            Stand::Above(by) => format!("above{by:.0}"),
            Stand::Middle => "middle".to_string(),
            Stand::First => "first".to_string(),
            Stand::Jumped => "jumped".to_string(),
        }
    }
}

const STANDS: [Stand; 3] = [Stand::Above(400.0), Stand::Middle, Stand::First];

/// A scenario: its name, the pane the window has, and where the reader stands.
#[derive(Clone, Copy)]
struct Spot {
    name: &'static str,
    pane: (f32, f32),
    stand: Stand,
}

/// The Thread of `thread_of_turns` with `LONG` turns, a turn at work under it, and the reader at its end.
fn open_long(cx: &mut TestAppContext, pane: (f32, f32)) -> Opened {
    let _longer = Longer::of(LONG);
    let opened = open_the_thread(cx, pane, at_work());
    let rows = cx.update(|cx| opened.view.read(cx).rows.len());
    assert!(rows >= 300, "the long Thread has rows to read: {rows}");
    opened
}

/// The reader is where `stand` says, at rest.
fn stand_in(opened: &Opened, cx: &mut TestAppContext, stand: Stand) {
    match stand {
        Stand::Above(by) => {
            let gone = opened.put(cx, Start::Above(by));
            assert!(gone >= by, "the reader is {by} points over the end: {gone}");
        }
        Stand::Jumped => {
            let item = messages(cx, &opened.view)[1];
            assert!(built_from(opened, cx) > item, "the message that the list is taken to is not built: {item}");
            cx.update(|cx| opened.view.update(cx, |view, cx| view.glide_to(item, cx)));
            opened.settle(cx, 800);
        }
        Stand::Middle | Stand::First => {
            cx.update(|cx| {
                opened.view.update(cx, |view, cx| {
                    let lead = usize::from(view.from > 0);
                    let row = lead + if matches!(stand, Stand::First) { 0 } else { view.rows.len() / 2 };
                    view.list.update(cx, |list, cx| list.scroll_to_item_at(row, 10.0, cx));
                });
            });
            // The first rows that are built, drawn, are what asks for the rows before them to be built (`cursor::recorded_part`): the reader of the middle has the rows he stands on measured and
            // is at rest, and the reader at the first rows is given ONE frame, so that the rows that come over him come in the frames that are judged.
            if matches!(stand, Stand::First) {
                opened.draw(cx);
            } else {
                opened.settle(cx, 600);
            }
        }
    }
}

/// The first item that is built.
fn built_from(opened: &Opened, cx: &mut TestAppContext) -> usize {
    cx.update(|cx| opened.view.read(cx).from)
}

/// The message at the top of the list, the block of it, and how far into it the list stands.
#[derive(Clone, Copy, Debug)]
struct Here {
    item: usize,
    part: usize,
    offset: f32,
}

impl Here {
    fn of(opened: &Opened, cx: &mut TestAppContext) -> Here {
        let seen = look(opened, cx);
        let (item, part) = seen.rows.first().expect("a row stands at the top of the list").key;
        Here { item, part, offset: seen.anchor.1 }
    }

    fn same_as(&self, other: &Here) -> bool {
        self.item == other.item && self.part == other.part && (self.offset - other.offset).abs() <= SAME
    }

    fn words(&self) -> String {
        format!("item {} block {} at {:.1}", self.item, self.part, self.offset)
    }
}

/// What a scenario found.
struct Reading {
    walk: Walk,
    was: Here,
    is: Here,
    /// How far the rows that were painted in two frames in a row moved.
    painted: Painted,
    /// The first item that was built when the reader stood, and the first that is built after the walk: less where the rows before it were built under the reader's eye.
    built: (usize, usize),
}

impl Reading {
    /// What is wrong, in words. A reader who has the pane made narrower has the rows below him wrap again, so that the message he reads is asked to be the same and no more
    /// (`strict` is false).
    fn faults(&self, strict: bool) -> Vec<String> {
        let walk = &self.walk;
        let mut faults = Vec::new();
        if walk.jumps > 0 {
            faults.push(format!(
                "{}: {} of {} frames moved a row in sight by more than the hand gave, the worst by {:+.1} points (the first in frame {})",
                walk.name,
                walk.jumps,
                walk.frames,
                walk.worst,
                walk.first.map_or("-".to_string(), |at| at.to_string())
            ));
        }
        if (self.was.item, self.was.part) != (self.is.item, self.is.part) || (strict && (self.was.offset - self.is.offset).abs() > SAME) {
            faults.push(format!("{}: the list stood at {} and stands at {}", walk.name, self.was.words(), self.is.words()));
        }
        if strict && (self.painted.worst > SAME || self.painted.strays > 0) {
            faults.push(format!(
                "{}: a row that was painted moved by {:.1} points between two frames, and {} moved apart from the rest{}",
                walk.name,
                self.painted.worst,
                self.painted.strays,
                self.painted.first.as_ref().map_or(String::new(), |first| format!(" (the first: {first})"))
            ));
        }
        faults
    }
}

/// How far the rows that were painted in two frames in a row moved.
#[derive(Default)]
struct Painted {
    /// The farthest that the rows moved together, in a frame.
    worst: f32,
    /// How many rows moved otherwise than the rest, in all.
    strays: usize,
    /// The first of them: the message, the pair of frames and how far it went against the rest.
    first: Option<String>,
}

/// How far the rows that are one row of the list moved between two frames in a row. The end of a block is not read: it is measured from the bottom of the list, which a card that takes room
/// from the field moves while no row goes anywhere.
fn painted_moves(snaps: &[Snap]) -> Painted {
    let mut painted = Painted::default();
    for (frame, pair) in snaps.windows(2).enumerate() {
        let moves: Vec<(usize, f32)> = pair[0]
            .rows
            .iter()
            .filter(|(item, ..)| pair[0].single.contains(item) && pair[1].single.contains(item))
            .filter_map(|(item, top, _)| pair[1].top_of(*item).map(|now| (*item, now - top)))
            .collect();
        let Some(scroll) = super::super::scroll_scan::mode(&moves.iter().map(|(_, by)| *by).collect::<Vec<f32>>()) else { continue };
        painted.worst = painted.worst.max(scroll.abs());
        for (item, by) in moves.iter().filter(|(_, by)| (by - scroll).abs() > 1.0) {
            painted.strays += 1;
            painted.first.get_or_insert_with(|| format!("message {item} between the frames {frame} and {}, {by:+.1} against {scroll:+.1}", frame + 1));
        }
    }
    painted
}

/// The long Thread, the reader where `spot` says, and `frames` frames in which `play` does what the agent and the window do in each (it says whether it drew a frame of its own). The hand gives nothing.
fn reads(cx: &mut TestAppContext, spot: Spot, frames: usize, rules: Rules, mut play: impl FnMut(usize, &Opened, &mut TestAppContext) -> bool) -> Reading {
    let opened = open_long(cx, spot.pane);
    header();
    let built = built_from(&opened, cx);
    stand_in(&opened, cx, spot.stand);
    assert!(!opened.read(cx).follows, "{}: the reader is not at the end", spot.name);
    let was = Here::of(&opened, cx);
    let name = format!("{}/{}", spot.name, spot.stand.label());
    let mut snaps = vec![opened.read(cx)];
    let done = walk(cx, &opened, &name, spot.pane, frames, rules, |k, opened, cx| {
        snaps.push(opened.read(cx));
        let drew = play(k, opened, cx);
        if drew {
            snaps.push(opened.read(cx));
        }
        (0.0, drew)
    });
    snaps.push(opened.read(cx));
    let is = Here::of(&opened, cx);
    let painted = painted_moves(&snaps);
    report(&done, &opened, cx);
    record(&format!(
        "reading\t{name}\t{}x{}\t{}\t{}\t{:.1}\t{}\t{}\t{:+.1}\tbuilt from {built} to {}",
        spot.pane.0,
        spot.pane.1,
        was.words(),
        is.words(),
        painted.worst,
        painted.strays,
        done.jumps,
        done.worst,
        built_from(&opened, cx)
    ));
    Reading { walk: done, was, is, painted, built: (built, built_from(&opened, cx)) }
}

// ---- what the agent says and the window does -----------------------------------------------------------------------------------------------

/// What the agent says is heard and the frame is drawn, with the card that asks docked over the field as the window does it.
fn asks(cx: &mut TestAppContext, opened: &Opened, told: Vec<Event>) -> bool {
    cx.update_window(opened.handle, |_, window, cx| {
        opened.terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        opened.view.update(cx, |view, cx| {
            view.sync(cx);
            view.ask_sync(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
    true
}

/// What the agent says is heard and the frame is drawn.
fn says(cx: &mut TestAppContext, opened: &Opened, told: Vec<Event>) -> bool {
    hear(cx, opened.handle, &opened.terminal, &opened.view, told);
    true
}

fn a_question() -> Event {
    Event::Ask { id: 7, what: AskKind::Question, title: "Which parser?".into(), details: vec![], offers: vec!["Hand-written".into(), "nom".into()], shape: chat::Shape::default() }
}

/// A question comes over the field in the frame 8 and is answered in the frame 50.
fn a_question_is_asked(k: usize, opened: &Opened, cx: &mut TestAppContext) -> bool {
    match k {
        8 => asks(cx, opened, vec![a_question()]),
        50 => says(cx, opened, vec![Event::Answered { id: 7, label: Some("nom".into()), ok: true }]),
        _ => false,
    }
}

/// The fourteen lines of what a call printed.
fn printed() -> Vec<Detail> {
    (1..=14).map(|n| Detail::Output(format!("test line {n} ... ok"))).collect()
}

/// The agent asks leave for a call in the frame 8, and the person presses `Allow once` on the card in the frame 40: the card goes when the agent says it heard, and the call ends with its output and an
/// answer. A second call asks in the frame 70 and the agent answers it by itself (it was allowed at the agent's own screen) in the frame 90.
fn leave_is_asked(k: usize, opened: &Opened, cx: &mut TestAppContext) -> bool {
    let ask = |id: u64| permission(id, "cargo test --release", "execute", vec![Detail::Output("$ cargo test --release".into())]);
    match k {
        8 => asks(cx, opened, ask(7)),
        40 => {
            forget_told();
            cx.update_window(opened.handle, |_, window, cx| click_on(window, cx, "chat-ask-7-0")).expect("the window is open");
            assert!(
                said_so().iter().any(|said| matches!(said, chat::Input::Answer { ask: 7, choice: Some(0) })),
                "the press on Allow once was told to the agent: {:?}",
                said_so()
            );
            true
        }
        44 => says(cx, opened, vec![Event::Answered { id: 7, label: Some("Allow once".into()), ok: true }]),
        48 => says(cx, opened, vec![Event::ToolEnded { id: "call-7".into(), title: "cargo test --release".into(), ok: true, details: printed(), stopped: false }]),
        52 => says(cx, opened, vec![said(format!("The tests pass. {}", "word ".repeat(30)), true)]),
        70 => asks(cx, opened, ask(8)),
        90 => says(cx, opened, vec![Event::Answered { id: 8, label: Some("Allow once".into()), ok: true }]),
        94 => says(cx, opened, vec![Event::ToolEnded { id: "call-8".into(), title: "cargo test --release".into(), ok: true, details: printed(), stopped: false }]),
        _ => false,
    }
}

// ---- the scenarios -------------------------------------------------------------------------------------------------------------------------

/// Every stand of the reader for one scenario, told first and pinned after: the faults of all of them at once.
fn every_stand(
    cx: &mut TestAppContext,
    name: &'static str,
    pane: (f32, f32),
    frames: usize,
    mut play: impl FnMut(usize, &Opened, &mut TestAppContext) -> bool,
) -> Vec<String> {
    let mut faults = Vec::new();
    for stand in STANDS {
        let found = reads(cx, Spot { name, pane, stand }, frames, PAD_RULES, &mut play);
        faults.extend(found.faults(true));
    }
    faults
}

#[gpui_kit::test]
fn a_question_over_the_field_moves_nothing_a_reader_of_a_long_thread_is_reading(cx: &mut TestAppContext) {
    let mut faults = Vec::new();
    for (name, pane) in [("ask_at_once", BIG), ("ask_at_once_tall", TALL)] {
        faults.extend(every_stand(cx, name, pane, 90, a_question_is_asked));
    }
    assert!(faults.is_empty(), "the Thread did not keep the reader's place:\n{}", faults.join("\n"));
}

#[gpui_kit::test]
fn a_question_whose_room_comes_by_degrees_moves_nothing_a_reader_of_a_long_thread_is_reading(cx: &mut TestAppContext) {
    let _by_degrees = room_by_degrees_in_test();
    let mut faults = Vec::new();
    for (name, pane) in [("ask_by_degrees", BIG), ("ask_by_degrees_tall", TALL)] {
        faults.extend(every_stand(cx, name, pane, 90, a_question_is_asked));
    }
    assert!(faults.is_empty(), "the Thread did not keep the reader's place:\n{}", faults.join("\n"));
}

#[gpui_kit::test]
fn a_call_that_asks_leave_and_is_allowed_moves_nothing_a_reader_of_a_long_thread_is_reading(cx: &mut TestAppContext) {
    let mut faults = every_stand(cx, "leave_asked", BIG, 120, leave_is_asked);
    faults.extend(every_stand(cx, "leave_asked_tall", TALL, 120, leave_is_asked));
    assert!(faults.is_empty(), "the Thread did not keep the reader's place:\n{}", faults.join("\n"));
}

#[gpui_kit::test]
fn an_answer_written_under_a_reader_of_a_long_thread_while_the_pane_is_made_narrower_and_wide_again_holds_the_message_he_reads(cx: &mut TestAppContext) {
    let _front = Front::told();
    let narrow = (620.0, BIG.1);
    let mut faults = Vec::new();
    for stand in STANDS {
        let spot = Spot { name: "split_moves", pane: BIG, stand };
        let found = reads(cx, spot, 240, Rules { carry: false, top_only: true }, |k, opened, cx| {
            if k == 80 {
                resize(opened, cx, narrow);
            }
            if k == 160 {
                resize(opened, cx, BIG);
            }
            if k % 3 == 0 { says(cx, opened, vec![said(format!(" And {k} more: {}", "word ".repeat(12)), false)]) } else { false }
        });
        faults.extend(found.faults(false));
    }
    assert!(faults.is_empty(), "the Thread did not keep the reader's place:\n{}", faults.join("\n"));
}

// ---- what changes over the view of a reader of the long Thread -----------------------------------------------------------------------------

#[gpui_kit::test]
fn a_run_that_opens_above_the_view_of_a_long_thread_moves_nothing_in_sight(cx: &mut TestAppContext) {
    let _longer = Longer::of(LONG);
    above_the_views(cx, Change::Run, &[("w_run_near", true), ("w_run_far", false)]);
}

#[gpui_kit::test]
fn a_thought_that_opens_above_the_view_of_a_long_thread_moves_nothing_in_sight(cx: &mut TestAppContext) {
    let _longer = Longer::of(LONG);
    above_the_views(cx, Change::Thought, &[("w_thought_near", true), ("w_thought_far", false)]);
}

#[gpui_kit::test]
fn a_command_card_that_opens_above_the_view_of_a_long_thread_moves_nothing_in_sight(cx: &mut TestAppContext) {
    let _longer = Longer::of(LONG);
    above_the_views(cx, Change::Command, &[("w_command_near", true), ("w_command_far", false)]);
}

#[gpui_kit::test]
fn a_picture_that_comes_late_above_the_view_of_a_long_thread_moves_nothing_in_sight(cx: &mut TestAppContext) {
    let _longer = Longer::of(LONG);
    above_the_views(cx, Change::Picture, &[("w_picture_near", true), ("w_picture_far", false)]);
}

#[gpui_kit::test]
fn a_run_or_a_thought_that_opened_above_is_climbed_into_in_a_long_thread_without_a_jump(cx: &mut TestAppContext) {
    let _longer = Longer::of(LONG);
    climbs_into(cx, Change::Run, [("w2_run_near", 0), ("w2_run_far", 14)]);
    climbs_into(cx, Change::Thought, [("w2_thought_near", 0), ("w2_thought_far", 14)]);
}

#[gpui_kit::test]
fn a_command_card_or_a_picture_that_changed_above_is_climbed_into_in_a_long_thread_without_a_jump(cx: &mut TestAppContext) {
    let _longer = Longer::of(LONG);
    climbs_into(cx, Change::Command, [("w2_command_near", 0), ("w2_command_far", 14)]);
    climbs_into(cx, Change::Picture, [("w2_picture_near", 0), ("w2_picture_far", 14)]);
}

// ---- the rows that are built over a reader of the first rows ---------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_reader_at_the_first_message_of_a_long_thread_has_the_earlier_rows_built_over_him_and_stays_where_he_reads(cx: &mut TestAppContext) {
    let found = reads(cx, Spot { name: "at_rest", pane: BIG, stand: Stand::First }, 40, PAD_RULES, |_, _, _| false);
    let faults = found.faults(true);
    assert!(faults.is_empty(), "the Thread did not keep the reader's place:\n{}", faults.join("\n"));
    assert!(found.built.1 < found.built.0, "the rows before the first were built when the reader came to them: {:?}", found.built);
}

/// A reader `rows` rows under the first row that is built, at rest, who climbs by hand for `frames` frames: the pad of a touchpad, or the notches of a wheel. The rows before the first come
/// in sight at the end of the climb and are built while the hand goes on (`cursor::recorded_part`).
fn climbs_to_the_first_rows(cx: &mut TestAppContext, name: &str, by_wheel: bool, rows: usize, frames: usize) -> (Walk, (usize, usize)) {
    let opened = open_long(cx, BIG);
    header();
    let built = built_from(&opened, cx);
    cx.update(|cx| {
        opened.view.update(cx, |view, cx| {
            let lead = usize::from(view.from > 0);
            view.list.update(cx, |list, cx| list.scroll_to_item_at(lead + rows, 10.0, cx));
        });
    });
    opened.settle(cx, 600);
    assert_eq!(built_from(&opened, cx), built, "{name}: the reader is far from the first rows, and nothing is built over him yet");
    let line = cx.update_window(opened.handle, |_, window, _| f32::from(window.line_height())).expect("the window is open");
    let rules = Rules { carry: by_wheel, top_only: false };
    let done = walk(cx, &opened, name, BIG, frames, rules, |k, opened, cx| {
        if !by_wheel {
            send(opened, cx, pad(PAD));
            (PAD, false)
        } else if k % 6 == 0 {
            send(opened, cx, notch(1.0));
            (line, false)
        } else {
            (0.0, false)
        }
    });
    report(&done, &opened, cx);
    (done, (built, built_from(&opened, cx)))
}

#[gpui_kit::test]
fn a_reader_who_climbs_by_hand_to_the_first_rows_of_a_long_thread_has_the_earlier_ones_built_over_him_without_a_jump(cx: &mut TestAppContext) {
    let mut faults = Vec::new();
    for (name, by_wheel, rows, frames) in [("climb_pad", false, 24, 330), ("climb_notch", true, 12, 480)] {
        let (done, built) = climbs_to_the_first_rows(cx, name, by_wheel, rows, frames);
        record(&format!("climbed\t{name}\tbuilt from {} to {}\tmoved {:.0} of {:.0}", built.0, built.1, done.moved, done.gave));
        if done.jumps > 0 {
            faults.push(format!("{name}: {} of {} frames moved a row in sight by more than the hand gave, the worst by {:+.1} points", done.jumps, done.frames, done.worst));
        }
        if built.1 >= built.0 {
            faults.push(format!("{name}: the climb did not come to the first rows that are built, so that nothing was built over it: {built:?}"));
        }
        if done.moved < 0.8 * done.gave {
            faults.push(format!("{name}: the list followed the hand for {:.0} of the {:.0} points that it gave", done.moved, done.gave));
        }
    }
    assert!(faults.is_empty(), "the Thread did not keep the reader's place:\n{}", faults.join("\n"));
}

#[gpui_kit::test]
fn a_reader_who_jumped_to_an_earlier_message_of_a_long_thread_is_not_taken_back_to_the_end_by_what_the_agent_writes(cx: &mut TestAppContext) {
    let _front = Front::told();
    let spot = Spot { name: "jumped_stream", pane: BIG, stand: Stand::Jumped };
    let found = reads(cx, spot, 180, PAD_RULES, |k, opened, cx| {
        if k % 3 == 0 { says(cx, opened, vec![said(format!(" And {k} more: {}", "word ".repeat(12)), false)]) } else { false }
    });
    let faults = found.faults(true);
    assert!(faults.is_empty(), "the Thread did not keep the reader's place:\n{}", faults.join("\n"));
}

/// A reader who is at the line that offers the earlier rows (as `Home` leaves him) has them built over him when the rows under the line are drawn: the first message that is built stands
/// where he saw it under the line in every frame after, and in no frame of the rows coming does it stand at the top of the list (`ChatView::widen_to`, `Spans::take_hold`).
#[gpui_kit::test]
fn a_reader_at_the_line_that_offers_the_earlier_rows_of_a_long_thread_sees_the_first_message_stand_where_it_stood_in_every_frame(cx: &mut TestAppContext) {
    let opened = open_long(cx, BIG);
    header();
    let first = built_from(&opened, cx);
    let item = cx.update(|cx| opened.view.read(cx).rows.first().expect("rows are built").ix);
    assert_eq!(item, first, "the first row that is built is the first item that is built");
    cx.update(|cx| opened.view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item_at(0, 0.0, cx))));
    let mut snaps = vec![opened.draw(cx)];
    for _ in 0..12 {
        snaps.push(opened.frame(cx));
    }
    let at = snaps[0].top_of(item).expect("the first message that is built is in sight under the line that offers the earlier ones");
    let tops: Vec<String> = snaps.iter().map(|snap| snap.top_of(item).map_or("-".to_string(), |top| format!("{top:.1}"))).collect();
    let worst = snaps.iter().filter_map(|snap| snap.top_of(item)).map(|top| (top - at).abs()).fold(0.0_f32, f32::max);
    let after = built_from(&opened, cx);
    record(&format!("door\tthe first message stood at {at:.1} and in each frame at {}\tbuilt from {first} to {after}\tworst {worst:.1}", tops.join(" ")));
    assert!(after < first, "the rows before the first were built when the reader came to the line that offers them: from {first} to {after}");
    assert!(worst <= SAME, "the first message that was built did not stay where the reader saw it under the line: {at:.1} and then {}", tops.join(" "));
}
