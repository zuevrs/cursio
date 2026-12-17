//! The Thread keeps the reader's place while an agent works. For every change of height that can come while a person reads (an answer that is written and cut into rows, a call that ends
//! with its output, a thought that gives way to the answer, a diff that comes in, the end of the turn, a question or a chip over the field, the field that grows, a picture that comes late)
//! and for every place the reader can be in (at the end, a little above it, far above it, at the top, on the very row that changes), the window is drawn by hand, one frame at a time, with a
//! stand-in agent that says what a play says (nothing real runs), and each frame is read:
//!
//! - where the reader does not follow the end, the row at the top of the list keeps its place to the half of a point (which row it is, and how far into it the list stands:
//!   `MessageScroller::logical_scroll_top`, the place the list itself keeps), and the list decides one thing in every frame (follows, scrolled up, offers the way back);
//! - where he follows it, the end of the Thread stays in view, no row goes down, and the list decides one thing in every frame;
//! - where the end comes up to a reader (the room under the last row that a turn gives back is more than the way he had to the end), he is at the end, and follows from there: he is
//!   judged as a reader up to that frame (`arrival`), and the frames after it are the stand of one who follows.
//!
//! A cell of the table is one line (`CURSIO_SCAN_TSV` names the file, as `scroll_scan::record` writes it): the play, the stand, how far above the end the reader was put, the verdict,
//! how far the place moved at most, and the first thing that was wrong. The window has the work of a turn set as a person has it (`Calls::Grouped`).

use super::follow_and_line::began;
use super::follow_idle::{a_subagent, a_waiting_message, the_goal};
use super::scroll_scan::*;
use super::*;
use crate::acp::plan::{Phase, Todo, TodoStatus};
use crate::chat::{Detail, Step, StepStatus};

/// Finished turns before the play: far more rows than the box holds, so that the reader has room to go up.
const TURNS: usize = 24;
/// The frames of a play, a frame every 16.7 ms of the window's clock.
const TICKS: usize = 100;
/// The frames after the play, 50 ms apart, in which what eases in comes to its place.
const LATER: usize = 12;
/// How far the place of the row at the top may be from where it was and still be where it was: the list works in fractions of a point.
const SAME: f32 = 0.5;

/// Where a play is run: how many turns of `finished` stand before it, the box of the window, and what is put before the name of its line in the table. A Thread of more than
/// `chat_msgs::FIRST` items is built from its last items, with the line that offers the earlier ones over its first row (`long`).
#[derive(Clone, Copy)]
struct Hall {
    turns: usize,
    pane: (f32, f32),
    tag: &'static str,
}

/// The Thread of the table: far more rows than the box holds, built whole.
const SHORT: Hall = Hall { turns: TURNS, pane: BIG, tag: "" };

/// The row that a play changes, for the reader who stands on it.
#[derive(Clone, Copy, Debug)]
enum Which {
    Answer,
    Tool,
    Thought,
    /// The call before the last one: a card that changes above the end.
    EarlierTool,
    Plan,
}

/// Where the reader is when it happens.
#[derive(Clone, Copy, Debug)]
enum Stand {
    /// At the exact end: the list follows it.
    Follows,
    /// This many points above the end.
    Up(f32),
    /// At the first row.
    Top,
    /// With the row that the play changes at the top of the list, a little way into it.
    On(Which),
    /// With the message in the middle of the rows that are built at the top of the list, a little way into it.
    Mid,
}

impl Stand {
    fn label(self) -> String {
        match self {
            Stand::Follows => "follows".to_string(),
            Stand::Up(by) => format!("up{by:.0}"),
            Stand::Top => "top".to_string(),
            Stand::On(which) => format!("on_{}", format!("{which:?}").to_lowercase()),
            Stand::Mid => "mid".to_string(),
        }
    }
}

/// What happens in a frame of a play.
// A few dozen steps of a play are made in a test, so the size of the largest is of no matter.
#[allow(clippy::large_enum_variant)]
enum Do {
    /// The agent says it.
    Tell(Vec<Event>),
    /// A card that asks comes: told, and docked over the field as the window does it.
    Ask(Event),
    /// The person writes this in the field (nothing is sent).
    Write(&'static str),
    /// The picture of the last answer is on its disk now, and the Thread is told that its row changed.
    Picture,
}

/// A stand-in agent: what is told before the reader takes his place (the turn is at work), and what happens in which frame after that.
struct Play {
    name: &'static str,
    setup: Vec<Event>,
    script: Vec<(usize, Do)>,
    /// The row that the play changes, where a reader can stand on it.
    on: Option<Which>,
}

impl Play {
    /// Whether the play has calls. A person who has the setting `Every call` sees each of them as a row of its own, and the work of a turn folds into a line when the turn ends: such a play is run
    /// a second time as he has it.
    fn has_calls(&self) -> bool {
        let told = self.script.iter().filter_map(|(_, what)| if let Do::Tell(events) = what { Some(events) } else { None }).flatten();
        self.setup.iter().chain(told).any(|event| matches!(event, Event::ToolBegan { .. }))
    }
}

fn words(count: usize) -> String {
    "word ".repeat(count)
}

fn paragraph(n: usize) -> String {
    format!("Paragraph {n}: {}", words(40))
}

/// The turn that the agent is at work on.
fn begins() -> Vec<Event> {
    vec![user("Please go through the rows of the list, one by one"), Event::Started, Event::Working { doing: None, secs: 1 }]
}

fn tell(tick: usize, events: Vec<Event>) -> (usize, Do) {
    (tick, Do::Tell(events))
}

/// More words of the answer that is being written.
fn more(tick: usize, text: String) -> (usize, Do) {
    tell(tick, vec![said(text, false)])
}

fn ended(id: &str, title: &str, details: Vec<Detail>) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details, stopped: false }
}

fn output(lines: usize) -> Vec<Detail> {
    (1..=lines).map(|n| Detail::Output(format!("test line {n} ... ok"))).collect()
}

fn a_diff() -> Vec<Detail> {
    let mut details = vec![Detail::File("src/lib.rs".into())];
    details.extend((0..3).map(|n| Detail::Removed(format!("    let old_{n} = rows.len();"))));
    details.extend((0..6).map(|n| Detail::Added(format!("    let new_{n} = rows.iter().count() + {n};"))));
    details
}

fn a_question() -> Event {
    Event::Ask { id: 7, what: AskKind::Question, title: "Which parser?".into(), details: vec![], offers: vec!["Hand-written".into(), "nom".into()], shape: chat::Shape::default() }
}

fn picture_path() -> PathBuf {
    crate::testkit::scratch::dir("stays-put").join("late.png")
}

// ---- the plays ---------------------------------------------------------------------------------------------------------------------------

/// One paragraph that grows by a few words in every third frame: a row that is never cut.
fn stream_one_block() -> Play {
    let mut setup = begins();
    setup.push(said(words(60), true));
    Play { name: "stream_one_block", setup, script: (0..TICKS).step_by(3).map(|tick| more(tick, words(12))).collect(), on: Some(Which::Answer) }
}

/// One paragraph that is taller than the list already and grows by a few words in every third frame: a reader can be inside the row that grows.
fn stream_long_paragraph() -> Play {
    let mut setup = begins();
    setup.push(said(words(700), true));
    Play { name: "stream_long_paragraph", setup, script: (0..TICKS).step_by(3).map(|tick| more(tick, words(12))).collect(), on: Some(Which::Answer) }
}

/// An answer of paragraphs that grows past what a row holds, so that it is cut into a row for each block while it is written.
fn stream_blocks() -> Play {
    let mut setup = begins();
    setup.push(said(format!("{}\n\n{}", paragraph(0), paragraph(1)), true));
    let script = (0..TICKS).step_by(3).map(|tick| more(tick, if tick > 0 && tick % 12 == 0 { format!("\n\n{}", paragraph(tick / 12 + 1)) } else { words(12) })).collect();
    Play { name: "stream_blocks", setup, script, on: Some(Which::Answer) }
}

/// An answer with a list, a block of code whose fence closes late and a table that is finished a row at a time.
fn stream_markdown() -> Play {
    let mut setup = begins();
    setup.push(said("Here is what I found:\n\n- the first point, with some words\n- the second point\n".into(), true));
    let chunks: [(usize, &str); 10] = [
        (6, "- the third point, with a longer line that wraps because it has a good many words in it and then some more words to fill a second line\n"),
        (12, "- the fourth point\n\n"),
        (18, "```rust\nfn main() {\n"),
        (24, "    println!(\"hello\");\n"),
        (30, "    let rows = vec![1, 2, 3];\n"),
        (36, "}\n```\n\n"),
        (42, "| name | rows |\n|------|------|\n| a | 1 |\n"),
        (48, "| b | 2 |\n"),
        (54, "| c | 3 |\n\n"),
        (60, "After that the answer is plain words again, and goes on for a while. "),
    ];
    let mut script: Vec<(usize, Do)> = chunks.iter().map(|(tick, text)| more(*tick, (*text).to_string())).collect();
    script.extend((66..TICKS).step_by(3).map(|tick| more(tick, words(12))));
    Play { name: "stream_markdown", setup, script, on: Some(Which::Answer) }
}

/// A run of calls, one after the other, each ending with a line or two of output (the run is one line that counts them).
fn tools_run() -> Play {
    let mut setup = begins();
    setup.push(said("Let me run the tests one by one.".into(), true));
    setup.push(began("t-1", "cargo test first", "execute"));
    let mut script = vec![tell(2, vec![ended("t-1", "cargo test first", output(2))])];
    for n in 0..8 {
        let (id, title) = (format!("t{n}"), format!("cargo test case_{n}"));
        script.push(tell(6 + n * 8, vec![began(&id, &title, "execute")]));
        script.push(tell(10 + n * 8, vec![ended(&id, &title, output(2))]));
    }
    Play { name: "tools_run", setup, script, on: Some(Which::Tool) }
}

/// A call that ends with fourteen lines of output, and the answer that comes after it.
fn tool_card_ends() -> Play {
    let mut setup = begins();
    setup.push(began("b1", "cargo build --release", "execute"));
    let script = vec![
        tell(10, vec![ended("b1", "cargo build --release", output(14))]),
        tell(30, vec![said(format!("The build is done. {}", words(40)), true)]),
        more(60, words(20)),
    ];
    Play { name: "tool_card_ends", setup, script, on: Some(Which::Tool) }
}

/// An edit that ends with its diff, and the answer after it.
fn edit_card() -> Play {
    let mut setup = begins();
    setup.push(began("e1", "Edit src/lib.rs", "edit"));
    let script = vec![
        tell(10, vec![ended("e1", "Edit src/lib.rs", a_diff())]),
        tell(30, vec![said(format!("I changed the function. {}", words(40)), true)]),
        more(60, words(20)),
    ];
    Play { name: "edit_card", setup, script, on: Some(Which::Tool) }
}

/// A thought that is written, and the answer that begins while the thought is still the last row.
fn thought_then_answer() -> Play {
    let mut setup = begins();
    setup.push(Event::Thought { text: "Looking at the room under the last row. ".into() });
    let mut script: Vec<(usize, Do)> = (3..30).step_by(3).map(|tick| tell(tick, vec![Event::Thought { text: words(12) }])).collect();
    script.push(tell(36, vec![said(format!("Here is the answer. {}", words(40)), true)]));
    script.push(more(60, words(20)));
    Play { name: "thought_then_answer", setup, script, on: Some(Which::Thought) }
}

/// The turn ends: the answer is finished, the line of the turn and the card of what it changed come, and the room of the line goes.
fn turn_ends() -> Play {
    let mut setup = begins();
    setup.push(began("e1", "Edit src/lib.rs", "edit"));
    setup.push(ended("e1", "Edit src/lib.rs", a_diff()));
    setup.push(said(answer(2, 40), true));
    let script = vec![
        more(6, words(12)),
        tell(12, vec![done()]),
        tell(14, vec![Event::Checkpoint { turn: 1, scope: "chat".into(), root: "/nowhere/project".into(), files: 1 }]),
    ];
    Play { name: "turn_ends", setup, script, on: Some(Which::Answer) }
}

/// The turn ends under an answer of many paragraphs, whose last blocks were still being written: they are let go, the line of the turn and the card of what it changed come.
fn turn_ends_long() -> Play {
    let mut setup = begins();
    setup.push(began("e1", "Edit src/lib.rs", "edit"));
    setup.push(ended("e1", "Edit src/lib.rs", a_diff()));
    setup.push(said(answer(12, 60), true));
    let script = vec![
        more(4, format!("\n\n{}", paragraph(12))),
        more(8, words(12)),
        tell(12, vec![done()]),
        tell(14, vec![Event::Checkpoint { turn: 1, scope: "chat".into(), root: "/nowhere/project".into(), files: 1 }]),
    ];
    Play { name: "turn_ends_long", setup, script, on: Some(Which::Answer) }
}

/// A question that waits for an answer, over the field, and the answer.
fn ask_card() -> Play {
    let mut setup = begins();
    setup.push(said(answer(2, 40), true));
    let script = vec![(8, Do::Ask(a_question())), tell(50, vec![Event::Answered { id: 7, label: Some("nom".into()), ok: true }])];
    Play { name: "ask_card", setup, script, on: None }
}

/// A message that waits for its turn.
fn queued_message() -> Play {
    let mut setup = begins();
    setup.push(said(answer(2, 40), true));
    Play { name: "queued_message", setup, script: vec![tell(8, vec![a_waiting_message()])], on: None }
}

/// A message that waited goes into the Thread when the turn ends: the program takes it up from the queue and its turn begins.
fn queue_taken() -> Play {
    let mut setup = begins();
    setup.push(said(answer(2, 40), true));
    let script = vec![
        tell(8, vec![a_waiting_message()]),
        tell(40, vec![done()]),
        tell(44, vec![Event::Unqueued { at: 0 }, user("and then run the unit tests"), Event::Started, Event::Working { doing: None, secs: 1 }]),
        tell(60, vec![said(format!("Running them now. {}", words(30)), true)]),
    ];
    Play { name: "queue_taken", setup, script, on: None }
}

/// The list of to-dos over the field, and a step of it.
fn todos() -> Play {
    let todo = |content: &str, status| Todo { content: content.into(), status, notes: Vec::new(), blocker: None, details: None };
    let first = vec![todo("Split the lexer", TodoStatus::InProgress), todo("Add the tests", TodoStatus::Pending)];
    let next = vec![todo("Split the lexer", TodoStatus::Completed), todo("Add the tests", TodoStatus::InProgress), todo("Write the notes", TodoStatus::Pending)];
    let mut setup = begins();
    setup.push(said(answer(2, 40), true));
    let script = vec![
        tell(8, vec![Event::Todos { phases: vec![Phase { name: "Parser".into(), tasks: first }] }]),
        tell(40, vec![Event::Todos { phases: vec![Phase { name: "Parser".into(), tasks: next }] }]),
    ];
    Play { name: "todos", setup, script, on: None }
}

/// The field grows by three lines and goes back.
fn composer_grows() -> Play {
    let mut setup = begins();
    setup.push(said(answer(2, 40), true));
    let script = vec![(8, Do::Write("one\ntwo\nthree\nfour")), (50, Do::Write(""))];
    Play { name: "composer_grows", setup, script, on: None }
}

/// The chips over the field: a goal, then a helper.
fn foot_chips() -> Play {
    let mut setup = begins();
    setup.push(said(answer(2, 40), true));
    Play { name: "foot_chips", setup, script: vec![tell(8, vec![the_goal()]), tell(30, vec![a_subagent()])], on: None }
}

/// A picture in the answer that is not on its disk at first and comes while the answer goes on.
fn late_picture() -> Play {
    let _ = std::fs::remove_file(picture_path());
    let mut setup = begins();
    setup.push(said(format!("Here is the screen:\n\n![the screen]({})\n\nAnd this is what I found in it. {}", crate::testkit::file_address(&picture_path()), words(40)), true));
    let mut script = vec![(12, Do::Picture)];
    script.extend((15..TICKS).step_by(6).map(|tick| more(tick, words(12))));
    Play { name: "late_picture", setup, script, on: Some(Which::Answer) }
}

/// A call that prints while it runs: the last lines of what it printed are under its row as they come (the row of a call at work shows the last five), and the call ends with all of it.
fn tool_prints() -> Play {
    let mut setup = begins();
    setup.push(said("Building it.".into(), true));
    setup.push(began("b1", "cargo build --release", "execute"));
    let line = |n: usize| Detail::Output(format!("   Compiling crate_{n} v0.1.{n}"));
    let mut script: Vec<(usize, Do)> = (1..=8).map(|n| tell(n * 6, vec![Event::Output { id: "b1".into(), lines: (1..=n).map(line).collect() }])).collect();
    script.push(tell(60, vec![ended("b1", "cargo build --release", output(14))]));
    script.push(tell(76, vec![said(format!("It builds. {}", words(30)), true)]));
    Play { name: "tool_prints", setup, script, on: Some(Which::Tool) }
}

/// Two calls at work with an answer between them: the earlier one ends late with a long output while the later one is the last row of the Thread, and a reader can be on the earlier
/// one with the end of the Thread far below him.
fn late_end_above() -> Play {
    let mut setup = begins();
    setup.push(began("a1", "cargo test --all", "execute"));
    setup.push(said(answer(12, 60), true));
    setup.push(began("a2", "cargo clippy", "execute"));
    let script = vec![
        tell(12, vec![ended("a1", "cargo test --all", output(14))]),
        tell(40, vec![ended("a2", "cargo clippy", output(3))]),
        tell(50, vec![said(format!("Both are done. {}", words(30)), true)]),
    ];
    Play { name: "late_end_above", setup, script, on: Some(Which::EarlierTool) }
}

/// The plan of the turn is told again as it goes: the same card gets steps and its marks change, with the answer going on under it.
fn plan_grows() -> Play {
    let step = |what: &str, status| Step { what: what.into(), status };
    let mut setup = begins();
    setup.push(said(answer(2, 40), true));
    setup.push(Event::Plan { steps: vec![step("Read the parser", StepStatus::Doing), step("Add the flag", StepStatus::Pending)] });
    setup.push(said(answer(12, 60), true));
    let script = vec![
        tell(4, vec![said(format!("Starting with the parser. {}", words(30)), true)]),
        more(10, words(12)),
        tell(
            20,
            vec![Event::Plan {
                steps: vec![
                    step("Read the parser", StepStatus::Done),
                    step("Add the flag", StepStatus::Doing),
                    step("Write the tests, one for each of the places that read the flag, and one for the help text", StepStatus::Pending),
                    step("Update the notes", StepStatus::Pending),
                ],
            }],
        ),
        more(30, words(12)),
        tell(
            50,
            vec![Event::Plan {
                steps: vec![
                    step("Read the parser", StepStatus::Done),
                    step("Add the flag", StepStatus::Done),
                    step("Write the tests, one for each of the places that read the flag, and one for the help text", StepStatus::Doing),
                    step("Update the notes", StepStatus::Pending),
                    step("Run the whole suite", StepStatus::Pending),
                ],
            }],
        ),
        more(60, words(20)),
    ];
    Play { name: "plan_grows", setup, script, on: Some(Which::Plan) }
}

/// A line of what went wrong comes in the middle of the turn, and the answer goes on.
fn note_arrives() -> Play {
    let mut setup = begins();
    setup.push(said(answer(2, 40), true));
    let script = vec![
        tell(10, vec![Event::Note { text: "The connection dropped and came back.".into(), bad: true }]),
        tell(30, vec![said(format!("Back again. {}", words(30)), true)]),
        more(60, words(20)),
    ];
    Play { name: "note_arrives", setup, script, on: None }
}

/// The readout of the context moves through the turn: the count grows, and the cost comes.
fn usage_ticks() -> Play {
    let mut setup = begins();
    setup.push(said(answer(2, 40), true));
    let script = (0..TICKS).step_by(10).map(|tick| tell(tick, vec![Event::Usage { used: 20_000 + tick as u64 * 1_300, size: 200_000, cost: None }])).collect();
    Play { name: "usage_ticks", setup, script, on: None }
}

// ---- the run of a cell -------------------------------------------------------------------------------------------------------------------

/// The place that the list keeps for the reader: the row at its top (which item, which block of it) and how far into it the list stands.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    item: usize,
    part: usize,
    offset: f32,
}

/// What one frame drew, the place that the list kept in it, and how far the list stood from its end (`below`).
struct Frame {
    snap: Snap,
    place: Option<Place>,
    below: f32,
}

struct Run {
    frames: Vec<Frame>,
    above: f32,
    /// How many rows the Thread had when the reader had taken his place, and after the play.
    rows: (usize, usize),
}

fn place_of(opened: &Opened, cx: &mut TestAppContext) -> Option<Place> {
    cx.update(|cx| {
        let view = opened.view.read(cx);
        let top = view.list.read(cx).logical_scroll_top();
        let row = top.item_ix.checked_sub(usize::from(view.from > 0))?;
        let entry = view.rows.get(row)?;
        Some(Place { item: entry.ix, part: entry.part, offset: f32::from(top.offset_in_item) })
    })
}

/// What the list says of how far it is from its end.
fn below_of(opened: &Opened, cx: &mut TestAppContext) -> f32 {
    cx.update(|cx| opened.view.read(cx).list.read(cx).below())
}

fn frame_of(opened: &Opened, cx: &mut TestAppContext, snap: Snap) -> Frame {
    Frame { place: place_of(opened, cx), below: below_of(opened, cx), snap }
}

fn rows_len(opened: &Opened, cx: &mut TestAppContext) -> usize {
    cx.update(|cx| opened.view.read(cx).rows.len())
}

/// What the agent says of itself to the window, by hand.
fn hears(cx: &mut TestAppContext, opened: &Opened, told: Vec<Event>) {
    cx.update(|cx| {
        opened.terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        opened.view.update(cx, |view, cx| view.sync(cx));
    });
}

fn do_it(cx: &mut TestAppContext, opened: &Opened, what: &Do) {
    match what {
        Do::Tell(events) => hears(cx, opened, events.clone()),
        Do::Ask(event) => cx
            .update_window(opened.handle, |_, window, cx| {
                opened.terminal.update(cx, |terminal, cx| terminal.hears(std::slice::from_ref(event), cx));
                opened.view.update(cx, |view, cx| {
                    view.sync(cx);
                    view.ask_sync(window, cx);
                });
            })
            .expect("the window is open"),
        Do::Write(text) => cx
            .update_window(opened.handle, |_, window, cx| {
                opened.view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value(*text, window, cx)));
            })
            .expect("the window is open"),
        Do::Picture => {
            let pixels: Vec<u8> = (0..480 * 300u32).flat_map(|at| [(at % 480 * 255 / 480) as u8, (at / 480 * 255 / 300) as u8, 90, 255]).collect();
            std::fs::write(picture_path(), crate::term_images::encode_uncompressed_png(480, 300, 6, &pixels).expect("a picture")).expect("the picture is written");
            cx.update(|cx| {
                let last = opened.terminal.read(cx).chat().expect("a conversation").items.iter().rposition(|item| matches!(item, Item::Said(_))).expect("an answer");
                opened.view.update(cx, |view, cx| {
                    if let Some(rows) = view.list_rows_of(last) {
                        view.list.update(cx, |list, cx| list.remeasure_items(rows, cx));
                    }
                    cx.notify();
                });
            });
        }
    }
}

/// The reader stands with the row of the item `which` names at the top of the list, a little way into it.
fn stand_on(cx: &mut TestAppContext, opened: &Opened, which: Which) {
    let row = cx.update(|cx| {
        let items = &opened.terminal.read(cx).chat().expect("a conversation").items;
        let is = |item: &Item| match which {
            Which::Answer => matches!(item, Item::Said(_)),
            Which::Tool | Which::EarlierTool => matches!(item, Item::Tool(_)),
            Which::Thought => matches!(item, Item::Thought(_)),
            Which::Plan => matches!(item, Item::Plan(_)),
        };
        let skip = usize::from(matches!(which, Which::EarlierTool));
        let at = items.iter().enumerate().filter(|(_, item)| is(item)).map(|(at, _)| at).rev().nth(skip).unwrap_or_else(|| panic!("{which:?} is told"));
        opened.view.read(cx).list_row_of(at).expect("a row for the item")
    });
    go_to_row(cx, opened, row, 10.0);
}

fn go_to_row(cx: &mut TestAppContext, opened: &Opened, row: usize, inset: f32) {
    cx.update(|cx| opened.view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item_at(row, inset, cx))));
    opened.settle(cx, 600);
}

/// None where the reader cannot stand as the stand says: the row that the play changes is the last row of the Thread, and a reader on it is at its end.
fn run(cx: &mut TestAppContext, play: &Play, stand: Stand, grouped: bool) -> Option<Run> {
    run_in(cx, SHORT, play, stand, grouped)
}

/// The list row of the first message that is built: the line that offers the earlier ones, where a Thread is built from a window of its items, is no message to read.
fn first_row(opened: &Opened, cx: &mut TestAppContext) -> usize {
    cx.update(|cx| usize::from(opened.view.read(cx).from > 0))
}

/// The list row of the message in the middle of those that are built.
fn middle_row(opened: &Opened, cx: &mut TestAppContext) -> usize {
    cx.update(|cx| {
        let view = opened.view.read(cx);
        usize::from(view.from > 0) + view.rows.len() / 2
    })
}

/// `run`, in the Thread that `hall` says.
fn run_in(cx: &mut TestAppContext, hall: Hall, play: &Play, stand: Stand, grouped: bool) -> Option<Run> {
    let scene = Scene { name: "stays_put", history: finished(hall.turns), later: Vec::new(), front: true, find: false };
    let opened = if grouped { scene.open_grouped(cx, hall.pane) } else { scene.open(cx, hall.pane) };
    if hall.turns * 3 > crate::chat_msgs::FIRST {
        assert_eq!(first_row(&opened, cx), 1, "a Thread of {} turns is built from a window of its last items, with the line that offers the earlier ones over its first row", hall.turns);
    }
    hears(cx, &opened, play.setup.clone());
    opened.settle(cx, 600);
    let above = match stand {
        Stand::Follows => opened.put(cx, Start::End),
        Stand::Up(by) => opened.put(cx, Start::Above(by)),
        Stand::Top => {
            let row = first_row(&opened, cx);
            go_to_row(cx, &opened, row, 0.0);
            0.0
        }
        Stand::Mid => {
            let row = middle_row(&opened, cx);
            go_to_row(cx, &opened, row, 10.0);
            0.0
        }
        Stand::On(which) => {
            opened.to_the_end(cx);
            stand_on(cx, &opened, which);
            0.0
        }
    };
    let first = opened.draw(cx);
    if matches!(stand, Stand::On(_)) && first.follows {
        return None;
    }
    let rows_before = rows_len(&opened, cx);
    let mut frames = vec![frame_of(&opened, cx, first)];
    for tick in 0..TICKS {
        for (at, what) in &play.script {
            if *at == tick {
                do_it(cx, &opened, what);
            }
        }
        let snap = opened.frame(cx);
        frames.push(frame_of(&opened, cx, snap));
    }
    for _ in 0..LATER {
        opened.pass(cx, Duration::from_millis(50));
        let snap = opened.draw(cx);
        frames.push(frame_of(&opened, cx, snap));
    }
    Some(Run { frames, above, rows: (rows_before, rows_len(&opened, cx)) })
}

// ---- what is read of a run ---------------------------------------------------------------------------------------------------------------

/// How far the bottom of the last item that was drawn is below the bottom of the list (negative: above it).
fn last_gap(snap: &Snap) -> Option<f32> {
    snap.ends.iter().next_back().map(|(_, gap)| *gap)
}

/// Whether a row that is one row of the list got shorter from `before` to `now`: a call that ended and is a line again, a card that was put away.
fn got_shorter(before: &Snap, now: &Snap) -> bool {
    before.rows.iter().filter(|(item, ..)| before.single.contains(item) && now.single.contains(item)).any(|(item, top, bottom)| {
        now.rows.iter().any(|(at, now_top, now_bottom)| at == item && (bottom - top) - (now_bottom - now_top) > 1.0)
    })
}

/// The first row of the Thread that went DOWN from `before` to `now` by more than the frame gave back, as it is for a list that follows its end: the item, how far, and how far it might.
/// A frame gives back what the room under the last row lost, what the box of the list grew by, what the item and the rows under it lost in height, and what the end still has to come down
/// to its place of rest (`rest`, given when a row got shorter in the run: how far the end of the Thread is below the list when it is at rest; the list eases a row that got shorter down to it,
/// as it eases one that got taller up to it).
/// Only a row that is ONE row of the list says where its item stands (an answer that is cut into rows has the top of whichever block is first in the box).
fn went_down(before: &Snap, now: &Snap, rest: Option<f32>) -> Option<(usize, f32, f32)> {
    let both: Vec<usize> = before.rows.iter().map(|(item, ..)| *item).filter(|item| now.top_of(*item).is_some()).collect();
    let height = |snap: &Snap, item: usize| snap.rows.iter().find(|(at, ..)| *at == item).map_or(0.0, |(_, top, bottom)| bottom - top);
    let owed = match (rest, last_gap(before)) {
        (Some(rest), Some(gap)) => (rest - gap).max(0.0),
        _ => 0.0,
    };
    let given_back = (before.room - now.room).max(0.0) + ((now.bottom - now.top) - (before.bottom - before.top)).max(0.0) + owed;
    both.iter().filter(|item| before.single.contains(item) && now.single.contains(item)).find_map(|item| {
        let by = now.top_of(*item)? - before.top_of(*item)?;
        let lost: f32 = both.iter().filter(|other| *other >= item).map(|other| height(before, *other) - height(now, *other)).sum();
        let allowed = 1.0 + given_back + lost.max(0.0);
        (by > allowed).then_some((*item, by, allowed))
    })
}

/// Whether the row at the top of a reader's list is where it was or further back. The rows of a list whose end came up to a reader go down (it is clamped), those of a list that takes
/// a reader to its end go UP.
fn did_not_go_up(before: Place, now: Place) -> bool {
    match (now.item, now.part).cmp(&(before.item, before.part)) {
        std::cmp::Ordering::Less => true,
        std::cmp::Ordering::Equal => now.offset <= before.offset + SAME,
        std::cmp::Ordering::Greater => false,
    }
}

/// The frame in which the end of the Thread came to a reader who was not at it, if it did: the list measures the way to the end as no more than `RETAKE` points, the way that the way
/// back is not offered for, and the row at his top stayed or went down since the frame before. The room under the last row that a turn gives back does that to a reader who was within it,
/// and so does a card under him that is put away: the end comes up, and he is at the end as one who came down by hand is, and the list lets him follow. A list that carries a reader to
/// the end is not this: it moves the rows UP.
fn arrival(stand: Stand, frames: &[Frame]) -> Option<usize> {
    use crate::chat_ui::scroller::RETAKE;
    if matches!(stand, Stand::Follows) || frames.first()?.below <= RETAKE {
        return None;
    }
    let at = frames.iter().position(|frame| frame.below <= RETAKE)?;
    did_not_go_up(frames[at - 1].place?, frames[at].place?).then_some(at)
}

/// What is wrong in the frames of a run, in words: none when the Thread kept the reader's place. A reader is judged up to the frame in which the end came to him (`arrival`): after it
/// he follows, and the stand of the table that follows is the one that judges that.
fn judge(stand: Stand, frames: &[Frame]) -> Vec<String> {
    let mut faults = Vec::new();
    let frames = &frames[..arrival(stand, frames).unwrap_or(frames.len())];
    let first = &frames[0];
    let decision = |snap: &Snap| (snap.follows, snap.up, snap.pill);
    if let Some((k, now)) = frames.iter().enumerate().skip(1).find(|(_, frame)| decision(&frame.snap) != decision(&first.snap)) {
        faults.push(format!(
            "frame {k}: the list decides (follows, scrolled up, way back) {:?} where the first frame had {:?}",
            decision(&now.snap),
            decision(&first.snap)
        ));
    }
    match stand {
        Stand::Follows => {
            if !first.snap.follows {
                faults.push("the reader is not at the end to begin with".to_string());
            }
            // The rows of a list that follows its end go UP as the end grows. They go down only by what the frame gave back (`went_down`). Anything more is the end going past its place and coming back.
            // What the end still has to come down to its place of rest is owed only to a row that got shorter: where none did, an end that is under its place is the list having gone past it.
            let shrank = frames.windows(2).any(|pair| got_shorter(&pair[0].snap, &pair[1].snap));
            let rest = if shrank { frames.last().and_then(|frame| last_gap(&frame.snap)) } else { None };
            if let Some((k, item, by, allowed)) = frames
                .windows(2)
                .enumerate()
                .find_map(|(k, pair)| went_down(&pair[0].snap, &pair[1].snap, rest).map(|(item, by, allowed)| (k + 1, item, by, allowed)))
            {
                faults.push(format!("frame {k}: the row of the item {item} went down by {by:.1} on a list that follows its end, where what the frame gave back allowed {allowed:.1}"));
            }
            // The list eases the end to its place (a row that came is slid in, a picture that came late is followed over some frames): the end is in view where the list is at rest.
            if let Some(gap) = frames.last().and_then(|frame| last_gap(&frame.snap)).filter(|gap| *gap > 1.0) {
                faults.push(format!("frame {}: the end of the Thread is {gap:.1} points below the list at rest", frames.len() - 1));
            }
        }
        _ => {
            let Some(was) = first.place else {
                faults.push("the list keeps no row at its top".to_string());
                return faults;
            };
            if first.snap.follows {
                faults.push("the reader stands where the list follows its end".to_string());
            }
            if let Some((k, now)) = frames.iter().enumerate().skip(1).find(|(_, frame)| {
                !frame.place.is_some_and(|now| now.item == was.item && now.part == was.part && (now.offset - was.offset).abs() <= SAME)
            }) {
                faults.push(format!("frame {k}: the row at the top was item {} block {} at {:.1} and is {:?}", was.item, was.part, was.offset, now.place));
            }
        }
    }
    faults
}

/// How far the place of the reader moved at most (a reader, up to the frame in which the end came to him), or how far the end of the Thread was out of view at most (one who follows it).
fn worst(stand: Stand, run: &Run) -> f32 {
    match stand {
        Stand::Follows => run.frames.iter().filter_map(|frame| last_gap(&frame.snap)).fold(0.0_f32, f32::max),
        _ => {
            let read = &run.frames[..arrival(stand, &run.frames).map_or(run.frames.len(), |at| at + 1)];
            let first = read[0].place;
            read.iter().skip(1).filter_map(|frame| Some((frame.place?.offset - first?.offset).abs())).fold(0.0_f32, f32::max)
        }
    }
}

fn line(name: &str, stand: Stand, run: &Run, found: &[String]) -> String {
    let arrived = arrival(stand, &run.frames);
    format!(
        "stays\t{}\t{}\t{:.0}\t{}\t{:.1}\trows {}>{}\t{}",
        name,
        stand.label(),
        run.above,
        match (found.is_empty(), arrived) {
            (false, _) => "FAIL",
            (true, Some(_)) => "arrives",
            (true, None) => "ok",
        },
        worst(stand, run),
        run.rows.0,
        run.rows.1,
        match (found.first(), arrived) {
            (Some(fault), _) => fault.clone(),
            (None, Some(at)) => format!("the end came up to the reader in frame {at}, and he follows from there"),
            (None, None) => String::new(),
        }
    )
}

/// The frames round the first fault of a run, for the one who reads the table: what each frame decided and where it stood.
fn explain(name: &str, stand: Stand, run: &Run, fault: &str) {
    let Some(at) = fault.strip_prefix("frame ").and_then(|rest| rest.split(':').next()).and_then(|k| k.parse::<usize>().ok()) else {
        return;
    };
    eprintln!("dump {name} / {} round frame {at}", stand.label());
    for k in at.saturating_sub(3)..=(at + 3).min(run.frames.len() - 1) {
        let Frame { snap, place, below } = &run.frames[k];
        let last: Vec<String> = snap.rows.iter().rev().take(3).map(|(item, top, bottom)| format!("{item}:{top:.0}..{bottom:.0}")).collect();
        eprintln!(
            "  f{k}: follows={} up={} pill={} below={below:.1} gap={:?} room={:.1} box={:.0}..{:.0} place={:?} last={}",
            snap.follows,
            snap.up,
            snap.pill,
            last_gap(snap).map(|gap| (gap * 10.0).round() / 10.0),
            snap.room,
            snap.top,
            snap.bottom,
            place.map(|place| (place.item, place.part, (place.offset * 10.0).round() / 10.0)),
            last.join(" ")
        );
    }
}

/// The cells that fail and are left as they are, each with why: a cell that is here is recorded in the table and not asserted. None is here for a fault that is not known.
const LEFT: &[(&str, &str, &str)] = &[];

/// Every stand of the reader for the play: one line of the table for each, and the faults of all of them said at once. A play that has calls is played twice: in the Thread as a person has it
/// (the calls of a turn are one line) and in the one that has a row for each call, whose work folds when the turn ends (its name ends in `+every`).
fn check(cx: &mut TestAppContext, play: Play) {
    let mut stands = vec![Stand::Follows, Stand::Up(10.0), Stand::Up(30.0), Stand::Up(120.0), Stand::Up(400.0), Stand::Top];
    stands.extend(play.on.map(Stand::On));
    check_in(cx, SHORT, play, &stands);
}

/// `check`, for the stands that are given, in the Thread that `hall` says.
fn check_in(cx: &mut TestAppContext, hall: Hall, play: Play, stands: &[Stand]) {
    let threads: &[bool] = if play.has_calls() { &[true, false] } else { &[true] };
    let mut faults = Vec::new();
    for &grouped in threads {
        let name = if grouped { format!("{}{}", hall.tag, play.name) } else { format!("{}{}+every", hall.tag, play.name) };
        for &stand in stands {
            let Some(run) = run_in(cx, hall, &play, stand, grouped) else {
                record(&format!("stays\t{name}\t{}\t0\tn/a\t\t\tthe row that changes is the end of the Thread, and a reader on it is at the end", stand.label()));
                continue;
            };
            let found = judge(stand, &run.frames);
            record(&line(&name, stand, &run, &found));
            if let Some(first) = found.first() {
                explain(&name, stand, &run, first);
            }
            if !LEFT.iter().any(|(left, at, _)| *left == name && *at == stand.label()) {
                faults.extend(found.into_iter().map(|fault| format!("{name} / {}: {fault}", stand.label())));
            }
        }
    }
    assert!(faults.is_empty(), "the Thread did not keep the reader's place:\n{}", faults.join("\n"));
}

#[cfg(test)]
mod judging {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    fn frame(snap: Snap, place: Option<Place>) -> Frame {
        Frame { snap, place, below: 0.0 }
    }

    /// A frame of a list that follows its end, whose last item ends `gap` points below the box.
    fn following(gap: f32) -> Frame {
        frame(Snap { follows: true, ends: BTreeMap::from([(9, gap)]), ..Snap::default() }, None)
    }

    /// A frame of a reader whose list stands at `offset` into the block `part` of the item 5.
    fn reading(part: usize, offset: f32) -> Frame {
        frame(Snap { up: true, pill: true, ..Snap::default() }, Some(Place { item: 5, part, offset }))
    }

    #[test]
    fn a_reader_whose_list_keeps_the_row_at_its_top_to_the_half_of_a_point_is_where_he_was() {
        let frames = [reading(0, 40.0), reading(0, 40.25), reading(0, 39.75), reading(0, 40.0)];
        assert_eq!(judge(Stand::Up(120.0), &frames), Vec::<String>::new());
        assert_eq!(judge(Stand::On(Which::Answer), &frames), Vec::<String>::new());
    }

    #[test]
    fn a_reader_whose_row_at_the_top_moved_by_more_than_that_or_is_another_row_is_told_in_the_frame_it_happened() {
        let moved = judge(Stand::Up(120.0), &[reading(0, 40.0), reading(0, 40.0), reading(0, 52.0)]);
        assert_eq!(moved.len(), 1, "{moved:?}");
        assert!(moved[0].starts_with("frame 2:"), "{moved:?}");
        let other_block = judge(Stand::Top, &[reading(0, 0.0), reading(1, 0.0)]);
        assert!(other_block.iter().any(|fault| fault.starts_with("frame 1:")), "{other_block:?}");
        let none = judge(Stand::Up(30.0), &[reading(0, 3.0), frame(Snap { up: true, pill: true, ..Snap::default() }, None)]);
        assert!(none.iter().any(|fault| fault.starts_with("frame 1:")), "a frame that has no row at its top is a fault: {none:?}");
    }

    #[test]
    fn a_reader_that_the_list_takes_to_the_end_or_that_it_stops_offering_the_way_back_to_is_told_even_where_the_row_stood() {
        let mut taken = reading(0, 3.0);
        taken.snap.follows = true;
        taken.snap.up = false;
        taken.snap.pill = false;
        let found = judge(Stand::Up(30.0), &[reading(0, 3.0), taken]);
        assert!(found.iter().any(|fault| fault.contains("the list decides")), "{found:?}");
    }

    /// A frame of a reader whose list measures `below` points to its end, with the row at his top `offset` into the block 0 of the item 5.
    fn reading_over(below: f32, offset: f32) -> Frame {
        Frame { below, ..reading(0, offset) }
    }

    /// The same frame once the list lets him follow.
    fn following_from(below: f32, offset: f32) -> Frame {
        let mut frame = reading_over(below, offset);
        frame.snap.follows = true;
        frame.snap.up = false;
        frame.snap.pill = false;
        frame
    }

    #[test]
    fn the_end_that_comes_up_to_a_reader_is_his_arrival_and_not_a_list_that_took_him_to_it() {
        // The room under the last row went, the end came up to a reader who was 10 points from it, the rows went down by 3, and he follows.
        let came = [reading_over(10.0, 26.0), reading_over(10.0, 26.0), following_from(0.0, 23.0)];
        assert_eq!(arrival(Stand::Up(10.0), &came), Some(2));
        assert_eq!(judge(Stand::Up(10.0), &came), Vec::<String>::new());
        // What the rows do after that is a follower's, and is not told as a reader's.
        let after = [reading_over(10.0, 26.0), following_from(0.0, 23.0), following_from(0.0, 80.0)];
        assert_eq!(judge(Stand::Up(10.0), &after), Vec::<String>::new());
        // Before it he is judged as a reader: a row at his top that moved in a frame before it is told.
        let before = judge(Stand::Up(10.0), &[reading_over(10.0, 26.0), reading_over(10.0, 40.0), following_from(0.0, 23.0)]);
        assert!(before.iter().any(|fault| fault.starts_with("frame 1:")), "{before:?}");
    }

    #[test]
    fn a_list_that_takes_a_reader_to_the_end_by_moving_the_rows_up_is_not_taken_for_an_end_that_came_up_to_him() {
        let carried = [reading_over(30.0, 6.0), following_from(0.0, 120.0)];
        assert_eq!(arrival(Stand::Up(30.0), &carried), None);
        let found = judge(Stand::Up(30.0), &carried);
        assert!(found.iter().any(|fault| fault.contains("the list decides")), "{found:?}");
        assert!(found.iter().any(|fault| fault.contains("the row at the top")), "{found:?}");
        // A way to the end that the list measures as longer than the way back asks is no arrival, whatever the rows did.
        assert_eq!(arrival(Stand::Up(30.0), &[reading_over(30.0, 6.0), reading_over(20.0, 3.0)]), None);
        // One who follows has none, and nor has one who was at the end to begin with.
        assert_eq!(arrival(Stand::Follows, &[following_from(10.0, 6.0), following_from(0.0, 3.0)]), None);
        assert_eq!(arrival(Stand::Up(10.0), &[reading_over(2.0, 6.0), reading_over(0.0, 3.0)]), None);
    }

    #[test]
    fn a_follower_whose_end_stays_in_view_is_judged_well_and_one_whose_end_goes_out_of_view_or_whose_rows_go_down_is_not() {
        let kept = [following(0.0), following(-0.5), following(0.4), following(-30.0)];
        assert_eq!(judge(Stand::Follows, &kept), Vec::<String>::new());
        let out = judge(Stand::Follows, &[following(0.0), following(0.0), following(6.0)]);
        assert!(out.iter().any(|fault| fault.starts_with("frame 2:") && fault.contains("below the list")), "{out:?}");
        let row = |top: f32| frame(Snap { follows: true, rows: vec![(9, top, top + 60.0)], single: BTreeSet::from([9]), ..Snap::default() }, None);
        let moved = judge(Stand::Follows, &[row(380.0), row(400.0)]);
        assert!(moved.iter().any(|fault| fault.contains("went down")), "{moved:?}");
        assert_eq!(judge(Stand::Follows, &[row(400.0), row(380.0)]), Vec::<String>::new(), "rows that rise with the end are what following is");
    }

    #[test]
    fn the_end_of_a_follower_may_lag_while_the_list_eases_it_and_is_judged_where_the_list_comes_to_rest() {
        let easing = judge(Stand::Follows, &[following(0.0), following(181.0), following(60.0), following(0.0)]);
        assert_eq!(easing, Vec::<String>::new(), "{easing:?}");
        let stuck = judge(Stand::Follows, &[following(0.0), following(181.0), following(40.0)]);
        assert!(stuck.iter().any(|fault| fault.starts_with("frame 2:") && fault.contains("at rest")), "{stuck:?}");
    }

    #[test]
    fn a_row_that_got_shorter_lets_itself_and_the_rows_above_it_go_down_by_the_shrink_and_by_no_more() {
        let shrunk = |top8: f32, top9: f32, bottom: f32| {
            frame(Snap { follows: true, rows: vec![(8, top8, top9), (9, top9, bottom)], single: BTreeSet::from([8, 9]), ..Snap::default() }, None)
        };
        assert_eq!(
            judge(Stand::Follows, &[shrunk(100.0, 160.0, 260.0), shrunk(110.0, 170.0, 260.0)]),
            Vec::<String>::new(),
            "the last row got 10 shorter and its bottom stayed: the rows above it go down by 10"
        );
        let more = judge(Stand::Follows, &[shrunk(100.0, 160.0, 260.0), shrunk(125.0, 185.0, 275.0)]);
        assert!(more.iter().any(|fault| fault.contains("went down")), "25 are not, when the row lost 10: {more:?}");
    }

    #[test]
    fn the_rows_of_a_follower_may_go_down_with_an_end_that_comes_down_to_its_place_of_rest_after_a_row_got_shorter_and_by_no_more() {
        let easing = |gap: f32, top: f32, height: f32| {
            frame(Snap { follows: true, rows: vec![(9, top, top + height)], single: BTreeSet::from([9]), ends: BTreeMap::from([(9, gap)]), ..Snap::default() }, None)
        };
        // A call ended and its card is a line again: it was 160 high and is 60 now. The end was 177 points above the bottom of the list and comes down to 74 above it, and the rows go
        // down with it, by 100 for what the card lost and by 103 for the way that the end has still to come.
        let kept = judge(Stand::Follows, &[easing(-177.0, 300.0, 160.0), easing(-150.0, 327.0, 60.0), easing(-74.0, 403.0, 60.0)]);
        assert_eq!(kept, Vec::<String>::new(), "{kept:?}");
        let too_far = judge(Stand::Follows, &[easing(-177.0, 300.0, 160.0), easing(-150.0, 600.0, 60.0), easing(-74.0, 403.0, 60.0)]);
        assert!(too_far.iter().any(|fault| fault.starts_with("frame 1:") && fault.contains("went down")), "300 are not, where 204 come: {too_far:?}");
        // No row got shorter: an end that is above its place and comes down is the list having gone past it and coming back, and the rows that go down with it are told.
        let past = judge(Stand::Follows, &[easing(-177.0, 300.0, 60.0), easing(-150.0, 327.0, 60.0), easing(-74.0, 403.0, 60.0)]);
        assert!(past.iter().any(|fault| fault.starts_with("frame 1:") && fault.contains("went down")), "{past:?}");
    }

    #[test]
    fn a_row_got_shorter_when_a_row_that_is_one_row_of_the_list_lost_more_than_a_point() {
        let one = |height: f32| Snap { rows: vec![(9, 100.0, 100.0 + height)], single: BTreeSet::from([9]), ..Snap::default() };
        assert!(got_shorter(&one(100.0), &one(60.0)));
        assert!(!got_shorter(&one(100.0), &one(99.5)));
        assert!(!got_shorter(&one(60.0), &one(100.0)), "a row that got taller is not one that got shorter");
        let cut = Snap { rows: vec![(9, 100.0, 200.0)], ..Snap::default() };
        assert!(!got_shorter(&cut, &one(10.0)), "an item that is cut into rows has no height of its own");
    }

    #[test]
    fn the_rows_of_a_follower_may_go_down_by_the_room_that_the_frame_gave_back_and_by_no_more() {
        let kept = |room: f32, top: f32| frame(Snap { follows: true, room, rows: vec![(9, top, top + 60.0)], single: BTreeSet::from([9]), ..Snap::default() }, None);
        assert_eq!(judge(Stand::Follows, &[kept(62.0, 380.0), kept(24.0, 418.0)]), Vec::<String>::new(), "38 points of room given back are 38 points for the rows to go down by");
        let too_far = judge(Stand::Follows, &[kept(62.0, 380.0), kept(24.0, 430.0)]);
        assert!(too_far.iter().any(|fault| fault.contains("went down")), "50 are not: {too_far:?}");
    }
}

macro_rules! each_play {
    ($($test:ident: $play:ident;)+) => {
        $(
            #[gpui_kit::test]
            fn $test(cx: &mut TestAppContext) {
                check(cx, $play());
            }
        )+
    };
}

each_play! {
    an_answer_of_one_paragraph_that_is_written_keeps_the_readers_place: stream_one_block;
    a_paragraph_taller_than_the_list_that_is_written_keeps_the_readers_place_inside_it: stream_long_paragraph;
    an_answer_that_is_cut_into_rows_while_it_is_written_keeps_the_readers_place: stream_blocks;
    an_answer_with_a_list_code_and_a_table_that_are_written_keeps_the_readers_place: stream_markdown;
    a_run_of_calls_that_come_and_end_keeps_the_readers_place: tools_run;
    a_call_that_ends_with_its_output_keeps_the_readers_place: tool_card_ends;
    an_edit_that_ends_with_its_diff_keeps_the_readers_place: edit_card;
    a_thought_that_gives_way_to_the_answer_keeps_the_readers_place: thought_then_answer;
    the_end_of_a_turn_keeps_the_readers_place: turn_ends;
    the_end_of_a_turn_under_a_long_answer_keeps_the_readers_place: turn_ends_long;
    a_question_over_the_field_keeps_the_readers_place: ask_card;
    a_message_that_waits_keeps_the_readers_place: queued_message;
    a_message_that_waited_and_is_taken_up_keeps_the_readers_place: queue_taken;
    the_list_of_to_dos_over_the_field_keeps_the_readers_place: todos;
    a_field_that_grows_keeps_the_readers_place: composer_grows;
    the_chips_over_the_field_keep_the_readers_place: foot_chips;
    a_picture_that_comes_late_keeps_the_readers_place: late_picture;
    a_call_that_prints_while_it_runs_keeps_the_readers_place: tool_prints;
    a_call_that_ends_late_above_the_last_row_keeps_the_readers_place: late_end_above;
    a_plan_that_is_told_again_as_it_goes_keeps_the_readers_place: plan_grows;
    a_note_that_comes_in_the_middle_of_a_turn_keeps_the_readers_place: note_arrives;
    the_readout_of_the_context_that_moves_keeps_the_readers_place: usage_ticks;
}

mod long;

// ---- a list that takes a reader for one who is at the end ----------------------------------------------------------------------------------

/// The control of the table: a list that takes every reader within 48 points of the end (two lines, as it did) for one who is at it carries the reader of a Thread, whose answer is waiting
/// for a message that the person queued, to the end, and the table sees it. If this is not seen, the green of the table is for want of looking and not for what the list does.
#[gpui_kit::test]
fn a_list_that_takes_a_reader_two_lines_over_the_end_for_one_at_it_is_seen_to_move_him_by_the_table(cx: &mut TestAppContext) {
    let stand = Stand::Up(30.0);
    let run = {
        let _reach = Reach::of(48.0);
        run(cx, &queued_message(), stand, true).expect("a reader above the end has a run")
    };
    let found = judge(stand, &run.frames);
    assert!(!found.is_empty(), "the table sees the list take the reader to the end: {:?}", run.frames.iter().map(|frame| frame.place).collect::<Vec<_>>());
}

// ---- a hand that drifts while the answer is written ----------------------------------------------------------------------------------------

/// What the list decided about half a second after a hand drifted up from the end while the answer was being written.
#[derive(Debug)]
struct Drift {
    follows: bool,
    arrow: bool,
    below: f32,
    /// How many times the arrow came or went after the hand let go.
    flips: usize,
    /// How far the row at the top moved after the hand let go.
    moved: f32,
}

/// The reader follows the end of an answer that is written (`fast`: twelve words in every third frame, 240 words a second; or not at all), his pad drifts `by` points up in one event and lets
/// go, and the window draws 40 frames with the hand off the list.
fn drifted(cx: &mut TestAppContext, by: f32, fast: bool) -> Drift {
    let scene = Scene { name: "stays_put", history: finished(TURNS), later: Vec::new(), front: true, find: false };
    let opened = scene.open_grouped(cx, BIG);
    hears(cx, &opened, stream_one_block().setup);
    opened.settle(cx, 600);
    opened.put(cx, Start::End);
    let mut count = 0;
    let mut grow = |cx: &mut TestAppContext| {
        if fast && count % 3 == 0 {
            hears(cx, &opened, vec![said(words(12), false)]);
        }
        count += 1;
    };
    for _ in 0..10 {
        grow(cx);
        opened.frame(cx);
    }
    assert!(opened.read(cx).follows, "the reader follows the end of the answer that is written");
    opened.wheel(cx, Wheel::Pixels(by));
    let mut frames = vec![opened.frame(cx)];
    let first = place_of(&opened, cx);
    for _ in 0..40 {
        grow(cx);
        frames.push(opened.frame(cx));
    }
    let last = frames.last().expect("frames");
    Drift {
        follows: last.follows,
        arrow: last.pill,
        below: below_of(&opened, cx),
        flips: frames.windows(2).filter(|pair| pair[0].pill != pair[1].pill).count(),
        moved: match (first, place_of(&opened, cx)) {
            (Some(was), Some(now)) if (was.item, was.part) == (now.item, now.part) => (now.offset - was.offset).abs(),
            _ => f32::INFINITY,
        },
    }
}

/// A drift of a hand from the end, in points, against Cursor's numbers (`thread_rows/m02829_transcript-plane-tuning.ts.js:7-9`: the end is near within 4 points, the hand is the reader's for 250 ms,
/// a drift that nobody made is no more than 2; `ui_kit/m06799_plane.tsx.js:156-158`; the rule is `other/m06757_bottom-pin.ts.js`: any step of a hand away from the bottom lets it go, and the pin
/// is taken again by a reader who comes down to within the near measure, or by a list that is idle at the bottom when it IS near it, `idle-at-bottom`): the first step up lets go of the end
/// however small it is, the end is taken again where it is within 4 points once the hand has been off for a quarter of a second, and a step of more is a reader who has left: he keeps
/// the row he reads, has the way back shown, and is not taken to the end by what is written under him.
#[gpui_kit::test]
fn a_hand_that_drifts_up_from_the_end_while_the_answer_is_written_is_taken_back_within_four_points_and_a_step_of_more_is_left_where_it_is(cx: &mut TestAppContext) {
    let retake = crate::chat_ui::scroller::RETAKE;
    let mut faults = Vec::new();
    for fast in [false, true] {
        for by in [1.0, 2.0, 3.0, 4.0, 5.0, 8.0, 12.0, 30.0, 60.0] {
            let drift = drifted(cx, by, fast);
            let name = format!("{} / {by:.0} points", if fast { "fast stream" } else { "no stream" });
            record(&format!(
                "stays\tdrift_{}\tby{by:.0}\t0\t{}\t{:.1}\tfollows {} arrow {} flips {}\t",
                if fast { "fast" } else { "idle" },
                if drift.follows {
                    "follows"
                } else if drift.moved <= SAME {
                    "ok"
                } else {
                    "MOVED"
                },
                drift.below,
                drift.follows,
                drift.arrow,
                drift.flips
            ));
            if drift.flips > 1 {
                faults.push(format!("{name}: the way back came or went {} times", drift.flips));
            }
            if by > retake {
                if drift.follows || !drift.arrow || drift.moved > SAME {
                    faults.push(format!("{name}: a step of more than {retake} is a reader who has left: {drift:?}"));
                }
            } else if !fast && (!drift.follows || drift.arrow) {
                faults.push(format!("{name}: a hand within {retake} points of the end, off the list for a quarter of a second, is at the end: {drift:?}"));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
