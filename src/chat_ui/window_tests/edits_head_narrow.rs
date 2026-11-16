//! The head of the card of a turn's changes in a Thread pane of about 480 points (`fix429`, the look review's b1861): `6 Files Changed +9 −3` took more than the room that the head gave its
//! title, and the buttons at its right, which stand beside the title down to a card of 392 points, were painted over the end of the numbers and cut the `−3`. The numbers keep their whole width
//! now and it is the title that gives way (`6 Files`, one line of it seen); where even that is not enough the buttons go under the title, as they did.
//! MENDED to the new fact (`build315`): Undo all and Keep all are in the foot of the card now and the head holds the title, the numbers and Review only, so in this range the
//! title no longer gives way: it is as wide at 360 points as at 860, and the numbers still keep their whole width.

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
fn the_numbers_in_the_head_of_the_card_of_the_changes_keep_their_whole_width_and_so_does_the_title(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, six_files());
    // The head at each width from a narrow pane to a wide one, 480 among them: what the window drew, by the names that a script knows it by.
    let mut seen: Vec<(u32, Boxes)> = Vec::new();
    for width in (360u32..=640).step_by(4) {
        cx.update_window(handle, |_, window, cx| seen.push((width, drawn_at(window, cx, width as f32)))).unwrap();
    }
    cx.update_window(handle, |_, window, cx| seen.push((860, drawn_at(window, cx, 860.0)))).unwrap();
    let at = |boxes: &Boxes| boxes.keys().find_map(|name| name.strip_prefix("chat-turn-edits-")).expect("the card of the turn").to_string();
    // The numbers are whole at every width: the block of the title holds them, and where Review is on their line it begins after them.
    for (width, boxes) in &seen {
        let at = at(boxes);
        let get = |name: &str| *boxes.get(&format!("{name}-{at}")).unwrap_or_else(|| panic!("{name}-{at} is drawn at {width}px: {:?}", boxes.keys().collect::<Vec<_>>()));
        let (block, counts, review) = (get("turn-changes"), get("turn-counts"), get("turn-edits-open"));
        assert!(counts.2 >= 20.0, "the numbers have a box at {width}px: {counts:?}");
        assert!(counts.0 + counts.2 <= block.0 + block.2 + 0.5, "the numbers end inside the title's block at {width}px: {counts:?} in {block:?}");
        let one_line = counts.1 < review.1 + review.3 && review.1 < counts.1 + counts.3;
        assert!(!one_line || counts.0 + counts.2 <= review.0 + 0.5, "Review is over the end of the numbers at {width}px: numbers {counts:?}, Review {review:?}");
    }
    // The title is one line before the numbers, and it is whole from 360 points: it was the part that gave way when the three buttons stood in the head with it.
    let wide = {
        let (_, boxes) = seen.last().expect("the wide head");
        boxes[&format!("turn-title-{}", at(boxes))]
    };
    let mut shortest = wide.2;
    for (width, boxes) in &seen {
        let at = at(boxes);
        let (title, counts) = (boxes[&format!("turn-title-{at}")], boxes[&format!("turn-counts-{at}")]);
        assert!(title.3 <= 26.0, "the title is one line high at {width}px: {title:?}");
        assert!(title.0 + title.2 <= counts.0 + 0.5, "the title ends before the numbers at {width}px: {title:?} {counts:?}");
        shortest = shortest.min(title.2);
    }
    assert!(shortest >= wide.2 - 0.5, "the title is whole at every width from 360 to 640 points: the widest it is {}, the narrowest {shortest}", wide.2);
}
