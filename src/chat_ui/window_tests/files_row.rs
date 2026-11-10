//! A call that changed several files is ONE row that says how many (`Edited 3 files`, with the sum of its lines at the right) and opens to a card
//! for each file, headed with that file: it named the first file only, and the others were found by opening it. A call that changed one file is
//! the row of that file, as it was (`rich::files_words` is the rule for the words, `tests/files_row.rs` pins it).

use super::*;
use crate::chat::{Detail, How};

fn call(id: &str, title: &str, details: Vec<Detail>) -> [Event; 2] {
    [
        Event::ToolBegan { id: id.into(), title: title.into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details, stopped: false },
    ]
}

/// One call that changed three files (item 1), one that changed one (item 2) and one that changed one with a long path (item 3), in a turn that
/// has more than one call and so a fold.
fn turn() -> Vec<Event> {
    let (rem, add, same) = (|text: &str| Detail::Removed(text.into()), |text: &str| Detail::Added(text.into()), |text: &str| Detail::Same(text.into()));
    let mut said = vec![Event::User { text: "rename the helper".into(), queued: false, files: Vec::new() }, Event::Started];
    said.extend(call(
        "e1",
        "apply_patch",
        vec![
            Detail::File("src/a.rs".into()),
            rem("fn helper() {}"),
            add("fn assist() {}"),
            Detail::File("src/b.rs".into()),
            same("use crate::x;"),
            rem("helper();"),
            add("assist();"),
            add("// renamed"),
            Detail::File("src/c.rs".into()),
            rem("helper()"),
            add("assist()"),
        ],
    ));
    said.extend(call("e2", "Edit src/d.rs", vec![Detail::File("src/d.rs".into()), rem("a"), add("b")]));
    // And one file whose path is 300 letters long (item 3): the worst of the words that a row of one file has.
    let long = format!("src/{}/e.rs", "deep/".repeat(58));
    said.extend(call("e3", &format!("Edit {long}"), vec![Detail::File(long.clone()), rem("a"), add("b")]));
    said.push(Event::Said { text: "Renamed in four files.".into(), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 2 });
    said
}

#[gpui_kit::test]
fn a_call_that_changed_three_files_is_one_row_with_no_file_of_its_own_and_a_card_for_each_file_when_it_is_open(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turn());
    for width in [860.0f32, 420.0] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.folds.insert(1, true);
                cx.notify();
            });
            let boxes = drawn_at(window, cx, width);
            let when = format!("at {width}px");
            // The row of three files is not the row of the first of them: no link to a file stands in it.
            assert!(boxes.contains_key("chat-tool-1") && boxes.contains_key("chat-tool-2"), "both rows are drawn {when}: {:?}", names_with(&boxes, "chat-tool-"));
            assert!(!boxes.contains_key("chat-line-path-1"), "the row of three files names none of them {when}: {:?}", names_with(&boxes, "chat-line-"));
            assert!(boxes.contains_key("chat-line-object-1") && boxes.contains_key("chat-line-chip-1-0"), "it says how many, and the lines {when}");
            // The row of one file is what it was: its file is the link.
            assert!(boxes.contains_key("chat-line-path-2"), "the row of one file has its file {when}: {:?}", names_with(&boxes, "chat-line-"));
            for ix in [1, 2, 3] {
                assert!(boxes[&format!("chat-tool-{ix}")].3 <= 30.0, "the row {ix} is one line {when}: {:?}", boxes[&format!("chat-tool-{ix}")]);
            }
            // The path of 300 letters gives way, and the counts at the end of its row stay whole inside it.
            let (row, chip) = (boxes["chat-tool-3"], boxes["chat-line-chip-3-0"]);
            assert!(chip.0 >= row.0 && chip.0 + chip.2 <= row.0 + row.2, "the counts of the long path are inside its row {when}: row {row:?}, chip {chip:?}");
            // Open, the call has a card for each file, each headed with its own file. A call is a line until it is pressed (its cards are in what
            // it opens to), and the list is read in the frame after it was opened.
            view.update(cx, |view, cx| view.toggle("tool-1", 1, cx));
            crate::widgets::advance_clock(std::time::Duration::from_millis(600));
            let open = drawn_again(window, cx);
            assert_eq!(
                names_with(&open, "chat-hunk-head-e1-").len(),
                3,
                "a card for each of the three files {when}: {:?} in {:?}",
                names_with(&open, "chat-hunk-"),
                names_with(&open, "chat-tool-")
            );
            view.update(cx, |view, cx| view.toggle("tool-1", 1, cx));
        })
        .unwrap();
    }
}
