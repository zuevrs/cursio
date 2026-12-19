//! The one search when the account in use turns after what it lists was read: a session of the account that was left opens nothing and brings no pane to the front, whichever key picks it, as a message of
//! that account is turned away; what is the account in use's own, the login's own Threads and the sessions of an agent that keeps no file are gone back to, and the first account's again once the person turns
//! back, also with Back. A read of the Threads that comes in after the turn, or that finds nothing, is not taken for the account in use's. The panes are stand-ins, no agent runs, and the two accounts are folders
//! of a scratch place (`goto_search_tests::TwoAccounts`).

use super::super::agent_door_tests::{begins_a_thread, window_of};
use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::float_window_tests::run;
use super::super::popover_kit::{drawn, window};
use super::goto_search_tests::{
    TwoAccounts, goes_back, here_of, is_read_again, picks_the_message_of, press, reads_the_threads_in, results_of_the_search, said_by_the_search, tabs_of, tell_lines,
    thread_at, threads_at,
};
use super::*;
use crate::palette::Choice;
use crate::session_index::{Hit, Refreshed};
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
    // A read of the Threads came to no files meanwhile: the search that Back brings in front is a look at it again, which is not held against.
    run(cx, handle, &workspace, |ws, _, _| ws.goto.words_failed = Some(accounts_in_use()));
    goes_back(cx, handle, &workspace);
    assert!(said_by_the_search(cx, &workspace).is_some(), "Back brought the search in front");
    assert!(cx.update(|cx| workspace.read(cx).nav.search_return.is_none()), "once");
    assert!(!is_read_again(cx, &workspace), "and nothing was put off");
    assert!(cx.update(|cx| workspace.read(cx).goto.words_failed.is_none()), "the read that came to no files is no reason not to read the Threads again");
}

/// What a read of the Threads that was begun in the folder of `file` brings: the words of its one Thread, and where the Threads of that account lie, for the work in `work`.
fn read_of(file: &Path, id: &str, cwd: &str, work: &Path) -> (Arc<session_index::Index>, Here) {
    let (index, _) = thread_at(file, id, cwd);
    let account = file.parent().expect("a folder of an account").to_path_buf();
    (index, here_of(vec![(Product::Claude, account)], vec![(work.to_path_buf(), vec![work.to_path_buf()])]))
}

/// Whether `index` is the words that the window holds.
fn holds(goto: &Goto, index: &Arc<session_index::Index>) -> bool {
    goto.words.as_ref().is_some_and(|held| Arc::ptr_eq(held, index))
}

/// A read of the Threads that began while the first account was in use and comes in after the person turned to the second: what it read is the first account's, so it is not taken for the second's whenever it
/// came in, and the Threads are read again; the read that begins after the turn is the second's, and the first account's words are not the ones in use when the person turns back.
#[test]
fn a_read_that_began_under_the_first_account_and_came_in_after_the_turn_is_not_taken_for_the_seconds() {
    let stand = TwoAccounts::new("came-late");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let second = stand.second();
    let mut goto = Goto::new(&[]);
    // The read begins with the first account in use, and is going on when the person turns to the second, which no window is told.
    let began_under_the_first = accounts_in_use();
    let (first_words, first_here) = read_of(&stand.first, "c1", &cwd, &work);
    stand.turn_to("second");
    assert!(goto.words_came(began_under_the_first, Some((Refreshed::New(first_words.clone()), first_here)), None), "what came is looked at again");
    assert!(holds(&goto, &first_words), "the words that came are held ...");
    assert!(goto.account_turned(), "... as the first account's: they are not listed for the second");
    // The read that begins after the turn is the second's, and its words are taken for it.
    let (second_words, second_here) = read_of(&second, "c2", &cwd, &work);
    assert!(goto.words_came(accounts_in_use(), Some((Refreshed::New(second_words.clone()), second_here)), None));
    assert!(holds(&goto, &second_words) && !goto.account_turned(), "the words of the account in use are listed");
    // The person turns back to the first account, whose words are not the ones that are held now.
    stand.turn_to("first");
    assert!(goto.account_turned());
}

/// The first look at the Threads, with nothing saved by the last run, comes to no files: another Cursio is at them, or the folders of the agents could not be asked. That is no look and no empty answer: nothing is
/// held and the time is not remembered (the next look does not wait for what a look is fresh for). Where the other Cursio is at the files, the read still says where the Threads lie for the account in use, and where
/// the folders could not be asked nothing is known of that. No read is begun again by a look that the window makes by itself, only when the person looks at the search again; the look that comes after the other
/// Cursio let go of the files reads them and is remembered.
#[test]
fn a_first_read_that_came_to_no_files_is_no_look_and_the_next_one_reads_again() {
    let stand = TwoAccounts::new("came-busy");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let (words, here) = read_of(&stand.first, "b1", &cwd, &work);
    for kept_from_the_files in [true, false] {
        let mut goto = Goto::new(&[]);
        assert!(goto.words_are_stale(), "nothing was read yet");
        let (_, busy_here) = read_of(&stand.first, "b2", &cwd, &work);
        let outcome = kept_from_the_files.then_some((Refreshed::Busy, busy_here));
        let told = goto.words_came(accounts_in_use(), outcome, None);
        assert_eq!(told, kept_from_the_files, "the search is told where what it looks through changed, and that is where the Threads are known to lie");
        assert!(goto.words.is_none(), "there are no words, and an empty index is not made of it");
        assert!(goto.words_are_stale() && goto.words_at.is_none(), "the time of the failed read is not remembered: the next look reads again");
        assert_eq!((goto.accounts_read.is_some(), goto.here.is_some(), goto.here_made), (kept_from_the_files, kept_from_the_files, u64::from(kept_from_the_files)));
        assert!(!goto.account_turned());
        // Not a look that the window makes by itself, which would ask the other Cursio again and again, but the person's.
        assert!(!goto.wants_a_read(), "no read is begun for the account that none could be read for");
        goto.looks_again();
        assert!(goto.wants_a_read(), "the search is opened again: the Threads are read");
    }
    // The Threads are read after the unlock, and that is a look: the words and the time are held, and the search is told.
    let mut goto = Goto::new(&[]);
    goto.words_came(accounts_in_use(), Some((Refreshed::Busy, here_of(Vec::new(), Vec::new()))), None);
    goto.looks_again();
    assert!(goto.words_came(accounts_in_use(), Some((Refreshed::New(words.clone()), here)), None));
    assert!(holds(&goto, &words) && !goto.words_are_stale() && goto.accounts_read.is_some() && goto.here.is_some());
    assert!(goto.words_failed.is_none() && !goto.wants_a_read(), "what looked is fresh, and nothing is held against it");
}

/// A read that came to no files when the last run saved its words: those are what the search looks through for now, and the next look reads again. Where another Cursio is at the files the read has found where
/// the Threads lie for the account in use, so the saved words are looked through for that account alone and a switch of account is seen. Words that an earlier read of this window brought are held as they are
/// when a read comes to no files, and as old as they were: the person turned to the second account meanwhile, and the words are still the first account's, so that none of them is listed for the second
/// whether the read of the second account failed or not, and they are listed again when the person turns back.
#[test]
fn a_read_that_came_to_no_files_keeps_what_is_held_as_the_account_that_it_was_read_for_and_as_old_as_it_was() {
    let stand = TwoAccounts::new("came-held");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let second = stand.second();
    // What the last run saved is held while the first read does not come to the files, whether the folders could not be asked or another Cursio is at the files.
    let (saved, _) = thread_at(&stand.first, "h0", &cwd);
    let mut cold = Goto::new(&[]);
    assert!(!cold.words_came(accounts_in_use(), None, Some(saved.clone())));
    assert!(holds(&cold, &saved) && cold.words_are_stale() && cold.accounts_read.is_none());
    let mut bound = Goto::new(&[]);
    let (_, bound_here) = read_of(&stand.first, "h0", &cwd, &work);
    assert!(bound.words_came(accounts_in_use(), Some((Refreshed::Busy, bound_here)), Some(saved.clone())), "the search is told: what it looks through is the account in use's now");
    assert!(holds(&bound, &saved) && bound.here.is_some() && bound.words_are_stale() && !bound.account_turned());
    stand.turn_to("second");
    assert!(bound.account_turned() && bound.wants_a_read(), "the account turned: what is held is not listed, and the Threads are read for the second");
    stand.turn_to("first");

    // A read of the first account came, and its words aged out (or the account turned, which puts them off as well).
    let mut goto = Goto::new(&[]);
    let (first_words, first_here) = read_of(&stand.first, "h1", &cwd, &work);
    assert!(goto.words_came(accounts_in_use(), Some((Refreshed::New(first_words.clone()), first_here)), None));
    assert!(!goto.words_are_stale() && !goto.account_turned());
    let made = goto.here_made;
    goto.words_stale();
    stand.turn_to("second");
    assert!(goto.account_turned());
    // The read of the second account came to no files, whichever way: the words, where they lie and the account that they were read for are the first account's still, and the time is not made young.
    let (_, busy_here) = read_of(&second, "h2", &cwd, &work);
    assert!(!goto.words_came(accounts_in_use(), Some((Refreshed::Busy, busy_here)), None));
    assert!(!goto.words_came(accounts_in_use(), None, None));
    assert!(holds(&goto, &first_words) && goto.here_made == made && goto.words_are_stale());
    assert!(goto.account_turned(), "the first account's words are not the second's");
    assert!(!goto.wants_a_read(), "the look that the window makes once a second does not ask for a read again, for the account that none could be read for");
    // The person turns back to the first account before any read of the second comes: its words are listed again, and nothing was said of the second's.
    stand.turn_to("first");
    assert!(!goto.account_turned());
    assert!(goto.wants_a_read(), "the first account is another than the one that none could be read for, and its words are old");
    // The second account is in use again, and the person has not looked at the search again: still no read. The read that does look at its files makes its words the ones in use.
    stand.turn_to("second");
    assert!(!goto.wants_a_read());
    let (second_words, second_here) = read_of(&second, "h3", &cwd, &work);
    assert!(goto.words_came(accounts_in_use(), Some((Refreshed::New(second_words.clone()), second_here)), None));
    assert!(holds(&goto, &second_words) && !goto.account_turned() && !goto.words_are_stale());
}

/// A read whose files were all as they were is a look as one that read them is: it is remembered, with the account and where the Threads lie, and nothing is read again before it is old.
#[test]
fn a_read_that_found_every_file_as_it_was_is_a_look_whose_words_stay() {
    let stand = TwoAccounts::new("came-same");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let (words, here) = read_of(&stand.first, "s1", &cwd, &work);
    let mut goto = Goto::new(&[]);
    assert!(goto.words_came(accounts_in_use(), Some((Refreshed::New(words.clone()), here)), None));
    goto.words_stale();
    let (_, again) = read_of(&stand.first, "s1", &cwd, &work);
    assert!(goto.words_came(accounts_in_use(), Some((Refreshed::Same, again)), None));
    assert!(holds(&goto, &words) && !goto.words_are_stale() && !goto.account_turned());
}

/// The search stands open on a message of the first account, and the read of the Threads that was going on since the first account was in use comes in after the person turned to the second, and after the
/// search was put away and opened again: nothing of it is listed, the Threads are to be read again, and Return on what is left opens nothing. The read that begins after the turn lists the message of the
/// second account, which is the one gone to.
#[gpui_kit::test]
fn an_open_search_lists_nothing_of_a_read_that_came_in_after_the_turn_and_the_message_of_the_account_in_use_once_that_is_read(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("came-open");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let second = stand.second();
    let (first_words, first_here) = read_of(&stand.first, "o1", &cwd, &work);
    let (later_words, later_here) = read_of(&stand.first, "o2", &cwd, &work);
    let (second_words, second_here) = read_of(&second, "o3", &cwd, &work);
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    let (heard, _listening) = tell_lines(cx, &workspace);
    // A read that began with the first account in use came in, and the search is opened on its message.
    let began_under_the_first = accounts_in_use();
    let first_read = began_under_the_first.clone();
    run(cx, handle, &workspace, move |ws, _, _| ws.goto.words_came(first_read, Some((Refreshed::New(first_words), first_here)), None));
    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("\"cache", window, cx));
    drawn(cx, handle, "palette-");
    assert_eq!(results_of_the_search(cx, &workspace), Some(1));
    // The person turns to the second account while the next read is going on, which began under the first. The search is put away and opened again before that read comes in: it lists nothing of the first
    // account either, and wants the Threads read.
    stand.turn_to("second");
    press(cx, handle, "escape");
    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("\"cache", window, cx));
    drawn(cx, handle, "palette-");
    assert_eq!((results_of_the_search(cx, &workspace), is_read_again(cx, &workspace)), (Some(0), true));
    // The read that was going on comes in: the search looks again as it is told to, and lists nothing of it.
    run(cx, handle, &workspace, move |ws, _, cx| {
        if ws.goto.words_came(began_under_the_first, Some((Refreshed::New(later_words), later_here)), None) {
            ws.refresh_palette(cx);
        }
    });
    assert_eq!((results_of_the_search(cx, &workspace), is_read_again(cx, &workspace)), (Some(0), true));
    press(cx, handle, "alt-enter");
    assert_eq!((tabs_of(cx, &workspace), heard.borrow().len()), (1, 0), "nothing was opened by a row that is not listed, and no line was said for it");
    // The read that began after the turn comes in: the message of the second account is listed, and gone to.
    run(cx, handle, &workspace, move |ws, _, cx| {
        if ws.goto.words_came(accounts_in_use(), Some((Refreshed::New(second_words), second_here)), None) {
            ws.refresh_palette(cx);
        }
    });
    assert_eq!(results_of_the_search(cx, &workspace), Some(1));
    press(cx, handle, "alt-enter");
    assert_eq!((tabs_of(cx, &workspace), heard.borrow().len()), (2, 0), "the message of the second account is gone to, and no line turned it away");
}

/// The search is opened for the first time with nothing saved, and the read of the Threads comes to no files because another Cursio is at them: the search lists nothing and does not read again by itself. The
/// person puts it away and opens it again after the other Cursio let go: the Threads are to be read (the failed read was no look, so no wait for `WORDS_FRESH`), and once they are, their message is listed and gone to.
/// Nothing is polled: no read is begun between the two openings.
#[gpui_kit::test]
fn a_search_opened_again_after_a_read_came_to_no_files_reads_the_threads_and_lists_their_message(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("came-return");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let (words, here) = read_of(&stand.first, "r1", &cwd, &work);
    let (_, busy_here) = read_of(&stand.first, "r2", &cwd, &work);
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    let (heard, _listening) = tell_lines(cx, &workspace);
    let wants_a_read = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).goto.wants_a_read());
    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("\"cache", window, cx));
    drawn(cx, handle, "palette-");
    assert_eq!((results_of_the_search(cx, &workspace), wants_a_read(cx)), (Some(0), true), "nothing is read yet");
    // The read comes to no files: no row, and no time is remembered.
    run(cx, handle, &workspace, move |ws, _, cx| {
        if ws.goto.words_came(accounts_in_use(), Some((Refreshed::Busy, busy_here)), None) {
            ws.refresh_palette(cx);
        }
    });
    let words_are_stale = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).goto.words_are_stale());
    assert_eq!((results_of_the_search(cx, &workspace), words_are_stale(cx), wants_a_read(cx)), (Some(0), true, false), "the read that failed is no look, and none is begun until the search is looked at again");
    // The search is put away and opened again: it wants the Threads read, and holds none.
    press(cx, handle, "escape");
    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("\"cache", window, cx));
    drawn(cx, handle, "palette-");
    assert_eq!((results_of_the_search(cx, &workspace), wants_a_read(cx)), (Some(0), true));
    // The read that it begins comes in: the message is listed, and gone to.
    run(cx, handle, &workspace, move |ws, _, cx| {
        if ws.goto.words_came(accounts_in_use(), Some((Refreshed::New(words), here)), None) {
            ws.refresh_palette(cx);
        }
    });
    assert_eq!((results_of_the_search(cx, &workspace), wants_a_read(cx)), (Some(1), false));
    press(cx, handle, "alt-enter");
    assert_eq!((tabs_of(cx, &workspace), heard.borrow().len()), (2, 0), "the message is gone to, and no line turned it away");
}

/// The last run saved the words of a Thread of each account, and the first read of this window comes to no files because another Cursio is at them: what the last run saved is looked through for the account in
/// use alone, as where a read had come, so the message of the other account is not listed, and the one that is listed is gone to.
#[gpui_kit::test]
fn what_the_last_run_saved_lists_nothing_of_the_other_account_once_a_read_came_to_no_files(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("came-saved");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let second = stand.second();
    let saved = threads_at(&[(stand.first.as_path(), "w1"), (second.as_path(), "w2")], &cwd);
    let (_, busy_here) = read_of(&stand.first, "w1", &cwd, &work);
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    let (heard, _listening) = tell_lines(cx, &workspace);
    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("\"cache", window, cx));
    drawn(cx, handle, "palette-");
    // What the last run saved is looked through as it stands until a read has come, and the read comes to no files.
    run(cx, handle, &workspace, move |ws, _, cx| {
        ws.goto.words_came(accounts_in_use(), None, Some(saved));
        ws.refresh_palette(cx);
    });
    run(cx, handle, &workspace, move |ws, _, cx| {
        if ws.goto.words_came(accounts_in_use(), Some((Refreshed::Busy, busy_here)), None) {
            ws.refresh_palette(cx);
        }
    });
    assert_eq!(results_of_the_search(cx, &workspace), Some(1), "the message of the first account, which is in use, and not the second's");
    press(cx, handle, "alt-enter");
    assert_eq!((tabs_of(cx, &workspace), heard.borrow().len()), (2, 0), "the message is gone to, and no line turned it away");
}
