//! A snoozed session whose agent asks while two stacks are shown side by side is woken ONCE, and a window that is closed in the middle of that comparison (after the screen it was on was lost)
//! comes back, from what the first window wrote, with: the same stacks and no comparison; the words of both compared Threads, and of the other two, each in its own field; each Thread read at
//! the message where it was read; each Thread begun again at its own first session, offering the turn that the restart cut and saying nothing by itself; and the snoozes as the question left
//! them (the session that asked is back once, the other three still sleep), also when the restarted Thread asks again.
//!
//! The two windows are windows of GPUI's test platform under ONE hold of the window lock, because the snoozes are one file for the whole process and nothing else may touch it between them.
//! Panes are stand-ins: no agent is run and no program is started, and what the second window's Threads are told is what an agent tells of a session that it goes back to (the rows, with no end
//! of a turn, and the word that the load is done). A real restart of the app, a real screen and a real agent are what a run on a Mac exercises, and none of that is here. No test here pins a
//! word, a size or a colour.

use super::*;
use crate::chat::How;
use crate::chat_ui::continue_where::{cut_and_offered, offered_to_go_on};
use crate::chat_ui::reading_file;

/// How many turns each Thread has said when the window is closed: three items each in the first window, so that a reader can stand well away from both ends of it.
const TURNS: usize = 20;

/// The items that the first and the third Thread are read at while they are side by side: far from each other and from both ends.
const FIRST_READ: usize = 22;
const THIRD_READ: usize = 37;

/// The turns of a Thread as the first window lives them: a message of the person, a short answer and the end of the turn.
fn lived(count: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..count {
        said.push(Event::User { text: format!("message {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {n}: what was found in the files, in a few words."), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// The same turns as the record of the session tells them to a window that comes later: two items to a turn, and no end of a turn.
fn told_again(count: usize) -> Vec<Event> {
    lived(count).into_iter().filter(|event| !matches!(event, Event::Done { .. })).collect()
}

/// The turn that an item belongs to, where each turn has `to_a_turn` items.
fn turn_of(item: usize, to_a_turn: usize) -> usize {
    item / to_a_turn
}

/// What the program of `pane` tells, as the pump of the pane does it: the events, and the one `notify` that ends a batch of them.
fn tell(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, events: &[Event]) {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(events, cx);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// The Thread in `pane` is read away from its end: its list stands at `item`, as for a reader who went back to a message by hand.
fn read_at(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId, item: usize) {
    let chat = cx.update(|cx| view.read(cx).panes[&pane].chat.clone()).expect("the pane shows a Thread");
    cx.update(|cx| chat.update(cx, |chat, cx| chat.read_at_for_test(item, cx)));
    quiet(cx, handle);
}

/// The item at the top of the list of the Thread in `pane` when it is read away from its end, and none when its end is in sight.
fn at_top(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> Option<usize> {
    cx.update(|cx| view.read(cx).panes[&pane].chat.as_ref().and_then(|chat| chat.read(cx).reading_place(cx)))
}

/// The pause after the list was still is over: the window files where the Thread in `pane` is read.
fn keeps_place(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) {
    let chat = cx.update(|cx| view.read(cx).panes[&pane].chat.clone()).expect("the pane shows a Thread");
    cx.update(|cx| chat.update(cx, |chat, cx| chat.keep_place_now(cx)));
}

/// How many places of Threads are filed in `dir`.
fn files_in(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir).map_or(0, |entries| entries.flatten().filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json")).count())
}

/// The words that the disk holds for the Thread of the pane with the number `pane`, as the next window would find them.
fn words_on_disk(drafts: &std::path::Path, pane: PaneId) -> Option<String> {
    crate::scrollsave::read_chat_draft_in(drafts, &[format!("chat-pane::{pane}")]).map(|draft| draft.text)
}

/// The words in the field of the Thread in `pane`.
fn field_in(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> String {
    cx.update(|cx| view.read(cx).panes[&pane].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_default())
}

/// The line that the program of `pane` was begun with.
fn first_line(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> String {
    cx.update(|cx| view.read(cx).panes[&pane].terminal.read(cx).initial_command().unwrap_or_default().to_string())
}

/// The pane that was made again for `session`: the one whose first line goes back to it. A restart numbers the panes again, so the number says nothing.
fn pane_resuming(cx: &mut TestAppContext, view: &Entity<Workspace>, session: &str) -> PaneId {
    let wanted = format!("--resume {session}");
    let found: Vec<PaneId> = cx.update(|cx| {
        let ws = view.read(cx);
        ws.panes.iter().filter(|(_, pane)| pane.terminal.read(cx).initial_command().is_some_and(|line| line.contains(&wanted))).map(|(id, _)| *id).collect()
    });
    assert_eq!(found.len(), 1, "one pane goes back to {session}: {found:?}");
    found[0]
}

/// Anything that a Thread said to its agent in words or as an answer since the test began: the turn that a restart cut is the person's to go on with, and nothing says it by itself.
fn said_in_words() -> Vec<(Option<String>, Input)> {
    ChatView::said_by_threads().into_iter().filter(|(_, said)| matches!(said, Input::Say { .. } | Input::Answer { .. } | Input::Pick { .. } | Input::Reply { .. })).collect()
}

/// The agent of pane 3 asks, and no other does: its session is back, once, for its question, and the three others still sleep.
fn the_question_comes(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, list: &[sessions::Past], stage: &str) -> Vec<Stand> {
    asks(cx, handle, view, 3);
    let woke = vec![stand(&list[2])];
    only_the_askers_are_back(list, &[2], &woke, stage);
    woke
}

/// The window opens again over the layout that the first one wrote, as the window of a new run of the app does when its server is new too (`Workspace::restore`): every Thread is made again from
/// its record, in the stack it was in, and the list of earlier sessions is the one that the first window had. It is opened under the window lock that the first window holds.
fn restarted(cx: &mut TestAppContext, state: crate::config::State, list: Vec<sessions::Past>) -> (AnyWindowHandle, Entity<Workspace>) {
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.builtin_agents = Some(false);
                // The programs of the agents are there whatever this computer has installed: a Thread is begun again by what its record says, and a program that is not found is not begun at all.
                ws.found = crate::sessions::Product::all().iter().map(|product| product.binary().to_string()).collect();
                ws.persist = true;
                ws.restore(&state, window, cx);
                ws.save_task = None;
                ws.persist = false;
                ws.files.following = ws.current_directory(cx);
                let root = PathBuf::from(ROOT);
                ws.files.tree = Some(files::Tree::far(root.clone()));
                ws.ask_for_the_sessions();
                ws.files.card.set_test_earlier(root, list);
                ws
            })
        })
        .expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
    })
    .expect("the window is open");
    quiet(cx, handle);
    (handle, view)
}

/// The program of `pane` of the new window speaks as an agent does that went back to a session: it says hello with the session, tells what was said in it, and says that the load is done. `before` is the
/// number that the pane had in the first window, which the folder of the Thread is named by.
fn comes_up_again(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, before: PaneId, session: &str) {
    let mut told = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: format!("/w/{before}"), ready: true, session: Some(session.to_string()) }];
    told.extend(told_again(TURNS));
    told.push(Event::User { text: "choose".into(), queued: false, files: Vec::new() });
    let rows = told.len() as u64 - 2;
    told.push(Event::Resumed { loaded: true, told: rows });
    tell(cx, view, pane, &told);
}

/// Four sessions sleep until their agents need the person, and each is taken up by a Thread that has said twenty turns, is at work, and has words in its field. The first pane of each stack is shown
/// beside the other and both are read well away from the end of their Threads. The question of the third Thread comes at `when` and the screen is lost; the window is then closed in the middle of the
/// comparison and opened again over what it wrote.
fn through_a_restart(cx: &mut TestAppContext, when: Arrives) {
    assert_ne!(when, Arrives::AfterTheComparison, "the window is closed while the two stacks are side by side");
    let _noon = at_noon();
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("sleep-restart");
    let places = reading_file::use_test_dir("sleep-restart");
    let list = the_sessions();
    let (_guard, handle, view) = window_of_stacks(cx, list.clone());
    let _fresh = Fresh::file();
    let _looking = Looking::now();
    // No server is there: a word that a Thread says counts as sent when the link is pretended up, so that anything that went out by itself is seen.
    let _link = crate::terminal::pretend_link_up();
    ChatView::forget_told();
    look(cx, &view);

    for session in &list {
        put_to_sleep(cx, handle, &view, session, None);
    }
    assert!(list.iter().all(asleep), "all four sleep until they need the person");
    for (pane, session) in (1..).zip(&list) {
        thread_in(cx, handle, &view, pane, &session.id);
        tell(cx, &view, pane, &lived(TURNS));
        at_work(cx, &view, pane, &session.id);
        type_words(cx, handle, &view, pane, &format!("words {pane}"));
    }
    assert!(list.iter().all(asleep), "taking a session up does not wake it");
    let home = named_rows(&[("solo", &[1, 2]), ("pair", &[3, 4]), ("docs", &[5])]);
    assert_eq!(stack_rows(cx, &view), home);
    let panes = terminals(cx, &view);
    let held: Vec<Option<String>> = list.iter().map(|session| Some(session.id.clone())).collect();
    let mut words: Vec<String> = (1..=4).map(|pane| format!("words {pane}")).collect();
    // What the agents say has to be later than the snoozes.
    wait(cx, Duration::from_secs(60));

    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(1, 3, window, cx));
    assert!(comparing(cx, &view), "the two panes are side by side");
    read_at(cx, handle, &view, 1, FIRST_READ);
    read_at(cx, handle, &view, 3, THIRD_READ);

    let (mut woke, mut asking): (Vec<Stand>, Vec<PaneId>) = (Vec::new(), Vec::new());
    if when == Arrives::WhileCompared {
        woke = the_question_comes(cx, handle, &view, &list, "while compared");
        asking = vec![3];
    }
    screen_is_lost(cx, handle);
    assert!(comparing(cx, &view), "the comparison goes on");
    if when == Arrives::WhileTheScreenIsGone {
        woke = the_question_comes(cx, handle, &view, &list, "while the screen is gone");
        asking = vec![3];
    }
    // The words go on being typed in the Thread that asks.
    type_words(cx, handle, &view, 3, " more");
    words[2] = "words 3 more".to_string();
    whole(cx, &view, &panes, &held, &words, &asking, "before the window is closed");

    // The window is closed in the middle of the comparison, as a close does it: the words that a pause has not written are written, the place of each Thread that is read is filed, and the layout
    // is what the end of the comparison would leave.
    let first_at = at_top(cx, &view, 1).expect("the first Thread is still read away from its end");
    let third_at = at_top(cx, &view, 3).expect("the third Thread is still read away from its end");
    assert!(turn_of(first_at, 3).abs_diff(turn_of(third_at, 3)) > 1, "each Thread is read where it was read: {first_at} and {third_at}");
    cx.update(|cx| view.update(cx, |ws, cx| ws.keep_drafts(cx)));
    keeps_place(cx, &view, 1);
    keeps_place(cx, &view, 3);
    assert!(files_in(places.path()) >= 2, "the place of each of the two compared Threads is filed");
    assert_eq!(words_on_disk(drafts.path(), 1).as_deref(), Some("words 1"), "the words of the first compared Thread are on disk");
    assert_eq!(words_on_disk(drafts.path(), 3).as_deref(), Some("words 3 more"), "the words of the second compared Thread are on disk");
    let state = cx.update(|cx| view.read(cx).state(cx));
    let written: Vec<(Option<String>, Vec<u32>)> = state.tabs.iter().map(|tab| (tab.name.clone(), leaves_saved(&tab.root))).collect();
    assert_eq!(
        written,
        vec![(Some("solo".to_string()), vec![1, 2]), (Some("pair".to_string()), vec![3, 4]), (Some("docs".to_string()), vec![5])],
        "what is written in the middle of the comparison has each Thread in its own stack",
    );
    let cut: Vec<bool> = (1..=4).map(|pane| state.tabs.iter().find_map(|tab| tab.agents.get(&pane)).is_some_and(|agent| agent.in_turn)).collect();
    assert!(cut[0], "the Thread of the first pane was at work when the window was closed");
    let (front_tab, front_pane) = (state.active, state.tabs[state.active].focused);

    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    cx.run_until_parked();
    let ids: Vec<&str> = list.iter().map(|session| session.id.as_str()).collect();
    let _disk = crate::workspace::carry_on::sessions_on_disk(&ids);
    let (handle, view) = restarted(cx, state, list.clone());
    let told = told_from_now_on(cx, &view);
    look(cx, &view);

    // The layout: every Thread is in the stack it came from, in the order it had there, and no comparison is brought back.
    let made: Vec<PaneId> = list.iter().map(|session| pane_resuming(cx, &view, &session.id)).collect();
    let rows = stack_rows(cx, &view);
    let shape: Vec<(Option<String>, usize)> = rows.iter().map(|(name, panes)| (name.clone(), panes.len())).collect();
    assert_eq!(shape, vec![(Some("solo".to_string()), 2), (Some("pair".to_string()), 2), (Some("docs".to_string()), 1)], "the stacks are the ones that were written");
    assert_eq!(rows[0].1, vec![made[0], made[1]], "the first stack holds the first two Threads, in their order");
    assert_eq!(rows[1].1, vec![made[2], made[3]], "the second stack holds the other two, in their order");
    assert!(!comparing(cx, &view), "a comparison is not brought back");
    assert!(each_pane_in_one_tab(cx, &view), "each pane is in one tab and in no other");
    assert_eq!(cx.update(|cx| view.read(cx).panes.len()), 5, "no pane was made or lost: the four Threads and the shell");
    let (at, focused) = in_front_now(cx, &view);
    assert_eq!(at, front_tab, "the tab that was in front is in front");
    // The pane that had the keyboard held the session of the same number (the shell of the last tab holds none).
    if (1..=4).contains(&front_pane) {
        assert_eq!(focused, made[front_pane as usize - 1], "and the keyboard is in the Thread that had it");
    }

    // Each Thread is begun again at the session it was in, as the first line of its program says, and never at another.
    for (pane, session) in made.iter().zip(&list) {
        let line = first_line(cx, &view, *pane);
        assert!(line.contains(&format!("--resume {}", session.id)), "the Thread of {} goes back to its own session: {line}", session.title);
        for other in list.iter().filter(|other| other.id != session.id) {
            assert!(!line.contains(&other.id), "and to no other session: {line}");
        }
    }
    assert!(said_in_words().is_empty(), "nothing was said to an agent by itself: {:?}", said_in_words());

    // The agents go back to their sessions and tell what was said in them.
    for ((pane, session), before) in made.iter().zip(&list).zip(1..) {
        comes_up_again(cx, &view, *pane, before, &session.id);
    }
    quiet(cx, handle);
    let held_now: std::collections::BTreeMap<PaneId, String> = made.iter().copied().zip(list.iter().map(|session| session.id.clone())).collect();
    assert_eq!(sessions_by_pane(cx, &view), held_now, "the window has each session once, in the Thread that went back to it");

    // The turn that the restart cut is offered once to each Thread that was in a turn, and to no other, and nothing goes on by itself.
    for (n, pane) in made.iter().enumerate() {
        let (offered, by_the_restart) = cx.update(|cx| {
            let terminal = view.read(cx).panes[pane].terminal.read(cx);
            (offered_to_go_on(terminal), cut_and_offered(terminal))
        });
        assert_eq!((offered, by_the_restart), (cut[n], cut[n]), "the Thread {} offers to go on where it stopped only if its turn was cut", n + 1);
    }
    assert!(said_in_words().is_empty(), "nothing was said to an agent by itself: {:?}", said_in_words());

    // The words of both compared Threads, and of the two others, are each in its own field.
    let fields: Vec<String> = made.iter().map(|pane| field_in(cx, &view, *pane)).collect();
    assert_eq!(fields, words, "the words in every field are where they were: each Thread has its own");

    // The Thread in front is read where it was read, and the Thread of the other stack is read where it was read once its stack is shown.
    let first_now = at_top(cx, &view, made[0]).expect("the first Thread came back away from its end, where its place was filed");
    assert!(turn_of(first_now, 2).abs_diff(turn_of(first_at, 3)) <= 1, "the first Thread is read at the message where it was read: now at item {first_now}, before at item {first_at}");
    goes_to(cx, handle, &view, made[2]);
    quiet(cx, handle);
    let third_now = at_top(cx, &view, made[2]).expect("the third Thread came back away from its end, where its place was filed");
    assert!(turn_of(third_now, 2).abs_diff(turn_of(third_at, 3)) <= 1, "the third Thread is read at the message where it was read: now at item {third_now}, before at item {third_at}");

    // The snoozes are as the question left them: the session that asked is back, as it was marked the first time, and the three others still sleep. No line says that a snooze came back.
    only_the_askers_are_back(&list, &[2], &woke, "after the restart");
    assert!(back_lines(&told).is_empty(), "nothing is said to be back: {:?}", back_lines(&told));

    // The Thread that asked is at work again and asks again: its snooze was ended once, for its first question, and nothing ends it a second time.
    at_work(cx, &view, made[2], &list[2].id);
    asks(cx, handle, &view, made[2]);
    only_the_askers_are_back(&list, &[2], &woke, "after the restarted Thread asked again");
    assert!(back_lines(&told).is_empty(), "still nothing is said to be back: {:?}", back_lines(&told));

    // The programs are over: the session that asked is in the list once, and the three that still sleep are not.
    for pane in &made {
        ends(cx, &view, *pane);
    }
    look(cx, &view);
    assert_eq!(listed(cx, &view), ["Tune the build"], "only the session that asked is listed, and the others sleep on");
    assert!(line_of(&described(cx, &view), "Tune the build").contains("woke "), "and the list says that the row came back");
}

#[gpui_kit::test]
fn a_snoozed_session_that_asks_while_two_stacks_are_compared_is_woken_once_and_a_restart_in_the_middle_keeps_both_drafts_places_and_stacks(cx: &mut TestAppContext) {
    through_a_restart(cx, Arrives::WhileCompared);
}

#[gpui_kit::test]
fn a_snoozed_session_that_asks_while_the_screen_is_gone_and_two_stacks_are_compared_is_woken_once_and_a_restart_keeps_what_the_person_had(cx: &mut TestAppContext) {
    through_a_restart(cx, Arrives::WhileTheScreenIsGone);
}

// The same restart with named layouts kept, and with comparisons and an early wake in the window that was opened again: it shares the helpers above.
#[path = "session_sleep_layouts_restart_tests.rs"]
mod layouts;
