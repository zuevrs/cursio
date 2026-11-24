//! A call of computer use as a row of its own (b3377, Cursor's `ComputerUseToolCallView`): the tools of the screen that Cursio gives an agent (`screen_click`, `screen_screenshot`...) say what the call
//! is, using the computer, and not the names of a server and a tool; where the call carries a picture its card says what the picture is (a caption) and, where the call was given a place, where
//! the pointer was. The words are `chat_tools::computer_use` and `rich::server_row` and are pinned with no window in `tests/computer_row.rs`; here is what the window draws for each of the calls, by
//! the pieces that the row names (`chat-line-name-N` and `-args-N` where it says what was done, `chat-computer-caption-N` and `chat-computer-position-N` in the card). A call of any other tool of
//! a server says its names as it did. No agent runs: the Thread is told by hand.

use super::*;

/// A real PNG of this size, in a folder of this run's own.
fn picture_file(name: &str, width: u32, height: u32) -> PathBuf {
    let dir = crate::testkit::scratch::dir("computer-row");
    let pixels: Vec<u8> = (0..width * height).flat_map(|at| [(at % width * 255 / width) as u8, (at / width * 255 / height) as u8, 90, 255]).collect();
    let path = dir.join(name);
    std::fs::write(&path, crate::term_images::encode_uncompressed_png(width, height, 6, &pixels).unwrap()).unwrap();
    path
}

/// The address of a file as the engine writes it into the card of a tool (`![image](file:///...)`).
fn line_of(path: &Path) -> Detail {
    Detail::Output(format!("![image]({})", crate::testkit::file_address(path)))
}

/// A call of a tool of Cursio's own server that went well, given `args` and printing `details`.
fn call(id: &str, tool: &str, args: &str, details: Vec<Detail>) -> Vec<Event> {
    let title = format!("mcp__cursio__{tool}");
    vec![
        Event::ToolBegan { id: id.into(), title: title.clone(), kind: "other".into(), parent: None, agent: None, args: Some(args.into()) },
        Event::ToolEnded { id: id.into(), title, ok: true, details, stopped: false },
    ]
}

fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

#[gpui_kit::test]
fn a_call_of_the_screen_tools_is_a_row_of_using_the_computer_and_its_card_has_a_caption_and_a_place_where_it_carries_a_picture(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let shot = picture_file("window.png", 720, 450);
    // Item 0 is the message. 1: a picture of a window, 3: a click that was given a place and carries a picture of what it did, 5: a click that printed words only, 7: another tool of
    // Cursio's own, that is no computer use. A line of what the agent said stands between the calls so that each is a row and none is in a fold; the turn is open.
    let mut told = vec![Event::User { text: "look at the window".into(), queued: false, files: Vec::new() }];
    told.extend(call("a", "screen_screenshot", "window: 12", vec![Detail::Output("window 12, 720x450".into()), line_of(&shot)]));
    told.push(said("One."));
    told.extend(call("b", "screen_click", "x: 412, y: 220, window: 12", vec![Detail::Output("clicked in window 12".into()), line_of(&shot)]));
    told.push(said("Two."));
    told.extend(call("c", "screen_click", "x: 5, y: 6, window: 12", vec![Detail::Output("clicked in window 12".into())]));
    told.push(said("Three."));
    told.extend(call("d", "pane_list", "limit: 3", vec![Detail::Output("pane 1".into())]));
    told.push(said("Four."));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        let has = |name: String| boxes.contains_key(&name);
        for item in [1, 3, 5] {
            assert!(has(format!("chat-line-name-{item}")) && has(format!("chat-line-args-{item}")), "the row of computer use says what was done and what it was given (item {item}): {:?}", names_with(&boxes, "chat-line-"));
            assert!(!has(format!("chat-line-server-{item}")), "and not the name of the server (item {item}): {:?}", names_with(&boxes, "chat-line-"));
        }
        assert!(has("chat-line-server-7".into()) && has("chat-line-name-7".into()), "another tool of the server says its names as it did: {:?}", names_with(&boxes, "chat-line-"));
        // What a picture is, in the card of the call that carries one, and where the pointer was where the call says.
        for item in [1, 3] {
            assert!(has(format!("chat-toolpic-{item}-0")), "the picture is in the card (item {item}): {:?}", names_with(&boxes, "chat-"));
            assert!(has(format!("chat-computer-caption-{item}")), "the picture has its caption (item {item}): {:?}", names_with(&boxes, "chat-computer-"));
        }
        assert!(has("chat-computer-position-3".into()), "the click was given a place: {:?}", names_with(&boxes, "chat-computer-"));
        assert!(!has("chat-computer-position-1".into()), "a picture of a window was given none");
        for item in [5, 7] {
            assert!(!has(format!("chat-computer-caption-{item}")) && !has(format!("chat-computer-position-{item}")), "a call with no picture has neither (item {item})");
        }
    })
    .unwrap();
}
