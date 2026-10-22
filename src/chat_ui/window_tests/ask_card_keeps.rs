//! What the card that asks keeps besides its pictures and its rows (`pictures::CARD_KEEPS`) is what its chrome measures: the padding at top
//! and bottom, the head, the foot and the gaps between the parts. The pictures are given the room that is left of the window's, so a
//! number that is too big makes them smaller than they need to be (before this it was 152 and the card measured 10 to 16 points less).
//! The card is the one of the golden `golden_ask_pictures_one`: a quiet title over a question of one line and a note under it, one picture
//! with its words, three choices and the row for words of the user's own, and the foot with its one button.

use super::*;

/// A real PNG of this size on a disk of the test's own.
fn picture_file(name: &str, width: u32, height: u32) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-card-keeps-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let pixels: Vec<u8> = (0..width * height).flat_map(|at| [(at % width * 255 / width) as u8, (at / width * 255 / height) as u8, 90, 255]).collect();
    let path = dir.join(name);
    std::fs::write(&path, crate::term_images::encode_uncompressed_png(width, height, 6, &pixels).unwrap()).unwrap();
    path
}

/// The window of the golden `one`, with its card over the field.
fn asked_with_one_picture(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let path = picture_file("login.png", 480, 300);
    let said = vec![
        Event::User { text: "pick".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
        Event::Ask {
            id: 1,
            what: AskKind::Question,
            title: "Which login page should we ship?\n\nThe page as it is now.".into(),
            details: vec![],
            offers: vec!["The first".into(), "The second".into(), "Neither".into()],
            shape: chat::Shape {
                head: Some("Need input".into()),
                free: Some("Other\u{2026}".into()),
                kept: true,
                pictures: vec![chat::AskPicture { uri: format!("file://{}", path.display()), alt: "The login page as it is now".into(), data_uri: None }],
                ..Default::default()
            },
        },
    ];
    let (guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_sync(window, cx))).unwrap();
    (guard, handle, view)
}

#[gpui_kit::test]
fn the_card_keeps_as_much_besides_its_picture_and_its_rows_as_pictures_says_it_does(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = asked_with_one_picture(cx);
    // The picture is read and decoded off the thread that draws, so it is looked at twice, the way a person sees it come.
    cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 860.0)).unwrap();
    cx.run_until_parked();
    let boxes = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 860.0)).unwrap();
    let (card, well) = (boxes["chat-ask-1"], boxes["chat-ask-1-pictures"]);
    let (first, last) = (boxes["chat-ask-1-0"], boxes["chat-ask-1-other"]);
    let rows = last.1 + last.3 - first.1;
    // What the card is, less the box of the pictures (their well included) and the box of the rows (the gaps between them included). The
    // window tells a place to half a point, and the number is that rounded up to the point: it is never less than what was measured, and
    // never more than a point and a half above it.
    let chrome = card.3 - well.3 - rows;
    let keeps = crate::chat_ui::pictures::CARD_KEEPS;
    assert!(
        keeps >= chrome - 0.5 && keeps < chrome + 1.5,
        "the card keeps {chrome} points besides its pictures and its rows (it is {} high, the pictures' well {}, the rows {rows}) and `CARD_KEEPS` says {keeps}",
        card.3,
        well.3,
    );
    // The rows are as `pictures::kept` counts them: a row of `ROW_HEIGHT`, with two points between one and the next.
    let counted = crate::chat_ui::pictures::kept(4, 0);
    assert!((rows - counted).abs() < 0.5, "the four rows are {rows} high and `kept` counts {counted}");
}

#[gpui_kit::test]
fn the_pictures_are_given_what_the_room_has_left_so_that_the_card_fills_its_room_and_does_not_pass_it(cx: &mut TestAppContext) {
    // In a window of 700 points the card has the room of 450. The picture is given what is left of it once the chrome and the rows are
    // kept, so the card ends within a point and a half of the room: a number that is too small makes it scroll, and one that is too
    // big (it was 152) leaves 16 points of the room unused, which the picture could have had.
    let (_guard, handle, _view) = asked_with_one_picture(cx);
    cx.update_window(handle, |_, window, cx| drawn_at_height(window, cx, 1100.0, 700.0)).unwrap();
    cx.run_until_parked();
    let boxes = cx.update_window(handle, |_, window, cx| drawn_at_height(window, cx, 1100.0, 700.0)).unwrap();
    let card = boxes["chat-ask-1"];
    let room = ask_card::room_of(700.0);
    assert!(card.3 <= room + 0.5, "the card is {} high and its room is {room}: it must not be taller", card.3);
    assert!(card.3 > room - 1.5, "the card is {} high and its room is {room}: the picture could have had more of it", card.3);
}

/// `drawn_at` for a window of this height too.
fn drawn_at_height(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}
