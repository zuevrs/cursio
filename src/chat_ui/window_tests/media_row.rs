//! The pictures of a message are ONE row of small square thumbnails (design14_media_row), in the field that is being written, in the message
//! that was sent and in the box that edits it: a picture is a thumbnail and no card, a file and what an `@` mention read stay cards, the x on
//! a thumbnail's corner takes off the picture that it stands on and none other, and the order that the attachments were put in is the order
//! that each row has. The rules under the drawing (which is a thumbnail, how a row wraps) are `tests/media_row.rs`.
use super::*;
use crate::chat_ui::media_row::{GAP, HANG, THUMB, rows_for};

/// The smallest picture there is: a 1 x 1 PNG.
const TINY_PNG: [u8; 67] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06,
    0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D,
    0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// A picture that goes along with a message, in a folder of this run's own.
fn a_picture(name: &str) -> PathBuf {
    let path = a_file(name);
    std::fs::write(&path, TINY_PNG).unwrap();
    path
}

/// What a path is as the window keeps it in a list of attachments.
fn text_of(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// A box that is drawn is as wide and as high as a thumbnail.
fn is_square(thumb: (f32, f32, f32, f32)) -> bool {
    (thumb.2 - THUMB).abs() < 0.5 && (thumb.3 - THUMB).abs() < 0.5
}

/// `inner` lies inside `outer` (a point of give for the rounding of the layout).
fn is_inside(inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)) -> bool {
    inner.0 >= outer.0 - 1.0 && inner.1 >= outer.1 - 1.0 && inner.0 + inner.2 <= outer.0 + outer.2 + 1.0 && inner.1 + inner.3 <= outer.1 + outer.3 + 1.0
}

#[gpui_kit::test]
fn a_picture_in_the_field_is_one_thumbnail_and_no_card_and_a_file_and_a_mention_stay_cards(cx: &mut TestAppContext) {
    // Both pictures are named for what is in them: a file is judged by its bytes as well as by its ending, and a PNG that is called `.jpg` goes along under its own name, a moment later.
    let (one, notes, two) = (a_picture("row-one.png"), a_file("row-notes.txt"), a_picture("row-two.png"));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| {
            view.attach(&[one.clone(), notes.clone(), two.clone()], cx);
            let snapshot = context::Snapshot { kind: context::Kind::Terminal, label: "zsh".into(), text: "$ ls\n".into() };
            assert!(view.keep_context(snapshot, cx), "the mention is among the files");
        });
        assert_eq!(view.read(cx).attached().len(), 4, "{:?}", view.read(cx).attached());
        let boxes = frames_of(window, cx);
        // The files are [picture, file, picture, mention]: the pictures are the squares of one row, in the order that they were put in, with the
        // file that stood between them not in the row.
        let (first, second) = (boxes["chat-file-0"], boxes["chat-file-2"]);
        assert!(is_square(first) && is_square(second), "a picture is a square of {THUMB}: {first:?} {second:?}");
        assert!((first.1 - second.1).abs() < 0.5, "one row: {first:?} {second:?}");
        assert!((second.0 - (first.0 + THUMB + GAP)).abs() < 0.5, "side by side with the gap between: {first:?} {second:?}");
        assert!(is_inside(first, boxes["chat-file-row"]) && is_inside(second, boxes["chat-file-row"]), "the row holds them");
        // The file is a card, wider than a thumbnail, and so is the mention; both stand under the row.
        let (card, pill) = (boxes["chat-file-1"], boxes["chat-context-3"]);
        assert!(card.2 > THUMB + 20.0 && pill.2 > THUMB + 20.0, "cards: {card:?} {pill:?}");
        assert!(card.1 >= first.1 + THUMB - 0.5 && pill.1 >= first.1 + THUMB - 0.5, "the cards are under the row: {card:?} {pill:?} {first:?}");
        // A picture has no card and so no badge; the file has the badge of what it weighs.
        let names: Vec<&String> = boxes.keys().collect();
        assert!(!boxes.contains_key("chat-file-weight-0") && !boxes.contains_key("chat-file-weight-2"), "no badge on a picture: {names:?}");
        assert!(boxes.contains_key("chat-file-weight-1"), "the file's badge: {names:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_row_of_thumbnails_wraps_at_the_width_of_the_pane_as_the_rule_says(cx: &mut TestAppContext) {
    let pictures: Vec<PathBuf> = (0..8).map(|n| a_picture(&format!("wrap-{n}.png"))).collect();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.attach(&pictures, cx));
        assert_eq!(view.read(cx).attached().len(), 8);
        for width in [860.0, 520.0, 420.0, 360.0, 330.0] {
            window.resize(gpui_kit::size(px(width), px(760.0)));
            window.bounds_changed(cx);
            let boxes = frames_of(window, cx);
            let row = boxes["chat-file-row"];
            let mut ys: Vec<i32> = (0..8).map(|n| boxes[&format!("chat-file-{n}")].1.round() as i32).collect();
            ys.dedup();
            assert_eq!(ys.len(), rows_for(8, row.2), "at {width}: a row {} wide holds its thumbnails in {ys:?}", row.2);
            for n in 0..8 {
                let thumb = boxes[&format!("chat-file-{n}")];
                assert!(is_square(thumb) && is_inside(thumb, row), "at {width}: thumbnail {n} {thumb:?} in {row:?}");
            }
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_picture_whose_file_is_gone_is_still_one_thumbnail_and_comes_off_with_its_x(cx: &mut TestAppContext) {
    let (gone, kept) = (a_picture("gone-one.png"), a_picture("gone-two.png"));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.attach(&[gone.clone(), kept.clone()], cx));
        std::fs::remove_file(&gone).unwrap();
        let boxes = frames_of(window, cx);
        assert!(is_square(boxes["chat-file-0"]) && is_square(boxes["chat-file-1"]), "both are thumbnails: {:?} {:?}", boxes["chat-file-0"], boxes["chat-file-1"]);
        click_named(window, cx, "chat-file-0-remove");
        assert_eq!(view.read(cx).attached(), [text_of(&kept)], "the one that is gone is taken off like any other");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_x_of_a_thumbnail_takes_off_that_picture_and_none_other_and_the_rest_keep_their_order(cx: &mut TestAppContext) {
    let (a, notes, b, c) = (a_picture("x-a.png"), a_file("x-notes.txt"), a_picture("x-b.png"), a_picture("x-c.png"));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.attach(&[a.clone(), notes.clone(), b.clone(), c.clone()], cx));
        let boxes = frames_of(window, cx);
        // The x's box is on the top right corner of its thumbnail and reaches past both edges, so that the middle of the picture is not in it
        // and the box stops short of the thumbnail that comes after.
        let (thumb, x, next) = (boxes["chat-file-2"], boxes["chat-file-2-remove"], boxes["chat-file-3"]);
        assert!((x.0 + x.2 - (thumb.0 + thumb.2) - HANG).abs() < 1.0 && (thumb.1 - x.1 - HANG).abs() < 1.0, "{HANG} past both edges: {x:?} on {thumb:?}");
        assert!(x.2 >= crate::controls::HIT - 0.5 && x.3 >= crate::controls::HIT - 0.5, "found in a box of the size of a hand: {x:?}");
        let middle = (thumb.0 + thumb.2 / 2.0, thumb.1 + thumb.3 / 2.0);
        assert!(!(middle.0 >= x.0 && middle.0 <= x.0 + x.2 && middle.1 >= x.1 && middle.1 <= x.1 + x.3), "the middle of the picture is not on the x: {middle:?} {x:?}");
        assert!(x.0 + x.2 <= next.0 + 0.5, "the box does not reach the next thumbnail: {x:?} {next:?}");
        // A press on the picture itself takes nothing off: it may be meant to look at it.
        click_named(window, cx, "chat-file-0");
        assert_eq!(view.read(cx).attached().len(), 4);
        // The x of the third file, which is the second picture, takes that picture off and no other.
        click_named(window, cx, "chat-file-2-remove");
        assert_eq!(view.read(cx).attached(), [text_of(&a), text_of(&notes), text_of(&c)]);
        // The one that was after it has its place, in the row and in the list.
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-file-0") && boxes.contains_key("chat-file-2") && !boxes.contains_key("chat-file-3"), "{:?}", boxes.keys().collect::<Vec<_>>());
        assert!((boxes["chat-file-2"].0 - (boxes["chat-file-0"].0 + THUMB + GAP)).abs() < 0.5, "the pictures that are left stand side by side");
        click_named(window, cx, "chat-file-0-remove");
        assert_eq!(view.read(cx).attached(), [text_of(&notes), text_of(&c)]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_x_is_a_stop_of_the_tab_key_and_enter_takes_the_picture_off(cx: &mut TestAppContext) {
    let (a, b) = (a_picture("key-a.png"), a_picture("key-b.png"));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.attach(&[a.clone(), b.clone()], cx));
        let _ = frames_of(window, cx);
        let stop = view.read(cx).stop_handle("chat-file-1-remove", cx);
        window.focus(&stop, cx);
        window.render_frame(cx);
        assert_eq!(crate::controls::stop_here(window).as_deref(), Some("chat-file-1-remove"), "the keyboard is on the x of the second thumbnail");
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(view.read(cx).attached(), [text_of(&a)], "Enter on the x took off the picture it is on");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_that_was_sent_has_its_pictures_in_a_row_at_the_top_of_its_box_and_its_files_above_the_box(cx: &mut TestAppContext) {
    let pictures: Vec<PathBuf> = (0..4).map(|n| a_picture(&format!("sent-{n}.png"))).collect();
    let notes = a_file("sent-notes.txt");
    let mut files: Vec<String> = pictures.iter().map(|path| text_of(path)).collect();
    files.push(text_of(&notes));
    let said = vec![
        Event::User { text: a_message_of_lines(8), queued: false, files },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        let card = boxes["msg-box-0"];
        let thumbs: Vec<_> = (0..4).map(|n| boxes[&format!("user-file-{n}")]).collect();
        // The row stands at the top of the box, inside its padding, one row, in order, and the words are under it.
        for (n, thumb) in thumbs.iter().enumerate() {
            assert!(is_square(*thumb) && is_inside(*thumb, card), "picture {n}: {thumb:?} in {card:?}");
            assert!((thumb.1 - (card.1 + S2)).abs() < 1.0, "at the top of the box: {thumb:?} in {card:?}");
            assert!((thumb.0 - (card.0 + S3 + n as f32 * (THUMB + GAP))).abs() < 1.0, "picture {n} in its place in the row: {thumb:?} in {card:?}");
        }
        assert!(card.3 > S2 + THUMB + S2 + PROSE * PROSE_LINE, "the words are under the row: the box is {card:?}");
        // The file is a card above the box, and the box has no card for a picture above it.
        let notes_card = boxes["user-file-4"];
        assert!(notes_card.1 + notes_card.3 <= card.1 + 0.5, "the file is above the box: {notes_card:?} {card:?}");
        assert!(!boxes.contains_key("user-file-weight-0"), "no badge for a picture");
        // A press on a picture is not a press on the box of words that it stands in: that one opens the box that edits the words.
        click_named(window, cx, "user-file-0");
        assert!(!frames_of(window, cx).contains_key("msg-edit-box-0"), "a press on a picture is no edit");
        click_named(window, cx, "msg-box-0");
        assert!(frames_of(window, cx).contains_key("msg-edit-box-0"), "a press on the words is, so the press on the picture was held back and not lost");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_that_is_a_picture_alone_has_a_box_for_it_and_no_words_in_it(cx: &mut TestAppContext) {
    let alone = a_picture("alone.png");
    let said = vec![
        Event::User { text: String::new(), queued: false, files: vec![text_of(&alone)] },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        let (card, thumb) = (boxes["msg-pictures-0"], boxes["user-file-0"]);
        assert!(is_square(thumb) && is_inside(thumb, card), "{thumb:?} in {card:?}");
        assert!((card.3 - (2.0 * S2 + THUMB)).abs() < 1.0, "the box is the row and its padding: {card:?}");
        assert!(!boxes.contains_key("msg-box-0"), "there are no words, and so no box of words to press: {:?}", boxes.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_box_that_edits_a_message_shows_its_pictures_as_thumbnails_and_the_x_takes_off_the_right_one(cx: &mut TestAppContext) {
    let (a, notes, b) = (a_picture("edit-a.png"), a_file("edit-notes.txt"), a_picture("edit-b.png"));
    let said = vec![
        Event::User { text: "look at these".into(), queued: false, files: vec![text_of(&a), text_of(&notes), text_of(&b)] },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-0");
        let boxes = frames_of(window, cx);
        let edit = boxes["msg-edit-box-0"];
        let (first, file, second) = (boxes["msg-edit-file-0-0"], boxes["msg-edit-file-0-1"], boxes["msg-edit-file-0-2"]);
        assert!(is_square(first) && is_square(second) && is_inside(first, edit) && is_inside(second, edit), "{first:?} {second:?} in {edit:?}");
        assert!(file.2 > THUMB + 20.0 && file.1 >= first.1 + THUMB - 0.5, "the file is a card under the row: {file:?}");
        assert!(boxes.contains_key("msg-edit-file-0-0-remove") && boxes.contains_key("msg-edit-file-0-2-remove"), "an x on each picture");
        // The x of the second picture takes that one off and leaves the file and the first.
        click_named(window, cx, "msg-edit-file-0-2-remove");
        let left = view.read(cx).editing.as_ref().expect("the box is open").files.clone();
        assert_eq!(left, [text_of(&a), text_of(&notes)]);
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("msg-edit-file-0-0") && boxes.contains_key("msg-edit-file-0-1") && !boxes.contains_key("msg-edit-file-0-2"));
    })
    .unwrap();
}
