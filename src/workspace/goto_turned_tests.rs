//! The one search when the account in use turns after what it lists was read: a session of the account that was left opens nothing and brings no pane to the front, whichever key picks it, as a message of
//! that account is turned away; what is the account in use's own, the login's own Threads and the sessions of an agent that keeps no file are gone back to, and the first account's again once the person turns
//! back, also with Back. The panes are stand-ins, no agent runs, and the two accounts are folders of a scratch place (`goto_search_tests::TwoAccounts`).

use super::super::agent_door_tests::{begins_a_thread, window_of};
use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::float_window_tests::run;
use super::super::popover_kit::window;
use super::goto_search_tests::{TwoAccounts, goes_back, is_read_again, picks_the_message_of, reads_the_threads_in, said_by_the_search, tell_lines, thread_at};
use super::*;
use crate::palette::Choice;
use crate::session_index::Hit;
use crate::sessions::{Past, Product};
use crate::testkit::agent_sheet::test_home::TestHome;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The keys that pick a row of the one search, as `(alternate, other)`: Return, ⌥↵ (the agent's own screen) and ⌘↵ (beside the pane in front).
const KEYS: [(bool, bool); 3] = [(false, false), (false, true), (true, false)];

/// A session of Claude Code that was begun in `work`, whose file is `file`, as the one search lists it.
fn session_in(file: &Path, id: &str, work: &Path) -> Past {
    Past {
        product: Product::Claude,
        id: id.to_string(),
        title: "Sweep the cache".to_string(),
        cwd: work.to_path_buf(),
        at: std::time::SystemTime::now(),
        file: Some(file.to_path_buf()),
        archived: false,
        named: false,
    }
}

/// What a key does on the row of `past` in the one search (`run_choice`).
fn picks_the_session(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, past: &Past, alternate: bool, other: bool) {
    let past = past.clone();
    run(cx, handle, workspace, move |ws, window, cx| ws.run_choice(Choice::Session(past), alternate, other, window, cx));
}

/// What a key does on the message `hit` of the one search (`open_found_words`): the pane that it went to, and none where nothing was opened.
fn picks_the_message(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, hit: &Hit, alternate: bool, other: bool) -> Option<PaneId> {
    let hit = hit.clone();
    run(cx, handle, workspace, move |ws, window, cx| {
        ws.open_found_words(&hit, other, alternate, window, cx);
        ws.goto.found_in
    })
}

/// The tabs there are, and the one in front.
fn shape(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (usize, usize) {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.tabs.len(), ws.active)
    })
}

/// The pane that has the keyboard in the tab in front.
fn focused(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// What is written in the field of pane `id`.
fn draft_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> String {
    cx.update(|cx| workspace.read(cx).panes[&id].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_default())
}

fn write_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        let chat = workspace.read(cx).panes[&id].chat.clone().expect("a Thread");
        chat.update(cx, |chat, cx| chat.typed_apart(words, window, cx));
    })
    .expect("the window is open");
}

/// A session row of the first account that the search listed while that account was in use, and was picked after the person turned to the second, which no window is told: nothing is opened and no pane that
/// holds the session comes to the front, whichever key picks it; a line says so, the sessions are read again, and the same row goes where it went once the first account is in use again.
#[gpui_kit::test]
fn a_session_of_the_account_that_was_left_opens_nothing_whichever_key_picks_it_and_is_gone_back_to_once_the_account_is_in_use_again(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("turned-session");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, _) = stand.work();
    let past = session_in(&stand.first, "s1", &work);
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    let (heard, _listening) = tell_lines(cx, &workspace);
    // The sessions were read while the first account was in use, and the search lists the row.
    let listed = past.clone();
    run(cx, handle, &workspace, move |ws, _, _| {
        ws.goto.set_test_heard(vec![super::Heard { past: listed, root: work }]);
        ws.goto.sessions_accounts = Some(accounts_in_use());
    });
    let offered = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).session_entries(cx).len());
    assert_eq!(offered(cx), 1, "the row is listed while the first account is in use");

    // The first account is in use: the session is gone back to, in a tab of its own that holds it.
    picks_the_session(cx, handle, &workspace, &past, false, true);
    assert_eq!((shape(cx, &workspace), heard.borrow().len()), ((2, 1), 0));
    // The person goes back to the first tab and turns to the second account. The row is still in the list that the search holds, and the tab that holds the session is another account's.
    run(cx, handle, &workspace, |ws, window, cx| ws.select_tab_at(0, window, cx));
    assert_eq!(shape(cx, &workspace), (2, 0));
    stand.turn_to("second");
    for (told, (alternate, other)) in KEYS.into_iter().enumerate() {
        picks_the_session(cx, handle, &workspace, &past, alternate, other);
        assert_eq!(shape(cx, &workspace), (2, 0), "alternate {alternate}, other {other}: nothing was opened and the tab that holds the session was not brought to the front");
        assert_eq!(heard.borrow().len(), told + 1, "alternate {alternate}, other {other}: one line said so");
        assert_eq!(heard.borrow()[told], not_looked_through());
    }
    assert_eq!(offered(cx), 0, "the sessions that were read are let go of, and none is offered until they are read again");

    // The person turns back to the first account: the same row goes where it went before, and no other line is said.
    stand.turn_to("first");
    picks_the_session(cx, handle, &workspace, &past, false, true);
    assert_eq!((shape(cx, &workspace), heard.borrow().len()), ((2, 1), 3));
}

/// Whether a session is turned away depends on where its file lies and on the account in use, and on nothing else: only a file of the account that was left is, and one that the login keeps, one that has no
/// file to say whose it is, and one of an agent that keeps no file of its own are gone back to whichever account is in use or none.
#[gpui_kit::test]
fn a_session_is_turned_away_only_where_its_file_lies_with_an_account_that_is_not_the_one_in_use(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("turned-matrix");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, _) = stand.work();
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    let first = session_in(&stand.first, "m1", &work);
    let own = session_in(&stand.own, "m2", &work);
    let no_file = Past { file: None, ..session_in(&stand.first, "m3", &work) };
    let other_agent = Past { product: Product::Cursor, ..session_in(&stand.first, "m4", &work) };
    let turned_away = |cx: &mut TestAppContext, past: &Past| {
        let past = past.clone();
        run(cx, handle, &workspace, move |ws, _, _| ws.session_is_gone(&past).is_some())
    };
    let verdicts = |cx: &mut TestAppContext| [turned_away(cx, &first), turned_away(cx, &own), turned_away(cx, &no_file), turned_away(cx, &other_agent)];
    assert_eq!(verdicts(cx), [false; 4], "the first account is in use: every one is gone back to");
    stand.turn_to("second");
    assert_eq!(verdicts(cx), [true, false, false, false], "the second account is in use: the first account's only");
    stand.back_to_the_login("second");
    assert_eq!(verdicts(cx), [true, false, false, false], "no account is in use, and what lies in the folder of an account is no more the login's than another account's is");
    stand.turn_to("first");
    assert_eq!(verdicts(cx), [false; 4], "the first account is in use again: every one is gone back to");
}

/// A message of the first account that the search listed, and that was picked after the person turned to the second, which no window is told: nothing is opened, no pane that holds the Thread comes to the front
/// and what is written in the fields of the panes is as it was, whichever key picks it; the same message is gone to once the first account is in use again.
#[gpui_kit::test]
fn a_message_of_the_account_that_was_left_opens_nothing_whichever_key_picks_it_and_no_draft_is_touched(cx: &mut TestAppContext) {
    let home = TestHome::new("turned-message");
    let stand = TwoAccounts::new("turned-message");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (_guard, handle, workspace) = window_of(cx, &home, &[(1, "claude"), (2, "claude")], false);
    begins_a_thread(&workspace, 1, "Claude Code", &home, cx);
    begins_a_thread(&workspace, 2, "Claude Code", &home, cx);
    let (heard, _listening) = tell_lines(cx, &workspace);
    // Pane 1 holds the Thread of the first account, which was read while that account was in use; the person has written in both panes and has the keyboard in pane 2.
    let project = home.project();
    let (_, hit) = thread_at(&stand.first, "agent-door-1", &project.to_string_lossy());
    reads_the_threads_in(cx, handle, &workspace, &[stand.first.clone()], &project);
    write_in(cx, handle, &workspace, 2, "half a sentence");
    write_in(cx, handle, &workspace, 1, "another draft");
    run(cx, handle, &workspace, |ws, window, cx| ws.focus_pane(2, window, cx));
    let drafts = |cx: &mut TestAppContext| (draft_of(cx, &workspace, 2), draft_of(cx, &workspace, 1));
    let written = ("half a sentence".to_string(), "another draft".to_string());
    assert_eq!((focused(cx, &workspace), drafts(cx)), (2, written.clone()));

    stand.turn_to("second");
    for (told, (alternate, other)) in KEYS.into_iter().enumerate() {
        assert_eq!(picks_the_message(cx, handle, &workspace, &hit, alternate, other), None, "alternate {alternate}, other {other}: nothing was opened");
        assert_eq!(heard.borrow().len(), told + 1, "alternate {alternate}, other {other}: one line said so");
        assert_eq!(heard.borrow()[told], not_looked_through());
        assert_eq!((shape(cx, &workspace), focused(cx, &workspace), drafts(cx)), ((1, 0), 2, written.clone()), "alternate {alternate}, other {other}");
    }
    assert!(is_read_again(cx, &workspace), "the next search reads the Threads again");

    // The person turns back to the first account: the pane that holds the Thread comes to the front, and the fields are as they were.
    stand.turn_to("first");
    assert_eq!(picks_the_message(cx, handle, &workspace, &hit, false, false), Some(1));
    assert_eq!((focused(cx, &workspace), drafts(cx), heard.borrow().len()), (1, written, 3));
}

/// The person turned to the second account and back before pressing Back: the message that was picked is the first account's, which is in use, so the search is brought in front as it was left, and once.
#[gpui_kit::test]
fn back_brings_the_search_in_front_when_the_account_was_turned_away_from_and_back_to_since_the_message_was_picked(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("turned-back");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (_, cwd) = stand.work();
    let (index, _) = thread_at(&stand.first, "b3", &cwd);
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    picks_the_message_of(cx, handle, &workspace, index);
    stand.turn_to("second");
    stand.turn_to("first");
    goes_back(cx, handle, &workspace);
    assert!(said_by_the_search(cx, &workspace).is_some(), "Back brought the search in front");
    assert!(cx.update(|cx| workspace.read(cx).nav.search_return.is_none()), "once");
    assert!(!is_read_again(cx, &workspace), "and nothing was put off");
}
