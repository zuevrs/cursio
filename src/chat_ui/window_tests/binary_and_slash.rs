//! What the card of a call shows when it did not print lines of text (b1812) or is no tool that ran (b1813): the bytes of a program are ONE quiet line that says how many
//! there were, and the reply of a slash command is a card of its own, titled with the command, open of itself, in the font of code, that the find reads as it reads a tool's.
//! The words of the first are `chat_tools::binary_words` (`chat_tools/binary_words_tests.rs`), the two calls of the second are `acp::tests::slash_reply`.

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

/// The first bytes of a program as a reader that does not know them makes lines of them: replacement marks among a few letters, a NUL and some controls.
fn program(lines: usize) -> Vec<Detail> {
    (0..lines).map(|n| Detail::Output(format!("\u{fffd}\u{fffd}\u{fffd}\u{fffd}\0\u{1}\u{2}__TEXT{n}\u{fffd}\u{fffd}\u{fffd}\0\0"))).collect()
}

fn inside(inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)) -> bool {
    inner.0 >= outer.0 - 0.5 && inner.1 >= outer.1 - 0.5 && inner.0 + inner.2 <= outer.0 + outer.2 + 0.5 && inner.1 + inner.3 <= outer.1 + outer.3 + 0.5
}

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

#[gpui_kit::test]
fn the_bytes_of_a_program_are_one_quiet_line_in_the_card_of_the_command(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, rest) = at_rest(cx, turn("what is in it", call("c1", "head -c 96 /bin/ls", "execute", program(6))));
    assert!(rest.contains_key("chat-tool-1") && !rest.contains_key("chat-tool-body-1"), "the row of the command is shut: {:?}", names_with(&rest, "chat-"));
    cx.update_window(handle, |_, window, cx| {
        let open = pressed(window, cx, "chat-tool-1");
        let (body, line) = (
            open.get("chat-tool-body-1").copied().unwrap_or_else(|| panic!("the card is open: {:?}", names_with(&open, "chat-"))),
            open.get("chat-binary-1").copied().unwrap_or_else(|| panic!("the card holds the line that says it was bytes: {:?}", names_with(&open, "chat-"))),
        );
        assert!(inside(line, body), "the line is inside the card: {line:?} in {body:?}");
        // Mended to the new fact (pack_thread_blocks_like_cursor_1129): the card is ONE box, whose lines are the command and the one line, with the box's room over and under them (it was a line, a gap and a well).
        assert!(body.3 <= 2.0 * well::line() + 5.0 * S2, "and it is the command and the one line, not the six lines of boxes that were printed: {body:?}");
        // A `head` only looks, so its row says what it looks at and the card keeps the command as it was worded, first; the one line stands under it.
        let raw = open.get("chat-raw-1").copied().unwrap_or_else(|| panic!("the card keeps the command that ran: {:?}", names_with(&open, "chat-")));
        assert!(inside(raw, body) && raw.1 < line.1, "the command stands over the one line: {raw:?} over {line:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_bytes_of_a_command_that_does_more_than_look_are_the_one_line_alone_in_its_card(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _rest) = at_rest(cx, turn("run it", call("c1", "./prog --dump", "execute", program(40))));
    cx.update_window(handle, |_, window, cx| {
        let open = pressed(window, cx, "chat-tool-1");
        let (body, line) = (
            open.get("chat-tool-body-1").copied().unwrap_or_else(|| panic!("the card is open: {:?}", names_with(&open, "chat-"))),
            open.get("chat-binary-1").copied().unwrap_or_else(|| panic!("the card holds the line that says it was bytes: {:?}", names_with(&open, "chat-"))),
        );
        assert!(inside(line, body) && body.3 <= 2.0 * 24.0, "the one line is all of the card, not forty lines of boxes: {body:?}");
        assert!(!open.contains_key("chat-raw-1") && !open.contains_key("chat-tool-all-1"), "no command to keep and no way to more lines: {:?}", names_with(&open, "chat-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_lines_of_a_command_that_printed_text_are_set_as_they_were(cx: &mut TestAppContext) {
    let text: Vec<Detail> = (1..=6).map(|n| Detail::Output(format!("test case {n} ... ok"))).collect();
    let (_guard, handle, _terminal, _rest) = at_rest(cx, turn("run them", call("c1", "cargo test", "execute", text)));
    cx.update_window(handle, |_, window, cx| {
        let open = pressed(window, cx, "chat-tool-1");
        let body = open.get("chat-tool-body-1").copied().unwrap_or_else(|| panic!("the card is open: {:?}", names_with(&open, "chat-")));
        assert!(!open.contains_key("chat-binary-1"), "text is not bytes: {:?}", names_with(&open, "chat-"));
        assert!(body.3 >= 6.0 * 16.0, "its six lines are in the card: {body:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_reply_of_a_slash_command_is_a_card_titled_with_the_command_that_is_open_of_itself_and_the_find_reads(cx: &mut TestAppContext) {
    let reply: Vec<Detail> = ["# Context", "* system   4,102", "* tools    11,630", "  total   15,732 of 200,000"].iter().map(|line| Detail::Output((*line).into())).collect();
    let (_guard, handle, terminal, rest) = at_rest(cx, turn("how full is it", call("s1", "/context", crate::activity::SLASH, reply)));
    let (row, body, object) = (
        rest.get("chat-tool-1").copied().unwrap_or_else(|| panic!("the reply is a row of the list: {:?}", names_with(&rest, "chat-"))),
        rest.get("chat-tool-body-1").copied().unwrap_or_else(|| panic!("it is open of itself: {:?}", names_with(&rest, "chat-"))),
        rest.get("chat-line-object-1").copied().unwrap_or_else(|| panic!("its title is the command: {:?}", names_with(&rest, "chat-"))),
    );
    assert!(row.3 <= 30.0, "the title is one line: {row:?}");
    assert!(inside(object, row), "and the command stands in it: {object:?} in {row:?}");
    assert!(body.3 >= 4.0 * 16.0, "the four lines of the reply are in the card: {body:?}");
    assert!(!rest.contains_key("chat-said-1"), "the reply is no message of the agent: {:?}", names_with(&rest, "chat-said"));
    assert!(rest.contains_key("chat-said-2"), "the words that end the turn are");
    // The find reads the title and the lines as it reads a tool's: only the reply has them.
    let items = cx.update(|cx| terminal.read(cx).chat().unwrap().items.clone());
    assert_eq!(find::matches(&items, "/context"), vec![1], "the title");
    assert_eq!(find::matches(&items, "15,732"), vec![1], "a line of the reply");
    // A press on the title shuts it.
    cx.update_window(handle, |_, window, cx| {
        let shut = pressed(window, cx, "chat-tool-1");
        assert!(shut.contains_key("chat-tool-1") && !shut.contains_key("chat-tool-body-1"), "a press shuts the card: {:?}", names_with(&shut, "chat-"));
    })
    .unwrap();
}
