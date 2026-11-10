//! A command that ended with a code that is not 0 says so in a few quiet words at the right of its row (`exit 101`): not red, not a line under
//! the row, and no wider than its words, so that the command is what gives way in a narrow pane. A command that went well, one that the person
//! stopped and one that has not ended say nothing (`rich::exit_words` is the rule, `tests/command_exit.rs` pins it as words).

use super::*;
use crate::chat::{Detail, How};

fn call(id: &str, title: &str, ok: bool, stopped: bool, details: Vec<Detail>) -> [Event; 2] {
    [
        Event::ToolBegan { id: id.into(), title: title.into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: id.into(), title: title.into(), ok, details, stopped },
    ]
}

/// A turn of five commands: one that went well (item 1), one that failed with its code and what it printed (2), one that the agent says went well
/// and ended with 1, as OpenCode words an `rg` that found nothing (3), one that the person stopped, with the code of the signal (4), and one that
/// went well again (5).
fn turn() -> Vec<Event> {
    let out = |text: &str| Detail::Output(text.into());
    let mut said = vec![Event::User { text: "check it".into(), queued: false, files: Vec::new() }, Event::Started];
    said.extend(call("c1", "Run ls src", true, false, vec![out("lib.rs")]));
    said.extend(call("c2", "Run cargo test --release", false, false, vec![out("test a ... FAILED"), out("test result: FAILED"), Detail::Exit(101)]));
    said.extend(call("c3", "Run rg nothing src", true, false, vec![Detail::Exit(1)]));
    said.extend(call("c4", "Run sleep 600", false, true, vec![Detail::Exit(143)]));
    said.extend(call("c5", "Run cargo check", true, false, vec![out("Finished")]));
    said.push(Event::Said { text: "Two of them did not end well.".into(), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 3 });
    said
}

#[gpui_kit::test]
fn a_command_that_ended_with_a_code_has_a_chip_at_the_right_of_its_row_and_the_others_have_none(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turn());
    for width in [860.0f32, 520.0, 360.0] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.folds.insert(1, true);
                cx.notify();
            });
            let boxes = drawn_at(window, cx, width);
            let when = format!("at {width}px");
            let chip = |ix: usize| boxes.get(&format!("chat-line-chip-{ix}-0")).copied();
            for ix in [2, 3] {
                let (row, object, chip) = (boxes[&format!("chat-tool-{ix}")], boxes[&format!("chat-line-object-{ix}")], chip(ix).unwrap_or_else(|| panic!("the command {ix} says its code {when}: {:?}", names_with(&boxes, "chat-line-"))));
                assert!(chip.0 >= object.0 + object.2 - 1.0, "the chip of {ix} stands after the words of the command {when}: object {object:?}, chip {chip:?}");
                assert!(chip.0 + chip.2 <= row.0 + row.2, "and inside the row {when}: row {row:?}, chip {chip:?}");
                assert!(chip.3 <= 24.0 && row.3 <= 30.0, "one line, and the row is no taller for it {when}: row {row:?}, chip {chip:?}");
            }
            for ix in [1, 4, 5] {
                assert!(chip(ix).is_none(), "the command {ix} did not end with a code and says none {when}");
            }
            // The row is as it was in every other way: it opens (it has what it printed), and nothing else of its failure is drawn.
            for name in ["chat-tool-fail-", "chat-tool-exit-", "chat-tool-failed-"] {
                assert!(names_with(&boxes, name).is_empty(), "{name}N is not drawn {when}");
            }
        })
        .unwrap();
    }
}

// The worst of the words and of the lines: a command of 300 letters and a code that is eleven characters wide, after a print of 5,000 lines, of
// which the engine keeps its first and its last. The row is one line, the chip is whole and inside it, and the command is what gives way.
#[gpui_kit::test]
fn a_command_of_three_hundred_letters_and_a_print_of_five_thousand_lines_keep_one_row_and_a_whole_chip(cx: &mut TestAppContext) {
    let title = format!("Run {}", "x".repeat(300));
    let mut printed: Vec<Detail> = (0..6).map(|n| Detail::Output(format!("line {n}"))).collect();
    printed.push(Detail::Left(4_984));
    printed.extend((4_990..5_000).map(|n| Detail::Output(format!("line {n}"))));
    printed.push(Detail::Exit(i32::MIN));
    let mut said = vec![Event::User { text: "check it".into(), queued: false, files: Vec::new() }, Event::Started];
    said.extend(call("c1", &title, false, false, printed));
    said.push(Event::Said { text: "It printed a lot.".into(), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 3 });
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    for width in [860.0f32, 360.0] {
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_at(window, cx, width);
            let when = format!("at {width}px");
            let (row, object, chip) = (boxes["chat-tool-1"], boxes["chat-line-object-1"], boxes["chat-line-chip-1-0"]);
            assert!(row.3 <= 30.0, "the row is one line {when}: {row:?}");
            assert!(chip.0 + chip.2 <= row.0 + row.2 && chip.0 >= row.0, "the chip is inside the row {when}: row {row:?}, chip {chip:?}");
            assert!(chip.2 >= 60.0 && chip.3 <= 24.0, "and it is whole: its words are on one line {when}: {chip:?}");
            assert!(object.0 + object.2 <= chip.0 + 1.0 && object.2 >= 40.0, "the command gives way to it, and is still seen {when}: object {object:?}, chip {chip:?}");
        })
        .unwrap();
    }
}
