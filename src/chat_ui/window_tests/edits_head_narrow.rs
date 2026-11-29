//! The head of the card of a turn's changes in a Thread pane of about 480 points (`fix429`, the look review's b1861): `6 Files Changed +9 −3` took more than the room that the head gave its
//! title, and the buttons at its right were painted over the end of the numbers and cut the `−3`.
//! MENDED to the new fact (`pack_thread_blocks_like_cursor_1129`): the card is Cursor's, whose head says only `6 Files Changed` and has `Undo all`, `Keep all` and `Review` at its right, so there are no
//! numbers to keep whole any more; what stays is the rule that fix429 was for: the buttons keep their whole words, in order, none painted over another or over the title, none past the card's edge, and where
//! the head is narrower than all of them it is the title that gives way (one line of it seen).

use super::*;
use crate::chat::{Detail, How};

/// A turn that changed six files, `+9 −3` in all: three of them took a line out and put two in, three only put a line in.
fn six_files() -> Vec<Event> {
    let mut said = vec![Event::User { text: "touch them".into(), queued: false, files: Vec::new() }];
    for file in 0..6 {
        let path = format!("src/part{file}.rs");
        let mut details = vec![Detail::File(path.clone())];
        if file < 3 {
            details.extend([Detail::Removed("old".into()), Detail::Added("new".into()), Detail::Added("newer".into())]);
        } else {
            details.push(Detail::Added("new".into()));
        }
        said.extend([
            Event::ToolBegan { id: format!("t{file}"), title: format!("Editing {path}"), kind: "edit".into(), parent: None, agent: None, args: None },
            Event::ToolEnded { id: format!("t{file}"), title: format!("Edited {path}"), ok: true, details, stopped: false },
        ]);
    }
    said.extend([Event::Said { text: "Done.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 2 }]);
    said
}

#[gpui_kit::test]
fn the_buttons_in_the_head_of_the_card_of_the_changes_keep_their_whole_width_and_it_is_the_title_that_gives_way(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, six_files());
    // The head at each width from a narrow pane to a wide one, 480 among them: what the window drew, by the names that a script knows it by.
    let mut seen: Vec<(u32, Boxes)> = Vec::new();
    for width in (360u32..=640).step_by(4) {
        cx.update_window(handle, |_, window, cx| seen.push((width, drawn_at(window, cx, width as f32)))).unwrap();
    }
    cx.update_window(handle, |_, window, cx| seen.push((860, drawn_at(window, cx, 860.0)))).unwrap();
    let at = |boxes: &Boxes| boxes.keys().find_map(|name| name.strip_prefix("chat-turn-edits-")).expect("the card of the turn").to_string();
    let wide = {
        let (_, boxes) = seen.last().expect("the wide head");
        boxes[&format!("turn-title-{}", at(boxes))]
    };
    for (width, boxes) in &seen {
        let at = at(boxes);
        let get = |name: &str| *boxes.get(&format!("{name}-{at}")).unwrap_or_else(|| panic!("{name}-{at} is drawn at {width}px: {:?}", boxes.keys().collect::<Vec<_>>()));
        let (card, title, undo, keep, review) = (get("chat-turn-edits"), get("turn-title"), get("turn-edits-revert"), get("turn-edits-keep"), get("turn-edits-open"));
        // The words of the three buttons are whole, in the order they are read, none over another, and the last is inside the card.
        for (name, button) in [("Undo all", undo), ("Keep all", keep), ("Review", review)] {
            assert!(button.2 >= 40.0, "{name} has the room of its words at {width}px: {button:?}");
        }
        assert!(undo.0 + undo.2 <= keep.0 + 0.5 && keep.0 + keep.2 <= review.0 + 0.5, "Undo all, Keep all and Review stand in that order, none over another at {width}px: {undo:?} {keep:?} {review:?}");
        assert!(review.0 + review.2 <= card.0 + card.2 + 0.5, "the last of them is inside the card at {width}px: {review:?} in {card:?}");
        // The title gives way: it ends before the buttons begin, and what is seen of it is one line, as high as it is where the head is wide.
        assert!(title.0 + title.2 <= undo.0 + 0.5, "the title ends before the buttons at {width}px: {title:?} {undo:?}");
        assert!(title.3 <= wide.3 + 0.5, "one line of the title is seen at {width}px: {title:?} against {wide:?}");
    }
}
