//! What a script's `ctl user-file-0` presses is the LAST DRAWN box of that name, and a row that has scrolled out of the list is not drawn any more:
//! what it named has to go with it, or the script presses a place where nothing is (b41; `-weight-` did the same until `fix33_element_chip_once`).
//! `render.rs` forgets, once a frame and by their beginning, the names that only some rows make; the pictures and files of a message that was sent
//! (`user-file-N`, `user-file-row-N`) were not among them. `frames_of` clears every name between its frames, which is what hides this, so these
//! tests read the table as a script does: after a frame, with nothing cleared by hand.
use super::*;

/// The smallest picture there is: a 1 x 1 PNG (the bytes `media_row.rs` keeps for its own tests).
const TINY_PNG: [u8; 67] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06,
    0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D,
    0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// A picture that goes along with a message, in a folder of this run's own.
fn a_stale_picture(name: &str) -> String {
    let path = a_file(name);
    std::fs::write(&path, TINY_PNG).unwrap();
    path.to_string_lossy().into_owned()
}

/// A conversation whose first message went along with `files`, and that is long enough for the list to be scrolled away from it.
fn a_long_thread_whose_first_message_has(files: Vec<String>) -> Vec<Event> {
    let mut said = vec![Event::User { text: "look at these".into(), queued: false, files }];
    for turn in 0..10 {
        said.push(Event::Said { text: format!("Answer {turn}.\n\n{}", "A paragraph of the answer, which takes room in the list.\n\n".repeat(5)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
        said.push(Event::User { text: format!("and then {turn}"), queued: false, files: Vec::new() });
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
fn the_pictures_and_files_of_a_message_that_has_scrolled_out_of_the_list_are_not_where_they_were(cx: &mut TestAppContext) {
    let (picture, notes) = (a_stale_picture("stale-one.png"), a_file("stale-notes.txt").to_string_lossy().into_owned());
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_long_thread_whose_first_message_has(vec![picture, notes]));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(500.0)));
        window.bounds_changed(cx);
        // At the top, the first message is drawn with its picture (a thumbnail in the row of pictures) and its file (a card).
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(0, cx)));
        let boxes = after_the_move(window, cx);
        assert!(
            boxes.contains_key("msg-box-0") && boxes.contains_key("user-file-0") && boxes.contains_key("user-file-1") && boxes.contains_key("user-file-row-0"),
            "the first message is drawn with what went along: {:?}",
            names_with(&boxes, "user-")
        );
        // At the end, that row is far above what is drawn: nothing that it named is where it was.
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx)));
        let boxes = after_the_move(window, cx);
        assert!(!boxes.contains_key("msg-box-0"), "the first message is out of the list now: {:?}", names_with(&boxes, "msg-box-"));
        assert!(
            !boxes.contains_key("user-file-0") && !boxes.contains_key("user-file-1") && !boxes.contains_key("user-file-row-0"),
            "what it named has gone with it, or `ctl user-file-0` presses a place where nothing is: {:?}",
            names_with(&boxes, "user-")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_chips_of_the_box_that_edits_a_message_are_not_where_they_were_once_its_row_has_scrolled_out_of_the_list(cx: &mut TestAppContext) {
    // `msg-edit-file-N-M` begins as `msg-` does, which `render.rs` forgets: this pins that it stays so (b41 named it among the names that are not).
    let (picture, notes) = (a_stale_picture("stale-edit.png"), a_file("stale-edit-notes.txt").to_string_lossy().into_owned());
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_long_thread_whose_first_message_has(vec![picture, notes]));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(500.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(0, cx)));
        let _ = after_the_move(window, cx);
        click_named(window, cx, "msg-box-0");
        let boxes = after_the_move(window, cx);
        assert!(
            boxes.contains_key("msg-edit-box-0") && boxes.contains_key("msg-edit-file-0-0") && boxes.contains_key("msg-edit-file-0-1"),
            "the box that edits the first message has its chips: {:?}",
            names_with(&boxes, "msg-edit-")
        );
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx)));
        let boxes = after_the_move(window, cx);
        assert!(
            !boxes.contains_key("msg-edit-box-0") && !boxes.contains_key("msg-edit-file-0-0") && !boxes.contains_key("msg-edit-file-0-1"),
            "the chips of the box went with its row: {:?}",
            names_with(&boxes, "msg-edit-")
        );
    })
    .unwrap();
}
