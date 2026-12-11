//! The end of a Thread at work goes up over a move, whatever it is that comes in, and never in one step: after each thing the agent does (a thought, a call, the words of an answer,
//! a block of code, a table, the end of the turn, a call that begins while the last words of the answer still wait to come into view) every frame is drawn and the list's own
//! height is read in it. A list that follows its end goes up by exactly what its rows grew by, so the difference of two frames is the move that a reader sees, and what the
//! frames took of the way in all is set beside what the biggest of them took. A move of the end that `glide` holds is spread over a few frames (the first of them takes a third
//! of the way at most); a step takes all of it in one. The window's motion clock and the executor's are moved by the test, so the numbers are the same in every run. The message
//! that is sent next is not among them: where a sent message goes is another matter (`send_flip.rs`).
//!
//! The fold of a turn's work into one line when the turn ends is not read here: a window test cannot step the clock that the fold runs on (the Thread of a test took 95 points of it in one frame,
//! 400 ms after the end of the turn, and none in the frames before), so what the person sees of it is owed to a real window.
//!
//! The last test was ignored for as long as the first cut of an answer into rows was a step. An answer of more than 1,200 bytes is a row for each of its blocks, and the frame in which an
//! answer is first cut so gives its rows their own boxes, which begin at the height of their rows: what the box of the one row had not yet got to was gone at once (about 250 points where
//! twelve paragraphs come in one piece), and the end went up by it in one frame. The walk finds no step in it now (the end goes up 983.5 points in all and 32.0 in the biggest frame), so it
//! is run with the others and says if the step comes back.

use super::follow_and_line::{began, thread_at_work};
use super::follow_idle::{frames, moment};
use super::*;
use crate::chat::{Detail, Event, How};
use crate::chat_ui::flash_frames::{Recorder, row_key, want};
use crate::widgets;

/// The rows are named for the frames that a run writes down, and not any more when it ends, also when it fails.
struct Wanting;

impl Wanting {
    fn on() -> Self {
        want(true);
        Self
    }
}

impl Drop for Wanting {
    fn drop(&mut self) {
        want(false);
    }
}

/// How long a frame is, in milliseconds.
pub(super) const FRAME: u64 = 17;
/// The pane is tall enough for a row to stay in sight while a turn grows by a screen.
const PANE: f32 = 900.0;
/// A way of fewer points than this is none that a reader sees, and has no step in it.
const NOTICED: f32 = 6.0;
/// The most of a way that one frame may take. A glide takes about 37 per cent of its way in its first frame, the pace of the words and the line under the answer go on
/// in the same frames, and a step takes all of it.
const IN_ONE_FRAME: f32 = 0.6;
/// The most that the end may go in one frame whatever the way is: three lines of text. What goes by more than this in one frame is a hop, also when it is a part of a longer way.
const MOST_IN_A_FRAME: f32 = 60.0;
/// How many of the first frames of a step that was found are written out.
const TRACED: usize = 4;

fn words(count: usize) -> String {
    (0..count).map(|at| format!("word{at} ")).collect()
}

fn paragraphs(count: usize) -> String {
    (0..count).map(|at| format!("Paragraph {at} says {}\n\n", words(24))).collect()
}

const CODE: &str = "\n\nThe loader looks like this:\n\n```rust\nfn load(path: &Path) -> Result<String> {\n    let text = fs::read_to_string(path)?;\n    let text = text.replace(\"\\r\\n\", \"\\n\");\n    Ok(text)\n}\n```\n\nThat is all it does.";

const TABLE: &str = "\n\nWhat each part does:\n\n| part | job |\n| --- | --- |\n| loader | reads the file |\n| parser | makes the tree |\n| printer | writes it back |\n| checker | tells what is wrong |\n";

const LIST: &str = "\n\nThe steps:\n\n- open the file\n- read it whole\n- hand the text to the parser\n- keep the path for the messages\n";

/// One frame, `ms` after the last, written down as the recorder of the flash frames writes a frame down.
fn draw(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, rec: &mut Recorder, ms: u64) {
    if ms > 0 {
        moment(cx, ms);
    }
    cx.update_window(handle, |_, window, cx| {
        crate::probe::forget();
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
    })
    .expect("the window is open");
    let at = widgets::clock_ms();
    cx.update(|cx| rec.look(at, cx));
}

/// How tall the rows of the list were in the last frame that was written down.
fn content(rec: &Recorder) -> f32 {
    rec.frames.last().and_then(|frame| frame.list).map(|list| list.content).expect("a frame of the list was written down")
}

/// The Thread is told `told`, the frame of the news is drawn at once, and `after` more are drawn, one every `FRAME` ms. What comes back is how far the end went up in each of these
/// frames, in points (down is less than nothing).
fn step(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, rec: &mut Recorder, told: Vec<Event>, after: usize) -> Vec<f32> {
    let mut last = content(rec);
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        view.update(cx, |view, cx| view.sync(cx));
    })
    .expect("the window is open");
    let mut moves = Vec::new();
    for at in 0..=after {
        draw(cx, handle, view, rec, if at == 0 { 0 } else { FRAME });
        let now = content(rec);
        moves.push(now - last);
        last = now;
    }
    moves
}

/// Whether the end took a step: the biggest frame took more of the way than `IN_ONE_FRAME` (a way that goes up and comes back is a step by this too), or more than `MOST_IN_A_FRAME`.
fn is_a_step(moves: &[f32]) -> bool {
    let total: f32 = moves.iter().sum();
    let worst = moves.iter().map(|by| by.abs()).fold(0.0_f32, f32::max);
    (worst >= NOTICED && worst > total.abs() * IN_ONE_FRAME) || worst > MOST_IN_A_FRAME
}

/// What the last rows did in the frames of one step (`from` is the place of its first in the recorder, `moves` how far the end went in each): the first four, and the five around the one
/// that went furthest, one line for each: the time, how much of the answer was in view, how tall the row at the end said it was, how tall the list is, and the place and height of the
/// last rows (`ITEM.PART@TOP+HEIGHT`).
fn trace(rec: &Recorder, from: usize, moves: &[f32]) -> String {
    let worst = moves.iter().enumerate().fold((0, 0.0_f32), |most, (at, by)| if by.abs() > most.1 { (at, by.abs()) } else { most }).0;
    let shown = (0..moves.len()).filter(|at| *at < TRACED || at.abs_diff(worst) <= 2);
    shown
        .map(|at| {
            let frame = &rec.frames[from + at];
            let note = frame.note.as_deref().unwrap_or("").split(' ').take(2).collect::<Vec<_>>().join(" ");
            let list = frame.list.map_or(String::new(), |list| format!("content {:.0} in {:.0}", list.content, list.viewport));
            let mut rows: Vec<_> = frame.places.iter().filter_map(|(name, place)| Some((row_key(name)?, place))).collect();
            rows.sort_by_key(|(key, _)| *key);
            let rows: Vec<String> = rows.iter().rev().take(7).rev().map(|((item, part), place)| format!("{item}.{part}@{:.0}+{:.0}", place.y, place.h)).collect();
            format!("{at:>3} {:>5} ms  {:>6.1}  {note}  {list}  {}", frame.ms, moves[at], rows.join(" "))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn ended(id: &str, title: &str, lines: usize) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: (1..=lines).map(|at| Detail::Output(format!("{at}\tline {at} of what it printed"))).collect(), stopped: false }
}

pub(super) fn said(text: &str, fresh: bool) -> Event {
    Event::Said { text: text.into(), fresh }
}

pub(super) fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 3 }
}

/// What one thing that came in did to the end of the Thread: how far the end went up in each frame after it, and the frames of it as `trace` writes them.
pub(super) struct Stepped {
    pub(super) what: String,
    pub(super) moves: Vec<f32>,
    pub(super) trace: String,
}

/// What the agent does, in the order that a turn has it, in a Thread at work in a window that is settled and in front: `setup` is told and drawn to put the Thread in the state that the
/// things after it begin in (it is not read), and `turn` is the thing that is told, the number of frames that are read after it, and what the end did in them against the frame before
/// each.
pub(super) fn table(cx: &mut TestAppContext, setup: Vec<(Vec<Event>, usize)>, turn: Vec<(&str, Vec<Event>, usize)>) -> Vec<Stepped> {
    let _wanting = Wanting::on();
    let _clock = widgets::step_clock_in_test();
    let mut rec = Recorder::default();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread_at_work(12));
    effort_card_frames::bring_to_front(cx, handle);
    frames(cx, handle, &view, PANE);
    for at in 0..41 {
        draw(cx, handle, &view, &mut rec, if at == 0 { 0 } else { FRAME });
    }
    for (told, after) in setup {
        step(cx, handle, &terminal, &view, &mut rec, told, after);
    }
    let mut out = Vec::new();
    for (what, told, after) in turn {
        let from = rec.frames.len();
        let moves = step(cx, handle, &terminal, &view, &mut rec, told, after);
        out.push(Stepped { what: what.to_string(), trace: trace(&rec, from, &moves), moves });
    }
    out
}

/// `table`, read for steps: the test is red when the end of the Thread took one.
fn walk(cx: &mut TestAppContext, setup: Vec<(Vec<Event>, usize)>, turn: Vec<(&str, Vec<Event>, usize)>) {
    let (mut lines, mut steps) = (Vec::new(), Vec::new());
    for one in table(cx, setup, turn) {
        let total: f32 = one.moves.iter().sum();
        let worst = one.moves.iter().map(|by| by.abs()).fold(0.0_f32, f32::max);
        let seen: Vec<String> = one.moves.iter().map(|by| format!("{by:.1}")).collect();
        let line = format!("{}: the end went up {total:.1} in all and {worst:.1} in the biggest frame: {}", one.what, seen.join(" "));
        if is_a_step(&one.moves) {
            steps.push(format!("{line}\n{}", one.trace));
        }
        lines.push(line);
    }
    eprintln!("the end of a thread at work, step by step:\n{}", lines.join("\n"));
    assert!(steps.is_empty(), "the end of the Thread took a step ({} of {} things that came in):\n{}\n\nall of them:\n{}", steps.len(), lines.len(), steps.join("\n\n"), lines.join("\n"));
}

#[gpui_kit::test]
fn the_end_of_a_thread_at_work_goes_up_over_a_move_for_each_thing_that_comes_in(cx: &mut TestAppContext) {
    walk(
        cx,
        Vec::new(),
        vec![
            ("a thought", vec![Event::Thought { text: "Looking at how the loader reads a file first.".into() }], 20),
            ("a call begins", vec![began("c1", "Read src/loader.rs", "read")], 20),
            ("the call ends with six lines", vec![ended("c1", "Read src/loader.rs", 6)], 20),
            ("a command begins", vec![began("c2", "Run cargo test", "execute")], 20),
            ("the command ends with twelve lines", vec![ended("c2", "Run cargo test", 12)], 20),
            ("the first words of the answer", vec![said("The loader reads the whole file at once.", true)], 30),
            ("a second paragraph", vec![said("\n\nThe parser gets the text and the path, so that its messages can name the file.", false)], 30),
            ("a block of code in one piece", vec![said(CODE, false)], 40),
            ("a table in one piece", vec![said(TABLE, false)], 40),
            ("a list in one piece", vec![said(LIST, false)], 40),
        ],
    );
}

#[gpui_kit::test]
fn the_end_of_a_reply_whose_words_are_all_in_view_goes_on_over_a_move_when_the_turn_ends(cx: &mut TestAppContext) {
    walk(
        cx,
        vec![(vec![said("The loader reads the whole file at once.", true)], 40)],
        vec![("the turn ends with all the words in view", vec![done()], 60)],
    );
}

#[gpui_kit::test]
fn the_last_words_of_a_reply_that_wait_to_come_into_view_let_the_end_go_on_over_a_move_when_the_turn_ends(cx: &mut TestAppContext) {
    walk(
        cx,
        vec![(vec![said("The loader reads the whole file at once.", true)], 30), (vec![said(&format!("\n\n{}", paragraphs(3)), false)], 3)],
        vec![("the turn ends with words still to come into view", vec![done()], 60)],
    );
}

#[gpui_kit::test]
fn the_last_words_of_a_reply_that_wait_to_come_into_view_let_the_end_go_on_over_a_move_when_a_call_begins(cx: &mut TestAppContext) {
    walk(
        cx,
        vec![(vec![said("The loader reads the whole file at once.", true)], 30), (vec![said(&format!("\n\n{}", paragraphs(3)), false)], 3)],
        vec![("a call begins with words still waiting", vec![began("c3", "Read src/parser.rs", "read")], 60)],
    );
}

#[gpui_kit::test]
fn an_answer_that_is_first_cut_into_rows_goes_up_over_a_move(cx: &mut TestAppContext) {
    walk(
        cx,
        vec![(vec![said("The loader reads the whole file at once.", true)], 30)],
        vec![("a burst of twelve paragraphs", vec![said(&format!("\n\n{}", paragraphs(12)), false)], 60)],
    );
}

#[gpui_kit::test]
fn the_work_of_a_turn_that_ends_folds_into_its_line_over_a_move(cx: &mut TestAppContext) {
    // The fold of what the turn did (two calls, a command and the words) into the one line that stays when the turn is over: the window's clock is the one that the test moves, and what is read is
    // how far the end of the list went in each frame, from the end of the turn to a second after it.
    walk(
        cx,
        vec![
            (vec![began("c1", "Read src/loader.rs", "read")], 3),
            (vec![ended("c1", "Read src/loader.rs", 6)], 3),
            (vec![began("c2", "Run cargo test", "execute")], 3),
            (vec![ended("c2", "Run cargo test", 12)], 3),
            (vec![said("The loader reads the whole file at once.", true)], 30),
        ],
        vec![("the turn ends after two calls and an answer", vec![done()], 70)],
    );
}
