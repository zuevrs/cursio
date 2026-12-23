//! The files that go along with a message stand in ONE row, in the field that is being written, in the message that was sent and in the box that edits it: the first of them that have room, in the
//! order they went along in, and at the end of the row a chip that says how many are left out (`More 4`) and opens the complete list. The rules under the plan are `attach_row/tests.rs`; these
//! tests draw the row in a window and press what it has. No agent runs: the Thread is told by hand.
use super::media_row::TINY_PNG;
use super::message_time::{Boxes, at, boxes, middle, size_to};
use super::small_hands::press;
use super::*;
use crate::chat_ui::attach_row::{Kind, Strip, more_width};
use gpui_kit::MouseButton;

// Where the keyboard is when the row changes under it, and after a picture of the list is chosen.
pub(super) mod keys;

fn a_picture(name: &str) -> PathBuf {
    let path = a_file(name);
    std::fs::write(&path, TINY_PNG).unwrap();
    path
}

/// A file of this run's own in a folder of its own, so that two files can be of one name.
fn a_file_in(folder: &str, name: &str) -> PathBuf {
    let dir = crate::testkit::scratch::dir("chat-window").join(folder);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, name).unwrap();
    path
}

fn text_of(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn paths_of(files: &[PathBuf]) -> Vec<String> {
    files.iter().map(|file| text_of(file)).collect()
}

/// The frame as the window has it once the row has measured itself (the first frame plans from a guess, the second from the width that was drawn).
pub(super) fn settled(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    let _ = boxes(cx, handle);
    boxes(cx, handle)
}

/// The places (from 0) of the files of the field that are drawn in a frame, as `chat-file-{n}` and `chat-context-{n}` say.
fn drawn_in_the_field(found: &Boxes) -> Vec<usize> {
    let mut drawn: Vec<usize> = found
        .keys()
        .filter_map(|name| name.strip_prefix("chat-file-").or_else(|| name.strip_prefix("chat-context-")))
        .filter_map(|rest| rest.parse::<usize>().ok())
        .collect();
    drawn.sort_unstable();
    drawn.dedup();
    drawn
}

/// The box of the file at `n` in the field: a picture or a file is `chat-file-{n}`, what a mention read is `chat-context-{n}`.
fn file_box(found: &Boxes, n: usize) -> (f32, f32, f32, f32) {
    found.get(&format!("chat-file-{n}")).or_else(|| found.get(&format!("chat-context-{n}"))).copied().unwrap_or_else(|| panic!("file {n} is not drawn"))
}

/// The count that a chip says in a frame, from the name that a script knows its words by (`chat-file-more-words-more-4`); none where the chip is not drawn.
pub(super) fn chip_says(found: &Boxes, chip: &str) -> Option<usize> {
    let words = format!("{chip}-words-more-");
    found.keys().find_map(|name| name.strip_prefix(&words).and_then(|count| count.parse().ok()))
}

fn one_line(boxes: &[(f32, f32, f32, f32)]) -> bool {
    boxes.windows(2).all(|pair| ((pair[0].1 + pair[0].3) - (pair[1].1 + pair[1].3)).abs() <= 1.0)
}

/// A window whose field holds `pictures` pictures and `cards` text files among them (a file after every second picture), the first of them put in at the first place. A message carries
/// at most `MOST_FILES` files, so that is the most the field can hold: a row of more is a message that was sent (`the_message`), and a field's row is made narrow.
fn field_with(cx: &mut TestAppContext, pictures: usize, cards: usize) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>, Vec<PathBuf>) {
    assert!(pictures + cards <= crate::chat_ui::MOST_FILES, "the field keeps no more than a message carries");
    let mut files: Vec<PathBuf> = (0..pictures).map(|n| a_picture(&format!("row-{n}.png"))).collect();
    for n in 0..cards {
        files.insert((n * 2 + 1).min(files.len()), a_file(&format!("row-notes-{n}.txt")));
    }
    let (guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    size_to(cx, handle, 860.0, 760.0);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.attach(&files, cx))).unwrap();
    (guard, handle, view, files)
}

pub(super) fn attached(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Vec<String> {
    cx.update_window(handle, |_, _, cx| view.read(cx).attached()).unwrap()
}

#[gpui_kit::test]
fn the_most_pictures_in_a_narrow_field_stand_in_one_row_and_the_chip_counts_the_rest(cx: &mut TestAppContext) {
    let most = crate::chat_ui::MOST_FILES;
    let (_guard, handle, view, files) = field_with(cx, most, 0);
    size_to(cx, handle, 380.0, 760.0);
    let found = settled(cx, handle);
    let row = at(&found, "chat-file-row");
    let drawn = drawn_in_the_field(&found);
    // The files that stand are the first ones, in the order that they went along in, side by side on one line.
    assert_eq!(drawn, (0..drawn.len()).collect::<Vec<_>>(), "the first files stand: {drawn:?}");
    let places: Vec<_> = drawn.iter().map(|&n| file_box(&found, n)).collect();
    assert!(one_line(&places), "one line: {places:?}");
    // The chip says how many are left out, exactly, and stands at the end of the line, inside it.
    let hidden = most - drawn.len();
    assert!(hidden > 0 && drawn.len() > 1, "{} stand", drawn.len());
    assert_eq!(chip_says(&found, "chat-file-more"), Some(hidden), "{:?}", found.keys().filter(|name| name.contains("more")).collect::<Vec<_>>());
    let chip = at(&found, "chat-file-more");
    let last = places[places.len() - 1];
    assert!(chip.0 >= last.0 + last.2 - 0.5, "the chip is after the last file: {chip:?} {last:?}");
    assert!(chip.0 + chip.2 <= row.0 + row.2 + 1.0, "the chip is inside the row: {chip:?} {row:?}");
    assert!(chip.2 >= more_width(hidden) - 1.0, "the chip has the room that the plan kept for it: {chip:?}");
    // The files that are left out are not built, so that no frame asks the disk about them.
    for n in drawn.len()..most {
        assert!(!found.contains_key(&format!("chat-file-{n}")), "file {n} is left out and is not drawn");
    }
    // Nothing of the data changed: the same files in the same order.
    assert_eq!(attached(cx, handle, &view), paths_of(&files));
}

#[gpui_kit::test]
fn the_row_is_one_line_at_every_width_and_pictures_and_cards_share_it_in_their_order(cx: &mut TestAppContext) {
    let (_guard, handle, _view, files) = field_with(cx, 6, 2);
    let total = files.len();
    assert_eq!(total, crate::chat_ui::MOST_FILES);
    for width in [980.0, 860.0, 620.0, 520.0, 420.0, 360.0, 330.0] {
        size_to(cx, handle, width, 760.0);
        let found = settled(cx, handle);
        let row = at(&found, "chat-file-row");
        let drawn = drawn_in_the_field(&found);
        assert!(!drawn.is_empty(), "at {width}: the first file stands");
        assert_eq!(drawn, (0..drawn.len()).collect::<Vec<_>>(), "at {width}: the first files stand, in order: {drawn:?}");
        let places: Vec<_> = drawn.iter().map(|&n| file_box(&found, n)).collect();
        assert!(one_line(&places), "at {width}: one line: {places:?}");
        let hidden = total - drawn.len();
        assert_eq!(chip_says(&found, "chat-file-more"), (hidden > 0).then_some(hidden), "at {width}: the chip says what is left out");
        // Everything that stands, and the chip, is inside the row, and nothing lies over what is before it.
        let mut right = row.0;
        for (n, one) in places.iter().enumerate() {
            assert!(one.0 >= right - 0.5, "at {width}: file {n} does not lie over the one before it ({one:?}, after {right})");
            right = one.0 + one.2;
            assert!(right <= row.0 + row.2 + 1.0, "at {width}: file {n} is inside the row {row:?}: {one:?}");
        }
        if hidden > 0 {
            let chip = at(&found, "chat-file-more");
            assert!(chip.0 >= right - 0.5 && chip.0 + chip.2 <= row.0 + row.2 + 1.0, "at {width}: the chip is after the last file and inside the row: {chip:?} {row:?}");
        }
    }
}

#[gpui_kit::test]
fn a_press_on_the_chip_opens_the_complete_list_in_order_and_escape_puts_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, view, _files) = field_with(cx, 6, 2);
    size_to(cx, handle, 380.0, 760.0);
    let found = settled(cx, handle);
    let (x, y) = middle(at(&found, "chat-file-more"));
    assert!(!found.keys().any(|name| name.starts_with("chat-file-list")), "no list until it is asked for");
    press(cx, handle, x, y, MouseButton::Left, 1);
    let found = settled(cx, handle);
    let lines: Vec<(usize, f32)> = (0..8).filter_map(|n| found.get(&format!("chat-file-list-{n}")).map(|one| (n, one.1))).collect();
    assert_eq!(lines.len(), 8, "a line for each of the files, hidden or not: {:?}", found.keys().filter(|name| name.starts_with("chat-file-list")).collect::<Vec<_>>());
    assert!(lines.windows(2).all(|pair| pair[0].1 < pair[1].1), "in the order that they went along in: {lines:?}");
    assert!(found.contains_key("chat-file-list-head"), "the list says how many there are");
    // Escape puts the list away and the files stay as they were.
    cx.simulate_keystrokes(handle, "escape");
    cx.run_until_parked();
    assert!(!settled(cx, handle).keys().any(|name| name.starts_with("chat-file-list")), "Escape puts the list away");
    assert_eq!(attached(cx, handle, &view).len(), 8);
    // A press beside it does the same.
    press(cx, handle, x, y, MouseButton::Left, 1);
    assert!(settled(cx, handle).contains_key("chat-file-list-0"), "the list opens again");
    press(cx, handle, 20.0, 120.0, MouseButton::Left, 1);
    assert!(!settled(cx, handle).keys().any(|name| name.starts_with("chat-file-list")), "a press beside the list puts it away");
}

#[gpui_kit::test]
fn a_narrow_window_keeps_the_remove_button_reachable_in_the_full_list(cx: &mut TestAppContext) {
    let (_guard, handle, view, files) = field_with(cx, 8, 0);
    let width = 318.0;
    size_to(cx, handle, width, 760.0);
    let (x, y) = middle(at(&settled(cx, handle), "chat-file-more"));
    press(cx, handle, x, y, MouseButton::Left, 1);
    let (x, y) = middle(at(&settled(cx, handle), "chat-file-list-0-remove"));
    assert!(x >= 0.0 && x < width, "the pointer must be able to reach Remove");
    press(cx, handle, x, y, MouseButton::Left, 1);
    let mut wanted = paths_of(&files);
    wanted.remove(0);
    assert_eq!(attached(cx, handle, &view), wanted);
}

#[gpui_kit::test]
fn the_keyboard_opens_the_list_walks_down_it_and_takes_off_the_file_it_is_on(cx: &mut TestAppContext) {
    let (_guard, handle, view, files) = field_with(cx, 8, 0);
    size_to(cx, handle, 380.0, 760.0);
    let _ = settled(cx, handle);
    // The chip is a stop of the Tab key, and Enter on it opens the list.
    cx.update_window(handle, |_, window, cx| {
        let stop = view.read(cx).stop_handle("chat-file-more", cx);
        window.focus(&stop, cx);
        window.render_frame(cx);
        assert_eq!(crate::controls::stop_here(window).as_deref(), Some("chat-file-more"), "the keyboard is on the chip");
    })
    .unwrap();
    // Enter is a key down and a key up on the chip (GPUI takes the two for a click), so it is pressed, and not only sent down.
    cx.update_window(handle, |_, window, cx| window.press("enter", cx)).unwrap();
    cx.run_until_parked();
    let found = settled(cx, handle);
    assert!(found.contains_key("chat-file-list-0") && found.contains_key("chat-file-list-7"), "Enter on the chip opens the list");
    // The keyboard is in the list: Down walks to the lines, Delete takes the file of the line off.
    cx.simulate_keystrokes(handle, "down down");
    cx.update_window(handle, |_, window, _| assert_eq!(crate::controls::stop_here(window).as_deref(), Some("chat-file-list-1"), "the second line has the keyboard")).unwrap();
    cx.simulate_keystrokes(handle, "delete");
    cx.run_until_parked();
    let mut wanted = paths_of(&files);
    wanted.remove(1);
    assert_eq!(attached(cx, handle, &view), wanted, "the second file went and no other");
    // Escape puts the list away and gives the keyboard back to where it came from.
    cx.simulate_keystrokes(handle, "escape");
    cx.run_until_parked();
    assert!(!settled(cx, handle).keys().any(|name| name.starts_with("chat-file-list")), "Escape puts the list away");
    cx.update_window(handle, |_, window, _| assert_eq!(crate::controls::stop_here(window).as_deref(), Some("chat-file-more"), "the keyboard is on the chip again")).unwrap();
}

#[gpui_kit::test]
fn the_buttons_of_a_line_act_on_the_file_of_that_line_and_none_other(cx: &mut TestAppContext) {
    let (_guard, handle, view, files) = field_with(cx, 7, 1);
    size_to(cx, handle, 380.0, 760.0);
    let found = settled(cx, handle);
    let (x, y) = middle(at(&found, "chat-file-more"));
    press(cx, handle, x, y, MouseButton::Left, 1);
    let list = settled(cx, handle);
    let all = paths_of(&files);
    assert_eq!(all.len(), 8);
    // The line of a picture has the pencil and the x; the line of a file that is no picture has the x alone.
    assert!(list.contains_key("chat-file-list-3-mark") && list.contains_key("chat-file-list-3-remove"), "{:?}", list.keys().filter(|name| name.starts_with("chat-file-list-3")).collect::<Vec<_>>());
    assert!(list.contains_key("chat-file-list-1-remove") && !list.contains_key("chat-file-list-1-mark"), "a text file has no pencil");
    let (rx, ry) = middle(at(&list, "chat-file-list-3-remove"));
    press(cx, handle, rx, ry, MouseButton::Left, 1);
    let mut wanted = all.clone();
    wanted.remove(3);
    assert_eq!(attached(cx, handle, &view), wanted, "the x of line 3 takes off the file of line 3");
    // The list stays up and says one less.
    let list = settled(cx, handle);
    assert!(list.contains_key("chat-file-list-6") && !list.contains_key("chat-file-list-7"), "{:?}", list.keys().filter(|name| name.starts_with("chat-file-list")).collect::<Vec<_>>());
    // The pencil of a line opens the marking of that picture and puts the list away.
    let (mx, my) = middle(at(&list, "chat-file-list-2-mark"));
    press(cx, handle, mx, my, MouseButton::Left, 1);
    assert!(!settled(cx, handle).keys().any(|name| name.starts_with("chat-file-list")), "the pencil puts the list away");
    assert_eq!(attached(cx, handle, &view), wanted, "and takes off nothing");
}

fn the_message(files: &[PathBuf]) -> Vec<Event> {
    vec![
        Event::Takes { image: true },
        Event::User { text: "look at these".into(), queued: false, files: paths_of(files) },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

#[gpui_kit::test]
fn a_message_that_was_sent_has_its_pictures_in_one_row_and_its_files_in_one_row_and_a_list_that_only_looks(cx: &mut TestAppContext) {
    let mut files: Vec<PathBuf> = (0..30).map(|n| a_picture(&format!("sent-{n}.png"))).collect();
    files.extend((0..20).map(|n| a_file_in(&format!("sent-folder-{}", n % 4), &format!("sent-notes-{n}.txt"))));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, the_message(&files));
    size_to(cx, handle, 860.0, 900.0);
    let found = settled(cx, handle);
    // Its pictures are one line; the chip says how many are left out of it.
    let pictures_chip = "user-file-more-0";
    let shown: Vec<usize> = (0..30).filter(|n| found.contains_key(&format!("user-file-{n}"))).collect();
    assert_eq!(shown, (0..shown.len()).collect::<Vec<_>>(), "the first pictures stand, in order");
    assert!(shown.len() > 1 && shown.len() < 30, "{} pictures stand", shown.len());
    let tops: Vec<_> = shown.iter().map(|n| at(&found, &format!("user-file-{n}"))).collect();
    assert!(one_line(&tops), "one line: {tops:?}");
    assert_eq!(chip_says(&found, pictures_chip), Some(30 - shown.len()));
    // The files that are cards are one line over the box, and their chip says what is left out of it.
    let cards: Vec<usize> = (30..50).filter(|n| found.contains_key(&format!("user-file-{n}"))).collect();
    assert!(!cards.is_empty() && cards.len() < 20, "some cards stand and some do not: {cards:?}");
    assert_eq!(chip_says(&found, "user-card-more-0"), Some(20 - cards.len()));
    let card_places: Vec<_> = cards.iter().map(|n| at(&found, &format!("user-file-{n}"))).collect();
    assert!(one_line(&card_places), "one line: {card_places:?}");
    assert!(card_places[0].1 + card_places[0].3 <= at(&found, "msg-box-0").1 + 0.5, "the cards are above the box");
    // A press on a chip opens the list of the message, all fifty in order, with no button that changes anything: what was sent is not changed.
    let (x, y) = middle(at(&found, pictures_chip));
    press(cx, handle, x, y, MouseButton::Left, 1);
    let list = settled(cx, handle);
    let lines: Vec<(usize, f32)> = (0..50).filter_map(|n| list.get(&format!("user-file-list-0-{n}")).map(|one| (n, one.1))).collect();
    assert_eq!(lines.len(), 50, "{:?}", list.keys().filter(|name| name.starts_with("user-file-list")).count());
    assert!(lines.windows(2).all(|pair| pair[0].1 < pair[1].1), "in order");
    assert!(!list.keys().any(|name| name.starts_with("user-file-list") && (name.ends_with("-remove") || name.ends_with("-mark"))), "no button that changes what was sent");
    cx.simulate_keystrokes(handle, "escape");
    cx.run_until_parked();
    assert!(!settled(cx, handle).keys().any(|name| name.starts_with("user-file-list")), "Escape puts it away");
    let kept = cx.update_window(handle, |_, _, cx| view.read(cx).terminal.read(cx).chat().map(|log| log.items.len()).unwrap_or(0)).unwrap();
    assert!(kept >= 2, "the message is still there and nothing was sent");
}

#[gpui_kit::test]
fn files_of_one_name_in_two_folders_are_told_apart_in_the_list_and_a_name_of_its_own_is_not(cx: &mut TestAppContext) {
    let (one, two, own) = (a_file_in("docs", "chat.rs"), a_file_in("src", "chat.rs"), a_file_in("src", "own.rs"));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    size_to(cx, handle, 860.0, 760.0);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| view.attach(&[one.clone(), two.clone(), own.clone()], cx));
        let entries = view.read(cx).attach_entries(Strip { kind: Kind::Draft, ix: 0 }, cx);
        let told: Vec<(String, Option<String>)> = entries.iter().map(|entry| (entry.label.name.clone(), entry.label.folder.clone())).collect();
        assert_eq!(told, [("chat.rs".to_string(), Some("docs".to_string())), ("chat.rs".to_string(), Some("src".to_string())), ("own.rs".to_string(), None)], "{told:?}");
        assert_eq!(entries.iter().map(|entry| entry.at).collect::<Vec<_>>(), [0, 1, 2], "each line knows its place");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_row_that_a_resize_takes_in_and_out_keeps_the_files_and_their_order(cx: &mut TestAppContext) {
    let (_guard, handle, view, files) = field_with(cx, 8, 0);
    let all = paths_of(&files);
    let mut counts = Vec::new();
    for width in [980.0, 700.0, 460.0, 340.0, 460.0, 700.0, 980.0] {
        size_to(cx, handle, width, 760.0);
        let found = settled(cx, handle);
        counts.push(drawn_in_the_field(&found).len());
        assert_eq!(attached(cx, handle, &view), all, "at {width}: the files are as they were");
    }
    // The room that comes back brings the files back: the count at a width is the same going out as coming in.
    assert_eq!(counts[1], counts[5], "{counts:?}");
    assert_eq!(counts[2], counts[4], "{counts:?}");
    assert!(counts[3] <= counts[2] && counts[2] <= counts[1] && counts[1] <= counts[0], "a narrower pane never holds more: {counts:?}");
}

#[gpui_kit::test]
fn the_box_that_edits_a_message_has_the_same_row_and_its_list_takes_a_file_off_that_message(cx: &mut TestAppContext) {
    let files: Vec<PathBuf> = (0..30).map(|n| a_picture(&format!("edit-{n}.png"))).collect();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, the_message(&files));
    size_to(cx, handle, 860.0, 760.0);
    cx.update_window(handle, |_, window, cx| {
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-0");
    })
    .unwrap();
    let found = settled(cx, handle);
    let chip = Strip { kind: Kind::Edit, ix: 0 }.chip_name();
    let shown = (0..30).filter(|n| found.contains_key(&format!("msg-edit-file-0-{n}"))).count();
    assert!(shown > 0 && shown < 30, "{shown} stand in the box that edits");
    assert_eq!(chip_says(&found, &chip), Some(30 - shown));
    let (x, y) = middle(at(&found, &chip));
    press(cx, handle, x, y, MouseButton::Left, 1);
    let list = settled(cx, handle);
    assert!(list.contains_key("msg-edit-file-list-0-29"), "the list has all thirty");
    // The lines scroll in a panel of about ten: the x that is pressed is the one of a line that is in view.
    let (rx, ry) = middle(at(&list, "msg-edit-file-list-0-3-remove"));
    press(cx, handle, rx, ry, MouseButton::Left, 1);
    let left = cx.update_window(handle, |_, _, cx| view.read(cx).editing.as_ref().map(|edit| edit.files.clone())).unwrap().expect("the box is open");
    let mut wanted = paths_of(&files);
    wanted.remove(3);
    assert_eq!(left, wanted, "the x of the fourth line took off the fourth file, and the box that the list hangs from stayed open");
    // Escape puts the list away first, and the box stays.
    cx.simulate_keystrokes(handle, "escape");
    cx.run_until_parked();
    assert!(!settled(cx, handle).keys().any(|name| name.starts_with("msg-edit-file-list")), "Escape puts the list away");
    assert!(cx.update_window(handle, |_, _, cx| view.read(cx).editing.is_some()).unwrap(), "the box that edits stays open");
}
