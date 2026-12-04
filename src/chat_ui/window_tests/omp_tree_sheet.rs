//! The window of the turns of omp's session over the Thread (`chat_ui::omp_sheets::tree`, `build72_omp_windows_2` q3): how it opens (typed `/tree` and
//! `/branch`, Escape twice on an empty field), what it lists (the way first, the whole tree after it, dropped turns quiet), and what a pick does
//! (the Thread goes back to just before the turn, as the arrow under a message does, or the window says in words why not). No agent runs: what omp
//! says of its tree is told to the Thread's log as the program tells it, and the Thread says it is omp.

use super::*;
use crate::chat::TreeTurn;
use std::time::Duration;

/// What the window says when it does not go back, as words that a person reads: the tests hold them.
const UNEVEN: &str = "The Thread and omp do not agree on how many turns there have been, so nothing was changed.";
const OTHER_WORDS: &str = "The Thread says something else at that turn than omp does, so nothing was changed.";
const NO_ANSWER: &str = "omp did not answer. The session may be too long for this window to read.";
const OTHERS_LOST: &str = "The other branches could not be read.";

/// The Thread of omp, ready, in the folder `/w`, with a finished turn for each of `texts`.
fn tree_thread(cx: &mut TestAppContext, who: &str, texts: &[&str]) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut events = vec![Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) }];
    for text in texts {
        events.push(Event::User { text: (*text).into(), queued: false, files: Vec::new() });
        events.push(Event::Said { text: "An answer.".into(), fresh: true });
        events.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    let (guard, handle, terminal, view) = slash_window(cx, events);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/w"))));
    cx.update(crate::app::bind_keys);
    (guard, handle, terminal, view)
}

fn turn(id: &str, parent: Option<&str>, text: &str, on_path: bool) -> TreeTurn {
    TreeTurn { id: id.into(), parent: parent.map(str::to_string), text: text.into(), at: None, on_path }
}

/// The three turns of the way, as omp's `get_branch_messages` tells them.
fn the_way() -> Vec<TreeTurn> {
    vec![turn("u1", None, "first", true), turn("u2", Some("u1"), "second", true), turn("u3", Some("u2"), "third", true)]
}

/// The whole tree: the way, and two turns of a branch that was dropped at the second.
fn the_tree() -> Vec<TreeTurn> {
    vec![
        turn("u1", None, "first", true),
        turn("u2", Some("u1"), "second", true),
        turn("u3", Some("u2"), "third", true),
        turn("u4", Some("u2"), "second, said another way", false),
        turn("u5", Some("u4"), "and then something else", false),
    ]
}

/// omp tells the Thread's log what it read of the tree, as the program does.
fn omp_says(cx: &mut TestAppContext, terminal: &Entity<Terminal>, turns: Vec<TreeTurn>, complete: bool, error: Option<&str>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Tree { turns, append: false, complete, error: error.map(str::to_string) }], cx);
            // The pane says so when output has come in, as `Room::hears` does.
            cx.notify();
        })
    });
    cx.run_until_parked();
}

fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| write_and_send(view, text, window, cx)).unwrap();
    cx.run_until_parked();
}

fn report(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> String {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        view.read(cx).picker_sheet_report(cx).expect("the window is open")
    })
    .unwrap()
}

fn is_shut(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, _, cx| view.read(cx).picker_sheet_report(cx).is_none()).unwrap()
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keys, cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// A key pressed with the keyboard in the field of the Thread, as a person does it.
fn press_in_the_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.focus(window, cx)));
        window.press(keys, cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// The place in the Thread's items of its n-th message of the person.
fn message_at(cx: &mut TestAppContext, terminal: &Entity<Terminal>, n: usize) -> usize {
    cx.update(|cx| {
        let log = terminal.read(cx).chat().expect("a conversation");
        log.items.iter().enumerate().filter(|(_, item)| matches!(item, Item::User { queued: false, .. })).nth(n).map(|(at, _)| at).expect("that message")
    })
}

#[gpui_kit::test]
fn typed_tree_opens_the_window_asks_omp_for_the_tree_and_shows_the_way_first_and_the_whole_tree_after(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = tree_thread(cx, "omp", &["first", "second", "third"]);
    forget_told();
    typed(cx, handle, &view, "/tree");
    let opened = report(cx, handle, &view);
    assert!(opened.starts_with("picker omp-tree: Session tree | reading"), "{opened}");
    assert_eq!(said_so(), [chat::Input::ReadTree], "omp is asked for the tree, and no word of the command goes to the model: {:?}", said_so());
    cx.update_window(handle, |_, _, cx| assert_eq!(view.read(cx).draft(cx), "", "the field is emptied, as for any command that was run")).unwrap();
    // The way comes first.
    omp_says(cx, &terminal, the_way(), false, None);
    let way = report(cx, handle, &view);
    assert!(way.contains("| ready |") && way.contains("| 3 turns |") && way.contains("rows [first | second | third]"), "{way}");
    assert!(way.contains("note \"Reading the other branches\u{2026}\""), "the window says that the rest is on its way: {way}");
    // The whole tree after it.
    omp_says(cx, &terminal, the_tree(), true, None);
    let whole = report(cx, handle, &view);
    assert!(whole.contains("| 5 turns |") && whole.contains("buttons [Close, Go back to here]"), "{whole}");
    assert!(whole.contains("note \"Go back to just before a turn: its words come back into the field.\""), "{whole}");
    let rows = cx.update(|cx| view.read(cx).picker_sheet_rows(cx));
    let expected: Vec<(usize, bool, Vec<String>, String)> = vec![
        (0, false, vec![], "first".into()),
        (0, false, vec!["fork".into()], "second".into()),
        (1, false, vec![], "third".into()),
        (1, true, vec!["dropped".into()], "second, said another way".into()),
        (1, true, vec!["dropped".into()], "and then something else".into()),
    ];
    assert_eq!(rows, expected, "a fork stands one step in, a dropped turn is quiet and says so");
}

#[gpui_kit::test]
fn typed_branch_is_the_same_list_called_rewind_and_words_after_the_command_are_searched_for(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = tree_thread(cx, "omp", &["first", "second", "third"]);
    typed(cx, handle, &view, "/branch third");
    omp_says(cx, &terminal, the_tree(), true, None);
    let said = report(cx, handle, &view);
    assert!(said.starts_with("picker omp-tree: Rewind | ready"), "{said}");
    assert!(said.contains("search \"third\"") && said.contains("rows [third]"), "the words go into the search: {said}");
}

#[gpui_kit::test]
fn return_on_a_turn_of_the_way_takes_the_thread_back_to_just_before_it_and_puts_its_words_in_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = tree_thread(cx, "omp", &["first", "second", "third"]);
    let (seen, _listening) = watch_events(&view, cx);
    typed(cx, handle, &view, "/tree");
    omp_says(cx, &terminal, the_tree(), true, None);
    press(cx, handle, "down");
    let lit = report(cx, handle, &view);
    assert!(lit.contains("lit second"), "{lit}");
    // Where the second message stands in the Thread before it is taken away.
    let second = message_at(cx, &terminal, 1);
    forget_told();
    press(cx, handle, "enter");
    assert!(is_shut(cx, handle, &view), "the window goes away");
    assert_eq!(*seen.borrow(), [format!("restart {second} false")], "the Thread goes back as the arrow under that message does: {:?}", seen.borrow());
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).draft(cx), "second", "its words are in the field, to be said again or changed");
        let log = terminal.read(cx).chat().expect("a conversation");
        assert_eq!(log.items.len(), second, "the Thread shows only what came before it");
    })
    .unwrap();
}

// Mended to the new fact: a turn of a dropped branch was refused in words and the window stayed open (`a_dropped_turn_is_refused_in_words_and_the_window_stays_open_for_another_pick`);
// since omp can move its place inside the session (`navigate_tree`) the window goes away and omp is asked to stand at the turn.
#[gpui_kit::test]
fn a_turn_of_another_branch_is_gone_to_by_asking_omp_to_stand_there_and_the_window_goes_away(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = tree_thread(cx, "omp", &["first", "second", "third"]);
    let (seen, _listening) = watch_events(&view, cx);
    typed(cx, handle, &view, "/tree");
    omp_says(cx, &terminal, the_tree(), true, None);
    for _ in 0..3 {
        press(cx, handle, "down");
    }
    assert!(report(cx, handle, &view).contains("lit second, said another way"));
    forget_told();
    press(cx, handle, "enter");
    assert!(is_shut(cx, handle, &view), "the window goes away");
    assert_eq!(said_so(), [chat::Input::GoToTurn { id: "u4".into() }], "omp is asked to stand at the turn, by its own name for it");
    assert!(seen.borrow().is_empty(), "the Thread is not cut here: omp tells it again when it has moved: {:?}", seen.borrow());
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(terminal.read(cx).chat().expect("a conversation").items.len(), 9, "the Thread is as it was until omp has answered");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_turn_of_another_branch_is_not_gone_to_while_the_agent_works(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = tree_thread(cx, "omp", &["first", "second", "third"]);
    typed(cx, handle, &view, "/tree");
    omp_says(cx, &terminal, the_tree(), true, None);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 1 }], cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
    for _ in 0..3 {
        press(cx, handle, "down");
    }
    forget_told();
    press(cx, handle, "enter");
    assert!(said_so().is_empty(), "nothing is asked of omp: {:?}", said_so());
    let said = report(cx, handle, &view);
    assert!(said.contains("note \"Stop what the agent is doing, or answer it, and then go back.\""), "{said}");
}

#[gpui_kit::test]
fn a_thread_and_a_session_that_do_not_agree_are_not_gone_back_in_and_nothing_is_changed(cx: &mut TestAppContext) {
    // omp has three turns on its way and the Thread shows two.
    let (_guard, handle, terminal, view) = tree_thread(cx, "omp", &["first", "second"]);
    let (seen, _listening) = watch_events(&view, cx);
    typed(cx, handle, &view, "/tree");
    omp_says(cx, &terminal, the_way(), true, None);
    press(cx, handle, "enter");
    let said = report(cx, handle, &view);
    assert!(said.contains(&format!("note \"{}\"", UNEVEN)), "{said}");
    assert!(seen.borrow().is_empty());
}

#[gpui_kit::test]
fn words_that_differ_at_the_place_are_not_gone_back_in_either(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = tree_thread(cx, "omp", &["first", "second", "third"]);
    let (seen, _listening) = watch_events(&view, cx);
    typed(cx, handle, &view, "/tree");
    let mut way = the_way();
    way[1].text = "something else entirely".into();
    omp_says(cx, &terminal, way, true, None);
    press(cx, handle, "down");
    press(cx, handle, "enter");
    let said = report(cx, handle, &view);
    assert!(said.contains(&format!("note \"{}\"", OTHER_WORDS)), "{said}");
    assert!(seen.borrow().is_empty());
}

#[gpui_kit::test]
fn an_agent_at_work_is_not_taken_back_under_its_own_feet(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = tree_thread(cx, "omp", &["first", "second", "third"]);
    let (seen, _listening) = watch_events(&view, cx);
    typed(cx, handle, &view, "/tree");
    omp_says(cx, &terminal, the_way(), true, None);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 1 }], cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
    press(cx, handle, "enter");
    let said = report(cx, handle, &view);
    assert!(said.contains("note \"Stop what the agent is doing, or answer it, and then go back.\""), "{said}");
    assert!(seen.borrow().is_empty(), "{:?}", seen.borrow());
}

#[gpui_kit::test]
fn an_omp_that_does_not_answer_is_told_in_words_after_the_wait(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = tree_thread(cx, "omp", &["first"]);
    typed(cx, handle, &view, "/tree");
    assert!(report(cx, handle, &view).contains("| reading |"));
    cx.executor().advance_clock(Duration::from_secs(9));
    cx.run_until_parked();
    let said = report(cx, handle, &view);
    assert!(said.contains(&format!("failed: {}", NO_ANSWER)), "{said}");
}

#[gpui_kit::test]
fn when_only_the_way_comes_the_rows_stay_and_the_line_says_the_other_branches_are_lost(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = tree_thread(cx, "omp", &["first", "second", "third"]);
    typed(cx, handle, &view, "/tree");
    omp_says(cx, &terminal, the_way(), false, None);
    cx.executor().advance_clock(Duration::from_secs(9));
    cx.run_until_parked();
    let said = report(cx, handle, &view);
    assert!(said.contains("| ready |") && said.contains("rows [first | second | third]"), "{said}");
    assert!(said.contains(&format!("note \"{}\"", OTHERS_LOST)), "{said}");
    // A tree that comes late is still shown.
    omp_says(cx, &terminal, the_tree(), true, None);
    let late = report(cx, handle, &view);
    assert!(late.contains("| 5 turns |"), "{late}");
}

#[gpui_kit::test]
fn a_tree_that_omp_could_not_read_is_the_failure_of_the_window_with_the_reason(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = tree_thread(cx, "omp", &["first"]);
    typed(cx, handle, &view, "/tree");
    omp_says(cx, &terminal, Vec::new(), true, Some("session is closed"));
    let said = report(cx, handle, &view);
    assert!(said.contains("failed: omp could not read the tree of this session: session is closed"), "{said}");
}

#[gpui_kit::test]
fn a_tree_from_an_earlier_reading_is_not_shown_in_a_window_that_is_asking_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = tree_thread(cx, "omp", &["first", "second", "third"]);
    typed(cx, handle, &view, "/tree");
    omp_says(cx, &terminal, the_tree(), true, None);
    assert!(report(cx, handle, &view).contains("| 5 turns |"));
    press(cx, handle, "escape");
    assert!(is_shut(cx, handle, &view));
    typed(cx, handle, &view, "/tree");
    let again = report(cx, handle, &view);
    assert!(again.contains("| reading |"), "what the log kept of the last reading is not this one's: {again}");
    omp_says(cx, &terminal, the_way(), false, None);
    assert!(report(cx, handle, &view).contains("| 3 turns |"));
}

#[gpui_kit::test]
fn the_window_does_not_exist_in_a_thread_of_another_agent(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = tree_thread(cx, "Claude Code", &["first", "second"]);
    forget_told();
    typed(cx, handle, &view, "/tree");
    assert!(is_shut(cx, handle, &view), "it is omp's window");
    assert!(!said_so().contains(&chat::Input::ReadTree), "{:?}", said_so());
}

#[gpui_kit::test]
fn escape_twice_on_an_empty_field_of_omp_opens_the_rewind_and_one_alone_does_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = tree_thread(cx, "omp", &["first", "second", "third"]);
    forget_told();
    press_in_the_field(cx, handle, &view, "escape");
    assert!(is_shut(cx, handle, &view), "the first Escape stays what it was");
    assert!(said_so().is_empty(), "{:?}", said_so());
    press_in_the_field(cx, handle, &view, "escape");
    let said = report(cx, handle, &view);
    assert!(said.starts_with("picker omp-tree: Rewind | reading"), "{said}");
    assert_eq!(said_so(), [chat::Input::ReadTree]);
    omp_says(cx, &terminal, the_tree(), true, None);
    assert!(report(cx, handle, &view).contains("| 5 turns |"));
    press(cx, handle, "escape");
    assert!(is_shut(cx, handle, &view), "one Escape closes it");
}

#[gpui_kit::test]
fn two_escapes_that_are_far_apart_are_two_single_ones(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = tree_thread(cx, "omp", &["first"]);
    press_in_the_field(cx, handle, &view, "escape");
    crate::widgets::advance_clock(Duration::from_millis(900));
    press_in_the_field(cx, handle, &view, "escape");
    assert!(is_shut(cx, handle, &view), "the second came too late to be a double one");
    // But it is the first of a new pair.
    press_in_the_field(cx, handle, &view, "escape");
    assert!(!is_shut(cx, handle, &view));
}

#[gpui_kit::test]
fn escape_twice_does_nothing_where_there_are_words_in_the_field_or_the_agent_works_or_it_is_another_agent(cx: &mut TestAppContext) {
    // Words in the field: Escape is not the rewind's.
    let (_guard, handle, _terminal, view) = tree_thread(cx, "omp", &["first"]);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("some words", window, cx))).unwrap();
    press_in_the_field(cx, handle, &view, "escape");
    press_in_the_field(cx, handle, &view, "escape");
    assert!(is_shut(cx, handle, &view));
}

#[gpui_kit::test]
fn escape_that_stops_the_agent_does_not_count_for_a_double_one(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = tree_thread(cx, "omp", &["first"]);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 1 }], cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
    press_in_the_field(cx, handle, &view, "escape");
    press_in_the_field(cx, handle, &view, "escape");
    assert!(is_shut(cx, handle, &view), "an Escape that stops the agent is not the first of a pair");
}

// Mended to the new fact (2026-12-05): a double Escape in the Thread of another agent opens the edit of its last message (`escape_edit.rs`), so what this holds is that it opens none
// of omp's windows and asks omp nothing.
#[gpui_kit::test]
fn escape_twice_in_a_thread_of_another_agent_opens_no_window_of_omp_and_asks_it_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = tree_thread(cx, "Claude Code", &["first"]);
    forget_told();
    press_in_the_field(cx, handle, &view, "escape");
    press_in_the_field(cx, handle, &view, "escape");
    assert!(is_shut(cx, handle, &view));
    assert!(said_so().is_empty(), "{:?}", said_so());
}
