//! A long paste into the Thread's field is ONE chip over it (build15_paste_chip), and not a page of words in it: the words are the file that
//! goes along with the message, the field keeps what the person wrote, a press on the chip puts the words back at the caret, the x takes it
//! away for good, and Shift and Command and V is the paste that is never a chip. The rules under it (the threshold, the names, the file, the
//! 20 MB) are `paste_chip/tests.rs`.
//!
//! What a card says is read by the names of its parts as `chip_kind_once.rs` says: `chat-file-name-N-WORDS` is the name, `chat-file-about-N-WORDS`
//! the line under it, `chat-file-N` the whole chip; a sent message has `user-file-` and the box that edits one `msg-edit-file-`.
use super::*;
use crate::chat::Input;
use crate::chat_ui::paste_chip::{hint, tip_in_field};
use crate::testkit::chords;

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

/// A text of `lines` lines of fifty characters each, the word `tag` first on each so that two texts are two.
fn words(tag: &str, lines: usize) -> String {
    (1..=lines).map(|n| format!("{tag} line {n:04}: the quick brown fox jumps over it\n")).collect()
}

/// The words as the name of a part writes them.
fn slug(words: &str) -> String {
    crate::probe::slug(words, || "card".to_string())
}

/// What the field has among its files, by the names of the files: the paste is a chip, and a chip is told by the file that it stands for.
fn kept_names(view: &Entity<ChatView>, cx: &App) -> Vec<String> {
    view.read(cx).files.iter().map(|file| Path::new(&file.path).file_name().unwrap().to_string_lossy().into_owned()).collect()
}

/// The keyboard is in the field, `text` is on the clipboard and the system's paste (Command and V on a Mac) is pressed.
fn paste(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, text: &str) {
    view.update(cx, |view, cx| window.focus(&view.focus, cx));
    cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
    window.press(&chords::secondary("v"), cx);
}

/// The names of what is drawn that begin with `prefix`, without it.
fn under(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>, prefix: &str) -> Vec<String> {
    boxes.keys().filter(|name| name.starts_with(prefix)).map(|name| name[prefix.len()..].to_string()).collect()
}

/// The middle of the x that the kit puts on the corner of a card: a disc of 20 points on the top right, over the 6 that the card is let out by.
fn x_of(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>, name: &str) -> (f32, f32) {
    let chip = boxes[name];
    (chip.0 + chip.2 - 10.0, chip.1 + 10.0)
}

/// The pointer moves to `at`, as a hand does before it presses what is shown only then (the x of a card).
fn move_to(window: &mut Window, cx: &mut App, at: (f32, f32)) {
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(at.0), px(at.1)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
        cx,
    );
}

/// A press and a let-go at `at`.
fn press_at(window: &mut Window, cx: &mut App, at: (f32, f32)) {
    let position = gpui_kit::point(px(at.0), px(at.1));
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }),
        cx,
    );
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
        cx,
    );
    window.render_frame(cx);
}

/// Time goes by on both clocks that the window is told the time by, so that what eases has come to rest: the executor's, which its timers live by,
/// and the motion clock, which `widgets::eased` reads and which in a window test is the wall clock (`widgets::moves()` is true) until it is moved.
/// A box that is read while the card of the field is still gliding to the height that its chips give it (`field_row::GLIDE`, 150 ms) is where the
/// card was, not where it will stand: under load the frames of a test are far enough apart for the card to move a good way between two of them.
fn settle_clocks(cx: &mut TestAppContext) {
    let step = std::time::Duration::from_millis(400);
    cx.executor().advance_clock(step);
    crate::widgets::advance_clock(step);
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_long_paste_is_one_chip_over_the_field_and_the_field_keeps_what_it_had(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let text = words("alpha", 312);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("what is this", window, cx)));
        paste(window, cx, &view, &text);
        let field = view.read(cx);
        assert_eq!(field.draft(cx), "what is this", "nothing of the paste is in the field");
        assert_eq!(field.files.len(), 1, "one chip");
        let (path, size, lines) = (field.files[0].path.clone(), field.files[0].size, field.files[0].lines);
        assert!(crate::os_paths::with_slashes(&path).contains("cursio-context/paste-") && path.ends_with(".txt"), "{path}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "the file is the words, all of them");
        assert_eq!((size, lines), (text.len() as u64, Some(312)));
        assert!(said_so().is_empty(), "nothing is said to the agent until Send is pressed: {:?}", said_so());
        // It is a chip like the others', by the same names, with its name and under it what is known: the lines, then the size, and no badge.
        let drawn = frames_of(window, cx);
        assert!(drawn.contains_key("chat-file-0"), "{:?}", drawn.keys().collect::<Vec<_>>());
        assert_eq!(under(&drawn, "chat-file-name-0-"), [slug("Pasted text")]);
        assert_eq!(under(&drawn, "chat-file-about-0-"), [slug(&format!("312 lines \u{b7} {}", crate::figures::size_words(text.len() as u64)))]);
        assert!(!drawn.contains_key("chat-file-weight-0"), "the lines are said once, under the name");
        assert!(!drawn.contains_key("chat-context-0"), "a paste is a file chip, as the others are named");
        // The chip's first lines are what it says when it is rested on, and the hint is under them.
        let tip = tip_in_field(&path);
        assert!(tip.starts_with("alpha line 0001: the quick brown fox jumps over it\nalpha line 0002") && tip.ends_with(&hint()), "{tip}");
        assert!(tip.contains("\u{2026}") && !tip.contains("line 0009"), "eight lines and an ellipsis: {tip}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_paste_of_a_thousand_characters_is_text_and_one_more_makes_the_chip(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let thousand = "a".repeat(1_000);
        paste(window, cx, &view, &thousand);
        assert_eq!(view.read(cx).draft(cx), thousand, "a thousand characters are words in the field");
        assert!(view.read(cx).files.is_empty());
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("", window, cx)));
        // 600 letters of three bytes each are 1,800 bytes and 600 characters: text.
        let wide = "\u{3042}".repeat(600);
        paste(window, cx, &view, &wide);
        assert_eq!(view.read(cx).draft(cx), wide, "bytes are not characters");
        assert!(view.read(cx).files.is_empty());
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("", window, cx)));
        paste(window, cx, &view, &"b".repeat(1_001));
        assert_eq!(view.read(cx).draft(cx), "", "a thousand and one is a chip, and the field stays empty");
        assert_eq!(view.read(cx).files.len(), 1);
    })
    .unwrap();
}

#[gpui_kit::test]
fn command_shift_v_pastes_the_words_as_they_are_and_the_next_command_v_is_a_chip_again(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let text = words("gamma", 40);
    cx.update_window(handle, |_, window, cx| {
        // The window's own keys, as the app binds them: the one under test is among them.
        crate::app::bind_keys(cx);
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        // The paste as text is one chord that the field binds the same on every system (`field_keys` in `app.rs`), so it is not the system's secondary
        // and stays what the app binds; the plain paste after it is the system's.
        window.press("cmd-shift-v", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).draft(cx), text, "all of it is in the field, as text");
        assert!(view.read(cx).files.is_empty(), "and no chip");
        // The key that asked for text asked once: the next paste is the plain one.
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("", window, cx)));
        window.press(&chords::secondary("v"), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).draft(cx), "", "Command and V folds it again");
        assert_eq!(view.read(cx).files.len(), 1);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_key_for_text_leaves_nothing_behind_where_no_field_of_the_thread_took_the_paste(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let text = words("delta", 40);
    cx.update_window(handle, |_, window, cx| {
        crate::app::bind_keys(cx);
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        // The keyboard is in no field of the Thread (an answer of the ask dock is the kit's own field, and takes the paste for itself): the key
        // asked for a paste as text and nobody here took it.
        window.blur(cx);
        view.update(cx, |view, cx| view.paste_as_text(window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert!(!crate::chat_ui::paste_chip::taken_as_text(), "the key asked for one paste and it is over: nothing waits for the next");
        assert!(view.read(cx).files.is_empty() && view.read(cx).draft(cx).is_empty(), "no field took it");
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        window.press(&chords::secondary("v"), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).files.len(), 1, "the next Command and V in the field is the chip's, not the text's");
        assert_eq!(view.read(cx).draft(cx), "");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_on_the_chip_puts_the_text_back_at_the_caret_byte_for_byte_and_takes_the_chip_away(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    // Both kinds of line end, a character of four bytes, and the last newline: what comes back is what went in.
    let text = format!("{}first\r\nsecond \u{1f600}\n\nlast\n", words("delta", 30));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| {
                input.set_value("beforeafter", window, cx);
                input.set_cursor_position(Position::new(0, 6), window, cx);
            })
        });
        paste(window, cx, &view, &text);
        assert_eq!(view.read(cx).files.len(), 1);
        assert_eq!(view.read(cx).draft(cx), "beforeafter");
        click_named(window, cx, "chat-file-0");
        let field = view.read(cx);
        assert_eq!(field.draft(cx), format!("before{text}after"), "at the caret, every byte");
        assert!(field.files.is_empty(), "the chip is gone: it is words again");
        assert_eq!(field.composer.read(cx).cursor(), "before".len() + text.len(), "the caret is after the words that came back");
        assert!(field.focus.is_focused(window), "and the keyboard is in the field");
        let drawn = frames_of(window, cx);
        assert!(!drawn.contains_key("chat-file-0"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_x_of_a_chip_takes_away_that_chip_and_none_other_and_the_names_follow_the_chips_that_are_left(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let (a, b, c) = (words("one", 30), words("two", 31), words("three", 32));
    let notes = a_file("paste-notes.txt");
    let kept = cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        paste(window, cx, &view, &a);
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&notes), cx));
        paste(window, cx, &view, &b);
        paste(window, cx, &view, &c);
        let kept = kept_names(&view, cx);
        assert_eq!(kept.len(), 4);
        assert!(kept[0].starts_with("paste-") && kept[1] == "paste-notes.txt" && kept[2].starts_with("paste-") && kept[3].starts_with("paste-"), "{kept:?}");
        kept
    })
    .unwrap();
    // The first paste began the glide of the field's card to the height that the chips give it, and in the first frames of that glide the box of
    // the second chip is 36 points or more below where it comes to rest (`y 348` to `356`, against `312`): a pointer put where the x was then is
    // on the edge of the x a few frames later, and on the chip's own body (which puts its words back in the field) or off the chip once the glide
    // is over. The clocks go by before each frame that is read from or pressed at, so that it is the card at rest that is read, whatever the
    // load of the machine (fix280).
    settle_clocks(cx);
    cx.update_window(handle, |_, window, cx| {
        let drawn = frames_of(window, cx);
        // The first is `Pasted text`, the next `Pasted text 2`, and the file between them is no pasted text and takes no number.
        assert_eq!(under(&drawn, "chat-file-name-0-"), [slug("Pasted text")]);
        assert_eq!(under(&drawn, "chat-file-name-2-"), [slug("Pasted text 2")]);
        // Four cards do not stand in one row of the field: the first three do, and the chip at the end of the row counts the fourth (`attach_row`), which stands in the row once there is room for it.
        assert!(under(&drawn, "chat-file-name-3-").is_empty(), "the fourth card has no room in the row: {:?}", under(&drawn, "chat-file-name-3-"));
        // The x is not shown until the card is rested on; the pointer goes there and the x of the second chip is pressed.
        let at = x_of(&drawn, "chat-file-2");
        move_to(window, cx, ((drawn["chat-file-2"].0 + 20.0), at.1 + 6.0));
    })
    .unwrap();
    settle_clocks(cx);
    cx.update_window(handle, |_, window, cx| {
        // The x is where the frame after the pointer came has the chip: on Windows that frame is not the first one (the field is 24 points taller and the
        // chips stand 13 higher), so the first frame's x is on the body of the chip.
        let at = x_of(&frames_of(window, cx), "chat-file-2");
        move_to(window, cx, at);
    })
    .unwrap();
    settle_clocks(cx);
    cx.update_window(handle, |_, window, cx| {
        // The box of the x is read once more, from the frame that the press is made in, so that nothing is left between them to move it.
        let drawn = frames_of(window, cx);
        let at = x_of(&drawn, "chat-file-2");
        press_at(window, cx, at);
        let left = kept_names(&view, cx);
        assert_eq!(left.len(), 3, "one was taken off: {left:?}");
        assert_eq!(view.read(cx).draft(cx), "", "the press was the x's alone: no text of another chip came into the field");
        assert_eq!(left, [kept[0].clone(), kept[1].clone(), kept[3].clone()], "the one under the x, and no other");
        assert!(std::fs::metadata(view.read(cx).files[0].path.clone()).is_ok(), "what is left is as it was");
        // The third is the second now, and says so.
        let again = frames_of(window, cx);
        assert_eq!(under(&again, "chat-file-name-2-"), [slug("Pasted text 2")], "the names follow the chips that are left");
        assert!(!again.contains_key("chat-file-3"));
        // The file is not deleted: nothing deletes what a message may still be sent with (it lives in the temporary folder, as an element's does).
        assert!(std::fs::metadata(dir_file(&kept[2])).is_ok(), "the file of the chip that was taken off is still there");
    })
    .unwrap();
}

/// A file of the folder that the window keeps what it made for messages in.
fn dir_file(name: &str) -> PathBuf {
    context_dir().join(name)
}

#[gpui_kit::test]
fn the_attachments_go_in_the_order_they_were_put_in_whatever_they_are(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    let (picture, notes) = (a_picture("paste-order.png"), a_file("paste-order.txt"));
    let (one, two) = (words("first", 30), words("second", 31));
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        paste(window, cx, &view, &one);
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&picture), cx));
        paste(window, cx, &view, &two);
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&notes), cx));
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("here", window, cx)));
        let before = view.read(cx).attached();
        assert_eq!(before.len(), 4);
        assert_eq!((before[1].clone(), before[3].clone()), (picture.to_string_lossy().into_owned(), notes.to_string_lossy().into_owned()));
        assert!(before[0].contains("paste-") && before[2].contains("paste-"), "{before:?}");
        // The picture is a thumbnail in its own row and the others are cards in theirs, each in its place among all of them.
        let drawn = frames_of(window, cx);
        assert_eq!(under(&drawn, "chat-file-name-0-"), [slug("Pasted text")]);
        assert_eq!(under(&drawn, "chat-file-name-2-"), [slug("Pasted text 2")]);
        assert!(drawn.contains_key("chat-file-1") && !drawn.contains_key("chat-file-name-1-pasted-text"), "{:?}", drawn.keys().collect::<Vec<_>>());
        view.update(cx, |view, cx| view.send(window, cx));
        match said_so().as_slice() {
            [Input::Say { text, files }] => {
                assert_eq!(text, "here");
                assert_eq!(files, &before, "the files go in the order that they were put in");
            }
            other => panic!("one message was said: {other:?}"),
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_chip_in_the_sent_message_is_drawn_from_its_file_with_its_name_and_its_weight_and_the_files_go_whole(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    // Five lines of 250 characters: the second is no more than a few lines, and still a paste that is long.
    let (one, two) = (words("sent-one", 90), format!("{}\n", "w".repeat(250)).repeat(5));
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        paste(window, cx, &view, &one);
        paste(window, cx, &view, &two);
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("please read both", window, cx)));
        view.update(cx, |view, cx| view.send(window, cx));
        let files = match said_so().as_slice() {
            [Input::Say { text, files }] => {
                assert_eq!(text, "please read both");
                files.clone()
            }
            other => panic!("one message was said: {other:?}"),
        };
        assert_eq!(files.len(), 2);
        assert_eq!(std::fs::read_to_string(&files[0]).unwrap(), one, "the agent is given the file, and the file is the paste");
        assert_eq!(std::fs::read_to_string(&files[1]).unwrap(), two);
        assert!(view.read(cx).files.is_empty() && view.read(cx).draft(cx).is_empty(), "what went is not in the field any more");
        // The conversation tells it back, and the message is drawn with its chips: the same names, lines and sizes, from the file.
        let echo = [Event::User { text: "please read both".into(), queued: false, files: files.clone() }];
        terminal.update(cx, |terminal, cx| terminal.hears(&echo, cx));
        view.update(cx, |view, cx| view.sync(cx));
        let drawn = frames_of(window, cx);
        assert_eq!(under(&drawn, "user-file-name-0-"), [slug("Pasted text")]);
        assert_eq!(under(&drawn, "user-file-name-1-"), [slug("Pasted text 2")]);
        assert_eq!(under(&drawn, "user-file-about-0-"), [slug(&format!("90 lines \u{b7} {}", crate::figures::size_words(one.len() as u64)))]);
        assert_eq!(under(&drawn, "user-file-about-1-"), [slug(&format!("5 lines \u{b7} {}", crate::figures::size_words(two.len() as u64)))]);
        assert!(!drawn.contains_key("user-file-weight-0"), "no badge: the lines are in the line under the name");
        // Once drawn, the weight is known: the file can go and the next frame says the same.
        std::fs::remove_file(&files[0]).unwrap();
        let again = frames_of(window, cx);
        assert_eq!(under(&again, "user-file-about-0-"), under(&drawn, "user-file-about-0-"));
        // The box that edits the message holds the same chips, and says the same.
        click_named(window, cx, "msg-box-0");
        let editing = frames_of(window, cx);
        assert_eq!(under(&editing, "msg-edit-file-name-0-"), [slug("Pasted text")]);
        assert_eq!(under(&editing, "msg-edit-file-name-1-"), [slug("Pasted text 2")]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_same_text_twice_is_the_one_chip_and_a_ninth_text_is_refused_with_a_line(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let text = words("same", 30);
        paste(window, cx, &view, &text);
        paste(window, cx, &view, &text);
        assert_eq!(view.read(cx).files.len(), 1, "the same words are the one file");
        for n in 0..9 {
            paste(window, cx, &view, &words(&format!("text{n}"), 30));
        }
        assert_eq!(view.read(cx).files.len(), MOST_FILES, "a message can carry up to {MOST_FILES} files");
        assert_eq!(view.read(cx).draft(cx), "", "and the one that does not fit is not in the field either");
        let said = notes(&terminal, cx);
        assert!(said.iter().any(|line| line == "The pasted text: a message can carry up to 8 files"), "{said:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_paste_over_fifty_megabytes_is_refused_with_a_line_and_no_file_is_made(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let pid = std::process::id();
        let before = std::fs::read_dir(context_dir()).map(|entries| entries.count()).unwrap_or(0);
        let huge = format!("{pid}{}", "h".repeat((chat::MOST_FILE as usize) + 1));
        paste(window, cx, &view, &huge);
        assert!(view.read(cx).files.is_empty(), "no chip");
        assert_eq!(view.read(cx).draft(cx), "", "and the words did not go into the field either");
        let said = notes(&terminal, cx);
        assert!(said.iter().any(|line| line == "The pasted text is larger than 50 MB, so it was not attached"), "{said:?}");
        let after = std::fs::read_dir(context_dir()).map(|entries| entries.count()).unwrap_or(0);
        assert!(after <= before + 1, "no file of {} MB was written: {before} files before, {after} after", huge.len() >> 20);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_paste_of_twenty_megabytes_is_a_chip_that_never_goes_through_the_field_and_costs_no_long_frame(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    // The file of the paste is kept by the window, where it keeps what it made for a message and for good; a test takes away its own, a pass or not.
    let mut made = crate::testkit::scratch::Made::default();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        // One line of 20 MB, the shape that costs the field a quarter of a second a frame.
        let huge = format!("{}{}", std::process::id(), "q".repeat(20 << 20));
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        cx.write_to_clipboard(ClipboardItem::new_string(huge.clone()));
        // The cost of the paste and of the frames is the work of this thread, which is its CPU clock and not the wall's: a load of 100 gives
        // a thread a tenth of a core, and a press that costs 0.1 s of work then takes more than a second of the wall's time.
        let started = crate::testkit::mutate::thread_cpu_time();
        window.press(&chords::secondary("v"), cx);
        let paste_took = crate::testkit::mutate::thread_cpu_time().saturating_sub(started);
        view.read(cx).files.iter().for_each(|file| made.add(&file.path));
        assert_eq!(view.read(cx).files.len(), 1, "a chip");
        assert_eq!(view.read(cx).composer.read(cx).value().len(), 0, "and not one byte of it went through the field");
        let frame_started = crate::testkit::mutate::thread_cpu_time();
        let drawn = frames_of(window, cx);
        let frames_took = crate::testkit::mutate::thread_cpu_time().saturating_sub(frame_started);
        eprintln!("20 MB in one line: the paste to the chip took {paste_took:?}; two frames with the chip took {frames_took:?} (CPU time)");
        assert!(paste_took.as_millis() < 1_000, "the paste of 20 MB took {paste_took:?} of CPU time");
        assert!(frames_took.as_millis() < 1_000, "two frames with it took {frames_took:?} of CPU time");
        assert_eq!(under(&drawn, "chat-file-about-0-"), [slug(&format!("1 line \u{b7} {}", crate::figures::size_words(huge.len() as u64)))], "{:?}", drawn.keys().collect::<Vec<_>>());
        // Sent, its file is the whole text.
        forget_told();
        view.update(cx, |view, cx| view.send(window, cx));
        match said_so().as_slice() {
            [Input::Say { files, .. }] => assert_eq!(std::fs::metadata(&files[0]).unwrap().len(), huge.len() as u64),
            other => panic!("one message was said: {other:?}"),
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_box_that_edits_a_message_takes_a_long_paste_as_a_chip_only_where_it_holds_chips_already(cx: &mut TestAppContext) {
    let notes = a_file("paste-edit-notes.txt").to_string_lossy().into_owned();
    let said = vec![
        Event::User { text: "with a file".into(), queued: false, files: vec![notes.clone()] },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::User { text: "words only".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done too.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let text = words("edit", 30);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        // The box of a message that has words only: the paste is words, as it always was.
        click_named(window, cx, "msg-box-3");
        let ix = the_edit_of(&view, cx).expect("open").0;
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        window.press(&chords::secondary("v"), cx);
        assert_eq!(the_edit_of(&view, cx).unwrap().1, format!("words only{text}"), "no chip in a box that holds none: the words go in");
        assert!(view.read(cx).editing.as_ref().unwrap().files.is_empty());
        assert_eq!(ix, 3);
        window.press("escape", cx);
        // The box of a message that has a file: the paste is a chip, among its files, after the file that was there.
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-0");
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        window.press(&chords::secondary("v"), cx);
        let edit = view.read(cx).editing.as_ref().unwrap();
        assert_eq!(edit.field.read(cx).value().to_string(), "with a file", "the words of the box are as they were");
        assert_eq!(edit.files.len(), 2);
        assert_eq!(edit.files[0], notes);
        assert_eq!(std::fs::read_to_string(&edit.files[1]).unwrap(), text);
        let drawn = frames_of(window, cx);
        assert_eq!(under(&drawn, "msg-edit-file-name-1-"), [slug("Pasted text")]);
        // A press on it brings the words into the box and takes the chip away, as in the field.
        click_named(window, cx, "msg-edit-file-0-1");
        let edit = view.read(cx).editing.as_ref().unwrap();
        assert_eq!(edit.files, std::slice::from_ref(&notes));
        assert_eq!(edit.field.read(cx).value().to_string(), format!("with a file{text}"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_on_another_computer_keeps_a_long_paste_as_text_for_it_cannot_be_given_a_file_of_this_one(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let text = words("far", 30);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, _| view.local = false);
        paste(window, cx, &view, &text);
        assert!(view.read(cx).files.is_empty(), "no chip where the files are not the agent's");
        assert_eq!(view.read(cx).draft(cx), text, "the words go into the field, as they always did");
    })
    .unwrap();
}
