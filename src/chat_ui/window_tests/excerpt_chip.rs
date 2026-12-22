//! The chip of words that were selected in a Terminal, in the field of a Thread: ONE chip for each quote, holding the selected words and nothing else; a second quote is a second chip, after
//! the files that are there; the same quote twice is one; a chip is taken off and put back alone; a draft that comes back from the disk has the chips as files and calls them again by their
//! files; and a Thread that cannot read a file of this computer takes none. A quote that a narrow row has no room for stays one press or Enter away, in the list that `More` opens. What the rules
//! under the chip are is `view_excerpt/tests.rs`, and how a quote comes from the Terminal is `terminal/excerpt/tests.rs` and `workspace::excerpt_window_tests`.
use super::attach_row::keys::{enter, focus_stop, frames, keyboard_in};
use super::attach_row::{attached, chip_says, settled};
use super::edit_and_revert::drawn_at;
use super::message_time::{Boxes, at, middle, size_to};
use super::small_hands::press;
use super::*;
use crate::chat_ui::attach_row::Strip;
use crate::cmdblocks::Part;
use crate::config::ThreadWidth;
use crate::excerpt::{self, Capture, Record, Run};
use crate::scrollsave::{self, ChatDraft};
use gpui_kit::MouseButton;

/// A quote of `words` taken from the output of `command`, which began at `started`, in the pane of a Project that no Thread of these tests works in.
fn quote(words: &str, command: &str, started: u64) -> Capture {
    let run = Run { started, digest: excerpt::digest(command), part: Part::Output, first: 1, lines: 1, command: Some(command.to_string()), exit: Some(0), twin: false, serial: None, cwd: None, output: None };
    Capture::new(words, Record { pane: 7, run: Some(run), project: Some("/projects/secret-app".to_string()), at: started }).expect("words to quote")
}

/// A quote of `words` that lay in no run of a command (the selection began in a prompt, or ran over two commands, or the shell marks nothing): the words are kept, and there is nowhere to go back to.
fn loose(words: &str) -> Capture {
    Capture::new(words, Record { pane: 7, run: None, project: Some("/projects/secret-app".to_string()), at: 1 }).expect("words to quote")
}

/// The quotes that the Thread asked the window to show the lines of, by their files, in the order it asked.
fn excerpts_asked_for(cx: &mut TestAppContext, view: &Entity<ChatView>) -> std::rc::Rc<std::cell::RefCell<Vec<String>>> {
    let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let heard = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::ExcerptSource(path) = event {
                heard.borrow_mut().push(path.clone());
            }
        })
        .detach()
    });
    asked
}

/// The places, among the four files of the test, of the ones that a frame leaves out of the row: a file is drawn as `chat-file-{n}` and a quote as `chat-excerpt-{n}`.
fn left_out(found: &Boxes) -> Vec<usize> {
    (0..4).filter(|n| !found.contains_key(&format!("chat-file-{n}")) && !found.contains_key(&format!("chat-excerpt-{n}"))).collect()
}

/// What a hand does to reach a file that the row left out: a press on the chip `More`, and a press on the line of that file in the list that opens.
fn reach_by_press(cx: &mut TestAppContext, handle: AnyWindowHandle, place: usize) {
    let found = settled(cx, handle);
    let (x, y) = middle(at(&found, "chat-file-more"));
    press(cx, handle, x, y, MouseButton::Left, 1);
    let list = settled(cx, handle);
    let (line_x, line_y) = middle(at(&list, &format!("chat-file-list-{place}")));
    press(cx, handle, line_x, line_y, MouseButton::Left, 1);
    frames(cx, handle);
}

/// What the keyboard does to reach it: Enter on the chip, Down to the line of that file, and Enter on the line.
fn reach_by_key(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, place: usize) {
    focus_stop(cx, handle, view, "chat-file-more");
    enter(cx, handle);
    for _ in 0..=place {
        cx.simulate_keystrokes(handle, "down");
    }
    cx.run_until_parked();
    assert_eq!(keyboard_in(cx, handle, view), format!("chat-file-list-{place}"), "the line of the file has the keyboard");
    enter(cx, handle);
}

/// The last of the four files, a quote that the row has left out, is reached from the list that `More` opens: by a press, with the keyboard in the line to write in, and by the keyboard, from the chip.
/// Each asks the window once, for the lines of that quote and no other, and the list goes: the keyboard is in the line to write in after the press and on the chip after the keys, where it was.
fn the_last_quote_is_reached(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, asked: &std::rc::Rc<std::cell::RefCell<Vec<String>>>, last: &str) {
    asked.borrow_mut().clear();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.focus.clone(), cx))).unwrap();
    frames(cx, handle);
    reach_by_press(cx, handle, 3);
    assert_eq!(*asked.borrow(), [last.to_string()], "a press on the line of the last quote asks for its lines, and for no other's");
    assert!(!settled(cx, handle).keys().any(|name| name.starts_with("chat-file-list")), "the list is put away");
    assert_eq!(keyboard_in(cx, handle, view), "field", "the keyboard is in the line to write in, where it was");
    // The list is opened a second time, and the line is still there.
    reach_by_key(cx, handle, view, 3);
    assert_eq!(*asked.borrow(), [last.to_string(), last.to_string()], "Enter on the line asks for the same lines");
    assert!(!settled(cx, handle).keys().any(|name| name.starts_with("chat-file-list")), "the list is put away");
    assert_eq!(keyboard_in(cx, handle, view), "chat-file-more", "the keyboard is on the chip that opened the list");
}

#[gpui_kit::test]
fn a_quote_is_one_chip_that_holds_the_selected_words_and_the_next_is_another_after_the_files_that_are_there(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("excerpt-more-list");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    forget_told();
    let plain = a_file("excerpt-notes.txt");
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&plain), cx));
        let (first, second) = (quote("alpha\nbeta", "seq 1 2", 11_000), quote("gamma", "make", 12_000));
        assert!(view.update(cx, |view, cx| view.add_excerpt(&first, cx)));
        assert!(view.update(cx, |view, cx| view.add_excerpt(&second, cx)));
        let field = view.read(cx);
        let paths = field.attached();
        assert_eq!(paths.len(), 3);
        assert_eq!(Path::new(&paths[0]), plain.as_path(), "the file that was there stays first, and the quotes come after it in the order they were put in");
        assert_eq!(std::fs::read_to_string(&paths[1]).unwrap(), "alpha\nbeta\n", "the words that were selected and no others");
        assert_eq!(std::fs::read_to_string(&paths[2]).unwrap(), "gamma\n");
        let kinds: Vec<Option<context::Kind>> = field.files.iter().map(|file| file.pill.as_ref().map(|pill| pill.kind)).collect();
        assert_eq!(kinds, [None, Some(context::Kind::Excerpt), Some(context::Kind::Excerpt)], "one chip for each quote, and the plain file is no chip");
        let name = |at: usize| Path::new(&paths[at]).file_name().unwrap().to_string_lossy().into_owned();
        assert!(name(1).starts_with("excerpt-") && name(2).starts_with("excerpt-") && name(1) != name(2), "{} {}", name(1), name(2));
        assert!(field.draft(cx).is_empty(), "no word of it is in the field: {:?}", field.draft(cx));
        assert!(said_so().is_empty(), "nothing is said to the agent until Send is pressed: {:?}", said_so());
        // The same quote again is the same file and the same chip.
        assert!(view.update(cx, |view, cx| view.add_excerpt(&first, cx)));
        assert_eq!(view.read(cx).attached(), paths);
        // The same words printed by another run of the command are another quote.
        let again = quote("alpha\nbeta", "seq 1 2", 13_000);
        assert!(view.update(cx, |view, cx| view.add_excerpt(&again, cx)));
        assert_eq!(view.read(cx).attached().len(), 4);
        // Mended to the new fact: the files go along in ONE row (`attach_row`), and in the normal column the four cards (the file and three quotes) no longer stand side by side. What the row has no room
        // for is counted by `More N`, which opens the complete list, so in any width no file is lost from the row: each is drawn or counted.
        let compact = drawn_at(window, cx, 860.0);
        let standing = (0..4).filter(|at| compact.contains_key(&format!("chat-file-{at}")) || compact.contains_key(&format!("chat-excerpt-{at}"))).count();
        let counted: usize = compact.keys().find_map(|name| name.strip_prefix("chat-file-more-words-more-")).and_then(|count| count.parse().ok()).unwrap_or(0);
        assert_eq!(standing + counted, 4, "{:?}", compact.keys().collect::<Vec<_>>());
        // A pane of the Wide step has the room for all four, and then each quote is a chip of its own, drawn, as it was held before.
        view.update(cx, |view, cx| view.set_column_look(ThreadWidth::Wide, false, cx));
        let drawn = drawn_at(window, cx, 1100.0);
        assert!(drawn.contains_key("chat-excerpt-1") && drawn.contains_key("chat-excerpt-2") && drawn.contains_key("chat-excerpt-3"), "{:?}", drawn.keys().collect::<Vec<_>>());
        assert!(!drawn.contains_key("chat-excerpt-0"), "the plain file has a card of its own");
        view.update(cx, |view, cx| view.set_column_look(ThreadWidth::Normal, false, cx));
    })
    .unwrap();
    // What `More N` counts is still within reach. The complete list that the chip opens has a line for each file, and the line of a quote asks the window for the lines it was taken from, as its chip does:
    // by a press and by the keyboard, at the width of the compact row above, in a narrow pane that leaves out more, and after the draft has come back from the disk.
    let paths = attached(cx, handle, &view);
    // The last quote has the words and the command of the first, and was printed by another run: its source is its own run's, and no other file is it.
    let started = |path: &str| excerpt::record_of(path).and_then(|record| record.run).map(|run| run.started);
    assert_eq!((started(&paths[1]), started(&paths[3])), (Some(11_000), Some(13_000)));
    let asked = excerpts_asked_for(cx, &view);
    size_to(cx, handle, 860.0, 760.0);
    let found = settled(cx, handle);
    assert_eq!(chip_says(&found, "chat-file-more").unwrap_or(0), left_out(&found).len(), "the chip counts what the row leaves out: {:?}", found.keys().collect::<Vec<_>>());
    // Where the compact row leaves the last quote out, it is behind `More`. Where it has room for it, its chip is drawn and a press on that is what the other tests do.
    if left_out(&found).contains(&3) {
        the_last_quote_is_reached(cx, handle, &view, &asked, &paths[3]);
    }
    // A narrow pane has room for the first card and leaves the quotes out.
    size_to(cx, handle, 380.0, 760.0);
    let found = settled(cx, handle);
    assert!(left_out(&found).contains(&3) && chip_says(&found, "chat-file-more").is_some(), "the narrow row leaves the last quote out and counts it: {:?}", found.keys().collect::<Vec<_>>());
    the_last_quote_is_reached(cx, handle, &view, &asked, &paths[3]);
    assert_eq!(attached(cx, handle, &view), paths, "nothing was taken off");
    // The window comes up again with the draft that was kept: the chips come back from their files, the narrow row leaves the last quote out and counts it, the line of the list is called by what
    // the chip of that quote says and not by the name of its file, and the line is reached as before.
    cx.update_window(handle, |_, window, cx| {
        let keys = view.read(cx).current_draft_keys(cx);
        scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { text: "why does this fail".into(), files: paths.clone(), ..Default::default() }).unwrap();
        view.update(cx, |view, _| {
            view.files.clear();
            view.draft_edited = false;
            view.draft_keys.clear();
        });
        view.update(cx, |view, cx| view.draft_restore(window, cx));
    })
    .unwrap();
    assert_eq!(attached(cx, handle, &view), paths, "the draft comes back with every quote");
    let found = settled(cx, handle);
    assert!(left_out(&found).contains(&3) && chip_says(&found, "chat-file-more").is_some(), "the last quote is behind the chip again: {:?}", found.keys().collect::<Vec<_>>());
    let lines = cx.update_window(handle, |_, _, cx| view.read(cx).attach_entries(Strip::draft(), cx)).unwrap();
    assert_eq!(lines.len(), 4);
    assert_eq!(Some(lines[3].label.name.clone()), view_excerpt::sent_words(&paths[3]).map(|words| words.label), "the line of a quote that came back is called by what its chip says");
    the_last_quote_is_reached(cx, handle, &view, &asked, &paths[3]);
}

#[gpui_kit::test]
fn a_message_carries_the_quotes_as_files_in_their_order_and_nothing_of_where_they_came_from(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    forget_told();
    let plain = a_file("excerpt-notes-sent.txt");
    cx.update_window(handle, |_, window, cx| {
        let (first, second) = (quote("one", "deploy --verbose", 21_000), quote("two", "make test", 22_000));
        assert!(view.update(cx, |view, cx| view.add_excerpt(&first, cx)));
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&plain), cx));
        assert!(view.update(cx, |view, cx| view.add_excerpt(&second, cx)));
        let paths = view.read(cx).attached();
        assert_eq!(paths.len(), 3);
        super::menus_and_slash::write_and_send(&view, "compare these", window, cx);
        // The files go in the order they stand in, with the words of the person and nothing else.
        assert_eq!(said_so(), [chat::Input::Say { text: "compare these".into(), files: paths.clone() }]);
        let wire = serde_json::to_string(&said_so()[0]).unwrap();
        for unselected in ["deploy", "make test", "secret-app", "verbose"] {
            assert!(!wire.contains(unselected), "what goes to the agent is the words and their files: {unselected} is in {wire}");
        }
        // The record of where the words came from is kept apart from the folder whose files an agent is let read without being asked.
        for path in paths.iter().filter(|path| view_excerpt::is_excerpt(path)) {
            let record = excerpt::record_path(Path::new(path));
            assert_ne!(record.parent(), Path::new(path).parent(), "{record:?} stands beside {path}");
            assert_ne!(record.parent(), Some(chat::context_dir().as_path()));
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_chip_is_taken_off_alone_and_undo_puts_it_back_where_it_stood(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, _, cx| {
        for (words, command, started) in [("one", "a", 31_000), ("two", "b", 32_000), ("three", "c", 33_000)] {
            assert!(view.update(cx, |view, cx| view.add_excerpt(&quote(words, command, started), cx)));
        }
        let all = view.read(cx).attached();
        view.update(cx, |view, cx| view.detach(1, cx));
        assert_eq!(view.read(cx).attached(), [all[0].clone(), all[2].clone()], "only the chip that was taken off is gone");
        assert!(std::path::Path::new(&all[1]).is_file(), "and its words are kept, for Undo");
        assert!(view.update(cx, |view, cx| view.put_back_chip(cx)), "Undo puts it back");
        assert_eq!(view.read(cx).attached(), all, "in the place it stood");
        assert!(!view.update(cx, |view, cx| view.put_back_chip(cx)), "and there is nothing more to put back");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_draft_that_comes_back_from_the_disk_has_the_chips_as_files_and_calls_them_again_by_their_files(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let made = quote("alpha", "seq 1 2", 41_000);
        assert!(view.update(cx, |view, cx| view.add_excerpt(&made, cx)));
        // A draft that was saved keeps the paths of its files and no more: its pills are made again from the files.
        let path = view.update(cx, |view, _| {
            view.files[0].pill = None;
            view.files[0].path.clone()
        });
        let drawn = frames_of(window, cx);
        assert!(drawn.contains_key("chat-excerpt-0"), "the chip of a quote is known by its file: {:?}", drawn.keys().collect::<Vec<_>>());
        let words = view_excerpt::sent_words(&path).expect("the chip is called again by its file and its record");
        assert_eq!(words.label, "seq 1 2", "it is called by the command that printed the words");
        assert!(words.tip.contains("alpha"), "and says the words when it is rested on: {}", words.tip);
        // A quote whose record is gone keeps its words, and is called by them.
        let dir = chat::context_dir();
        std::fs::create_dir_all(&dir).unwrap();
        let bare = dir.join(format!("excerpt-{:08x}-0123456789ab.txt", std::process::id()));
        std::fs::write(&bare, "alpha beta\n").unwrap();
        let said = view_excerpt::sent_words(bare.to_str().unwrap()).expect("the words are the quote's whatever the record says");
        assert_eq!(said.label, "alpha beta", "a chip whose record is gone is called by its words");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_draft_that_comes_back_without_the_file_of_a_quote_keeps_its_words_and_the_chip_as_a_card_that_says_so(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("excerpt-gone-quote");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        assert!(view.update(cx, |view, cx| view.add_excerpt(&quote("alpha", "seq 1 2", 71_000), cx)));
        assert!(view.update(cx, |view, cx| view.add_excerpt(&quote("beta", "make", 72_000), cx)));
        let paths = view.read(cx).attached();
        assert_eq!(paths.len(), 2);
        // The draft that was kept has the words of the person and both quotes. The system tidies the temporary folder, where the words of a quote are, and the file of the second quote is gone.
        let keys = view.read(cx).current_draft_keys(cx);
        scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { text: "why does this fail".into(), files: paths.clone(), ..Default::default() }).unwrap();
        std::fs::remove_file(&paths[1]).unwrap();
        // The Thread reads its draft again, as a window that comes up does.
        view.update(cx, |view, _| {
            view.files.clear();
            view.draft_edited = false;
            view.draft_keys.clear();
        });
        view.update(cx, |view, cx| view.draft_restore(window, cx));
        let field = view.read(cx);
        assert_eq!(field.attached(), paths, "both quotes come back: the one whose file is gone as a card that says so, in its place");
        assert!(!field.is_missing(&paths[0]) && field.is_missing(&paths[1]));
        assert_eq!(field.draft(cx), "why does this fail", "the words of the draft come back whole");
        let stem = std::path::Path::new(&paths[1]).file_stem().and_then(|stem| stem.to_str()).unwrap_or_default().to_string();
        let words = super::super::draft_missing::missing_words(&paths[1]);
        assert!(!stem.is_empty() && !words.contains(&stem), "the card says what it was, and not the number that its file is called by: {words}");
        // The quote that is there is the chip that it was, and the other is a card of its own.
        let drawn = frames_of(window, cx);
        assert!(drawn.contains_key("chat-excerpt-0"), "{:?}", drawn.keys().collect::<Vec<_>>());
        assert!(drawn.contains_key("chat-file-1") && !drawn.contains_key("chat-excerpt-1"), "{:?}", drawn.keys().collect::<Vec<_>>());
        // What the next save writes still names both, so that the restart after this one finds the card again, and it can be taken off by the person.
        assert_eq!(view.read(cx).draft_now(cx).files, paths);
        view.update(cx, |view, cx| view.detach(1, cx));
        assert_eq!(view.read(cx).draft_now(cx).files, [paths[0].clone()], "and the draft forgets it only when the card is taken off");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_same_words_quoted_again_are_the_chip_again_where_the_card_of_their_gone_file_stood_and_once_more_adds_nothing(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("excerpt-quoted-again");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let (first, second, third) = (quote("alpha\nbeta", "seq 1 2", 111_000), quote("beta", "make", 112_000), quote("gamma", "ls -l", 113_000));
        for made in [&first, &second, &third] {
            assert!(view.update(cx, |view, cx| view.add_excerpt(made, cx)));
        }
        let paths = view.read(cx).attached();
        assert_eq!(paths.len(), 3);
        // What each chip said of where its words were taken from when the quote was taken.
        let heads: Vec<Option<String>> = view.read(cx).files.iter().map(|file| file.pill.as_ref().and_then(|pill| pill.tip.clone())).collect();
        assert!(heads.iter().all(Option::is_some), "{heads:?}");
        // The draft was kept with the three quotes and the words of the person. The file of the second is gone when the window comes up again: it is the card that says so, and the others are chips.
        let keys = view.read(cx).current_draft_keys(cx);
        scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { text: "why does this fail".into(), files: paths.clone(), ..Default::default() }).unwrap();
        std::fs::remove_file(&paths[1]).unwrap();
        view.update(cx, |view, _| {
            view.files.clear();
            view.draft_edited = false;
            view.draft_keys.clear();
        });
        view.update(cx, |view, cx| view.draft_restore(window, cx));
        assert_eq!(view.read(cx).attached(), paths);
        assert!(view.read(cx).is_missing(&paths[1]) && !view.read(cx).is_missing(&paths[0]) && !view.read(cx).is_missing(&paths[2]));
        // The person selects the same words of the same run again and quotes them: the file is written again under its name, and the card is the chip again, in its place and not after the others.
        assert!(view.update(cx, |view, cx| view.add_excerpt(&second, cx)));
        let field = view.read(cx);
        assert_eq!(field.attached(), paths, "once, where the card stood");
        assert!(!field.is_missing(&paths[1]), "the field no longer says that its file is not there");
        assert_eq!((field.files[1].size, field.files[1].lines), (5, Some(1)), "with what the file weighs now");
        assert_eq!(std::fs::read_to_string(&paths[1]).unwrap(), "beta\n");
        let drawn = frames_of(window, cx);
        assert!(drawn.contains_key("chat-excerpt-1") && !drawn.contains_key("chat-file-1"), "{:?}", drawn.keys().collect::<Vec<_>>());
        // Each of the three is the chip that it was, in the order the quotes were put in: called by the command of its own quote, and saying of its place what it said when the quote was taken.
        let called: Vec<Option<String>> = paths.iter().map(|path| view_excerpt::sent_words(path).map(|words| words.label)).collect();
        assert_eq!(called, [Some("seq 1 2".to_string()), Some("make".to_string()), Some("ls -l".to_string())]);
        for (path, head) in paths.iter().zip(&heads) {
            let said = view_excerpt::sent_words(path).expect("the words of each quote are there");
            assert!(said.tip.starts_with(head.as_deref().unwrap_or_default()), "{} / {head:?}", said.tip);
        }
        assert_eq!(view.read(cx).draft_now(cx).files, paths, "and the draft that the next window reads has the same three");
        // The same words once more are the same chip.
        assert!(view.update(cx, |view, cx| view.add_excerpt(&second, cx)));
        assert_eq!(view.read(cx).attached(), paths);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_quote_taken_again_with_a_run_stops_saying_its_lines_are_gone_and_no_other_chip_and_no_quote_without_a_run_changes_what_a_press_left(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        // A fresh selection: two quotes of runs of commands and one of words that lay in no run. None says that its lines are gone: only a press that found them so does.
        let (first, second, third) = (quote("alpha", "seq 1 2", 311_000), quote("beta", "make", 312_000), loose("gamma"));
        for made in [&first, &second, &third] {
            assert!(view.update(cx, |view, cx| view.add_excerpt(made, cx)));
        }
        let paths = view.read(cx).attached();
        assert_eq!(paths.len(), 3);
        assert!(paths.iter().all(|path| !excerpt::is_lost(path)));
        let tip = |path: &str| view_excerpt::sent_words(path).expect("the words of a quote").tip;
        let fresh: Vec<String> = paths.iter().map(|path| tip(path)).collect();
        // A press found the lines of the first two gone (their Terminal was out of sight): both chips say so.
        excerpt::mark_lost(&paths[0]);
        excerpt::mark_lost(&paths[1]);
        assert!(tip(&paths[0]) != fresh[0] && tip(&paths[1]) != fresh[1]);
        // The person selects the lines of the first again and quotes them: its mark goes, it is the chip that it was and no new chip, and the other is left as the press left it.
        assert!(view.update(cx, |view, cx| view.add_excerpt(&first, cx)));
        assert_eq!(view.read(cx).attached(), paths);
        assert!(!excerpt::is_lost(&paths[0]) && excerpt::is_lost(&paths[1]));
        assert_eq!(tip(&paths[0]), fresh[0]);
        // The same words taken from no run have no lines to go back to: they are kept as a chip of their own, with their words, and no mark is taken from any other chip.
        excerpt::mark_lost(&paths[0]);
        assert!(view.update(cx, |view, cx| view.add_excerpt(&loose("alpha"), cx)));
        let kept = view.read(cx).attached();
        assert_eq!(kept.len(), 4, "{kept:?}");
        assert_eq!(&kept[..3], &paths[..]);
        assert_eq!(std::fs::read_to_string(&kept[3]).unwrap(), "alpha\n");
        assert!(excerpt::is_lost(&paths[0]) && excerpt::is_lost(&paths[1]) && !excerpt::is_lost(&kept[3]));
        for path in &kept {
            excerpt::clear_lost(path);
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn after_a_restart_each_quote_has_its_own_source_and_one_whose_record_is_gone_says_so_until_it_is_taken_again(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("excerpt-restart-source");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let (first, second, third) = (quote("alpha", "seq 1 2", 321_000), quote("beta", "make", 322_000), loose("delta"));
        for made in [&first, &second, &third] {
            assert!(view.update(cx, |view, cx| view.add_excerpt(made, cx)));
        }
        let paths = view.read(cx).attached();
        assert_eq!(paths.len(), 3);
        let tip = |path: &str| view_excerpt::sent_words(path).expect("the words of a quote").tip;
        let fresh: Vec<String> = paths.iter().map(|path| tip(path)).collect();
        // The window comes up again with the draft that was kept: the chips come back from their files, each saying what it said, and a record that was kept for each is read again.
        let keys = view.read(cx).current_draft_keys(cx);
        scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { text: "why does this fail".into(), files: paths.clone(), ..Default::default() }).unwrap();
        view.update(cx, |view, _| {
            view.files.clear();
            view.draft_edited = false;
            view.draft_keys.clear();
        });
        view.update(cx, |view, cx| view.draft_restore(window, cx));
        assert_eq!(view.read(cx).attached(), paths);
        let restored: Vec<String> = paths.iter().map(|path| tip(path)).collect();
        assert_eq!(restored, fresh, "no chip is another for the restart");
        // A press after the restart finds the lines of the second gone, and selecting them again clears that mark and no other.
        excerpt::mark_lost(&paths[1]);
        assert_ne!(tip(&paths[1]), fresh[1]);
        assert!(view.update(cx, |view, cx| view.add_excerpt(&second, cx)));
        assert_eq!(tip(&paths[1]), fresh[1]);
        assert_eq!(view.read(cx).attached(), paths);
        // The record of the first goes with the temporary folder: its chip is called by its words and says that its source is unavailable, which is all that is known; it does not say that it was
        // taken from no command. The chip of the words that lay in no run still says that, for its record says so.
        crate::testkit::small::lose_record(&paths[0]);
        let unknown = tip(&paths[0]);
        assert!(unknown.ends_with(tr!(excerpt::SOURCE_UNAVAILABLE)) && !unknown.contains(tr!(excerpt::NOT_ONE_COMMAND)), "{unknown}");
        assert_eq!(view_excerpt::sent_words(&paths[0]).map(|words| words.label).as_deref(), Some("alpha"));
        assert!(tip(&paths[2]).ends_with(tr!(excerpt::NOT_ONE_COMMAND)), "{}", tip(&paths[2]));
        assert_eq!(view.read(cx).attached(), paths, "the words stay in the draft whatever is kept of where they came from");
        // The same lines selected and quoted again write the record again: the chip is what it was.
        assert!(view.update(cx, |view, cx| view.add_excerpt(&first, cx)));
        assert_eq!(tip(&paths[0]), fresh[0]);
        assert_eq!(view_excerpt::sent_words(&paths[0]).map(|words| words.label).as_deref(), Some("seq 1 2"));
        assert_eq!(view.read(cx).attached(), paths);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_draft_whose_quotes_are_all_there_comes_back_as_the_chips_that_they_were_and_says_nothing(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("excerpt-kept-quote");
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        assert!(view.update(cx, |view, cx| view.add_excerpt(&quote("alpha", "seq 1 2", 81_000), cx)));
        let paths = view.read(cx).attached();
        let keys = view.read(cx).current_draft_keys(cx);
        scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { text: "and this".into(), files: paths.clone(), ..Default::default() }).unwrap();
        view.update(cx, |view, _| {
            view.files.clear();
            view.draft_edited = false;
            view.draft_keys.clear();
        });
        view.update(cx, |view, cx| view.draft_restore(window, cx));
        let field = view.read(cx);
        assert_eq!(field.attached(), paths, "the chip comes back with its file");
        assert!(!field.is_missing(&paths[0]), "and it is no card of a file that is not there");
        assert!(super::send_recovery::all_notes(&terminal, cx).is_empty(), "and nothing is said");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_on_another_computer_takes_no_chip_of_a_quote_and_keeps_nothing(cx: &mut TestAppContext) {
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, Vec::new());
    view.update(cx, |view, _| view.local = false);
    let added = cx.update(|cx| view.update(cx, |view, cx| view.add_excerpt(&quote("alpha", "ls", 51_000), cx)));
    assert!(!added, "a file of this computer is no file of that one");
    cx.update(|cx| assert!(view.read(cx).files.is_empty()));
}

#[gpui_kit::test]
fn a_press_on_the_chip_asks_the_window_to_show_where_the_words_were_taken_from(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let subscription = cx.update(|cx| {
        let heard = heard.clone();
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::ExcerptSource(path) = event {
                heard.borrow_mut().push(path.clone());
            }
        })
    });
    let path = cx
        .update_window(handle, |_, _, cx| {
            assert!(view.update(cx, |view, cx| view.add_excerpt(&quote("alpha", "ls", 61_000), cx)));
            let path = view.read(cx).attached().remove(0);
            view.update(cx, |view, cx| view.jump_to_excerpt(&path, cx));
            path
        })
        .unwrap();
    // An event is heard when the update that made it is over.
    cx.run_until_parked();
    assert_eq!(*heard.borrow(), [path], "the window is asked with the file that was pressed, which is how it finds the record");
    drop(subscription);
}
