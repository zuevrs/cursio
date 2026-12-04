//! The head of the page of one agent keeps the NAME of the agent whole at any width of the window. The word of how the agent stands and the menu of its accounts are beside the
//! name where the head has the room for all three, and the word goes under the name where it has not: a name is the one thing that the head never gives up (it was cut to
//! `Claud…` and `C…` by the word `Needs one step` and the chip of the account, at every width, and `update_agents_gui.sh` that pins "the name never gives way" saw it). The sentence that says what
//! to do (`Cursio cannot hear it yet`, with `Set up` beside it, b5340) is never cut either: it takes the lines it needs, and the head is as tall as its lines (it was one line cut with `…` beside the account's menu).

use super::agent_page::{pick, the_page};
use super::agents_health::{fine, told};
use super::welcome_settings::narrow;
use super::*;
use crate::agents_health::Found;
use crate::welcome::{Agent, Standing as Hooks};

/// How wide `text` is on one line at `size` in the window's own font, in points: what the box of a name is measured against (the name itself is set a little heavier, so it is never narrower).
fn width_of(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str, size: f32) -> f32 {
    cx.update_window(handle, |_, window, _| {
        let run = window.text_style().to_run(text.len());
        f32::from(window.text_system().shape_line(SharedString::from(text.to_string()), px(size), &[run], None).width) / crate::scale::factor()
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_name_in_the_head_is_whole_at_every_width_and_the_word_goes_under_it_when_it_does_not_fit_beside_it(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _home) = the_page(cx, "agent-page-head-name", &[]);
    let whole = width_of(cx, handle, "Claude Code", 13.5);
    for window_width in [1000.0, 560.0, 384.0] {
        let boxes = narrow(cx, handle, window_width, 760.0);
        let (name, word, column, head) = (boxes.at("agent-page-name"), boxes.at("agent-page-word"), boxes.at("agent-page-column"), boxes.at("agent-page-head"));
        assert!(name.w + 1.0 >= whole, "at {window_width} points the name is {} wide, its text is {whole}: it was cut ({name:?}, {word:?})", name.w);
        assert!(word.x >= name.right() - 0.5 || word.y >= name.bottom() - 0.5, "at {window_width} points the word is over the name: {name:?} {word:?}");
        assert!(word.right() <= column.right() + 0.5, "at {window_width} points the word is out of the head: {word:?} {column:?}");
        if boxes.has("select-agent-page-account") {
            let menu = boxes.at("select-agent-page-account");
            assert!(menu.x >= name.right() - 0.5 && menu.x >= word.right() - 0.5 || menu.y >= name.bottom() - 0.5, "at {window_width} points the menu of accounts is over the name: {name:?} {word:?} {menu:?}");
        }
        // The lines of the head, wherever the word went, are inside the head, which is as tall as they are.
        let last = if boxes.has("agent-page-where") { boxes.at("agent-page-where").bottom() } else { word.bottom().max(name.bottom()) };
        assert!(name.y >= head.y - 0.5 && last <= head.bottom() + 0.5, "at {window_width} points the lines are out of the head: {name:?} {word:?} {head:?} (the last line ends at {last})");
    }
}

/// The words of the head of the page that is open, as the dump reads them: the middle of its line `picked: <agent> | <words> | <button>`.
fn head_sentence(seen: &str, agent: &str) -> String {
    let start = format!("picked: {agent} | ");
    let line = seen.lines().map(str::trim).find(|line| line.starts_with(&start)).unwrap_or_else(|| panic!("the dump has no head for {agent}: {seen}"));
    line[start.len()..].split(" | ").next().unwrap_or_default().to_string()
}

/// The sentence is the one that the page says of the agent now, read from its dump: what it says is another test's, and this one asks only that it is whole where it is, with the door of the step inside the head.
#[gpui_kit::test]
fn the_sentence_of_what_to_do_is_whole_at_every_width_and_the_head_is_as_tall_as_its_lines_with_the_door_of_the_step_inside_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-head-sentence", &[]);
    // The agent is here and signed in with none of Cursio's hooks: its head says what to do, in one sentence, with the button that does it.
    let found = Agent::all()
        .iter()
        .map(|agent| (agent.id(), if agent.spec().key == "claude" { Found { hooks: Some(Hooks::Open), ..fine("/stand-in") } } else { fine("/stand-in") }))
        .collect();
    told(cx, &view, found);
    pick(cx, handle, "claude");
    let sentence = head_sentence(&said(cx, &view), "claude");
    let whole = width_of(cx, handle, &sentence, 13.5);
    for window_width in [1000.0, 860.0, 560.0, 410.0, 384.0] {
        let boxes = narrow(cx, handle, window_width, 760.0);
        let (name, word, head) = (boxes.at("agent-page-name"), boxes.at("agent-page-word"), boxes.at("agent-page-head"));
        // A box that is one line wide and one line high would cut it: it has as many lines as the sentence needs at the width it was given (a line is 17 points).
        let lines = (whole / word.w.max(1.0)).ceil();
        assert!(word.h + 0.5 >= lines * 17.0, "at {window_width} points the sentence is {whole} wide in a box {} wide and {} high: it is cut ({word:?})", word.w, word.h);
        assert!(boxes.has("agent-page-hooks-set-up"), "at {window_width} points the head has the door of its step (b5340)");
        let mut last = word.bottom().max(name.bottom());
        // The door is one of the things that wrap in the head; had the line of the frame drawn a second `Set up` it would be that one that the boxes name, far under the head.
        for kept in ["agent-page-where", "select-agent-page-account", "agent-page-hooks-set-up"] {
            if boxes.has(kept) {
                let spot = boxes.at(kept);
                assert!(spot.x >= word.right() - 0.5 || spot.y >= word.bottom() - 0.5 || spot.bottom() <= word.y + 0.5, "at {window_width} points {kept} is over the sentence: {word:?} {spot:?}");
                last = last.max(spot.bottom());
            }
        }
        assert!(name.y >= head.y - 0.5 && last <= head.bottom() + 0.5, "at {window_width} points the lines are out of the head: {name:?} {word:?} {head:?} (the last ends at {last})");
    }
}
