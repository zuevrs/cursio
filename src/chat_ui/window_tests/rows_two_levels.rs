//! The rows of work of a Thread read in two levels, as Cursor's do (his A1038a): the VERB of a row is in the quiet ink
//! and the THING that it was done to (a file, a tool's name, a command's words, the time and the count after a verb) in the faint one, a word space lies between the two, the words
//! of a thought that is open are faint, and the chevron of a row stands right after its words at the gap that the line of a run has, and not at the far end of the line.
//!
//! One Thread holds a read, a call of a tool of a server, a command, a thought that is shut and one that is open, a thought with a long title, a command longer than the line, and the
//! line of the run that holds them all. The test platform draws no picture and GPUI keeps the ink of a text to itself, so the inks are what the rows said they wore
//! (`agent_row::inks_drawn`, the way `files_chip_ink` reads a chip), and the places are the boxes that the window drew.

use super::*;
use crate::agent_row::inks_drawn;
use crate::chat::{Detail, How};
use crate::chat_ui::code_blocks::dim;
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

/// One word space of the row's font: 14 points of the system's, whose space is 0.28 of its em (3.9). It is the gap that the line of a run has always kept between its
/// words (`fold_row`, `S1`), so the rows' verb and thing, and their chevron, are held to the head's own number.
const SPACE: f32 = S1;
/// How far a place may be from its number: a point.
const WITHIN: f32 = 1.0;
/// The two widths that the Thread is read at: one where every row fits and one where the long words are cut.
const WIDTHS: [f32; 2] = [860.0, 420.0];

fn call(id: &str, title: &str, kind: &str, args: Option<&str>, details: Vec<Detail>) -> Vec<Event> {
    vec![
        Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: args.map(str::to_string) },
        Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details, stopped: false },
    ]
}

/// His message (item 0), then the run: a thought that is shut (1), a read (2), a call of a tool of a server (3), a command (4), a thought that is opened (5), a read (6), a thought with a
/// long title (7) and a command of a hundred and fifty letters (8); then the answer. A call stands between the last two thoughts, for two thoughts that follow each other are one.
fn the_thread() -> Vec<Event> {
    let lines = |n: usize| (1..=n).map(|at| Detail::Output(format!("{at}\tline {at} of the file"))).collect::<Vec<_>>();
    let long_command = format!("Run cargo test --release {}", "chat_ui::window_tests::rows_two_levels ".repeat(4));
    let long_title = "**Reading how a run is drawn, how its rows are set one after the other and what each of them says**\n\nThe rows hold a verb and a thing.";
    let mut said = vec![
        Event::User { text: "look at the rows".into(), queued: false, files: Vec::new() },
        Event::Thought { text: "The rows hold a picture, a verb and an object.".into() },
    ];
    said.extend(call("read", "Read src/chat_ui/rich.rs (lines 1-40)", "read", None, lines(3)));
    said.extend(call("server", "mcp__cursio__agent_start", "other", Some("{\"agent\": \"omp\"}"), lines(1)));
    said.extend(call("command", "Run ls -la", "execute", None, lines(2)));
    said.push(Event::Thought { text: "A quick look at what it printed.".into() });
    said.extend(call("between", "Read src/main.rs (lines 1-5)", "read", None, lines(1)));
    said.push(Event::Thought { text: long_title.into() });
    said.extend(call("long", &long_command, "execute", None, lines(2)));
    said.push(Event::Said { text: "The rows are drawn.".into(), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 3 });
    said
}

/// Where a call sits among the items of the Thread.
fn place_of(terminal: &Entity<Terminal>, cx: &App, id: &str) -> usize {
    let log = terminal.read(cx).chat().expect("a conversation");
    log.items.iter().position(|item| matches!(item, Item::Tool(tool) if tool.id == id)).unwrap_or_else(|| panic!("{id} is an item of the Thread"))
}

/// Where the thoughts sit among the items of the Thread, from the first.
fn thoughts_of(terminal: &Entity<Terminal>, cx: &App) -> Vec<usize> {
    let log = terminal.read(cx).chat().expect("a conversation");
    log.items.iter().enumerate().filter_map(|(at, item)| matches!(item, Item::Thought(_)).then_some(at)).collect()
}

/// How long a call or a thought is said to have taken, as the window would have seen it (a row has a time only when its tool took one, and no stand-in agent takes one in a test).
fn took_of(id: impl Hash, how_long: Duration) -> rows::Took {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut hasher);
    rows::Took { took: Some(how_long), ..rows::Took::begun(hasher.finish(), Instant::now(), false) }
}

/// The last drawn box `(x, y, width, height)` of a name, exact.
fn exact(name: &str) -> Option<(f32, f32, f32, f32)> {
    crate::probe::drawn_of(name).map(|(x, y, w, h, ..)| (x, y, w, h))
}

/// The Thread at `width`, its run open, with the times set, drawn until it settles.
fn drawn(window: &mut Window, cx: &mut App, terminal: &Entity<Terminal>, view: &Entity<ChatView>, width: f32) {
    let (command, thoughts) = (place_of(terminal, cx, "command"), thoughts_of(terminal, cx));
    view.update(cx, |view, cx| {
        view.folds.insert(1, true);
        view.took.insert(command, took_of("command", Duration::from_secs(3)));
        view.took.insert(thoughts[0], took_of(("thought", thoughts[0]), Duration::from_secs(3)));
        view.took.insert(thoughts[1], took_of(("thought", thoughts[1]), Duration::from_millis(100)));
        cx.notify();
    });
    window.resize(gpui_kit::size(px(width), px(1400.0)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
    // The rows of the opened run are still easing in after those frames, and how far they have come depends on the real time that the frames took, so on a machine under load the
    // press below was aimed at a place where the row of the thought no longer stood. The clock is run past the move before anything is measured or pressed.
    crate::widgets::advance_clock(Duration::from_millis(600));
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
}

/// Every finding of the test, so that the red run says all that is wrong and not the first.
#[derive(Default)]
struct Findings(Vec<String>);

impl Findings {
    fn that(&mut self, held: bool, what: impl FnOnce() -> String) {
        if !held {
            self.0.push(what());
        }
    }

    /// The gap between the right edge of `left` and the left edge of `right`, as the number that it ought to be, within a point.
    fn gap(&mut self, when: &str, left: &str, right: &str, ought: f32) {
        match (exact(left), exact(right)) {
            (Some(left_box), Some(right_box)) => {
                let gap = right_box.0 - (left_box.0 + left_box.2);
                self.that((gap - ought).abs() <= WITHIN, || format!("{when}: from {left} to {right} there are {gap:.1} points, and a word space is {ought:.1}"));
            }
            (left_box, right_box) => self.that(false, || format!("{when}: {left} ({}) and {right} ({}) are both drawn", left_box.is_some(), right_box.is_some())),
        }
    }

    /// The ink that a piece of a row said it wore.
    fn ink(&mut self, when: &str, name: &str, ought: gpui_kit::Hsla, ought_is: &str) {
        match inks_drawn().get(name) {
            Some((rest, _)) => self.that(*rest == ought, || format!("{when}: {name} is not {ought_is} (it wears {rest:?}, and {ought_is} is {ought:?})")),
            None => self.that(false, || format!("{when}: {name} says what ink it wears")),
        }
    }
}

/// The rightmost edge of the words of the line of a tool's row: its object, its chips and its time.
fn last_word_of(ix: usize) -> Option<(String, f32)> {
    let mut names = vec![format!("chat-line-object-{ix}"), format!("chat-line-time-{ix}")];
    names.extend((0..4).map(|at| format!("chat-line-chip-{ix}-{at}")));
    names.into_iter().filter_map(|name| exact(&name).map(|at| (name, at.0 + at.2))).max_by(|a, b| a.1.total_cmp(&b.1))
}

#[gpui_kit::test]
fn the_rows_of_work_have_a_verb_and_a_thing_in_two_inks_a_word_space_apart_and_their_chevron_right_after_their_words(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = grouped_window(cx, true, the_thread());
    cx.update_window(handle, |_, window, cx| {
        let theme = view.read(cx).theme;
        let (quiet, faint) = (dim(theme), theme.text_faint);
        let mut found = Findings::default();
        let (read, server, command, long) = (place_of(&terminal, cx, "read"), place_of(&terminal, cx, "server"), place_of(&terminal, cx, "command"), place_of(&terminal, cx, "long"));
        let thoughts = thoughts_of(&terminal, cx);
        assert_eq!(thoughts.len(), 3, "the Thread holds three thoughts: one shut, one that is opened and one with a long title");
        let (shut, open, titled) = (thoughts[0], thoughts[1], thoughts[2]);
        let head = 1;
        for width in WIDTHS {
            drawn(window, cx, &terminal, &view, width);
            let when = format!("at {width}");
            if width == WIDTHS[0] {
                // (b) the verb of a read, of a call and of a command is a word space from its thing, and so is the verb of a thought from what it took.
                for (what, ix) in [("a read", read), ("a call", server), ("a command", command)] {
                    found.gap(&format!("{what} {when}"), &format!("chat-verb-{ix}"), &format!("chat-line-object-{ix}"), SPACE);
                }
                found.gap(&format!("a thought {when}"), &format!("chat-thinking-label-verb-{shut}"), &format!("chat-thinking-label-thing-{shut}"), SPACE);
                found.gap(&format!("a thought that took a moment {when}"), &format!("chat-thinking-label-verb-{open}"), &format!("chat-thinking-label-thing-{open}"), SPACE);
                // (a) the verb in the quiet ink, the thing in the faint one, in the rows and in the line of the run.
                for (what, ix) in [("a read", read), ("a call", server), ("a command", command)] {
                    found.ink(&format!("{what} {when}"), &format!("chat-verb-{ix}"), quiet, "the quiet ink");
                    found.ink(&format!("{what} {when}"), &format!("chat-line-object-{ix}"), faint, "the faint ink");
                }
                found.ink(&format!("the time of a command {when}"), &format!("chat-line-time-{command}"), faint, "the faint ink");
                for (what, ix) in [("a thought", shut), ("a thought that took a moment", open)] {
                    found.ink(&format!("{what} {when}"), &format!("chat-thinking-label-verb-{ix}"), quiet, "the quiet ink");
                    found.ink(&format!("{what} {when}"), &format!("chat-thinking-label-thing-{ix}"), faint, "the faint ink");
                }
                found.ink(&format!("the line of the run {when}"), &format!("chat-runverb-{head}"), quiet, "the quiet ink");
                found.ink(&format!("the line of the run {when}"), &format!("chat-rundetails-{head}"), faint, "the faint ink");
                found.ink(&format!("how long the run took {when}"), &format!("chat-runtook-{head}"), faint, "the faint ink");
                // (c) the chevron stands a word space after the last word of a row and of a thought.
                for (what, ix) in [("a read", read), ("a call", server), ("a command", command)] {
                    match (last_word_of(ix), exact(&format!("chat-line-chevron-{ix}"))) {
                        (Some((word, right)), Some(chevron)) => found.that((chevron.0 - right - SPACE).abs() <= WITHIN, || {
                            format!("{what} {when}: the chevron is {:.1} points after {word}, and the gap of the line of a run is {SPACE:.1}", chevron.0 - right)
                        }),
                        (word, chevron) => found.that(false, || format!("{what} {when}: its last word ({}) and its chevron ({}) are drawn", word.is_some(), chevron.is_some())),
                    }
                }
                for (what, ix) in [("a thought", shut), ("a thought that took a moment", open)] {
                    found.gap(&format!("{what} {when}"), &format!("chat-thinking-label-{ix}"), &format!("chat-thought-chevron-{ix}"), SPACE);
                }
            }
            // The chevron is at the edge for a row whose words fill the line, and the words are cut before it and never go over it.
            for (what, line, chevron, words) in [
                ("a command longer than the line", format!("chat-tool-{long}"), format!("chat-line-chevron-{long}"), format!("chat-line-object-{long}")),
                ("a thought with a long title", format!("chat-thought-{titled}"), format!("chat-thought-chevron-{titled}"), format!("chat-thinking-label-{titled}")),
            ] {
                if width != WIDTHS[1] {
                    continue;
                }
                match (exact(&line), exact(&chevron), exact(&words)) {
                    (Some(line), Some(chevron), Some(words)) => {
                        let room = crate::chat_ui::user_box::OUTDENT;
                        found.that(((line.0 + line.2 - room) - (chevron.0 + chevron.2)).abs() <= WITHIN, || {
                            format!("{what} {when}: the chevron ends {:.1} before the edge of the line, which is where its room is", (line.0 + line.2 - room) - (chevron.0 + chevron.2))
                        });
                        found.that(words.0 + words.2 <= chevron.0 - SPACE + WITHIN, || format!("{what} {when}: its words end at {:.1} and the chevron begins at {:.1}", words.0 + words.2, chevron.0));
                    }
                    other => found.that(false, || format!("{what} {when}: its line, chevron and words are drawn: {other:?}")),
                }
            }
        }
        // (a) the words of a thought that is open are faint.
        drawn(window, cx, &terminal, &view, WIDTHS[0]);
        click_on(window, cx, &format!("chat-thought-{open}"));
        crate::widgets::advance_clock(Duration::from_millis(600));
        for _ in 0..3 {
            window.render_frame(cx);
        }
        found.that(exact(&format!("chat-thought-body-{open}")).is_some(), || "a press on the thought opens it".to_string());
        found.ink("a thought that is open", &format!("chat-thinking-label-text-{open}"), faint, "the faint ink");
        // The whole line is still the press: a press at the far end of the line of a shut row, past its chevron, opens it.
        for (what, line, body) in [("a command", format!("chat-tool-{command}"), format!("chat-tool-body-{command}")), ("a thought", format!("chat-thought-{shut}"), format!("chat-thought-body-{shut}"))] {
            let Some(line) = exact(&line) else {
                found.that(false, || format!("{what}: its line is drawn"));
                continue;
            };
            let (x, y) = (line.0 + line.2 - 2.0, line.1 + line.3 / 2.0);
            press_at(window, cx, x, y);
            crate::widgets::advance_clock(Duration::from_millis(600));
            for _ in 0..3 {
                window.render_frame(cx);
            }
            crate::probe::forget();
            window.render_frame(cx);
            found.that(exact(&body).is_some(), || format!("{what}: a press at the far end of its line ({x:.0}, {y:.0}) opens it"));
        }
        assert!(found.0.is_empty(), "the rows of work are not read as two levels yet:\n{}", found.0.join("\n"));
    })
    .unwrap();
}

/// A press of the pointer at a place of the window, through its real input path.
fn press_at(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }),
        cx,
    );
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
        cx,
    );
    window.render_frame(cx);
}
