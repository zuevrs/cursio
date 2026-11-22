//! What the new blocks of an answer name (the sign under a table, a rule, the lines of a block of code that goes on past the pane, a call that a model printed
//! as text, the places of a search of the web) is the LAST DRAWN box of its name, and a row that has scrolled out of the list is not drawn any more: what it
//! named has to go with it, or a script presses a place where nothing is (the layout lint of a script found the sign of a table far below the window, where
//! a row that was gone had left it). `render.rs` forgets, once a frame and by their beginning, the names that only some rows make; these tests read the table
//! as a script does, after a frame and with nothing cleared by hand (`stale_file_names.rs` is the same for the files of a message).

use super::*;
use crate::chat::{Detail, How};

/// The beginnings of the names that those blocks make.
const FAMILIES: [&str; 6] = ["chat-copy-table-", "chat-copy-cells-", "chat-rule-", "chat-block-lines-", "chat-call-", "chat-web-place-"];

/// A first turn that has all of them (a search of the web with two places, and an answer with a table, a rule, a line of 600 letters and a printed call),
/// then enough turns for the list to be scrolled away from it.
fn a_long_thread_whose_first_turn_has_every_block() -> Vec<Event> {
    let first = format!(
        "A table, a rule, a long line and a call:\n\n| name | size |\n| --- | ---: |\n| one | 1 |\n\n---\n\n```rust\nlet long = \"{}\";\n```\n\n\
         < | DSML | | calls>\n< | DSML | | invoke name=\"bash\">\n< | DSML | | parameter name=\"command\" string=\"true\">ls</ | DSML | | parameter>\n\
         </ | DSML | | invoke>\n</ | DSML | | calls>\n\nThat is all.",
        "x".repeat(600)
    );
    let query = "\"rust gpui table layout\"";
    let places = serde_json::json!([{"title": "Page 0", "url": "https://example.com/docs/p0"}, {"title": "Page 1", "url": "https://example.com/docs/p1"}]);
    let mut said = vec![
        Event::User { text: "look it up".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::ToolBegan { id: "w1".into(), title: query.into(), kind: "web_search".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "w1".into(), title: query.into(), ok: true, details: vec![Detail::Output(format!("Links: {places}"))], stopped: false },
        Event::ToolBegan { id: "f1".into(), title: "Fetch https://example.com/docs".into(), kind: "fetch".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "f1".into(), title: "Fetch https://example.com/docs".into(), ok: true, details: vec![Detail::Output("<title>Docs</title>".into())], stopped: false },
        Event::Said { text: first, fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ];
    for turn in 0..14 {
        said.push(Event::User { text: format!("and then {turn}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {turn}.\n\n{}", "A paragraph of the answer, which takes room in the list.\n\n".repeat(5)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// A few frames after the list was moved, as a window draws them, and the table of names as it stands, with no `probe::forget()`.
fn after_the_move(window: &mut Window, cx: &mut App) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    for _ in 0..3 {
        window.render_frame(cx);
    }
    boxes_drawn()
}

#[gpui_kit::test]
fn what_the_blocks_of_an_answer_name_goes_with_its_row_once_the_row_has_scrolled_out_of_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_long_thread_whose_first_turn_has_every_block());
    cx.update_window(handle, |_, window, cx| {
        // A window tall enough to draw the whole of the first turn.
        window.resize(gpui_kit::size(px(860.0), px(2600.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| {
            view.folds.insert(1, true);
            cx.notify();
        });
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(0, cx)));
        let _ = after_the_move(window, cx);
        // The card of the search of the web has its motion from the first frame after the press.
        view.update(cx, |view, cx| view.toggle("tool-1", 1, cx));
        window.render_frame(cx);
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        let boxes = after_the_move(window, cx);
        for family in FAMILIES {
            assert!(!names_with(&boxes, family).is_empty(), "{family}… is drawn at the top: {:?}", names_with(&boxes, "chat-"));
        }
        // At the end, that turn is far above what is drawn: nothing that its blocks named is where it was.
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx)));
        let boxes = after_the_move(window, cx);
        assert!(!boxes.contains_key("msg-box-0"), "the first message is out of the list now: {:?}", names_with(&boxes, "msg-box-"));
        let stale: Vec<String> = FAMILIES.iter().flat_map(|family| names_with(&boxes, family)).collect();
        assert!(stale.is_empty(), "what the blocks named has gone with their row, or a script presses a place where nothing is: {stale:?}");
    })
    .unwrap();
}
