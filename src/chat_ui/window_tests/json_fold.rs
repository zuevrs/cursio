//! The result of a tool that is ONE JSON object or list is a tree in the card of its row (b1695, Tern 0.9.7, `json_tree.rs`): the top is open and each entry is one line, an entry that holds more
//! is a line that a press opens and shuts, and what is not such a result, or is the print of a command, is the lines that any card holds. The tree is the lines of `json_fold`, which has its own tests.

use super::*;
use crate::chat::{Detail, How};

fn call(id: &str, title: &str, kind: &str, details: Vec<Detail>) -> [Event; 2] {
    [
        Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details, stopped: false },
    ]
}

/// A turn of one call (the item 1, under the message of the person that is the item 0) and the words that end it.
fn turn(said: &str, call: [Event; 2]) -> Vec<Event> {
    let mut events = vec![Event::User { text: said.into(), queued: false, files: Vec::new() }, Event::Started];
    events.extend(call);
    events.push(Event::Said { text: "Done.".into(), fresh: true });
    events.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    events
}

fn pretty(text: &str) -> Vec<Detail> {
    text.lines().map(|line| Detail::Output(line.to_string())).collect()
}

const ANSWER: &str = "{\n  \"name\": \"main.rs\",\n  \"size\": 1204,\n  \"tags\": [\n    \"rust\",\n    \"gui\"\n  ],\n  \"owner\": {\n    \"id\": 7,\n    \"name\": \"zuev\"\n  },\n  \"ok\": true\n}";

/// A press on the row that a script knows by `name`, and the window drawn again once the move that it makes is over.
fn pressed(window: &mut Window, cx: &mut App, name: &str) -> Boxes {
    click_on(window, cx, name);
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// The window with the call, drawn until it settles at 860 points.
fn at_rest(cx: &mut TestAppContext, events: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Boxes) {
    let (guard, handle, terminal, _view) = chat_window(cx, true, events);
    let boxes = cx
        .update_window(handle, |_, window, cx| {
            drawn_at(window, cx, 860.0);
            crate::widgets::advance_clock(std::time::Duration::from_millis(600));
            drawn_at(window, cx, 860.0)
        })
        .unwrap();
    (guard, handle, terminal, boxes)
}

fn tree_names(boxes: &Boxes) -> Vec<String> {
    names_with(boxes, "chat-json-")
}

/// A tool of a server that answered with JSON: its row opens to the top of the tree, each entry one line; a press on an entry that holds more opens it under itself, one level in, and a second press shuts it.
#[gpui_kit::test]
fn the_json_a_server_tool_answered_is_a_tree_whose_entries_open_and_shut_by_a_press(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, rest) = at_rest(cx, turn("stat it", call("c1", "mcp__files__stat", "other", pretty(ANSWER))));
    assert!(rest.contains_key("chat-tool-1") && tree_names(&rest).is_empty(), "the row is shut: {:?}", names_with(&rest, "chat-"));
    cx.update_window(handle, |_, window, cx| {
        let open = pressed(window, cx, "chat-tool-1");
        let names = tree_names(&open);
        for name in ["chat-json-1-r", "chat-json-1-r-0", "chat-json-1-r-1", "chat-json-1-r-2", "chat-json-1-r-3", "chat-json-1-r-4"] {
            assert!(open.contains_key(name), "{name} is a line of the tree: {names:?}");
        }
        assert!(!open.contains_key("chat-json-1-r-2-0") && !open.contains_key("chat-json-1-r-3-0"), "the entries that hold more are shut: {names:?}");
        assert!(!open.contains_key("chat-tool-all-1"), "the tree is its own way to more: {:?}", names_with(&open, "chat-"));
        let (top, name, tags) = (open["chat-json-1-r"], open["chat-json-1-r-0"], open["chat-json-1-r-2"]);
        assert!(name.1 > top.1 && tags.1 > name.1, "one line under the other, in the order the server wrote them: {top:?} {name:?} {tags:?}");

        let opened = pressed(window, cx, "chat-json-1-r-2");
        for name in ["chat-json-1-r-2-0", "chat-json-1-r-2-1"] {
            assert!(opened.contains_key(name), "{name} is under the entry that was opened: {:?}", tree_names(&opened));
        }
        assert!(opened["chat-json-1-r-2-0"].1 > opened["chat-json-1-r-2"].1, "under it");
        assert!(opened["chat-json-1-r-3"].1 > opened["chat-json-1-r-2-1"].1, "and the entries that follow go down by them");

        let shut = pressed(window, cx, "chat-json-1-r-2");
        assert!(!shut.contains_key("chat-json-1-r-2-0"), "a second press shuts it: {:?}", tree_names(&shut));
    })
    .unwrap();
}

/// The print of a command is the lines it printed, also when they are JSON; and a result of a server that is no JSON is its lines.
#[gpui_kit::test]
fn what_is_not_the_json_of_a_server_tool_is_the_lines_that_were_printed(cx: &mut TestAppContext) {
    for (title, kind, details) in [
        ("cargo run", "execute", pretty(ANSWER)),
        ("mcp__files__stat", "other", vec![Detail::Output("the file is there and it is not very large".to_string()), Detail::Output("and that is all".to_string())]),
        ("mcp__files__stat", "other", pretty("{\n  \"name\": \"main.rs\",\n  \"size\": 1204,\n  \"tags\": [\n    \"rust\"")),
    ] {
        let (_guard, handle, _terminal, _rest) = at_rest(cx, turn("do it", call("c1", title, kind, details)));
        cx.update_window(handle, |_, window, cx| {
            let open = pressed(window, cx, "chat-tool-1");
            assert!(open.contains_key("chat-tool-body-1"), "{title}: the card is open: {:?}", names_with(&open, "chat-"));
            assert!(tree_names(&open).is_empty(), "{title}: no tree: {:?}", tree_names(&open));
        })
        .unwrap();
    }
}

/// A result that the call printed in part (a middle that was left out) cannot be one value, so it is the lines, with the way to more that any card has.
#[gpui_kit::test]
fn a_result_with_a_middle_left_out_is_not_folded(cx: &mut TestAppContext) {
    let mut details = pretty(ANSWER);
    details.insert(6, Detail::Left(3));
    let (_guard, handle, _terminal, _rest) = at_rest(cx, turn("stat it", call("c1", "mcp__files__stat", "other", details)));
    cx.update_window(handle, |_, window, cx| {
        let open = pressed(window, cx, "chat-tool-1");
        assert!(tree_names(&open).is_empty(), "{:?}", tree_names(&open));
    })
    .unwrap();
}
