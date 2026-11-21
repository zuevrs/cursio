//! The card of a command as Cursor's is (his A1038a): where the agent said what the command is for, the row says it (`Ran Build the binary the end to end run needs`, the verb in the
//! quiet ink and the words in the faint one) and the card that the row opens to has the command itself, WHOLE, as its first line after a `$`, with what it printed under it in the
//! quiet ink, in the SAME box and from the same left edge; a command whose agent said nothing is as it was: its row says its command and its card is what it printed alone.
//!
//! One Thread holds a command with its words (a line of more than three hundred letters through the shell, with a quoted string, a variable and a number in it, and twelve lines
//! printed) and one without (`cargo build --release`, twelve lines too). The test platform draws no picture, so the words of a row and the runs of colour of a command are what
//! the row and the card said they drew (`rich::command_rows_said`, `rich::command_runs_drawn`, `agent_row::inks_drawn`, the way `rows_two_levels` reads the inks), and the places
//! are the boxes that the window drew.

use super::*;
use crate::agent_row::inks_drawn;
use crate::chat::{Detail, How};
use crate::chat_ui::code_blocks::{dim, well_ground};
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
        // The nine-line window of the output is the one it had: twelve lines are nine whole ones and the room over them, and the count stands under the card.
        assert!((out.3 - well::cap()).abs() <= 1.5, "the output holds nine lines {when}: {out:?} against {}", well::cap());
        assert!(open.contains_key("chat-well-fade-1") && open.contains_key("chat-tool-all-1"), "with its fade and its count {when}: {:?}", names_with(&open, "chat-"));

        // (d) One left edge, the mark and the words in the columns that the output has for its signs and its words, and the rule where the well had it.
        assert!((card.0 - raw.0).abs() <= WITHIN && (card.0 - out.0).abs() <= WITHIN, "the command and the output stand from the card's left edge {when}: {raw:?}, {out:?}, {card:?}");
        assert!((prompt.0 - (card.0 + S3)).abs() <= WITHIN, "the `$` stands where a sign of the output does {when}: {prompt:?} in {card:?}");
        assert!((words.0 - (card.0 + S3 + S3 + S2)).abs() <= WITHIN, "the words of the command start where the words of the output do {when}: {words:?} in {card:?}");
        let rules = names_with(&open, "chat-well-rule-1-");
        assert_eq!(rules.len(), 1, "the output has its one rule {when}: {rules:?}");
        assert!((open[&rules[0]].0 - (card.0 + S3 + S1)).abs() <= WITHIN, "where the well had it {when}: {:?} in {card:?}", open[&rules[0]]);

        // (b) The card of the second is what it was: what it printed alone, with no command and no card of its own.
        let plain = opened(window, cx, "chat-tool-2");
        let plain_out = box_of(&plain, "chat-tool-out-2", &when);
        for name in ["chat-raw-2", "chat-shell-card-2", "chat-raw-prompt-2"] {
            assert!(!plain.contains_key(name), "{name} is not drawn for a command that has no words {when}");
        }
        assert!((plain_out.3 - well::cap()).abs() <= 1.5, "its output is the same nine lines {when}: {plain_out:?}");
        assert!(inks_drawn().get("chat-raw-output-2").is_none(), "and in the quiet ink that the well has always had, no other grey {when}");
        // (d) The card is not narrower than the well was.
        let card = box_of(&plain, "chat-shell-card-1", &when);
        assert!(card.2 >= plain_out.2 - WITHIN, "the card is as wide as the well of a command with no words {when}: {card:?} against {plain_out:?}");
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
fn the_command_in_the_card_is_set_by_the_shell_lexer_in_the_palette_of_the_code_blocks_and_the_mark_is_faint(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, the_thread());
    cx.update_window(handle, |_, window, cx| {
        let theme = view.read(cx).theme;
        at_rest(window, cx, &view, 860.0);
        opened(window, cx, "chat-tool-1");
        // The mark is the faint ink of the row's words, the command's own text the ink of text, and what it printed is in the same faint grey as the mark (Cursor's card has both so).
        let inks = inks_drawn();
        assert_eq!(inks.get("chat-raw-prompt-1").map(|ink| ink.0), Some(theme.text_faint), "the `$` is faint");
        assert_eq!(inks.get("chat-raw-output-1").map(|ink| ink.0), Some(theme.text_faint), "what the command printed is in the grey of the `$`");
        let palette = palette_on(&theme, well_ground(theme));
        assert_eq!(inks.get("chat-raw-words-1").map(|ink| ink.0), Some(palette.text), "the command is in the ink of text where it has no colour of its own");
        assert_eq!(palette.text, theme.text, "which on the card is the text of the scheme");
        // The runs: the lexer's strings, variables and numbers have their hues, the names of programs, the operators and the flags are the text; no run is the colour of the text.
        let command = the_command();
        let runs = rich::command_runs_drawn().remove("chat-raw-words-1").expect("the command is set in runs of colour");
        assert!(!runs.is_empty() && runs.iter().all(|(start, end, colour)| start < end && *end <= command.len() && *colour != palette.text), "runs: {runs:?}");
        let colour_of = |words: &str| {
            let at = command.find(words).unwrap_or_else(|| panic!("{words} is in the command"));
            runs.iter().find(|(start, end, _)| *start == at && *end == at + words.len()).map(|run| run.2)
        };
        assert_eq!(colour_of("'smoke and fast'"), Some(palette.string), "a quoted string has the hue of strings: {runs:?}");
        assert_eq!(colour_of("$FEATURES"), Some(palette.kind), "a variable has the hue of what is said about a thing: {runs:?}");
        assert!(colour_of("cargo").is_none() && colour_of("&&").is_none() && colour_of("--release").is_none(), "names, operators and flags stay the text: {runs:?}");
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
        assert_eq!(said.get("chat-tool-2"), Some(&("Run".to_string(), "Run the tests".to_string())), "stopped: {said:?}");
        assert_eq!(said.get("chat-tool-3"), Some(&("Ran".to_string(), "Check the code for mistakes".to_string())), "failed: {said:?}");
        // A code that is not zero is still the quiet word at the end of the failed row.
        assert!(rest.contains_key("chat-line-chip-3-0"), "the failed row keeps its `exit 1`: {:?}", names_with(&rest, "chat-"));
        // The command at work has printed nothing: its card is the command alone.
        let open = opened(window, cx, "chat-tool-1");
        let (card, raw) = (box_of(&open, "chat-shell-card-1", "at work"), box_of(&open, "chat-raw-1", "at work"));
        assert!(inside(raw, card) && (card.3 - raw.3).abs() <= WITHIN, "the card is the command alone: {card:?}, {raw:?}");
        assert!(!open.contains_key("chat-tool-out-1"), "with no output under it: {:?}", names_with(&open, "chat-"));
    })
    .unwrap();
}
