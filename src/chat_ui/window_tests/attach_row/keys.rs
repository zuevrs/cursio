//! Where the keyboard is when a row of files changes under it: the person has it on the chip `More` or on the x of a thumbnail, and the pane is made wider or narrower, so that the chip goes
//! (every file has room) or the thumbnail goes (it has none). A window whose focused handle is in no frame sends every key to its root, so what is typed goes nowhere: the keyboard has to be on
//! something that is drawn, and the line to write in is where it goes when what it was on is not. Opening a picture from the list by key or by press is here as well: the list goes, the window
//! is asked for the picture and the keyboard is where it was. So is the list that the keyboard opened from the chip, when the pane is made wide and the chip goes: the list hangs from the chip
//! and goes with it. No agent runs: the Thread is told by hand and the pictures are small ones of this run's own.
use super::*;
use gpui_kit::test::TestWindowExt as _;
use std::cell::RefCell;
use std::rc::Rc;

/// The window is drawn until a plan that was made after a change of width, and what was asked for after it, have come.
pub(in crate::chat_ui::window_tests) fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        let _ = boxes(cx, handle);
        cx.run_until_parked();
    }
}

/// The keyboard comes to the stop called `name`, as Tab brings it, and the window draws.
pub(in crate::chat_ui::window_tests) fn focus_stop(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, name: &str) {
    cx.update_window(handle, |_, window, cx| {
        let stop = view.read(cx).stop_handle(name, cx);
        window.focus(&stop, cx);
        window.render_frame(cx);
        assert_eq!(crate::controls::stop_here(window).as_deref(), Some(name), "the keyboard is on {name}");
    })
    .unwrap();
}

/// Where the keyboard is, for a check and for the message of one that fails: `field` for the line to write in, the name of the stop that the last frame draws with the keyboard on it, `not drawn`
/// where it is on a handle that no frame has, `nowhere` where nothing has it.
pub(in crate::chat_ui::window_tests) fn keyboard_in(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> String {
    cx.update_window(handle, |_, window, cx| {
        if view.read(cx).focus.is_focused(window) {
            "field".to_string()
        } else if let Some(name) = crate::controls::stop_here(window) {
            name
        } else if window.focused(cx).is_some() {
            "not drawn".to_string()
        } else {
            "nowhere".to_string()
        }
    })
    .unwrap()
}

/// A letter is typed, as the system hands it to the app: the key it is on, and the text that the layout makes of it.
fn type_letter(cx: &mut TestAppContext, handle: AnyWindowHandle, letter: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(gpui_kit::Keystroke { modifiers: gpui_kit::Modifiers::none(), key: letter.to_string(), key_char: Some(letter.to_string()) }, cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn draft_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> String {
    cx.update_window(handle, |_, _, cx| view.read(cx).draft(cx)).unwrap()
}

/// Enter is a key down and a key up on what has the keyboard (GPUI takes the two for a click).
pub(in crate::chat_ui::window_tests) fn enter(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.press("enter", cx)).unwrap();
    cx.run_until_parked();
    frames(cx, handle);
}

/// Whether a complete list of a row's files is open, hung from whichever row.
fn a_list_is_open(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, _, cx| view.read(cx).attach.open.is_some()).unwrap()
}

/// Whether the keyboard is in the complete list of a row's files: on the list or on one of its lines.
fn in_the_list(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read(cx).keyboard_in_attach_list(window, cx)).unwrap()
}

/// The pictures that the Thread asked the window to show, by their files.
fn pictures_asked_for(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Rc<RefCell<Vec<PathBuf>>> {
    let asked = Rc::new(RefCell::new(Vec::<PathBuf>::new()));
    let heard = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::ViewPicture(picture) = event
                && let crate::chat_ui::picture_menu::Of::File(path) = &picture.of
            {
                heard.borrow_mut().push(path.clone());
            }
        })
        .detach()
    });
    asked
}

#[gpui_kit::test]
fn the_keyboard_on_the_chip_goes_to_the_line_when_a_wider_pane_has_room_for_every_file(cx: &mut TestAppContext) {
    let (_guard, handle, view, files) = field_with(cx, 8, 0);
    size_to(cx, handle, 380.0, 760.0);
    assert!(chip_says(&settled(cx, handle), "chat-file-more").is_some(), "the narrow pane leaves files out");
    focus_stop(cx, handle, &view, "chat-file-more");
    // The pane is made wide: the row has room for all of them and draws no chip.
    size_to(cx, handle, 980.0, 760.0);
    frames(cx, handle);
    let found = settled(cx, handle);
    assert_eq!(chip_says(&found, "chat-file-more"), None, "the wide pane has room for every file: {:?}", found.keys().filter(|name| name.contains("more")).collect::<Vec<_>>());
    assert_eq!(keyboard_in(cx, handle, &view), "field", "the keyboard was on the chip, which is not drawn any more: it is in the line to write in");
    type_letter(cx, handle, "q");
    assert_eq!(draft_of(cx, handle, &view), "q", "what is typed next is written in the line");
    assert_eq!(attached(cx, handle, &view), paths_of(&files), "every file is where it was");
}

#[gpui_kit::test]
fn the_keyboard_on_the_x_of_a_thumbnail_that_a_narrower_pane_leaves_out_goes_to_the_line_to_write_in(cx: &mut TestAppContext) {
    let (_guard, handle, view, files) = field_with(cx, 8, 0);
    size_to(cx, handle, 980.0, 760.0);
    let found = settled(cx, handle);
    assert_eq!(drawn_in_the_field(&found).len(), 8, "the wide pane draws every file");
    focus_stop(cx, handle, &view, "chat-file-7-remove");
    // The pane is made narrow: the last thumbnail is left out of the row, and the chip says it is.
    size_to(cx, handle, 380.0, 760.0);
    frames(cx, handle);
    let found = settled(cx, handle);
    assert!(!found.contains_key("chat-file-7") && chip_says(&found, "chat-file-more").is_some(), "the last file is left out and the chip counts it");
    assert_eq!(keyboard_in(cx, handle, &view), "field", "the keyboard was on the x of a file that is not drawn now: it is in the line to write in");
    type_letter(cx, handle, "q");
    assert_eq!(draft_of(cx, handle, &view), "q", "what is typed next is written in the line");
    // The file that was left out is still there, in the list that the chip opens.
    assert_eq!(attached(cx, handle, &view), paths_of(&files), "nothing was taken off");
}

#[gpui_kit::test]
fn the_keyboard_on_the_x_of_a_thumbnail_goes_to_the_line_when_the_pane_has_no_room_for_a_row(cx: &mut TestAppContext) {
    let (_guard, handle, view, _files) = field_with(cx, 8, 0);
    size_to(cx, handle, 980.0, 760.0);
    let _ = settled(cx, handle);
    focus_stop(cx, handle, &view, "chat-file-3-remove");
    // A pane under 200 points draws the card that says it has no room, and no row.
    size_to(cx, handle, 150.0, 760.0);
    frames(cx, handle);
    assert_eq!(keyboard_in(cx, handle, &view), "field", "the keyboard is on what the card draws");
    // The pane is wide again: the keyboard is in the line and what is typed is written there.
    size_to(cx, handle, 860.0, 760.0);
    frames(cx, handle);
    assert_eq!(keyboard_in(cx, handle, &view), "field");
    type_letter(cx, handle, "q");
    assert_eq!(draft_of(cx, handle, &view), "q");
}

#[gpui_kit::test]
fn enter_on_the_x_of_the_last_thumbnail_takes_that_file_off_and_the_keyboard_is_in_the_line(cx: &mut TestAppContext) {
    let (_guard, handle, view, files) = field_with(cx, 8, 0);
    size_to(cx, handle, 980.0, 760.0);
    let found = settled(cx, handle);
    assert_eq!(drawn_in_the_field(&found).len(), 8, "the wide pane draws every file");
    focus_stop(cx, handle, &view, "chat-file-7-remove");
    enter(cx, handle);
    assert_eq!(attached(cx, handle, &view), paths_of(&files[..7]), "the file of that x is off, and no other");
    assert_eq!(keyboard_in(cx, handle, &view), "field", "the x that had the keyboard went with its file: the keyboard is in the line to write in");
    type_letter(cx, handle, "q");
    assert_eq!(draft_of(cx, handle, &view), "q", "what is typed next is written in the line");
}

#[gpui_kit::test]
fn enter_on_the_line_of_a_picture_that_the_row_left_out_shows_that_picture_and_the_keyboard_is_on_the_chip_again(cx: &mut TestAppContext) {
    let (_guard, handle, view, files) = field_with(cx, 8, 0);
    size_to(cx, handle, 380.0, 760.0);
    let found = settled(cx, handle);
    let shown = drawn_in_the_field(&found).len();
    assert!(shown > 0 && shown < 8, "{shown} stand and the rest are left out");
    let asked = pictures_asked_for(cx, &view);
    focus_stop(cx, handle, &view, "chat-file-more");
    enter(cx, handle);
    assert!(settled(cx, handle).contains_key("chat-file-list-7"), "the list is open");
    // Down walks to the lines, the last of which is the last file, which the row has no room for.
    for _ in 0..8 {
        cx.simulate_keystrokes(handle, "down");
    }
    cx.run_until_parked();
    assert_eq!(keyboard_in(cx, handle, &view), "chat-file-list-7", "the last line has the keyboard");
    enter(cx, handle);
    assert_eq!(*asked.borrow(), [files[7].clone()], "the window was asked for the picture of that line, and for no other");
    assert!(!settled(cx, handle).keys().any(|name| name.starts_with("chat-file-list")), "the list is put away");
    assert_eq!(keyboard_in(cx, handle, &view), "chat-file-more", "the keyboard is back on the chip that opened the list");
    assert_eq!(attached(cx, handle, &view), paths_of(&files), "nothing was taken off");
}

#[gpui_kit::test]
fn a_press_on_the_line_of_a_picture_that_the_row_left_out_shows_it_and_leaves_the_keyboard_where_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, view, files) = field_with(cx, 8, 0);
    size_to(cx, handle, 380.0, 760.0);
    let found = settled(cx, handle);
    let asked = pictures_asked_for(cx, &view);
    // The keyboard is in the line to write in, and the pointer opens the list: a press on a chip leaves the keyboard where it was, and the list has it while it is open.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.focus.clone(), cx))).unwrap();
    frames(cx, handle);
    let (x, y) = middle(at(&found, "chat-file-more"));
    press(cx, handle, x, y, MouseButton::Left, 1);
    let list = settled(cx, handle);
    let (lx, ly) = middle(at(&list, "chat-file-list-6"));
    press(cx, handle, lx, ly, MouseButton::Left, 1);
    frames(cx, handle);
    assert_eq!(*asked.borrow(), [files[6].clone()], "the window was asked for the picture of the line that was pressed");
    assert!(!settled(cx, handle).keys().any(|name| name.starts_with("chat-file-list")), "the list is put away");
    assert_eq!(keyboard_in(cx, handle, &view), "field", "the keyboard is in the line to write in, where it was");
    type_letter(cx, handle, "q");
    assert_eq!(draft_of(cx, handle, &view), "q");
}

#[gpui_kit::test]
fn the_keyboard_on_the_chip_of_a_message_that_was_sent_goes_to_the_line_when_a_wider_pane_has_room_for_its_pictures(cx: &mut TestAppContext) {
    let files: Vec<PathBuf> = (0..10).map(|n| a_picture(&format!("sent-keys-{n}.png"))).collect();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, the_message(&files));
    size_to(cx, handle, 380.0, 760.0);
    let found = settled(cx, handle);
    assert!(chip_says(&found, "user-file-more-0").is_some(), "the narrow pane leaves some of the pictures out: {:?}", found.keys().filter(|name| name.contains("more")).collect::<Vec<_>>());
    focus_stop(cx, handle, &view, "user-file-more-0");
    size_to(cx, handle, 980.0, 760.0);
    frames(cx, handle);
    let found = settled(cx, handle);
    assert_eq!(chip_says(&found, "user-file-more-0"), None, "the wide pane has room for all ten");
    assert_eq!(keyboard_in(cx, handle, &view), "field", "the keyboard is in the line to write in");
    type_letter(cx, handle, "q");
    assert_eq!(draft_of(cx, handle, &view), "q");
}

#[gpui_kit::test]
fn the_list_that_the_keyboard_opened_goes_with_its_chip_when_a_wider_pane_has_room_for_every_file_and_the_chip_opens_it_again_in_a_narrow_one(cx: &mut TestAppContext) {
    let (_guard, handle, view, files) = field_with(cx, 8, 0);
    size_to(cx, handle, 380.0, 760.0);
    assert!(chip_says(&settled(cx, handle), "chat-file-more").is_some(), "the narrow pane leaves files out");
    focus_stop(cx, handle, &view, "chat-file-more");
    enter(cx, handle);
    let found = settled(cx, handle);
    assert!((0..8).all(|n| found.contains_key(&format!("chat-file-list-{n}"))), "Enter on the chip opens the list, with a line for each file");
    assert!(in_the_list(cx, handle, &view), "the list has the keyboard");
    // The pane is made wide: the row has room for all of them and draws no chip, and the list that hung from the chip goes with it.
    size_to(cx, handle, 980.0, 760.0);
    frames(cx, handle);
    let found = settled(cx, handle);
    assert_eq!(chip_says(&found, "chat-file-more"), None, "the wide pane has room for every file");
    assert!(!found.keys().any(|name| name.starts_with("chat-file-list")), "the list went with its chip: {:?}", found.keys().filter(|name| name.starts_with("chat-file-list")).collect::<Vec<_>>());
    assert!(!a_list_is_open(cx, handle, &view), "the list is put away, and not only out of sight");
    assert_eq!(keyboard_in(cx, handle, &view), "field", "the keyboard went from the list to the line to write in");
    type_letter(cx, handle, "q");
    assert_eq!(draft_of(cx, handle, &view), "q", "what is typed next is written in the line");
    assert_eq!(attached(cx, handle, &view), paths_of(&files), "every file is where it was");
    // The pane is narrow again: the chip is back and the list that went does not come back with it.
    size_to(cx, handle, 380.0, 760.0);
    frames(cx, handle);
    let found = settled(cx, handle);
    assert!(chip_says(&found, "chat-file-more").is_some(), "the narrow pane leaves files out again");
    assert!(!found.keys().any(|name| name.starts_with("chat-file-list")) && !a_list_is_open(cx, handle, &view), "no list comes back with the chip");
    // The chip opens the list once more, the keyboard is in it, and Escape gives the keyboard back to the chip.
    focus_stop(cx, handle, &view, "chat-file-more");
    enter(cx, handle);
    let found = settled(cx, handle);
    assert!((0..8).all(|n| found.contains_key(&format!("chat-file-list-{n}"))), "the chip opens the list again, with every file");
    assert!(in_the_list(cx, handle, &view), "the list has the keyboard");
    cx.simulate_keystrokes(handle, "escape");
    cx.run_until_parked();
    assert!(!settled(cx, handle).keys().any(|name| name.starts_with("chat-file-list")), "Escape puts the list away");
    assert_eq!(keyboard_in(cx, handle, &view), "chat-file-more", "the keyboard is on the chip that opened the list");
    assert_eq!(draft_of(cx, handle, &view), "q", "what was written is still there");
}

#[gpui_kit::test]
fn the_list_of_a_message_that_was_sent_goes_with_its_chip_when_a_wider_pane_has_room_for_its_pictures_and_the_keyboard_is_in_the_line(cx: &mut TestAppContext) {
    let files: Vec<PathBuf> = (0..10).map(|n| a_picture(&format!("sent-list-{n}.png"))).collect();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, the_message(&files));
    size_to(cx, handle, 380.0, 760.0);
    let found = settled(cx, handle);
    assert!(chip_says(&found, "user-file-more-0").is_some(), "the narrow pane leaves some of the pictures out: {:?}", found.keys().filter(|name| name.contains("more")).collect::<Vec<_>>());
    focus_stop(cx, handle, &view, "user-file-more-0");
    enter(cx, handle);
    let found = settled(cx, handle);
    assert!((0..10).all(|n| found.contains_key(&format!("user-file-list-0-{n}"))), "Enter on the chip opens the list of the message, with a line for each picture");
    assert!(in_the_list(cx, handle, &view), "the list has the keyboard");
    // The pane is made wide: all ten stand in the row, there is no chip, and the list goes with it.
    size_to(cx, handle, 980.0, 760.0);
    frames(cx, handle);
    let found = settled(cx, handle);
    assert_eq!(chip_says(&found, "user-file-more-0"), None, "the wide pane has room for all ten");
    assert!(!found.keys().any(|name| name.starts_with("user-file-list")), "the list went with its chip");
    assert!(!a_list_is_open(cx, handle, &view), "the list is put away, and not only out of sight");
    assert_eq!(keyboard_in(cx, handle, &view), "field", "the keyboard went from the list to the line to write in");
    type_letter(cx, handle, "q");
    assert_eq!(draft_of(cx, handle, &view), "q");
}
