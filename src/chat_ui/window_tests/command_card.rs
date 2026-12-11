//! The card of a command as Cursor's is (his A1038a, and `pack_thread_blocks_like_cursor_1129`): where the agent said what the command is for, the row says it (`Ran Build the binary the end to end run needs`,
//! the verb in the quiet ink and the words in the faint one) and the box that the row opens to has the command itself, WHOLE, as its first line after a `$`, with what it printed under it, in the SAME box and
//! from the same left edge; a command whose agent said nothing is as it was: its row says its command and its box is what it printed alone.
//!
//! One Thread holds a command with its words (a line of more than three hundred letters through the shell, with a quoted string, a variable and a number in it, and twelve lines
//! printed) and one without (`cargo build --release`, twelve lines too). The test platform draws no picture, so the words of a row and the runs of colour of a command are what
//! the row and the card said they drew (`rich::command_rows_said`, `rich::command_runs_drawn`, `agent_row::inks_drawn`, the way `rows_two_levels` reads the inks), and the places
//! are the boxes that the window drew. What the box looks like (its fill, its rim, its paddings, the columns) is no test's: a look is looked at, and pinned by no number.

use super::*;
use crate::agent_row::inks_drawn;
use crate::chat::{Detail, How};
use crate::chat_ui::code_blocks::dim;
use crate::highlight::palette_on;

/// What the agent said the first command is for.
const PURPOSE: &str = "Build the binary the end to end run needs";
/// The second command, whose agent said nothing: its row says it as it is.
const PLAIN: &str = "cargo build --release";
/// How close a place must be to its number.
const WITHIN: f32 = 0.5;

/// A command of more than three hundred letters, as an agent words a build and a run: a folder, a variable, a quoted string, a number and a long filter.
fn the_command() -> String {
    format!(
        "cd /Users/someone/project && FEATURES=offscreen,native-browser cargo build --release --locked --features \"$FEATURES\" --target-dir /tmp/e2e-target && ./scripts/run_e2e.sh --suite 'smoke and fast' --jobs 4 {}",
        "--filter chat_ui::window_tests::command_card ".repeat(3)
    )
}

/// A command that began, was given its words (where it has any) and ended, with `lines` lines printed.
fn call(id: &str, title: &str, purpose: Option<&str>, lines: usize) -> Vec<Event> {
    let mut told = vec![Event::ToolBegan { id: id.into(), title: title.into(), kind: "execute".into(), parent: None, agent: None, args: None }];
    told.extend(purpose.map(|words| Event::Assigned { id: id.into(), text: words.into() }));
    told.push(Event::ToolEnded {
        id: id.into(),
        title: title.into(),
        ok: true,
        details: (1..=lines).map(|at| Detail::Output(format!("   Compiling crate-{at} v0.{at}.0"))).collect(),
        stopped: false,
    });
    told
}

/// His message (item 0), the command with its words (1), the command with none (2), and the end of the turn.
fn the_thread() -> Vec<Event> {
    let mut said = vec![Event::User { text: "build it".into(), queued: false, files: Vec::new() }, Event::Started];
    said.extend(call("c1", &the_command(), Some(PURPOSE), 12));
    said.extend(call("c2", &format!("Run {PLAIN}"), None, 12));
    said.push(Event::Said { text: "Built.".into(), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 3 });
    said
}

/// The window at `width`, with the run open, drawn until it settles, and the boxes of what is named in it.
fn at_rest(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, width: f32) -> Boxes {
    view.update(cx, |view, cx| {
        view.folds.insert(1, true);
        cx.notify();
    });
    // The run opens with a move: the rows are where they stand when it is over, and a press is made where they stand.
    drawn_at(window, cx, width);
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    drawn_at(window, cx, width)
}

/// A press on the row that a script knows by `name`, and the window drawn again once the move that it makes is over.
fn opened(window: &mut Window, cx: &mut App, name: &str) -> Boxes {
    click_on(window, cx, name);
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

fn inside(inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)) -> bool {
    inner.0 >= outer.0 - WITHIN && inner.1 >= outer.1 - WITHIN && inner.0 + inner.2 <= outer.0 + outer.2 + WITHIN && inner.1 + inner.3 <= outer.1 + outer.3 + WITHIN
}

/// A box that the window drew, or the names that it did draw.
fn box_of(boxes: &Boxes, name: &str, when: &str) -> (f32, f32, f32, f32) {
    boxes.get(name).copied().unwrap_or_else(|| panic!("{name} is drawn {when}: {:?}", names_with(boxes, "chat-")))
}

/// The Thread at `width`: what the two rows say and the card of each opened, where the command of the first takes at least `lines` lines of its card.
fn the_two_cards(cx: &mut TestAppContext, width: f32, lines: f32) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, the_thread());
    cx.update_window(handle, |_, window, cx| {
        let theme = view.read(cx).theme;
        let when = format!("at {width}px");
        let rest = at_rest(window, cx, &view, width);

        // (a) The row of the first says its words after the verb, and the row of the second its command, as it did; both are one line and hold neither the command nor a card while they are shut.
        let said = rich::command_rows_said();
        assert_eq!(said.get("chat-tool-1"), Some(&("Ran".to_string(), PURPOSE.to_string())), "the first row says what the command is for {when}: {said:?}");
        assert_eq!(said.get("chat-tool-2"), Some(&("Ran".to_string(), PLAIN.to_string())), "the second row says its command {when}: {said:?}");
        for ix in [1, 2] {
            let row = box_of(&rest, &format!("chat-tool-{ix}"), &when);
            assert!(row.3 <= 30.0, "the row {ix} is one line {when}: {row:?}");
            for name in [format!("chat-raw-{ix}"), format!("chat-shell-card-{ix}")] {
                assert!(!rest.contains_key(&name), "{name} is in the card, not on the shut row {when}");
            }
        }
        // The verb is in the quiet ink and what follows it in the faint one, on both rows.
        for ix in [1, 2] {
            assert_eq!(inks_drawn().get(&format!("chat-verb-{ix}")).map(|ink| ink.0), Some(dim(theme)), "the verb of row {ix} is quiet {when}");
            assert_eq!(inks_drawn().get(&format!("chat-line-object-{ix}")).map(|ink| ink.0), Some(theme.text_faint), "its words are faint {when}");
        }

        // (b) The card of the first: the command, whole, with the output under it, in one box.
        let open = opened(window, cx, "chat-tool-1");
        let (card, raw, prompt, words, out) = (
            box_of(&open, "chat-shell-card-1", &when),
            box_of(&open, "chat-raw-1", &when),
            box_of(&open, "chat-raw-prompt-1", &when),
            box_of(&open, "chat-raw-words-1", &when),
            box_of(&open, "chat-tool-out-1", &when),
        );
        let body = box_of(&open, "chat-tool-body-1", &when);
        assert!(inside(card, body), "the card is in the body of the row {when}: {card:?} in {body:?}");
        assert!(inside(raw, card) && inside(out, card), "the command and the output are both in the ONE box {when}: {raw:?} and {out:?} in {card:?}");
        assert!(out.1 >= raw.1 + raw.3 - WITHIN, "the output is under the command {when}: {out:?} under {raw:?}");
        assert!(inside(words, raw) && words.0 + words.2 <= card.0 + card.2 + WITHIN, "the words of the command wrap at the card's edge {when}: {words:?} in {card:?}");
        assert!(the_command().chars().count() > 300, "the command is the long one");
        let taken = words.3 / well::line();
        assert!(taken >= lines, "a command of more than three hundred letters is set in lines, whole, and not cut to one {when}: {taken} lines of {}", well::line());
        // The output is scrolled inside the box, at most 200 points tall, and the three dots of the row's menu are in the box.
        assert!(out.3 <= 200.0 + WITHIN, "the output is 200 points tall at most {when}: {out:?}");
        assert!(open.contains_key("chat-raw-menu-1") && inside(open["chat-raw-menu-1"], card), "the dots of the menu are in the box {when}: {:?}", names_with(&open, "chat-"));
        // The old well is gone: no rule down the output's edge, no fade over its last line and no count of the lines under it.
        for old in ["chat-well-rule-1-0", "chat-well-fade-1"] {
            assert!(!open.contains_key(old), "{old} went with the well {when}: {:?}", names_with(&open, "chat-"));
        }
        assert!(!open.contains_key("chat-tool-all-1"), "twelve lines are all that the call has, so there is no way to more {when}: {:?}", names_with(&open, "chat-"));
        // One left edge for the command and the output.
        assert!(prompt.0 >= card.0 - WITHIN && (card.0 - raw.0).abs() <= WITHIN && (card.0 - out.0).abs() <= WITHIN, "the command and the output stand from the box's left edge {when}: {raw:?}, {out:?}, {card:?}");

        // (b) The card of the second: what it printed alone, in the same box, with no command and no `$` over it (its row says the command).
        let plain = opened(window, cx, "chat-tool-2");
        let plain_out = box_of(&plain, "chat-tool-out-2", &when);
        let plain_card = box_of(&plain, "chat-shell-card-2", &when);
        assert!(inside(plain_out, plain_card), "what it printed is in its box {when}: {plain_out:?} in {plain_card:?}");
        for name in ["chat-raw-2", "chat-raw-prompt-2"] {
            assert!(!plain.contains_key(name), "{name} is not drawn for a command that has no words {when}");
        }
        assert!(plain_out.3 <= 200.0 + WITHIN, "its output is 200 points tall at most too {when}: {plain_out:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_row_says_what_the_command_is_for_and_its_card_holds_the_command_whole_over_the_output_in_one_box(cx: &mut TestAppContext) {
    the_two_cards(cx, 860.0, 2.5);
}

#[gpui_kit::test]
fn the_same_two_cards_in_a_narrow_pane_where_the_command_takes_more_lines_and_is_still_whole(cx: &mut TestAppContext) {
    the_two_cards(cx, 480.0, 5.0);
}

#[gpui_kit::test]
fn the_command_in_the_card_is_set_by_the_shell_lexer_in_the_palette_of_the_code_blocks_fitted_to_the_box(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, the_thread());
    cx.update_window(handle, |_, window, cx| {
        let theme = view.read(cx).theme;
        at_rest(window, cx, &view, 860.0);
        opened(window, cx, "chat-tool-1");
        // The command is set in the palette of the code blocks, fitted to the ground of the box that holds it (`palette_on`, the one highlighter's own).
        let palette = palette_on(&theme, crate::chat_ui::thread_card::Seat::Turn.ground(theme));
        // The runs: the lexer's strings, variables and numbers have their hues, and no run is the colour of the text.
        let command = the_command();
        let runs = rich::command_runs_drawn().remove("chat-raw-words-1").expect("the command is set in runs of colour");
        assert!(!runs.is_empty() && runs.iter().all(|(start, end, colour)| start < end && *end <= command.len() && *colour != palette.text), "runs: {runs:?}");
        let colour_of = |words: &str| {
            let at = command.find(words).unwrap_or_else(|| panic!("{words} is in the command"));
            runs.iter().find(|(start, end, _)| *start == at && *end == at + words.len()).map(|run| run.2)
        };
        assert_eq!(colour_of("'smoke and fast'"), Some(palette.string), "a quoted string has the hue of strings: {runs:?}");
        assert_eq!(colour_of("$FEATURES"), Some(palette.kind), "a variable has the hue of what is said about a thing: {runs:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_a_command_at_work_printed_is_in_the_box_of_its_card_under_the_shut_line_and_in_the_open_box_and_never_in_both(cx: &mut TestAppContext) {
    let mut said = vec![Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started];
    said.push(Event::ToolBegan { id: "w".into(), title: "cargo build --release".into(), kind: "execute".into(), parent: None, agent: None, args: None });
    said.push(Event::Assigned { id: "w".into(), text: "Build the release binary".into() });
    said.push(Event::Output { id: "w".into(), lines: (1..=3).map(|at| Detail::Output(format!("   Compiling crate-{at} v0.{at}.0"))).collect() });
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 860.0);
        let (tail, row) = (box_of(&shut, "chat-tail-1", "under the shut row"), box_of(&shut, "chat-tool-1", "shut"));
        assert!(tail.1 >= row.1 + row.3 - WITHIN, "the tail is under the line of the row, not in it: {tail:?} under {row:?}");
        assert!(!shut.contains_key("chat-shell-card-1") && !shut.contains_key("chat-well-rule-1-0"), "it is a box and not the old well: {:?}", names_with(&shut, "chat-"));
        assert!(!shut.contains_key("chat-raw-menu-1"), "a tail has no dots");
        let open = opened(window, cx, "chat-tool-1");
        assert!(!open.contains_key("chat-tail-1"), "the row that is open has its box and no tail over it: {:?}", names_with(&open, "chat-"));
        let (card, raw, out) = (box_of(&open, "chat-shell-card-1", "open"), box_of(&open, "chat-raw-1", "open"), box_of(&open, "chat-tool-out-1", "open"));
        assert!(inside(raw, card) && inside(out, card), "the command and what it has printed so far are in the one box: {raw:?} and {out:?} in {card:?}");
        let body = box_of(&open, "chat-tool-body-1", "open");
        assert!((card.0 + card.2 - (body.0 + body.2)).abs() <= WITHIN, "the box ends where the column ends, as the card of changed files does: {card:?} in {body:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_verb_follows_the_state_of_the_call_and_a_command_at_work_opens_to_the_command_alone(cx: &mut TestAppContext) {
    let mut said = vec![Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started];
    // 1: at work and has printed nothing; 2: stopped; 3: failed with a code.
    said.push(Event::ToolBegan { id: "w".into(), title: "sleep 600 && echo done".into(), kind: "execute".into(), parent: None, agent: None, args: None });
    said.push(Event::Assigned { id: "w".into(), text: "Wait for the build to settle".into() });
    said.push(Event::ToolBegan { id: "s".into(), title: "cargo test".into(), kind: "execute".into(), parent: None, agent: None, args: None });
    said.push(Event::Assigned { id: "s".into(), text: "Run the tests".into() });
    said.push(Event::ToolEnded { id: "s".into(), title: "cargo test".into(), ok: false, details: Vec::new(), stopped: true });
    said.push(Event::ToolBegan { id: "f".into(), title: "cargo clippy".into(), kind: "execute".into(), parent: None, agent: None, args: None });
    said.push(Event::Assigned { id: "f".into(), text: "Check the code for mistakes".into() });
    said.push(Event::ToolEnded { id: "f".into(), title: "cargo clippy".into(), ok: false, details: vec![Detail::Output("error: 1 warning".into()), Detail::Exit(1)], stopped: false });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.folds.insert(1, true);
            cx.notify();
        });
        drawn_at(window, cx, 860.0);
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        let rest = drawn_at(window, cx, 860.0);
        let said = rich::command_rows_said();
        assert_eq!(said.get("chat-tool-1"), Some(&("Running".to_string(), "Wait for the build to settle".to_string())), "at work: {said:?}");
        // Mended to the new fact: a command that was stopped says `Stopped` (its plain `Run` read as one that had finished); the agent's own `Run` is cut as before.
        assert_eq!(said.get("chat-tool-2"), Some(&("Stopped".to_string(), "The tests".to_string())), "stopped, and the agent's `Run` that the verb says already is cut: {said:?}");
        assert_eq!(said.get("chat-tool-3"), Some(&("Ran".to_string(), "Check the code for mistakes".to_string())), "failed: {said:?}");
        // A code that is not zero is no word at the end of the failed row: it is the line at the foot of its box (`command_exit.rs` opens it).
        assert!(!rest.contains_key("chat-line-chip-3-0"), "the failed row has no word of its `exit 1`: {:?}", names_with(&rest, "chat-"));
        // The command at work has printed nothing: its card is the command alone.
        let open = opened(window, cx, "chat-tool-1");
        let (card, raw) = (box_of(&open, "chat-shell-card-1", "at work"), box_of(&open, "chat-raw-1", "at work"));
        assert!(inside(raw, card), "the box is the command alone: {card:?}, {raw:?}");
        assert!(!open.contains_key("chat-tool-out-1"), "with no output under it: {:?}", names_with(&open, "chat-"));
    })
    .unwrap();
}
