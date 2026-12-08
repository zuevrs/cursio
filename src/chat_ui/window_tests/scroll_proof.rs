//! What carries the jump (`fix162_thread_scroll_jumps`, t2). The scan (`scroll_scan`) found that ONE wheel event from the exact end of a Thread
//! moves every row by what the hand moved PLUS the padding of the list (`S4` over the first row and `END` under the last), and by `TODOS_ROOM` more
//! where the drawer of to-dos is open (it is part of the padding over the first row). From a place above the end the
//! same event moves the rows by exactly what the hand moved. The rule these tests hold is the one the owner's recording asks for: the list
//! must not move by more than the hand moves it.
//!
//! The tests:
//! * the rule itself, for every scene of the scan that jumped (RED with the range that the library's wheel mask measures, GREEN with the one
//!   of Cursio's scroller, with the first jump told row by row; `CURSIO_LIBRARY_RANGE=1` in the environment of a run asks for the library's);
//! * the heights that could have carried the jump, measured and written down (the room under the last row, the footer, the line that says
//!   New, the padding), none of which is the carrier: they are what the scan ruled out by variation;
//! * the cause on the Thread itself: with the library's range asked for, the first event from the end moves the rows by the padding of the list, the
//!   larger of it and the hand (the handler of the Thread's list is the kit's `ScrollBounce` since build308, F02; the copy of the mask that stood there
//!   before took both), the band held still;
//! * the cause on its own: the library's `MessageScroller` with no Cursio round it, padded `pt` over its rows and `pb` under them, takes the
//!   first event from its end by `pt + pb` more than the hand (kit 0.7.3) or by the larger of the hand and `pt + pb` (kit 0.8.1, where the
//!   `ScrollBounce` that wraps the list took the mask's place; build197, k3). The mask measures the range of the list from the rows alone, and so
//!   does the bounce, while the list's own scroll clamps with the padding in it, so the first event upward from the padded end leaves the padding
//!   in one frame;
//! * and its twin, with Cursio's scroller in place of the library's, which moves the rows by exactly what the hand moved.

use super::scroll_scan::*;
use super::*;
use crate::probe;
use gpui_kit::component::message_scroller as kit;
use std::io::Write as _;

/// What the kit's wheel mask makes of one notch of a wheel, and what the glide of a notch gives in all: the window's line height.
const NOTCH: f32 = 26.0;

/// How far the hand moved the list.
fn wanted(hand: Wheel) -> f32 {
    match hand {
        Wheel::Pixels(by) => by,
        Wheel::Notch => NOTCH,
    }
}

/// A line of what the proof measured: to the output, and to the file that `CURSIO_PROOF_TXT` names (appended) where it is set.
fn note(line: &str) {
    eprintln!("{line}");
    if let Some(path) = std::env::var_os("CURSIO_PROOF_TXT") {
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).expect("the notes can be written");
        writeln!(file, "{line}").expect("the notes can be written");
    }
}

/// The panes that the scan drew one scene in: the label of the size and its two hands.
type Panes = &'static [(&'static str, (f32, f32))];

/// The scenes of the scan in which the reader can scroll, and the panes that the scan drew each in.
const SCENES: [(&str, Panes); 7] = [
    ("rec_short", &[("840x700", BIG), ("410x600", SMALL)]),
    ("rec_short_new", &[("840x700", BIG)]),
    ("rec_long", &[("840x700", BIG), ("410x600", SMALL)]),
    ("tools_thought", &[("840x700", BIG), ("410x600", SMALL)]),
    ("at_work", &[("840x700", BIG), ("410x600", SMALL)]),
    ("find", &[("840x700", BIG)]),
    ("todos", &[("840x700", BIG)]),
];

/// The scenes of `SCENES` that each piece of the rule takes, so that the pieces between them are all of them (`the_pieces_of_the_rule_hold_every_scene_of_the_scan`).
const PIECES: [&[&str]; 4] = [&["rec_short", "rec_short_new"], &["rec_long", "find"], &["tools_thought", "todos"], &["at_work"]];

/// The rule for the scenes `taken`, every pane that the scan drew each in and four hands from the exact end. The 36 frames of each scan are the proof (what moves
/// after the frame that heard the event is what it looks for) and the window of each is opened and settled in the stepped clock's own time, so none is cut: the
/// rule is a test for each of `PIECES`, which the gate deals out, and not one test that holds all eleven panes (it took 20 seconds alone).
fn one_event_moves_the_rows_by_what_the_hand_moved_in(cx: &mut TestAppContext, taken: &[&str]) {
    let mut faults: Vec<String> = Vec::new();
    let mut first_told = String::new();
    for (name, panes) in SCENES.iter().filter(|(name, _)| taken.contains(name)) {
        for (label, pane) in panes.iter() {
            let opened = scene_named(name).open(cx, *pane);
            for hand in [Wheel::Pixels(2.0), Wheel::Pixels(8.0), Wheel::Pixels(40.0), Wheel::Notch] {
                opened.put(cx, Start::End);
                let scan = opened.scan(cx, hand);
                let (by, want, after) = (scan.moved_in_the_frame(), wanted(hand), scan.moved_afterwards());
                // A notch of a wheel glides since build308 (`scroller/wheel.rs`): the frame that hears it holds a fifth of it and the rest comes in the next ten. The rule
                // for it is the same rule counted over the whole glide: all of the notch and no more, no frame that moves the rows by more than the notch (the padding is
                // in none of them), and nothing after the glide is over (a third of a second).
                let late: f32 = scan.steps().iter().skip(20).map(|step| step.scroll).sum();
                let gliding = hand == Wheel::Notch;
                // Mended to the new fact: a hand of up to four points from the exact end is taken back by the Thread once it has been off for a quarter of a second, so what moves after the
                // frame that heard it is the hand's own way back (`Wheel::afterwards`), and a longer hand still leaves the rows where it put them.
                let fault = if gliding { (scan.total() - want).abs() > 1.0 || scan.largest().abs() > want + 1.0 || late.abs() > 1.0 } else { (by - want).abs() > 1.0 || (after - hand.afterwards()).abs() > 1.0 };
                if fault {
                    faults.push(if gliding {
                        format!(
                            "{name} {label}, hand {}: the rows went {:.1} in all (the hand: {want:.1}), the frame that moved them most {:.1}, and {late:.1} after a third of a second",
                            hand.label(),
                            scan.total(),
                            scan.largest(),
                        )
                    } else {
                        format!(
                            "{name} {label}, hand {}: the rows went {by:.1} in the frame that heard the event, {:+.1} more than the hand ({want:.1}), and {after:.1} after it",
                            hand.label(),
                            by - want,
                        )
                    });
                    if first_told.is_empty() {
                        first_told = format!("{name} {label}, hand {}, frame by frame:\n{}", hand.label(), describe(&scan.snaps[0], &scan.snaps[1]));
                    }
                }
            }
        }
    }
    assert!(
        faults.is_empty(),
        "{} runs moved the list by more than the hand moved it (the padding of the list is {} over the first row and {} under the last, {} more over the first where the drawer of to-dos is open):\n{}\n\nthe first of them:\n{first_told}",
        faults.len(),
        S4,
        END,
        TODOS_ROOM,
        faults.join("\n"),
    );
}

#[gpui_kit::test]
fn one_event_from_the_exact_end_moves_every_row_by_what_the_hand_moved_part_1_of_4(cx: &mut TestAppContext) {
    one_event_moves_the_rows_by_what_the_hand_moved_in(cx, PIECES[0]);
}

#[gpui_kit::test]
fn one_event_from_the_exact_end_moves_every_row_by_what_the_hand_moved_part_2_of_4(cx: &mut TestAppContext) {
    one_event_moves_the_rows_by_what_the_hand_moved_in(cx, PIECES[1]);
}

#[gpui_kit::test]
fn one_event_from_the_exact_end_moves_every_row_by_what_the_hand_moved_part_3_of_4(cx: &mut TestAppContext) {
    one_event_moves_the_rows_by_what_the_hand_moved_in(cx, PIECES[2]);
}

#[gpui_kit::test]
fn one_event_from_the_exact_end_moves_every_row_by_what_the_hand_moved_part_4_of_4(cx: &mut TestAppContext) {
    one_event_moves_the_rows_by_what_the_hand_moved_in(cx, PIECES[3]);
}

#[test]
fn the_pieces_of_the_rule_hold_every_scene_of_the_scan() {
    let mut taken: Vec<&str> = PIECES.iter().flat_map(|piece| piece.iter().copied()).collect();
    let mut scenes: Vec<&str> = SCENES.iter().map(|(name, _)| *name).collect();
    taken.sort_unstable();
    scenes.sort_unstable();
    assert_eq!(taken, scenes, "each scene of the scan is in one piece of the rule, and in no more");
}

#[gpui_kit::test]
fn the_heights_that_could_have_carried_the_jump_are_written_down(cx: &mut TestAppContext) {
    note("heights\tthing\tpoints");
    note(&format!("heights\tS4 (the list's padding over the first row)\t{S4}"));
    note(&format!("heights\tEND (the list's padding under the last row)\t{END}"));
    note(&format!("heights\tTODOS_ROOM (added to the padding over the first row while the drawer of to-dos is open)\t{TODOS_ROOM}"));
    note(&format!("heights\tNEW_LINE_ROW (the line that says New, without its gap)\t{}", rows::NEW_LINE_ROW));
    note(&format!("heights\tlive_line::ROOM (the line of the agent at work)\t{}", super::super::live_line::ROOM));
    for name in ["rec_short_new", "at_work"] {
        let opened = scene_named(name).open(cx, BIG);
        opened.put(cx, Start::End);
        let snap = opened.read(cx);
        note(&format!("heights\t{name}: the box of the list\t{:.1} .. {:.1} ({:.1} tall)", snap.top, snap.bottom, snap.bottom - snap.top));
        note(&format!("heights\t{name}: the room under the end that the frame meant\t{:.1}", snap.room));
        if let Some(line) = snap.line {
            let (_, _, _, tall, ..) = probe::drawn_of("chat-new-line").expect("the line is drawn");
            note(&format!("heights\t{name}: the line that says New is drawn from {line:.1} and is {tall:.1} tall"));
        }
        let gaps: Vec<(usize, f32)> = cx.update(|cx| opened.view.read(cx).slots.iter().enumerate().map(|(at, slot)| (at, slot.gap)).collect());
        for (item, top, bottom) in snap.seen() {
            let gap = gaps.get(*item).map_or(0.0, |(_, gap)| *gap);
            note(&format!("heights\t{name}: item {item} is drawn from {top:.1} to {bottom:.1}: {:.1} tall, with {gap:.1} of room above it\t{:.1}", bottom - top, bottom - top));
        }
        // The footer's row can be empty (no height): what the numbers need is that some row has one.
        assert!(snap.rows.iter().any(|(_, top, bottom)| bottom - top > 0.0), "{name}: a row has a height");
    }
}

/// Which scroller draws the bare list: the library's own (the pin of the fault) or Cursio's (`chat_ui/scroller.rs`, the mend).
enum Which {
    Library(Entity<kit::MessageScrollerState>),
    Own(Entity<MessageScrollerState>),
}

/// A list of 40 rows of 40 points, with `pt` over the first and `pb` under the last, and nothing round it: what the first event from its end does.
struct Bare {
    which: Which,
    pt: f32,
    pb: f32,
}

impl Render for Bare {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        probe::forget_named("bare-row-");
        let row = |ix: usize, _: &mut Window, _: &mut App| probe::named(div().h(px(40.0)).w_full(), move || format!("bare-row-{ix}"));
        let row_style = StyleRefinement::default().pb(px(0.0));
        match &self.which {
            Which::Library(list) => kit::MessageScroller::new("bare", list.clone(), row)
                .jump_button(false)
                .scrollbar(false)
                .with_row_style(row_style)
                .with_list_style(StyleRefinement::default().pt(px(self.pt)).pb(px(self.pb)))
                .into_any_element(),
            Which::Own(list) => MessageScroller::new("bare", list.clone(), row)
                .jump_button(false)
                .with_row_style(row_style)
                .with_list_padding(px(self.pt), px(self.pb))
                .into_any_element(),
        }
    }
}

/// How far the rows of a bare list went in the frame that heard ONE event of `by` points upward from its end; `own` says which scroller it is.
fn bare_list(cx: &mut TestAppContext, own: bool, pt: f32, pb: f32, by: f32) -> f32 {
    let _guard = lock_window();
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
            let which = if own { Which::Own(cx.new(|cx| MessageScrollerState::new(40, cx))) } else { Which::Library(cx.new(|cx| kit::MessageScrollerState::new(40, cx))) };
            cx.new(|_| Bare { which, pt, pb })
        })
        .expect("a window")
    });
    let frame = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        })
        .expect("the window is open");
    };
    let tops = || -> Vec<(usize, f32)> { (0..40).filter_map(|ix| probe::drawn_of(&format!("bare-row-{ix}")).map(|(_, y, ..)| (ix, y))).collect() };
    for _ in 0..4 {
        frame(cx);
    }
    cx.update(|cx| {
        view.update(cx, |bare, cx| match &bare.which {
            Which::Library(list) => list.update(cx, |list, cx| list.scroll_to_end(cx)),
            Which::Own(list) => list.update(cx, |list, cx| list.scroll_to_end(cx)),
        })
    });
    for _ in 0..4 {
        frame(cx);
    }
    let before = tops();
    assert!(before.len() > 3, "rows are drawn: {before:?}");
    cx.update_window(handle, |_, window, cx| window.dispatch_event(Wheel::Pixels(by).event((100.0, 100.0)), cx)).expect("the window is open");
    frame(cx);
    let after = tops();
    let moves: Vec<f32> = before.iter().filter_map(|(ix, y)| after.iter().find(|(at, _)| at == ix).map(|(_, now)| now - y)).collect();
    mode(&moves).expect("rows are drawn in both frames")
}

/// The paddings that the bare lists are tried with: none, over only, under only, one of the Thread's size (`S4` over, `S5` under), and that with the drawer.
const PADDINGS: [(f32, f32); 5] = [(0.0, 0.0), (16.0, 0.0), (0.0, 24.0), (16.0, 24.0), (56.0, 24.0)];

#[gpui_kit::test]
fn the_kits_wheel_mask_does_not_know_the_padding_of_the_list_it_covers(cx: &mut TestAppContext) {
    // A pin of the library, not of Cursio: while it holds, Cursio's own scroller (`chat_ui/scroller.rs`) is what keeps the Thread from jumping.
    // A library that measures the range of its list with the padding in it turns this red: then the copy is not needed any more.
    //
    // Mended to the new fact for gpui-kit 0.8.1 (build197, k3). The library has no wheel mask any more: its list is wrapped in `ScrollBounce`
    // (`gpui-base` `scroll_bounce.rs`), which takes the end of the list from `max_scroll_extent`, the rows alone, as the mask did, so the fault is
    // still there and the copy is still needed; only its size changed. Kit 0.7.3 moved the rows by the hand PLUS the padding (what this test said);
    // kit 0.8.1 moves them by the LARGER of the hand and the padding (measured for hands of 2, 8 and 40 points and the five paddings below: 16
    // for 16 over, 24 for 24 under, 40 for the Thread's own 16 and 24, 80 with the drawer; and the hand alone where the hand is the larger or
    // there is no padding). The name keeps the word `mask` because the docs of the copy (`scroller.rs`) name this test.
    for (pt, pb) in PADDINGS {
        for by in [2.0, 8.0, 40.0] {
            let moved = bare_list(cx, false, pt, pb, by);
            note(&format!("kit\tpadding {pt} over, {pb} under\tthe hand {by}\tthe rows went {moved:.1}"));
            let (padding, expected) = (pt + pb, by.max(pt + pb));
            assert!(
                (moved - expected).abs() < 0.6,
                "padding {pt} over and {pb} under: the rows went {moved:.1}, the hand {by} and the padding {padding}: the library takes the larger of the two with the first event ({expected}), and a hand that is not the larger takes the padding with it"
            );
        }
    }
}

#[gpui_kit::test]
fn the_threads_own_scroller_moves_the_rows_by_what_the_hand_moved_whatever_the_padding(cx: &mut TestAppContext) {
    for (pt, pb) in PADDINGS {
        for by in [2.0, 8.0, 40.0] {
            let moved = bare_list(cx, true, pt, pb, by);
            note(&format!("own\tpadding {pt} over, {pb} under\tthe hand {by}\tthe rows went {moved:.1}"));
            assert!((moved - by).abs() < 0.6, "padding {pt} over and {pb} under: the rows went {moved:.1} for a hand of {by}");
        }
    }
}

#[gpui_kit::test]
fn with_the_range_of_the_library_the_thread_jumps_by_its_padding(cx: &mut TestAppContext) {
    // The cause on the Thread itself: the range that the library's handler measures is the only difference, and the first event from the end then
    // moves the rows by the padding of the list (S4 and END; `TODOS_ROOM` more where the drawer of to-dos is open).
    //
    // Mended to the new fact (build308, F02). The handler of the Thread's list is the kit's `ScrollBounce` again, as for the bare list of the first
    // test of this file, and with it the first event moves the rows by the LARGER of the hand and the padding (40 for a hand of 8; 80 with the
    // drawer), where the copy of the mask that stood here before moved them by both (48 and 88). The band is held still: with it the same event
    // measured 41.5, the 1.5 points being the first throw of its edge, which the kit makes when the list moves by more than the hand (it takes the
    // jump for the list running into its end), and that is the band's, not the range's (`thread_rubber_band` holds the band).
    let _library = scroller::library_range::ask();
    let _still = scroller::band_still::ask();
    for (name, plus) in [("rec_short", S4 + END), ("todos", S4 + END + TODOS_ROOM)] {
        let opened = scene_named(name).open(cx, BIG);
        opened.put(cx, Start::End);
        let scan = opened.scan(cx, Wheel::Pixels(8.0));
        let moved = scan.moved_in_the_frame();
        note(&format!("cause\t{name}\tthe hand 8\tthe rows went {moved:.1}\twith the library's range"));
        let expected = 8.0f32.max(plus);
        assert!((moved - expected).abs() < 1.0, "{name}: the rows went {moved:.1}, and the larger of the hand (8) and the padding is {expected:.1}");
    }
}
