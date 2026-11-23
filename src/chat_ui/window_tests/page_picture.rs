//! The picture of a page that the agent took with its browser tools, at the end of the turn: the call keeps its thumbnail in its own row, and that
//! row is behind the one line that a turn's work becomes once the agent has said what it has to say, so the picture is shown again under the
//! answer. It is shown once, never where the row that took it is in sight, and only for a page: no other picture is moved down to the end.

use super::*;

/// A real PNG of this size, in a folder of this run's own.
fn picture_file(name: &str, width: u32, height: u32) -> PathBuf {
    let dir = crate::testkit::scratch::dir("page-picture");
    let pixels: Vec<u8> = (0..width * height).flat_map(|at| [(at % width * 255 / width) as u8, (at / width * 255 / height) as u8, 90, 255]).collect();
    let path = dir.join(name);
    std::fs::write(&path, crate::term_images::encode_uncompressed_png(width, height, 6, &pixels).unwrap()).unwrap();
    path
}

/// The address of a file as the engine writes it into the card of a tool (`![image](file:///...)`).
fn line_of(path: &Path) -> Detail {
    Detail::Output(format!("![image]({})", crate::testkit::file_address(path)))
}

/// A call of a server's tool that went well, and what it printed.
fn call(id: &str, tool: &str, details: Vec<Detail>) -> Vec<Event> {
    let title = format!("mcp__cursio__{tool}");
    vec![
        Event::ToolBegan { id: id.into(), title: title.clone(), kind: "other".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: id.into(), title, ok: true, details, stopped: false },
    ]
}

/// The turn: the question, the calls one after the other (one run of work), what the agent said at last, the end. The calls are the items from 1, the answer
/// comes after them and the footer, the end of the turn, after the answer.
fn turn(calls: Vec<Vec<Event>>) -> Vec<Event> {
    let mut said = vec![Event::User { text: "look at the page".into(), queued: false, files: Vec::new() }];
    for call in calls {
        said.extend(call);
    }
    said.push(Event::Said { text: "The page has a form.".into(), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 3 });
    said
}

#[gpui_kit::test]
fn the_last_picture_of_a_page_is_under_the_answer_where_the_row_that_took_it_is_in_a_shut_run(cx: &mut TestAppContext) {
    let first = picture_file("page-first.png", 720, 450);
    let last = picture_file("page-last.png", 400, 1000);
    let said = turn(vec![
        call("call-1", "browser_open", vec![Detail::Output("opened".into())]),
        call("call-2", "browser_screenshot", vec![line_of(&first)]),
        call("call-3", "browser_click", vec![Detail::Output("clicked".into())]),
        call("call-4", "browser_screenshot", vec![line_of(&last)]),
    ]);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        // The four calls are one line, shut: the answer came after the work and the turn is over. No row of theirs draws a picture.
        assert!(boxes.contains_key("chat-fold-1") && boxes.contains_key("chat-said-5"), "one line for the work, then the answer: {:?}", names_with(&boxes, "chat-"));
        let in_rows: Vec<String> = names_with(&boxes, "chat-toolpic-").into_iter().filter(|name| !name.starts_with("chat-toolpic-6-")).collect();
        assert!(in_rows.is_empty(), "the rows of the calls are out of sight: {in_rows:?}");
        // The picture of the page is at the end of the turn, the last of the two and only that one: 400 x 1000 is 80 by 200.
        assert!(boxes.contains_key("chat-page-picture-6"), "the end of the turn has the picture: {:?}", names_with(&boxes, "chat-"));
        assert_eq!(names_with(&boxes, "chat-toolpic-6-"), ["chat-toolpic-6-0"], "one picture, the last");
        let thumb = boxes["chat-toolpic-6-0"];
        assert!((thumb.3 - 200.0).abs() < 1.0 && (thumb.2 - 80.0).abs() < 1.0, "the last picture is the tall one: {thumb:?}");
        // It stands in the row that ends the turn, under the words of the answer.
        let (said, footer) = (boxes["chat-said-5"], boxes["chat-footer-6"]);
        assert!(thumb.1 >= said.1 + said.3 - 0.5, "under the answer: {thumb:?} under {said:?}");
        assert!(thumb.1 >= footer.1 - 0.5 && thumb.1 + thumb.3 <= footer.1 + footer.3 + 0.5, "inside the end of the turn: {thumb:?} in {footer:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_picture_is_not_shown_twice_where_the_row_that_took_it_is_in_sight(cx: &mut TestAppContext) {
    let shot = picture_file("page-alone.png", 720, 450);
    // One call and no other work with it is a row of its own, open at rest with its picture in it: the end of the turn has nothing to add.
    let said = turn(vec![call("call-1", "browser_screenshot", vec![line_of(&shot)])]);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        assert!(boxes.contains_key("chat-toolpic-1-0"), "the row of the call has the picture: {:?}", names_with(&boxes, "chat-"));
        assert!(names_with(&boxes, "chat-page-picture-").is_empty(), "and the end of the turn does not repeat it: {:?}", names_with(&boxes, "chat-"));
        assert_eq!(names_with(&boxes, "chat-toolpic-"), ["chat-toolpic-1-0"], "one picture in all");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_picture_of_the_screen_or_words_of_a_page_are_not_a_picture_of_a_page_at_the_end_of_the_turn(cx: &mut TestAppContext) {
    let screen = picture_file("screen-shot.png", 720, 450);
    let said = turn(vec![
        call("call-1", "browser_open", vec![Detail::Output("opened".into())]),
        call("call-2", "screen_screenshot", vec![line_of(&screen)]),
        call("call-3", "browser_snapshot", vec![Detail::Output("[1] a button".into())]),
    ]);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        assert!(boxes.contains_key("chat-fold-1"), "the work is one shut line: {:?}", names_with(&boxes, "chat-"));
        assert!(names_with(&boxes, "chat-page-picture-").is_empty(), "nothing of the page was pictured: {:?}", names_with(&boxes, "chat-"));
        assert!(names_with(&boxes, "chat-toolpic-").is_empty(), "and the picture of the screen stays in its shut row: {:?}", names_with(&boxes, "chat-toolpic-"));
    })
    .unwrap();
}
