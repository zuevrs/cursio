//! A picture that a tool sent (what an agent's `screen_screenshot` gives back) in the card of its row: a thumbnail that is there with the
//! row open at rest, no line of text that says where the file is, one quiet line where the file is not, and a size that does not grow
//! with the picture.

use super::*;

/// The box that the first picture of the row of the tool at `ix` is drawn in, and the one that the words of its absence stand in.
fn picture_of(boxes: &Boxes, ix: usize, at: usize) -> Option<(f32, f32, f32, f32)> {
    boxes.get(&format!("chat-toolpic-{ix}-{at}")).copied()
}

/// A real PNG of this size, in a folder of this run's own.
fn picture_file(name: &str, width: u32, height: u32) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-tool-pictures-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let pixels: Vec<u8> = (0..width * height).flat_map(|at| [(at % width * 255 / width) as u8, (at / width * 255 / height) as u8, 90, 255]).collect();
    let path = dir.join(name);
    std::fs::write(&path, crate::term_images::encode_uncompressed_png(width, height, 6, &pixels).unwrap()).unwrap();
    path
}

/// The address of a file as the engine writes it into the card of a tool (`![image](file:///...)`).
fn line_of(path: &Path) -> Detail {
    Detail::Output(format!("![image](file://{})", path.display()))
}

/// A call of a server's tool that went well, in the order of the Thread, and what it printed.
fn call(id: &str, tool: &str, details: Vec<Detail>) -> Vec<Event> {
    let title = format!("mcp__cursio__{tool}");
    vec![
        Event::ToolBegan { id: id.into(), title: title.clone(), kind: "other".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: id.into(), title, ok: true, details, stopped: false },
    ]
}

/// The turn: a question, the calls with a word of the agent between them (so that each is a row of its own and not one fold), the end.
fn turn(calls: Vec<Vec<Event>>) -> Vec<Event> {
    let mut said = vec![Event::User { text: "look at the screen".into(), queued: false, files: Vec::new() }];
    for call in calls {
        said.extend(call);
        said.push(Event::Said { text: "I looked.".into(), fresh: true });
    }
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 3 });
    said
}

/// The fold that the calls of the turn are one of once the turn is over (as `tool_rows.rs` opens it): its first item is where it stands.
fn open_the_work(view: &Entity<ChatView>, cx: &mut App) {
    view.update(cx, |view, cx| {
        view.folds.insert(1, true);
        cx.notify();
    });
}

#[gpui_kit::test]
fn a_picture_a_tool_sent_is_a_thumbnail_in_its_row_which_is_open_at_rest_and_the_address_is_not_a_line_of_words(cx: &mut TestAppContext) {
    let shot = picture_file("screen.png", 720, 450);
    let said = turn(vec![
        call("call-1", "screen_screenshot", vec![Detail::Output("window 12, 720x450".into()), line_of(&shot)]),
        call("call-2", "screen_windows", vec![Detail::Output("window 12, 720x450".into())]),
        call("call-3", "screen_windows", vec![Detail::Output("window 12, 720x450".into()), Detail::Output("window 13, 400x300".into())]),
    ]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        open_the_work(&view, cx);
        let rest = drawn_at(window, cx, 900.0);
        assert!(rest.contains_key("chat-tool-1") && rest.contains_key("chat-tool-3"), "both calls are rows: {:?}", names_with(&rest, "chat-tool-"));
        // The row that has a picture is open with nobody having pressed it, and the row that has only words is shut, as every row is.
        assert!(rest.contains_key("chat-tool-body-1"), "the picture is there at rest: {:?}", names_with(&rest, "chat-"));
        assert!(!rest.contains_key("chat-tool-body-3"), "a row with only words stays shut at rest");
        let (body, thumb) = (rest["chat-tool-body-1"], picture_of(&rest, 1, 0).expect("the picture is drawn in a box of its own"));
        // A 720 x 450 picture is cut to 200 points high, and its width follows in its proportions.
        assert!((thumb.3 - 200.0).abs() < 1.0 && (thumb.2 - 320.0).abs() < 1.0, "200 high and 320 wide: {thumb:?}");
        assert!(thumb.1 >= body.1 && thumb.1 + thumb.3 <= body.1 + body.3 + 0.5, "inside the card of its row: {thumb:?} in {body:?}");
        assert!(!rest.contains_key("chat-toolpic-1-0-unavailable"), "a picture that is there has no word for its absence");

        // The card of the row of words, opened, is what this card is without its picture: the picture takes its own height, the gap that
        // keeps it from the last line of words (8) and a point or so of room, and the line that names the file takes none, since it is
        // not a line of the card.
        view.update(cx, |view, cx| {
            view.toggle("tool-3", 3, cx);
            view.toggle("tool-5", 5, cx);
        });
        drawn_again(window, cx);
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        let both = drawn_again(window, cx);
        let (with, without, two_lines) = (both["chat-tool-body-1"].3, both["chat-tool-body-3"].3, both["chat-tool-body-5"].3);
        assert!((with - without - (200.0 + 8.0 + 4.0)).abs() < 1.5, "the card with the picture is {with} high and the one with words only {without}: the difference is the picture, its gap and no line of text");
        // The gap is ABOVE the picture, between it and the last line of words: it stands under the room that the card keeps above its lines (8),
        // the one line of words (what a second line adds to a card) and the gap (8). Without the gap it stood 8 higher and touched the line.
        let (line, offset) = (two_lines - without, thumb.1 - body.1);
        assert!(line > 10.0 && line < 30.0, "a line of words is {line} high");
        assert!(offset >= 8.0 + line + 8.0 - 0.5, "the picture stands {offset} under the top of its card; the room above, one line ({line}) and a gap of 8 are {}", 8.0 + line + 8.0);

        // The person may shut it, and the picture is gone with the card once the card has gone back: a card that shuts is drawn as it
        // goes (it is seen to shut at the first frame after the press), so the motion clock is moved past that.
        view.update(cx, |view, cx| view.toggle("tool-1", 1, cx));
        drawn_again(window, cx);
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        let shut = drawn_again(window, cx);
        assert!(!shut.contains_key("chat-tool-body-1") && picture_of(&shut, 1, 0).is_none(), "shut by a press: {:?}", names_with(&shut, "chat-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_picture_that_is_gone_or_is_no_picture_is_one_quiet_line_in_its_place_and_its_address_is_not_said(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("cursio-tool-pictures-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let words = dir.join("words.png");
    std::fs::write(&words, "some words that are no picture").unwrap();
    let said = turn(vec![
        call("call-1", "screen_screenshot", vec![Detail::Output("window 12, 720x450".into()), Detail::Output("![image](file:///no/such/screenshot.png)".into())]),
        call("call-2", "screen_screenshot", vec![Detail::Output("window 12, 720x450".into()), line_of(&words)]),
        call("call-3", "screen_windows", vec![Detail::Output("window 12, 720x450".into())]),
    ]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        open_the_work(&view, cx);
        let rest = drawn_at(window, cx, 900.0);
        // The words of a picture are the row's to show, so the row is open all the same: a person who looks for the picture is told.
        for ix in [1, 3] {
            assert!(rest.contains_key(&format!("chat-tool-body-{ix}")), "the row of a picture is open at rest, whether it can be drawn or not");
            assert!(picture_of(&rest, ix, 0).is_none(), "nothing is drawn of a picture that cannot be: {:?}", names_with(&rest, "chat-toolpic-"));
        }
        assert_eq!(names_with(&rest, "chat-toolpic-"), vec!["chat-toolpic-1-0-unavailable", "chat-toolpic-3-0-unavailable"], "one quiet line for each");
        // Open for comparison, the row of words only is what these are without that line: the quiet line is all that is added, and the
        // address that named the file is not said as a line of the card.
        view.update(cx, |view, cx| view.toggle("tool-5", 5, cx));
        drawn_again(window, cx);
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        let both = drawn_again(window, cx);
        let words_only = both["chat-tool-body-5"].3;
        for (ix, name) in [(1, "chat-toolpic-1-0-unavailable"), (3, "chat-toolpic-3-0-unavailable")] {
            let (body, quiet) = (both[&format!("chat-tool-body-{ix}")].3, both[name]);
            assert!(quiet.3 > 8.0 && quiet.3 < 24.0, "{name} is one line: {quiet:?}");
            assert!((body - words_only - (quiet.3 + 8.0 + 4.0)).abs() < 1.5, "the card of {name} is {body} high and the one of words only {words_only}: the quiet line and its gap are all that is added");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thumbnail_is_never_taller_than_200_points_a_small_one_is_a_hand_and_four_are_the_most_a_row_draws(cx: &mut TestAppContext) {
    let wide = picture_file("wide-shot.png", 720, 450);
    let tall = picture_file("tall-shot.png", 400, 1000);
    let tiny = picture_file("tiny-shot.png", 1, 1);
    let many: Vec<Detail> = std::iter::repeat_with(|| line_of(&wide)).take(6).collect();
    let said = turn(vec![call("call-1", "screen_screenshot", vec![line_of(&tall), line_of(&tiny)]), call("call-2", "screen_screenshot", many)]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        open_the_work(&view, cx);
        let boxes = drawn_at(window, cx, 900.0);
        // One that is taller than it is wide is cut to the height and not to the width, and one that is smaller than a hand is a hand.
        let (tall, tiny) = (picture_of(&boxes, 1, 0).expect("the tall one is drawn"), picture_of(&boxes, 1, 1).expect("the tiny one is drawn"));
        assert!((tall.3 - 200.0).abs() < 1.0 && (tall.2 - 80.0).abs() < 1.0, "400 x 1000 is 80 by 200: {tall:?}");
        assert!(tiny.2 >= crate::controls::HIT - 0.5 && tiny.3 >= crate::controls::HIT - 0.5, "a picture of one pixel is a hand to press: {tiny:?}");
        // Six pictures are four thumbnails, each as high as the picture says and no higher than 200.
        let names = names_with(&boxes, "chat-toolpic-3-");
        assert_eq!(names, ["chat-toolpic-3-0", "chat-toolpic-3-1", "chat-toolpic-3-2", "chat-toolpic-3-3"], "four of six pictures are drawn, in the order they came: {:?}", names_with(&boxes, "chat-"));
        for name in &names {
            let thumb = boxes[name];
            assert!((thumb.3 - 200.0).abs() < 1.0 && (thumb.2 - 320.0).abs() < 1.0, "{name} is 320 by 200: {thumb:?}");
        }
        let column = boxes["chat-tool-body-3"];
        assert!(names.iter().all(|name| boxes[name].0 + boxes[name].2 <= column.0 + column.2 + 0.5), "inside the card of the row: {column:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn where_the_column_is_narrower_than_a_thumbnail_the_thumbnail_keeps_its_proportions_and_is_not_cut(cx: &mut TestAppContext) {
    let wide = picture_file("wide-narrow.png", 720, 450);
    let said = turn(vec![call("call-1", "screen_screenshot", vec![line_of(&wide)])]);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 380.0);
        let (thumb, column) = (picture_of(&boxes, 1, 0).expect("the picture is drawn"), boxes["chat-tool-body-1"]);
        assert!(thumb.2 < 320.0 - 1.0, "the column is narrower than 320, and so is the thumbnail: {thumb:?}");
        assert!(thumb.0 + thumb.2 <= column.0 + column.2 + 0.5, "it is inside its column: {thumb:?} in {column:?}");
        assert!((thumb.2 / thumb.3 - 1.6).abs() < 0.03, "and keeps the proportions of 720 x 450, so that nothing of it is cut off: {thumb:?}");
    })
    .unwrap();
}
