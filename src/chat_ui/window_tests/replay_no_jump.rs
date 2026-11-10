//! The Thread that comes back from the agent's own screen stands still while its session takes the place of the preview (`build225` item 4: his hand
//! check C123, and what `build211` saw and left under `Seen, not mended`: the Thread's end moved by 28 points when the replay swapped in, and the rows of a
//! long answer came into view over two or three frames).
//!
//! The 28 points were the live line's room (`live_line::ROOM`), and the line was the line of the START: it came 300 ms after the first frame, over the
//! rows of the preview, lifted the end of a pane that keeps no room by its room, and went in the frame in which the agent was up, so the end came down
//! again over 200 ms. The rows of a preview are the Thread already and the field takes words for the agent, so the line does not stand over them any more
//! (`Standing::starts`); a Thread that has no preview has its line as it had.
//!
//! Each test is told to the window as the program of the pane tells it (no agent runs), and every frame of it is written down: where the last thing said
//! was drawn, where a row above it was, where the card of the field was, and whether the live line was there. A frame that went from the one before by
//! more than `STILL` is a move, and a failure says every frame. The card of a switch is the workspace's layer and is not in a Thread's window: what is
//! read here is the Thread alone.

use super::omp_field_stays::{Begins, hello, omp_window};
use super::*;
use crate::chat::{Event, PreviewRow};
use crate::widgets;
use std::time::Duration;

const WIDTH: f32 = 900.0;
/// A pane that keeps no room under its end (under `rest::TALL`): what the end of the Thread takes in is taken from the rows.
const FULL: f32 = 600.0;
/// A pane that keeps room of its own (over `rest::TALL`).
const TALL: f32 = 900.0;
/// How far a thing of the Thread may go from one frame to the next. The boxes are read exactly, so this is no rounding: it is the width of a nudge that
/// no eye sees.
const STILL: f32 = 1.0;
const SESSION: &str = "s-1";
/// A day of the file's own: the rows of the preview carry the times that the file gave them, as `cursio acp` reads them.
const FILE_AT: u64 = 1_700_000_000_000;

fn asked(n: usize) -> String {
    format!("message {n}")
}

fn answered(n: usize) -> String {
    format!("Answer {n}: what was found in the files, in a few words, so that the row is a line or two tall.")
}

/// An answer of thirty paragraphs: more than a dozen blocks, so the list has a row for each of them (`row_blocks`).
fn long_answer(n: usize) -> String {
    (0..30)
        .map(|k| format!("Paragraph {k} of the answer {n}: what was found in the files, said in enough words to take a line or two of the pane."))
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// An answer that is not plain text: a heading, a list, a block of code and a table, the rows whose height the list learns only when it draws them.
fn rich_answer(n: usize) -> String {
    format!(
        "## Answer {n}\n\nWhat was found in the files, in a few words.\n\n- the first file\n- the second file, with `inline code` in it\n- the third\n\n```rust\nfn main() {{\n    println!(\"{n}\");\n}}\n```\n\n| file | lines |\n| --- | --- |\n| a.rs | 10 |\n| b.rs | 20 |\n\nAnd a closing paragraph that takes a line or two of the pane, so that the row ends in text."
    )
}

/// What `cursio acp` reads from the file: what was asked and the answer to it, for each of the answers, with the time that the file gave them.
fn preview_of(answers: &[String]) -> Event {
    Event::Preview {
        rows: answers
            .iter()
            .enumerate()
            .flat_map(|(n, answer)| {
                let at = Some(FILE_AT + n as u64 * 60_000);
                [PreviewRow { user: true, text: asked(n), at }, PreviewRow { user: false, text: answer.clone(), at }]
            })
            .collect(),
    }
}

/// The same as the agent replays them.
fn replay_of(answers: &[String]) -> Vec<Event> {
    answers
        .iter()
        .enumerate()
        .flat_map(|(n, answer)| [Event::User { text: asked(n), queued: false, files: Vec::new() }, Event::Said { text: answer.clone(), fresh: true }])
        .collect()
}

/// The answers of a session that is long enough to fill a pane of any of the heights here (sixteen short exchanges).
fn session_of(count: usize) -> Vec<String> {
    (0..count).map(answered).collect()
}

/// What a frame drew.
#[derive(Clone, Debug)]
struct Stand {
    /// How long after the first frame, on the clock of the motion.
    at: u64,
    /// The top and the bottom of the last thing said, as the rows drew it.
    last: Option<(f32, f32)>,
    /// The top and the bottom of the answer before the last one: a row above the end, whose height the list learns when it draws it.
    above: Option<(f32, f32)>,
    /// The top of the card of the field.
    field: Option<f32>,
    /// The top of the live line, where one is drawn.
    line: Option<f32>,
    /// The log, for a failure to say.
    what: String,
}

/// The window drawn once, `ms` of the clock after the last frame, and what it drew.
fn draw(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, at: u64, ms: u64) -> Stand {
    widgets::advance_clock(Duration::from_millis(ms));
    crate::probe::forget();
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
    let top = |name: &str| crate::probe::drawn_of(name).map(|(_, top, ..)| top);
    let this = view.read(cx);
    let (last, above, what) = match this.terminal.read(cx).chat() {
        Some(log) => {
            let count = log.items.len();
            let span = |back: usize| count.checked_sub(back).and_then(|ix| this.spans.borrow().span_of(ix));
            (
                span(1),
                span(3),
                format!("items {count} ready {} working {} previewing {} swaps {}", log.ready, log.working.is_some(), log.previewing(), log.swaps),
            )
        }
        None => (None, None, "no log".to_string()),
    };
    Stand { at, last, above, field: top("chat-field"), line: top("chat-live-line"), what }
}

/// What the window hears at one moment (milliseconds after the first frame). An empty list is a frame and nothing else.
type Moment = (u64, Vec<Event>);

/// The frames of a script: the window at its size, then for each moment what is heard at it and a frame.
fn play(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, height: f32, script: Vec<Moment>) -> Vec<Stand> {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(WIDTH), px(height)));
        window.bounds_changed(cx);
        let mut at = 0;
        let mut stands = Vec::new();
        for (when, events) in script {
            if !events.is_empty() {
                terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
                view.update(cx, |view, cx| {
                    view.sync(cx);
                    view.note_preview(cx);
                    view.come_back_now(cx);
                });
            }
            stands.push(draw(view, window, cx, when, when - at));
            at = when;
        }
        stands
    })
    .unwrap()
}

/// The moments of a Thread that goes back to a session: the first frame with the rows of the preview, the frames of a start that is quick and of one that is
/// slow, the count of what the agent will tell at 50 ms, what it tells (behind the rows) at 300, and at 700 ms the swap: the agent is up. The frames after it
/// are the ones of a start (17 ms apart) and then the ones that a glide of 200 ms and the 300 ms of the line's wait would fall in.
fn script_of(answers: &[String]) -> Vec<Moment> {
    let mut script: Vec<Moment> =
        [0, 17, 33, 50, 100, 200, 300, 400, 600, 700, 717, 733, 750, 783, 833, 900, 1000, 1100, 1300, 1600].into_iter().map(|at| (at, Vec::new())).collect();
    let mut also = |at: u64, events: Vec<Event>| script.iter_mut().find(|(when, _)| *when == at).expect("a moment").1.extend(events);
    also(50, vec![Event::Loading { total: 2 * answers.len() as u64 + 8 }]);
    also(300, replay_of(answers));
    also(700, vec![hello(true, Some(SESSION)), Event::Resumed { loaded: true, told: 0 }]);
    script
}

/// A Thread that goes back to `SESSION` in a pane of `height`, with the rows of `answers` as its preview and then as its replay; the agent is up at 700 ms
/// and idle, as it is after the screen's work was broken off.
fn come_back(cx: &mut TestAppContext, height: f32, answers: &[String]) -> Vec<Stand> {
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked(SESSION), vec![Event::Reset, hello(false, Some(SESSION)), preview_of(answers)]);
    play(cx, handle, &terminal, &view, height, script_of(answers))
}

fn point(value: Option<f32>) -> String {
    value.map_or("      -".to_string(), |top| format!("{top:>7.1}"))
}

/// Every frame, one to a line, for a failure to say.
fn timeline(stands: &[Stand]) -> String {
    let pair = |span: Option<(f32, f32)>| span.map_or("      -       -".to_string(), |(top, bottom)| format!("{top:>7.1} {bottom:>7.1}"));
    stands
        .iter()
        .map(|stand| {
            format!(
                "{:>5} ms | last {} | above {} | field {} | line {} | {}",
                stand.at,
                pair(stand.last),
                pair(stand.above),
                point(stand.field),
                point(stand.line),
                stand.what
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn note(out: &mut Vec<String>, at: u64, what: &str, before: Option<f32>, after: Option<f32>) {
    match (before, after) {
        (Some(before), Some(after)) if (after - before).abs() > STILL => out.push(format!("{at} ms: {what} went from {before:.1} to {after:.1} ({:+.1})", after - before)),
        (Some(_), None) => out.push(format!("{at} ms: {what} is no longer drawn")),
        (None, Some(_)) => out.push(format!("{at} ms: {what} is drawn, and was not")),
        _ => {}
    }
}

/// What moved by more than `STILL` between two frames, in words.
fn moves(stands: &[Stand]) -> Vec<String> {
    let mut out = Vec::new();
    for pair in stands.windows(2) {
        let (before, after) = (&pair[0], &pair[1]);
        note(&mut out, after.at, "the top of the last answer", before.last.map(|last| last.0), after.last.map(|last| last.0));
        note(&mut out, after.at, "the bottom of the last answer", before.last.map(|last| last.1), after.last.map(|last| last.1));
        note(&mut out, after.at, "the top of a row above it", before.above.map(|above| above.0), after.above.map(|above| above.0));
        note(&mut out, after.at, "the bottom of a row above it", before.above.map(|above| above.1), after.above.map(|above| above.1));
        note(&mut out, after.at, "the card of the field", before.field, after.field);
    }
    out
}

fn still(stands: &[Stand], what: &str) {
    let moved = moves(stands);
    assert!(moved.is_empty(), "{what}: the Thread moved by itself between two frames:\n{}\nevery frame:\n{}", moved.join("\n"), timeline(stands));
    assert!(stands.iter().all(|stand| stand.last.is_some()), "{what}: the last answer was drawn in every frame:\n{}", timeline(stands));
    assert!(
        stands.iter().any(|stand| stand.at >= 1_600 && stand.what.contains("previewing false") && stand.what.contains("ready true")),
        "{what}: the swap came, and the frames went on after it:\n{}",
        timeline(stands)
    );
}

#[gpui_kit::test]
fn a_thread_that_comes_back_stands_still_from_the_press_to_the_swap_and_after_it_in_a_pane_that_keeps_no_room_under_its_end(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    assert!(widgets::moves(), "motion is wanted: a glide that is not run is no proof that there is none");
    let stands = come_back(cx, FULL, &session_of(16));
    still(&stands, "a pane under 700 points");
}

#[gpui_kit::test]
fn a_thread_that_comes_back_stands_still_in_a_pane_that_keeps_room_of_its_own(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    assert!(widgets::moves(), "motion is wanted");
    let stands = come_back(cx, TALL, &session_of(16));
    still(&stands, "a pane over 700 points");
}

#[gpui_kit::test]
fn the_rows_of_a_long_answer_stand_still_while_the_session_takes_the_place_of_the_preview(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    assert!(widgets::moves(), "motion is wanted");
    let answers = [session_of(15), vec![long_answer(15)]].concat();
    let stands = come_back(cx, FULL, &answers);
    still(&stands, "a long last answer");
}

#[gpui_kit::test]
fn rows_with_a_heading_a_list_a_block_of_code_and_a_table_stand_still_while_the_session_takes_the_place_of_the_preview(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    assert!(widgets::moves(), "motion is wanted");
    let answers: Vec<String> = (0..8).map(rich_answer).collect();
    // A pane that is tall enough for the last answer and a part of the one above it, so that a row above the end is drawn and can be seen to move.
    let stands = come_back(cx, TALL, &answers);
    still(&stands, "answers that are not plain text");
    assert!(stands.iter().all(|stand| stand.above.is_some()), "a row above the end was drawn in every frame:\n{}", timeline(&stands));
}

#[gpui_kit::test]
fn the_line_of_the_start_does_not_stand_over_the_rows_of_a_preview(cx: &mut TestAppContext) {
    // The Thread that has rows and no preview keeps its line of the start (`switch_first_frame`: a Thread that goes on with another agent).
    let _clock = widgets::step_clock_in_test();
    let stands = come_back(cx, FULL, &session_of(16));
    assert!(
        stands.iter().filter(|stand| stand.what.contains("previewing true")).count() >= 8 && stands.iter().all(|stand| stand.line.is_none()),
        "the rows of a preview stand and no line says that the agent starts, before or after the swap:\n{}",
        timeline(&stands)
    );
}

#[test]
fn the_line_of_the_start_stands_over_a_preview_only_while_the_first_install_of_the_adapter_is_said() {
    use crate::chat::ChatLog;
    use crate::chat_ui::live_line::Standing;
    let mut log = ChatLog::default();
    for event in [Event::Reset, hello(false, Some(SESSION)), preview_of(&session_of(2))] {
        log.apply(event);
    }
    assert!(log.previewing(), "the rows of the file stand");
    assert!(!Standing::of(&log, false).starts(), "and no line says that the agent starts over them");
    // The seconds of a first install are said by that line and by nothing else over a conversation (`edge` leaves them to it).
    log.apply(Event::Preparing { who: "omp".into(), secs: 0 });
    assert!(Standing::of(&log, false).starts(), "except while the adapter is put on the computer for the first time");
}
