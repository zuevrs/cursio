//! Pictures that stand in the words of the field (`placing.rs`): where a picture that is pasted, dropped or picked goes in the words, that it is drawn once, what is told of it when the message is
//! sent, and that it comes back to its place with the words (an arrow up, a draft kept). A picture goes where the caret was when the person asked for it, whatever was typed or finished first
//! after, and a field with no words has no place for one: the row over the field holds it as it always did.

use super::format_keys::{field_with, press, select, undo};
use super::*;
use crate::inline_media;
use std::ops::Range;

const PNG: [u8; 4] = [0x89, b'P', b'N', b'G'];

/// A picture in a folder of this run's own. `tail` makes two pictures of one name two different files.
fn shot(dir: &Path, name: &str, tail: u8) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, [PNG[0], PNG[1], PNG[2], PNG[3], tail]).unwrap();
    path
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The chips of the field that name a file: where each stands, and the file.
fn places(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<(Range<usize>, String)> {
    cx.update(|cx| view.read(cx).placed_chips(cx).into_iter().map(|place| (place.range, place.path)).collect())
}

fn words_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).draft(cx))
}

/// The words of the field as the agent is told them, and the files with them, of the first message that the window said.
fn first_said() -> (String, Vec<String>) {
    said_so()
        .into_iter()
        .find_map(|input| match input {
            chat::Input::Say { text, files } => Some((text, files)),
            _ => None,
        })
        .expect("the window said a message")
}

/// A chip is as long as the word that it stands for in the field.
const CHIP: usize = inline_media::CHIP_WORDS.len();

#[gpui_kit::test]
fn a_picture_dropped_into_words_stands_where_the_caret_is_and_the_row_does_not_draw_it_again(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("inline-drop");
    let one = shot(&dir, "one.png", 1);
    let (_guard, handle, view) = field_with(cx, "Before.\n\nAfter.", 7..7);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.drop_paths(std::slice::from_ref(&one), window, cx))).unwrap();
    assert_eq!(places(cx, &view), [(7..7 + CHIP, text(&one))], "the picture stands at the end of the first paragraph");
    assert_eq!(words_of(cx, &view), format!("Before.{}\n\nAfter.", inline_media::CHIP_WORDS), "and the words round it are as they were");
    cx.update(|cx| {
        assert_eq!(view.read(cx).attached(), [text(&one)], "it goes along with the message");
        assert!(view.read(cx).unplaced(cx).is_empty(), "and no row draws it a second time");
    });
    let row = cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.files_row(cx).is_some())).unwrap();
    assert!(!row, "the row over the field has nothing to draw");
}

#[gpui_kit::test]
fn a_picture_dropped_into_a_field_with_no_words_goes_in_the_row_as_it_always_did(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("inline-no-words");
    let one = shot(&dir, "one.png", 1);
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.drop_paths(std::slice::from_ref(&one), window, cx))).unwrap();
    assert!(places(cx, &view).is_empty(), "no words, no place");
    cx.update(|cx| assert_eq!(view.read(cx).unplaced(cx), [0], "the row holds it"));
    let row = cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.files_row(cx).is_some())).unwrap();
    assert!(row);
}

#[gpui_kit::test]
fn a_file_that_is_not_a_picture_stays_in_the_row_whatever_the_words(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("inline-card");
    let notes = dir.join("notes.txt");
    std::fs::write(&notes, "words").unwrap();
    let (_guard, handle, view) = field_with(cx, "See the notes.", 14..14);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.drop_paths(std::slice::from_ref(&notes), window, cx))).unwrap();
    assert!(places(cx, &view).is_empty());
    cx.update(|cx| assert_eq!((view.read(cx).attached(), view.read(cx).unplaced(cx)), (vec![text(&notes)], vec![0])));
}

#[gpui_kit::test]
fn pictures_dropped_together_stand_in_the_order_they_were_given(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("inline-order");
    let (a, b) = (shot(&dir, "a.png", 1), shot(&dir, "b.png", 2));
    let (_guard, handle, view) = field_with(cx, "Compare:", 8..8);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.drop_paths(&[a.clone(), b.clone()], window, cx))).unwrap();
    assert_eq!(places(cx, &view), [(8..8 + CHIP, text(&a)), (8 + CHIP..8 + 2 * CHIP, text(&b))]);
}

/// Moves the caret of the field to `at`, as a click does, without touching the words.
fn caret_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, at: usize) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_selected_range(at..at, cx)))).unwrap();
}

/// Two gestures that ask for a picture each at its own place of `abcdef` (the third and the sixth byte), and finish in the order given (`first_done`) or in the other. What stands in the words is
/// the pictures and where.
fn two_picks_finish(cx: &mut TestAppContext, first_done: bool) -> Vec<(Range<usize>, String)> {
    let dir = crate::testkit::scratch::fresh(if first_done { "inline-picks-in-order" } else { "inline-picks-crossed" });
    let (a, b) = (shot(&dir, "a.png", 1), shot(&dir, "b.png", 2));
    let (_guard, handle, view) = field_with(cx, "abcdef", 3..3);
    let first = cx.update(|cx| view.update(cx, |view, cx| view.begin_pick(cx)));
    caret_to(cx, handle, &view, 6);
    let second = cx.update(|cx| view.update(cx, |view, cx| view.begin_pick(cx)));
    assert!(first.is_some() && second.is_some(), "the field has words, so each gesture holds a place");
    let (a_files, b_files) = ([a.clone()], [b.clone()]);
    let mut finish = [(first, &a_files), (second, &b_files)];
    if !first_done {
        finish.reverse();
    }
    for (held, files) in finish {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.attach_picked(files, held, window, cx))).unwrap();
    }
    let found = places(cx, &view);
    assert_eq!(found.iter().map(|(_, path)| path.clone()).collect::<Vec<_>>(), [text(&a), text(&b)], "each stands where its own gesture was");
    found
}

#[gpui_kit::test]
fn two_picks_that_finish_in_the_order_they_were_asked_leave_each_picture_where_its_gesture_stood(cx: &mut TestAppContext) {
    let found = two_picks_finish(cx, true);
    assert_eq!(found.iter().map(|(range, _)| range.clone()).collect::<Vec<_>>(), [3..3 + CHIP, 6 + CHIP..6 + 2 * CHIP], "abc[a]def[b]");
}

#[gpui_kit::test]
fn two_picks_that_finish_in_the_other_order_leave_them_where_they_stood_all_the_same(cx: &mut TestAppContext) {
    let found = two_picks_finish(cx, false);
    assert_eq!(found.iter().map(|(range, _)| range.clone()).collect::<Vec<_>>(), [3..3 + CHIP, 6 + CHIP..6 + 2 * CHIP], "abc[a]def[b]");
}

#[gpui_kit::test]
fn what_is_typed_while_a_pick_is_open_moves_the_place_the_pick_holds(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("inline-typed-while-open");
    let one = shot(&dir, "one.png", 1);
    let (_guard, handle, view) = field_with(cx, "alpha beta", 5..5);
    let held = cx.update(|cx| view.update(cx, |view, cx| view.begin_pick(cx)));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.typed_apart("XY alpha beta", window, cx))).unwrap();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.attach_picked(std::slice::from_ref(&one), held, window, cx))).unwrap();
    assert_eq!(places(cx, &view), [(8..8 + CHIP, text(&one))], "after `alpha`, where it was asked for");
    assert_eq!(words_of(cx, &view), format!("XY alpha{} beta", inline_media::CHIP_WORDS));
}

#[gpui_kit::test]
fn a_chip_taken_out_of_the_words_leaves_its_file_in_the_row_and_the_x_takes_both_away(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("inline-take-out");
    let (a, b) = (shot(&dir, "a.png", 1), shot(&dir, "b.png", 2));
    let (_guard, handle, view) = field_with(cx, "One. Two.", 4..4);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.drop_paths(&[a.clone(), b.clone()], window, cx))).unwrap();
    assert_eq!(places(cx, &view).len(), 2);
    // A Backspace after the first chip takes it out of the words.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let range = 4..4 + CHIP;
            view.composer.update(cx, |input, cx| input.replace_text_in_range(Some(range), "", window, cx));
        })
    })
    .unwrap();
    assert_eq!(places(cx, &view), [(4..4 + CHIP, text(&b))], "the other one stands");
    cx.update(|cx| {
        assert_eq!(view.read(cx).attached(), [text(&a), text(&b)], "the file is still to go along");
        assert_eq!(view.read(cx).unplaced(cx), [0], "and the row draws it again");
    });
    // The x on the picture that stands in the words takes the file and its chip both.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.detach_placed(&text(&b), window, cx))).unwrap();
    assert!(places(cx, &view).is_empty());
    cx.update(|cx| assert_eq!(view.read(cx).attached(), [text(&a)]));
    assert_eq!(words_of(cx, &view), "One. Two.");
}

#[gpui_kit::test]
fn a_mark_or_a_list_written_over_words_that_hold_a_picture_leaves_the_picture_in_its_place(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("inline-format");
    let one = shot(&dir, "one.png", 1);
    let (_guard, handle, view) = field_with(cx, "Look here, then there.", 10..10);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.drop_paths(std::slice::from_ref(&one), window, cx))).unwrap();
    let words = words_of(cx, &view);
    assert_eq!(places(cx, &view), [(10..10 + CHIP, text(&one))]);
    cx.update(|cx| select(&view, 0..words.len(), cx));
    press(cx, handle, "cmd-i");
    assert_eq!(words_of(cx, &view), format!("*{words}*"), "the mark goes round all of the words, the picture's too");
    assert_eq!(places(cx, &view), [(11..11 + CHIP, text(&one))], "the picture is still a picture, one letter on by the mark before it");
    cx.update(|cx| {
        assert!(view.read(cx).unplaced(cx).is_empty(), "so the row does not draw it again");
        let said = view.read(cx).said_now(&view.read(cx).draft(cx), cx);
        assert_eq!((said.text.as_str(), said.files.as_slice()), ("*Look here,[Attachment 1] then there.*", [text(&one)].as_slice()), "and the agent is told where it stands");
    });
    // The same key takes the mark off again, with the picture where it was.
    press(cx, handle, "cmd-i");
    assert_eq!(words_of(cx, &view), words);
    assert_eq!(places(cx, &view), [(10..10 + CHIP, text(&one))]);
    // A list writes a lead before the line, and each step of undo gives back what it took.
    press(cx, handle, "cmd-shift-8");
    assert_eq!(words_of(cx, &view), format!("- {words}"));
    assert_eq!(places(cx, &view), [(12..12 + CHIP, text(&one))], "the lead is before the picture and the picture is as it was");
    undo(cx, handle);
    assert_eq!(words_of(cx, &view), words, "one undo takes the lead back");
    assert_eq!(places(cx, &view), [(10..10 + CHIP, text(&one))], "and the picture is in its place");
    cx.update(|cx| assert_eq!(view.read(cx).attached(), [text(&one)], "the file goes along all the while"));
}

#[gpui_kit::test]
fn a_message_is_told_with_a_label_where_each_picture_stands_and_the_files_in_the_order_of_the_labels(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("inline-send");
    let other = dir.join("other");
    std::fs::create_dir_all(&other).unwrap();
    // Two pictures of one name are two files.
    let (one, two) = (shot(&dir, "shot.png", 1), shot(&other, "shot.png", 2));
    let notes = dir.join("notes.txt");
    std::fs::write(&notes, "words").unwrap();
    forget_told();
    let (_guard, handle, view) = field_with(cx, "A\n\nB", 1..1);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.attach(std::slice::from_ref(&notes), cx))).unwrap();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.drop_paths(std::slice::from_ref(&two), window, cx))).unwrap();
    let end = words_of(cx, &view).len();
    caret_to(cx, handle, &view, end);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.drop_paths(std::slice::from_ref(&one), window, cx))).unwrap();
    // `two` stands after `A` and `one` after `B`: the labels count them in the order they stand in, whatever order they were put in.
    assert_eq!(places(cx, &view).iter().map(|(_, path)| path.clone()).collect::<Vec<_>>(), [text(&two), text(&one)]);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send(window, cx))).unwrap();
    let (said, files) = first_said();
    assert_eq!(said, "A[Attachment 1]\n\nB[Attachment 2]");
    assert_eq!(files, [text(&two), text(&one), text(&notes)], "the pictures of the words first, in the order of their labels, and the others after");
    assert_eq!(std::fs::read(&files[0]).unwrap().last(), Some(&2), "each label is bound to its own file, whatever the name");
    assert_eq!(std::fs::read(&files[1]).unwrap().last(), Some(&1));
    assert_eq!(words_of(cx, &view), "", "what was sent has left the field");
    cx.update(|cx| assert!(view.read(cx).attached().is_empty()));
    assert!(places(cx, &view).is_empty());
}

#[gpui_kit::test]
fn the_arrow_up_brings_a_message_back_with_its_pictures_in_their_places(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("inline-recall");
    let one = shot(&dir, "one.png", 1);
    let (_guard, handle, view) = field_with(cx, "Look: .", 6..6);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.drop_paths(std::slice::from_ref(&one), window, cx))).unwrap();
    let held = places(cx, &view);
    let words = words_of(cx, &view);
    assert_eq!(held.len(), 1);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.send(window, cx);
            assert_eq!(view.draft(cx), "");
            assert!(view.recall_step(true, window, cx), "the arrow up is the history's while the field has nothing in it");
        })
    })
    .unwrap();
    assert_eq!(words_of(cx, &view), words, "the words come back as they were, the picture one piece of them");
    assert_eq!(places(cx, &view), held, "in the same place");
    cx.update(|cx| {
        assert_eq!(view.read(cx).attached(), [text(&one)]);
        assert!(view.read(cx).unplaced(cx).is_empty(), "and the row does not draw it as well");
    });
}

#[gpui_kit::test]
fn a_draft_that_was_kept_comes_back_with_its_pictures_in_their_places(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("inline-draft");
    let dir = crate::testkit::scratch::fresh("inline-draft-files");
    let one = shot(&dir, "one.png", 1);
    let (_guard, handle, view) = field_with(cx, "Look: .", 6..6);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.drop_paths(std::slice::from_ref(&one), window, cx))).unwrap();
    let held = places(cx, &view);
    let words = words_of(cx, &view);
    cx.update(|cx| view.read(cx).draft_save_now(cx));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.files.clear();
            view.draft_keys.clear();
            view.draft_edited = false;
            view.empty = true;
            view.draft_restore(window, cx);
        })
    })
    .unwrap();
    assert_eq!(words_of(cx, &view), words);
    assert_eq!(places(cx, &view), held, "the picture stands in its place again");
    cx.update(|cx| {
        assert_eq!(view.read(cx).attached(), [text(&one)]);
        assert!(view.read(cx).unplaced(cx).is_empty());
    });
}

// ---- a part of a picture that the person comments on (`comment_on.rs`) -----------------------------------------------------

#[gpui_kit::test]
fn a_part_that_the_sheet_made_stands_in_the_words_where_the_caret_is_and_the_keyboard_is_in_the_field_and_nothing_is_sent(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("fragment-in-words");
    let part = shot(&dir, "part.png", 7);
    let before = shot(&dir, "before.png", 3);
    forget_told();
    let (_guard, handle, view) = field_with(cx, "Make this one bigger.\n\nKeep the rest.", 21..21);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.attach(std::slice::from_ref(&before), cx))).unwrap();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.attach_fragment(&part, window, cx))).unwrap();
    assert_eq!(places(cx, &view), [(21..21 + CHIP, text(&part))], "the part stands where the caret was");
    assert_eq!(words_of(cx, &view), format!("Make this one bigger.{}\n\nKeep the rest.", inline_media::CHIP_WORDS), "and the words round it are as they were");
    cx.update(|cx| assert_eq!(view.read(cx).attached(), [text(&before), text(&part)], "the file that was there is still there, and the part goes along with it"));
    let focused = cx.update_window(handle, |_, window, cx| gpui_kit::Focusable::focus_handle(view.read(cx).composer.read(cx), cx).is_focused(window)).unwrap();
    assert!(focused, "the keyboard is in the field, for the comment");
    assert!(said_so().is_empty(), "nothing is sent by this: Return is the person's");
}

#[gpui_kit::test]
fn a_part_that_the_sheet_made_for_an_empty_field_goes_in_the_row_and_the_words_are_left_to_the_person(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("fragment-no-words");
    let part = shot(&dir, "part.png", 7);
    forget_told();
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.attach_fragment(&part, window, cx))).unwrap();
    assert!(places(cx, &view).is_empty(), "no words, no place in them");
    assert_eq!(words_of(cx, &view), "", "and no word was written for the person");
    cx.update(|cx| assert_eq!((view.read(cx).attached(), view.read(cx).unplaced(cx)), (vec![text(&part)], vec![0]), "the row holds it"));
    assert!(said_so().is_empty());
}

/// What the window is asked to open for commenting: the pictures that the Thread asked a sheet for, in order.
fn asked_to_comment(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (std::rc::Rc<std::cell::RefCell<Vec<PathBuf>>>, impl Sized + use<>) {
    let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let kept = asked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::CommentOn(picture) = event
                && let crate::chat_ui::picture_menu::Of::File(path) = &picture.of
            {
                kept.borrow_mut().push(path.clone());
            }
        })
    });
    (asked, listening)
}

#[gpui_kit::test]
fn the_line_that_comments_on_a_picture_asks_the_window_for_the_sheet_only_where_the_thread_can_take_a_picture(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("fragment-asks");
    let one = shot(&dir, "one.png", 1);
    for (takes, expected) in [(true, 1), (false, 0)] {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: takes }]);
        let (asked, _listening) = asked_to_comment(cx, &view);
        cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.comment_on_picture(crate::chat_ui::picture_menu::ThreadPicture::file(one.clone(), ""), cx))).unwrap();
        assert_eq!(asked.borrow().len(), expected, "an agent that {} pictures", if takes { "takes" } else { "takes no" });
        assert_eq!(cx.update(|cx| view.read(cx).can_comment_on_a_picture(cx)), takes);
    }
}

/// A real picture of 16 by 12 points, a different file for each `n`.
fn real_png(dir: &Path, n: usize) -> String {
    let path = dir.join(format!("history-{n}.png"));
    image::RgbaImage::from_pixel(16, 12, image::Rgba([(n % 50) as u8 * 5, 120, 200, 255])).save(&path).unwrap();
    text(&path)
}

/// `messages` turns of a Thread in which each message of the person has a picture: the even ones as messages were before pictures stood in their words (the words, and the file in a row over
/// them), the odd ones with the label of the picture in the words.
fn history(dir: &Path, messages: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..messages {
        let file = real_png(dir, n);
        let words = if n % 2 == 0 { format!("Look at message {n}.") } else { format!("Message {n}: see {} for the problem.", inline_media::label(1)) };
        said.push(Event::User { text: words, queued: false, files: vec![file] });
        said.push(Event::Said { text: format!("Seen {n}."), fresh: true });
        said.push(Event::Done { how: chat::How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

#[gpui_kit::test]
fn a_long_history_of_pictures_reads_only_the_pictures_that_are_in_view(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("inline-history");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, history(&dir, 40));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        let _ = frames_of(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    let held = cx.update(|cx| crate::picture_cache::held_figures(cx));
    assert!(!held.files.is_empty(), "the pictures that are in view are asked for");
    assert!(held.files.len() < 16, "and not all forty, which a Thread of that age would cost to open: {} are held", held.files.len());
    let oldest = dir.join("history-0.png");
    assert!(!held.files.iter().any(|file| *file == oldest), "the oldest message is far out of view: its picture is not read");
    drop(view);
}
