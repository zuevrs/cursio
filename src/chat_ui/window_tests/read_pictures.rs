//! A read of a picture opens to the picture (`build227`, L3). The row of `Read shot.png` had nothing to open, and the picture that the agent saw was the one thing it
//! could not show. Now the row opens, shut at rest, to a thumbnail of the file that its title names (at most four), read from the disk only while it is open, and
//! only from inside the folder that the Thread works in: a name that climbs out of it, a link that leads out, a file that is no picture and a file that is too big
//! are each a quiet line in the place of the picture, and say nothing of the path. The rules of which file are in `chat_ui/pictures/read.rs`.

use super::*;
use crate::acp::Detail;
use crate::chat::How;
use std::path::Path;

/// A turn of the agent that read the file named in `title`, in the folder `folder`: the person's words (item 0), the read (item 1) and the answer.
fn read_of(folder: &Path, title: &str) -> Vec<Event> {
    vec![
        Event::Hello { who: "Claude".into(), cwd: folder.display().to_string(), ready: true, session: Some("s1".into()) },
        Event::User { text: "look at it".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "read".into(), title: title.into(), kind: "read".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "read".into(), title: title.into(), ok: true, details: Vec::<Detail>::new(), stopped: false },
        Event::Said { text: "That is the picture.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]
}

/// A picture of thirty pixels square, as a file.
fn picture_at(path: &Path) {
    std::fs::write(path, crate::term_images::encode_uncompressed_png(30, 30, 6, &vec![200u8; 30 * 30 * 4]).unwrap()).unwrap();
}

fn scratch(name: &str) -> std::path::PathBuf {
    crate::testkit::scratch::fresh(&format!("read-window-{name}"))
}

/// The row of the read at item 1, opened by a press on its line and settled. The middle of a long row is its path, which is a door of its own, so only a row with a short title is
/// pressed in its middle; the others are turned over as the keyboard turns them (`opened_by`).
fn opened(window: &mut Window, cx: &mut App) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    click_on(window, cx, "chat-tool-1");
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    drawn_again(window, cx)
}

/// The row of the read at item 1, turned over by the view and settled.
fn opened_by(view: &Entity<ChatView>, window: &mut Window, cx: &mut App) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    view.update(cx, |view, cx| view.toggle("tool-1", 1, cx));
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    drawn_again(window, cx)
}

#[gpui_kit::test]
fn a_read_of_a_picture_is_a_row_that_opens_to_a_thumbnail_of_it_and_draws_nothing_while_it_is_shut(cx: &mut TestAppContext) {
    let folder = scratch("opens");
    picture_at(&folder.join("shot.png"));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, read_of(&folder, "Read shot.png"));
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 860.0);
        assert!(shut.contains_key("chat-tool-1"), "the read is a row: {:?}", names_with(&shut, "chat-"));
        assert!(names_with(&shut, "chat-toolpic-").is_empty(), "shut, it draws no picture and asks nothing of the disk: {:?}", names_with(&shut, "chat-toolpic-"));
        let open = opened(window, cx);
        let thumb = open.get("chat-toolpic-1-0").copied().unwrap_or_else(|| panic!("it opens to the picture: {:?}", names_with(&open, "chat-")));
        assert!((thumb.2 - 30.0).abs() <= 1.0 && (thumb.3 - 30.0).abs() <= 1.0, "a thumbnail of the picture's own size: {thumb:?}");
        assert!(!open.contains_key("chat-toolpic-1-0-unavailable") && !open.contains_key("chat-toolpic-1-0-toobig"), "{:?}", names_with(&open, "chat-toolpic-"));
        let body = open.get("chat-tool-body-1").copied().expect("the row has its card");
        assert!(thumb.0 >= body.0 - 0.01 && thumb.0 + thumb.2 <= body.0 + body.2 + 0.01 && thumb.1 >= body.1 - 0.01, "the picture is in the card: {thumb:?} in {body:?}");
        // Pressed again it shuts, and the picture is no longer asked for.
        let again = opened(window, cx);
        assert!(names_with(&again, "chat-toolpic-").is_empty() && !again.contains_key("chat-tool-body-1"), "{:?}", names_with(&again, "chat-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_read_of_a_picture_by_its_whole_name_in_the_folder_is_drawn_too(cx: &mut TestAppContext) {
    let folder = scratch("whole");
    std::fs::create_dir_all(folder.join("docs")).unwrap();
    picture_at(&folder.join("docs/shot.png"));
    let title = format!("Read {}", folder.join("docs/shot.png").display());
    let (_guard, handle, _terminal, view) = chat_window(cx, true, read_of(&folder, &title));
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 860.0);
        let open = opened_by(&view, window, cx);
        assert!(open.contains_key("chat-toolpic-1-0"), "{:?}", names_with(&open, "chat-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_picture_bigger_than_the_thread_draws_is_a_sentence_and_not_read(cx: &mut TestAppContext) {
    let folder = scratch("big");
    let big = std::fs::File::create(folder.join("big.png")).unwrap();
    big.set_len(40 * 1024 * 1024).unwrap();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, read_of(&folder, "Read big.png"));
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 860.0);
        let open = opened(window, cx);
        assert!(open.contains_key("chat-toolpic-1-0-toobig"), "a sentence stands where the picture would: {:?}", names_with(&open, "chat-toolpic-"));
        assert!(!open.contains_key("chat-toolpic-1-0") && !open.contains_key("chat-toolpic-1-0-unavailable"), "{:?}", names_with(&open, "chat-toolpic-"));
    })
    .unwrap();
}

/// The row of a read of `title` in `folder`, opened: a quiet line stands where the picture would, and no picture is drawn.
fn refused(cx: &mut TestAppContext, folder: &Path, title: &str, why: &str) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, read_of(folder, title));
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 860.0);
        let open = opened_by(&view, window, cx);
        assert!(open.contains_key("chat-toolpic-1-0-unavailable"), "{why}: a quiet line stands where the picture would: {:?}", names_with(&open, "chat-toolpic-"));
        assert!(!open.contains_key("chat-toolpic-1-0"), "{why}: no picture is drawn");
    })
    .unwrap();
}

/// A folder of the Thread with a picture beside it, outside, and a note with the name of a picture inside.
fn with_a_picture_outside(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let parent = scratch(name);
    let folder = parent.join("work");
    std::fs::create_dir_all(folder.join("inner")).unwrap();
    picture_at(&parent.join("outside.png"));
    std::fs::write(folder.join("note.png"), "this is a note, and no picture").unwrap();
    (parent, folder)
}

#[gpui_kit::test]
fn a_name_that_climbs_out_of_the_folder_is_not_drawn(cx: &mut TestAppContext) {
    let (_parent, folder) = with_a_picture_outside("climb");
    refused(cx, &folder, "Read ../outside.png", "a relative name that climbs out");
}

#[gpui_kit::test]
fn a_whole_name_that_climbs_out_of_the_folder_is_not_drawn_either(cx: &mut TestAppContext) {
    let (_parent, folder) = with_a_picture_outside("whole-climb");
    let title = format!("Read {}", folder.join("inner/../../outside.png").display());
    refused(cx, &folder, &title, "a whole name through `..`");
}

#[gpui_kit::test]
fn a_whole_name_outside_the_folder_is_not_drawn(cx: &mut TestAppContext) {
    let (parent, folder) = with_a_picture_outside("whole-out");
    let title = format!("Read {}", parent.join("outside.png").display());
    refused(cx, &folder, &title, "a whole name outside");
}

#[gpui_kit::test]
fn a_note_with_the_name_of_a_picture_is_not_drawn(cx: &mut TestAppContext) {
    let (_parent, folder) = with_a_picture_outside("note");
    refused(cx, &folder, "Read note.png", "a note with the name of a picture");
}

#[gpui_kit::test]
fn a_picture_that_is_not_there_is_not_drawn(cx: &mut TestAppContext) {
    let (_parent, folder) = with_a_picture_outside("missing");
    refused(cx, &folder, "Read missing.png", "a file that is not there");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_link_in_the_folder_that_leads_out_of_it_is_where_it_leads(cx: &mut TestAppContext) {
    let parent = scratch("link");
    let folder = parent.join("work");
    std::fs::create_dir_all(&folder).unwrap();
    picture_at(&parent.join("outside.png"));
    std::os::unix::fs::symlink(parent.join("outside.png"), folder.join("link.png")).unwrap();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, read_of(&folder, "Read link.png"));
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 860.0);
        let open = opened(window, cx);
        assert!(open.contains_key("chat-toolpic-1-0-unavailable") && !open.contains_key("chat-toolpic-1-0"), "{:?}", names_with(&open, "chat-toolpic-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_read_of_a_file_that_is_no_picture_by_name_is_the_row_it_was(cx: &mut TestAppContext) {
    let folder = scratch("plain");
    std::fs::write(folder.join("main.rs"), "fn main() {}\n").unwrap();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, read_of(&folder, "Read main.rs"));
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 860.0);
        assert!(shut.contains_key("chat-tool-1") && names_with(&shut, "chat-toolpic-").is_empty());
        // It has printed nothing, so it has nothing to open, as before.
        click_on(window, cx, "chat-tool-1");
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        let after = drawn_again(window, cx);
        assert!(!after.contains_key("chat-tool-body-1") && names_with(&after, "chat-toolpic-").is_empty(), "{:?}", names_with(&after, "chat-"));
    })
    .unwrap();
}
