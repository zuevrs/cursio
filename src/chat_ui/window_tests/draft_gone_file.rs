//! The files of a draft that comes back (b4846): a file that was attached when the draft was kept and is gone when it is read again is not put back as a chip that has a size. The agent could not read it,
//! and the chip would say `0 B` of a file that is not there. The files that are there come back with the size they have now.
//!
//! What a file that is gone becomes is the NEW fact of these tests: it was let go of, the next save wrote the draft without it, and the message that came of that went without a file that its writer had
//! put on it, with no word of it. It stays in the field as the card of a file that is not there (`draft_missing`): the words and the other files come back whole, the next save and the restart after
//! it find its path, it is taken off or put right by the person, and no message goes while it is in the field.

use super::send_recovery::{all_notes, said_count};
use super::*;
use crate::chat::Input;
use crate::scrollsave::{self, ChatDraft};

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// What the Thread does when it comes up and reads its draft again, after a window before it ended: it knows nothing of the field it had, and finds the draft under its keys.
fn comes_up_again(view: &mut ChatView, window: &mut Window, cx: &mut Context<ChatView>) {
    view.files.clear();
    view.missing = super::super::draft_missing::Missing::default();
    view.composer.update(cx, |input, cx| input.set_value("", window, cx));
    view.empty = true;
    view.draft_edited = false;
    view.draft_keys.clear();
    view.draft_restore(window, cx);
}

#[gpui_kit::test]
fn a_file_of_a_kept_draft_that_is_gone_stays_as_a_card_that_says_so_and_the_others_come_with_their_size(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-gone-file");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("draft-gone-file");
    let (kept, gone, folder) = (dir.join("kept.txt"), dir.join("gone.txt"), dir.join("a folder"));
    std::fs::write(&kept, "one\ntwo\nthree\n").unwrap();
    std::fs::create_dir(&folder).unwrap();
    let keys = cx.update(|cx| view.read(cx).current_draft_keys(cx));
    scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { text: "read these".into(), files: vec![text(&gone), text(&kept), text(&folder)], ..Default::default() }).unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            // The Thread read its draft when it came up, and found nothing: it reads again, as it does for a key that it has not read.
            view.draft_keys.clear();
            view.draft_restore(window, cx);
        });
    })
    .unwrap();
    cx.update(|cx| {
        let view = view.read(cx);
        // MENDED to the NEW fact: this said `[kept]`, a file that is gone and a folder were let go of. They stay, in the order that the draft had them, as cards of files that are not there.
        assert_eq!(view.attached(), [text(&gone), text(&kept), text(&folder)], "every file of the draft comes back: the ones that are not there as cards that say so");
        assert!(view.is_missing(&text(&gone)) && view.is_missing(&text(&folder)), "a file that is gone and a folder are the cards of files that are not there");
        assert!(!view.is_missing(&text(&kept)), "and a file that is there is a file");
        assert_eq!(view.files[1].size, 14, "the file that is there has the size that it has now");
        assert_eq!(view.files[0].size, 0, "and a card of a file that is not there weighs nothing: it does not say a size");
        assert_eq!(view.draft(cx), "read these", "the words come back whole");
        assert!(super::super::draft_missing::missing_words(&text(&gone)).contains("gone.txt"), "the card says which file it is");
    });
}

#[gpui_kit::test]
fn a_file_that_a_draft_lost_stays_in_the_next_save_and_in_the_restart_after_it(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-gone-twice");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("draft-gone-twice");
    let (kept, gone) = (dir.join("kept.txt"), dir.join("gone.txt"));
    std::fs::write(&kept, "one\ntwo\n").unwrap();
    let keys = cx.update(|cx| view.read(cx).current_draft_keys(cx));
    scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { text: "after the restart".into(), files: vec![text(&gone), text(&kept)], ..Default::default() }).unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.draft_keys.clear();
            view.draft_restore(window, cx);
        });
        // The first restart brought the card, and a letter typed after it saves the draft: that save is where the file used to be forgotten.
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("after the restart, more", window, cx));
            view.draft_edited = true;
            view.draft_save_now(cx);
        });
        let saved = scrollsave::read_chat_draft_in(drafts.path(), &keys).expect("the draft was saved");
        assert_eq!(saved.files, [text(&gone), text(&kept)], "the save keeps the path of the file that is not there, in its place");
        assert_eq!(saved.text, "after the restart, more");
        // The second restart reads what that save wrote.
        view.update(cx, |view, cx| comes_up_again(view, window, cx));
        let view = view.read(cx);
        assert_eq!(view.attached(), [text(&gone), text(&kept)], "the second restart finds the card where it was, and the file that is there beside it");
        assert!(view.is_missing(&text(&gone)) && !view.is_missing(&text(&kept)));
        assert_eq!(view.draft(cx), "after the restart, more", "and the words that were written between");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_of_a_file_that_is_not_there_is_taken_off_and_the_draft_forgets_it_then(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-gone-off");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("draft-gone-off");
    let (kept, gone) = (dir.join("kept.txt"), dir.join("gone.txt"));
    std::fs::write(&kept, "one\n").unwrap();
    let keys = cx.update(|cx| view.read(cx).current_draft_keys(cx));
    scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { text: "words".into(), files: vec![text(&gone), text(&kept)], ..Default::default() }).unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.draft_keys.clear();
            view.draft_restore(window, cx);
            view.detach(0, cx);
        });
        let field = view.read(cx);
        assert_eq!(field.attached(), [text(&kept)], "the card is off, and the file that is there stays");
        assert!(!field.is_missing(&text(&gone)), "and the field no longer says that a file is not there");
        let saved = scrollsave::read_chat_draft_in(drafts.path(), &keys).expect("the draft was saved at once");
        assert_eq!(saved.files, [text(&kept)], "the draft forgets the file when the person took the card off, and not before");
        assert_eq!(saved.text, "words");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_does_not_go_while_a_file_that_is_not_there_is_in_the_field_and_goes_when_the_card_is_off(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-gone-send");
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("draft-gone-send");
    let (kept, gone) = (dir.join("kept.txt"), dir.join("gone.txt"));
    std::fs::write(&kept, "one\n").unwrap();
    let keys = cx.update(|cx| view.read(cx).current_draft_keys(cx));
    scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { text: "look at both".into(), files: vec![text(&gone), text(&kept)], ..Default::default() }).unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.draft_keys.clear();
            view.draft_restore(window, cx);
        });
        forget_told();
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(said_count(), 0, "nothing was said to the agent: the message does not go without the file that is not there");
        let field = view.read(cx);
        assert_eq!((field.draft(cx).as_str(), field.attached()), ("look at both", vec![text(&gone), text(&kept)]), "the words and both cards stay in the field as they were");
        let told: Vec<String> = all_notes(&terminal, cx).into_iter().filter(|line| line.contains("gone.txt") || line.contains("kept.txt")).collect();
        assert!(told.len() == 1 && told[0].contains("gone.txt"), "it is said which file it is, and of that one alone: {told:?}");
        // A second press says it again and sends nothing, and the card is what it was.
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(said_count(), 0);
        // The person takes the card off: the message goes with the file that is there, and with no other.
        view.update(cx, |view, cx| view.detach(0, cx));
        view.update(cx, |view, cx| view.send(window, cx));
        let said: Vec<Input> = said_so().into_iter().filter(|input| matches!(input, Input::Say { .. })).collect();
        assert_eq!(said, [Input::Say { text: "look at both".into(), files: vec![text(&kept)] }], "it goes once the card is off, with the file that is there");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_draft_whose_files_are_all_there_comes_back_as_files_and_goes_as_it_always_did(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-all-there");
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("draft-all-there");
    let (first, second) = (dir.join("first.txt"), dir.join("second.txt"));
    std::fs::write(&first, "one\n").unwrap();
    std::fs::write(&second, "two\nthree\n").unwrap();
    let keys = cx.update(|cx| view.read(cx).current_draft_keys(cx));
    scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { text: "both".into(), files: vec![text(&first), text(&second)], ..Default::default() }).unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.draft_keys.clear();
            view.draft_restore(window, cx);
        });
        let field = view.read(cx);
        assert_eq!(field.attached(), [text(&first), text(&second)]);
        assert!(!field.is_missing(&text(&first)) && !field.is_missing(&text(&second)), "no file is marked: they are there");
        forget_told();
        view.update(cx, |view, cx| view.send(window, cx));
        let said: Vec<Input> = said_so().into_iter().filter(|input| matches!(input, Input::Say { .. })).collect();
        assert_eq!(said, [Input::Say { text: "both".into(), files: vec![text(&first), text(&second)] }], "the message goes with both files");
        assert!(all_notes(&terminal, cx).iter().all(|line| !line.contains("first.txt") && !line.contains("second.txt")), "and nothing is said of a file");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_file_that_is_back_is_attached_over_its_card_where_it_stood_and_a_press_on_send_finds_it_too(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-gone-back");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("draft-gone-back");
    let (kept, back, later) = (dir.join("kept.txt"), dir.join("back.txt"), dir.join("later.txt"));
    std::fs::write(&kept, "one\n").unwrap();
    let keys = cx.update(|cx| view.read(cx).current_draft_keys(cx));
    scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { text: "mind these".into(), files: vec![text(&back), text(&kept), text(&later)], ..Default::default() }).unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.draft_keys.clear();
            view.draft_restore(window, cx);
        });
        assert!(view.read(cx).is_missing(&text(&back)) && view.read(cx).is_missing(&text(&later)));
        // The first file is put back on the disk and attached by hand (a pick, a drop): it takes the place of its card, and is not a second chip.
        std::fs::write(&back, "four\nfive\nsix\n").unwrap();
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&back), cx));
        let field = view.read(cx);
        assert_eq!(field.attached(), [text(&back), text(&kept), text(&later)], "it stands where its card stood, once");
        assert!(!field.is_missing(&text(&back)) && field.is_missing(&text(&later)), "and the other card is still the card of a file that is not there");
        assert_eq!((field.files[0].size, field.files[0].lines), (14, Some(3)), "with what the file weighs now");
        // The second file is back on the disk, and nobody attached it: the press on Send asks the disk again, and the message goes with it.
        std::fs::write(&later, "seven\n").unwrap();
        forget_told();
        view.update(cx, |view, cx| view.send(window, cx));
        let said: Vec<Input> = said_so().into_iter().filter(|input| matches!(input, Input::Say { .. })).collect();
        assert_eq!(said, [Input::Say { text: "mind these".into(), files: vec![text(&back), text(&kept), text(&later)] }], "the file that came back goes, and nothing was left behind");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_that_is_set_for_later_does_not_go_with_a_file_that_is_not_there_either(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-gone-later");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("draft-gone-later");
    let gone = dir.join("gone.txt");
    let keys = cx.update(|cx| view.read(cx).current_draft_keys(cx));
    scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { text: "tomorrow".into(), files: vec![text(&gone)], ..Default::default() }).unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.draft_keys.clear();
            view.draft_restore(window, cx);
        });
        assert!(view.read(cx).later_refusal(cx).is_some_and(|words| words.contains("gone.txt")), "the words that are set for later are refused with the name of the file");
        view.update(cx, |view, cx| view.detach(0, cx));
        assert_eq!(view.read(cx).later_refusal(cx), None, "and they are taken once the card is off");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_of_a_file_that_is_not_there_says_so_under_its_name_and_weighs_nothing_beside_the_cards_of_the_files_that_are(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-gone-card");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("draft-gone-card");
    let (kept, gone) = (dir.join("kept.txt"), dir.join("gone.txt"));
    std::fs::write(&kept, "one\ntwo\nthree\n").unwrap();
    let keys = cx.update(|cx| view.read(cx).current_draft_keys(cx));
    scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { text: "both".into(), files: vec![text(&gone), text(&kept)], ..Default::default() }).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| {
            view.draft_keys.clear();
            view.draft_restore(window, cx);
        });
        // What a card says is read by the names of its parts (`paste_chip.rs`): `chat-file-name-N-WORDS` is the name, `chat-file-about-N-WORDS` the line under it, `chat-file-weight-N` the badge.
        let drawn = frames_of(window, cx);
        let under = |prefix: &str| -> Vec<String> { drawn.keys().filter(|name| name.starts_with(prefix)).map(|name| name[prefix.len()..].to_string()).collect() };
        let slug = |words: &str| crate::probe::slug(words, || "card".to_string());
        assert!(drawn.contains_key("chat-file-0") && drawn.contains_key("chat-file-1"), "both files are cards in the row: {:?}", drawn.keys().collect::<Vec<_>>());
        assert_eq!(under("chat-file-name-0-"), [slug("gone.txt")], "the card of the file that is not there has its name");
        assert_eq!(under("chat-file-about-0-").len(), 1, "and says something under it, where the other cards say what they weigh");
        assert!(!drawn.contains_key("chat-file-weight-0"), "it weighs nothing: no size is said of a file that is not there");
        assert_eq!(under("chat-file-name-1-"), [slug("kept.txt")], "the card of the file that is there is as it always was");
        assert!(drawn.contains_key("chat-file-weight-1"), "and says what it weighs");
    })
    .unwrap();
}

/// What the Thread says of the files named in `names`: the notes, red or quiet, that have one of the names.
fn said_of(terminal: &Entity<Terminal>, names: &[&str], cx: &App) -> Vec<String> {
    all_notes(terminal, cx).into_iter().filter(|line| names.iter().any(|name| line.contains(*name))).collect()
}

#[gpui_kit::test]
fn the_refusal_of_a_file_that_is_not_there_goes_when_its_card_is_taken_off_and_no_other_note_goes_with_it(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-refusal-off");
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let (dir, elsewhere) = (crate::testkit::scratch::fresh("draft-refusal-off"), crate::testkit::scratch::fresh("draft-refusal-elsewhere"));
    let (kept, gone, copy) = (dir.join("kept.txt"), dir.join("ada.png"), elsewhere.join("ada-copy.txt"));
    std::fs::write(&kept, "one\n").unwrap();
    std::fs::write(&copy, "two\n").unwrap();
    let keys = cx.update(|cx| view.read(cx).current_draft_keys(cx));
    scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { text: "look at both".into(), files: vec![text(&gone), text(&kept)], ..Default::default() }).unwrap();
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.note("an older note of another thing", cx));
        view.update(cx, |view, cx| {
            view.draft_keys.clear();
            view.draft_restore(window, cx);
        });
        forget_told();
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(said_count(), 0, "the message does not go while the card is in the field");
        assert_eq!(said_of(&terminal, &["ada.png"], cx).len(), 1, "the Thread says that the file is not there, once");
        // Another note comes after the refusal: it is no part of what is taken back.
        terminal.update(cx, |terminal, cx| terminal.note("a later note of another thing", cx));
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(said_of(&terminal, &["ada.png"], cx).len(), 1, "a second press says it again in place of the first: the Thread tells it once");
        // The person takes the card off and attaches a new copy from elsewhere: the Thread stops saying that the file is not there, and says nothing else less.
        view.update(cx, |view, cx| view.detach(0, cx));
        assert!(said_of(&terminal, &["ada.png"], cx).is_empty(), "the refusal is gone with its card: {:?}", all_notes(&terminal, cx));
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&copy), cx));
        let notes = all_notes(&terminal, cx);
        assert!(notes.iter().any(|line| line == "an older note of another thing") && notes.iter().any(|line| line == "a later note of another thing"), "the other notes stay: {notes:?}");
        assert_eq!(view.read(cx).draft(cx), "look at both", "the words stay in the field");
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(said_count(), 1, "the message goes once, now that nothing in the field is missing");
        assert!(said_of(&terminal, &["ada.png"], cx).is_empty(), "and the Thread does not say that a file is not there");
    })
    .unwrap();
}

#[gpui_kit::test]
fn each_missing_file_keeps_its_own_refusal_until_its_own_card_is_settled(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-refusal-many");
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("draft-refusal-many");
    let (one, two, three) = (dir.join("one.txt"), dir.join("two.txt"), dir.join("three.txt"));
    let keys = cx.update(|cx| view.read(cx).current_draft_keys(cx));
    scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { text: "all three".into(), files: vec![text(&one), text(&two), text(&three)], ..Default::default() }).unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.draft_keys.clear();
            view.draft_restore(window, cx);
        });
        forget_told();
        let names = ["one.txt", "two.txt", "three.txt"];
        view.update(cx, |view, cx| view.send(window, cx));
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(said_of(&terminal, &names, cx).len(), 3, "each of the files is said once, though the press was made twice");
        // The first card is taken off: only its refusal goes.
        view.update(cx, |view, cx| view.detach(0, cx));
        let left = said_of(&terminal, &names, cx);
        assert!(left.len() == 2 && left.iter().all(|line| !line.contains("one.txt")), "the other two are still said: {left:?}");
        // The second file is back, and attached: its refusal goes, and the third card keeps its own.
        std::fs::write(&two, "back\n").unwrap();
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&two), cx));
        let left = said_of(&terminal, &names, cx);
        assert!(left.len() == 1 && left[0].contains("three.txt"), "only the file that is still not there is said: {left:?}");
        assert!(view.read(cx).is_missing(&text(&three)), "and its card is still the card of a file that is not there");
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(said_count(), 0, "nothing goes while that card is in the field");
        assert_eq!(said_of(&terminal, &names, cx).len(), 1, "and it is said once");
    })
    .unwrap();
}

#[gpui_kit::test]
fn two_missing_files_of_one_name_share_one_refusal_until_the_last_of_them_is_settled(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-refusal-twins");
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let (first, second) = (crate::testkit::scratch::fresh("draft-refusal-twin-a"), crate::testkit::scratch::fresh("draft-refusal-twin-b"));
    let (one, two) = (first.join("shot.png"), second.join("shot.png"));
    let keys = cx.update(|cx| view.read(cx).current_draft_keys(cx));
    scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { text: "both shots".into(), files: vec![text(&one), text(&two)], ..Default::default() }).unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.draft_keys.clear();
            view.draft_restore(window, cx);
        });
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(said_of(&terminal, &["shot.png"], cx).len(), 1, "the note names the file and not its folder: two files of one name are one line");
        view.update(cx, |view, cx| view.detach(0, cx));
        assert_eq!(said_of(&terminal, &["shot.png"], cx).len(), 1, "the line stays while the other file is still not there");
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(said_of(&terminal, &["shot.png"], cx).len(), 1, "and a press says it once");
        view.update(cx, |view, cx| view.detach(0, cx));
        assert!(said_of(&terminal, &["shot.png"], cx).is_empty(), "it goes with the last of the cards");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_refusal_of_a_card_that_goes_aside_with_the_draft_goes_too_and_is_said_again_when_it_is_pressed_again(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-refusal-apart");
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("draft-refusal-apart");
    let (kept, gone) = (dir.join("kept.txt"), dir.join("ada.png"));
    std::fs::write(&kept, "one\n").unwrap();
    let keys = cx.update(|cx| view.read(cx).current_draft_keys(cx));
    scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { text: "a draft".into(), files: vec![text(&gone), text(&kept)], ..Default::default() }).unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.draft_keys.clear();
            view.draft_restore(window, cx);
        });
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(said_of(&terminal, &["ada.png"], cx).len(), 1, "the press was refused and said which file");
        // A message is changed: the draft goes aside with its cards, and the Thread does not go on saying that a file of the field is not there.
        let apart = view.update(cx, |view, cx| view.take_apart(cx));
        assert!(said_of(&terminal, &["ada.png"], cx).is_empty(), "the field holds the message now: the refusal of a card that is not in it goes");
        // The draft comes back whole, with its card, and the next press says it once.
        view.update(cx, |view, cx| view.bring_apart_back(apart, window, cx));
        assert_eq!(view.read(cx).attached(), [text(&gone), text(&kept)], "the draft and its card are as they were");
        assert!(view.read(cx).is_missing(&text(&gone)));
        forget_told();
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(said_count(), 0, "nothing goes while the card is in the field");
        assert_eq!(said_of(&terminal, &["ada.png"], cx).len(), 1, "and it is said once");
    })
    .unwrap();
}
