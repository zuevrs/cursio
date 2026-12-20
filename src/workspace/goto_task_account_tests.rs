//! A task of an assistant that the one search found is picked, and the door of the tasks judges it again (`open_found_task`) and answers after a while: the account that the Thread works on may be turned in
//! that time, and what the door judged is then a Thread of the account that was left. It is not opened whichever Thread the answer names, nothing is opened in its place, a line says that this window does not
//! look through it, and the next search reads again; an account that was turned and turned back is the one that the row was pressed on; the account that a project was given is the one its Threads are held to;
//! and Return does what a click does, after which the search is asked again and goes to the Thread of the account in use. What is opened afterwards is the very Thread that the door answered for the row, in a tab
//! of its own or in the pane that holds it, at the message that the row says, with the way back to where the person was; a pane that holds the Thread of the account that was left is not brought to the front. A task
//! that was gone to leaves the search that it was picked in whole behind it, and Back brings that in front again as it was left, its words and its filter, once, as it does for a message, unless the account was
//! turned since; and an answer for a Thread whose folder is no place of a project that the window lists when the answer comes is turned away as one of another account is, though the Threads were read when it was
//! listed. The panes are stand-ins, no agent runs, and the accounts are folders of a scratch place (`goto_search_tests::TwoAccounts`). The door is the stand-in of `task_find`, made slow where a test needs the
//! account to be turned while it judges.

use super::super::agent_door_tests::{begins_a_thread, window_of};
use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::float_window_tests::run;
use super::super::popover_kit::window;
use super::goto_search_tests::{TwoAccounts, goes_back, is_read_again, press, reads_the_threads_in, said_by_the_search, tabs_of, tell_lines, thread_at};
use super::*;
use crate::assistant_find::access::AccountAtPress;
use crate::chat::{Event as Heard, Item};
use crate::session_index::Index;
use crate::sessions::Product;
use crate::task_find::hit::{Found, Gone, Hit, Part, Source};
use crate::task_find::port::Tasks;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::testkit::task_find::stand_in::{StandIn, hit};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

const NOW: i64 = 1_790_000_000;

/// A door of the tasks that is slow to judge a pick: what it was told to do in the meantime is done after it has judged and before it answers, on the thread that it is asked on, as a person acts while a
/// disk that is slow to answer is waited for. Everything else is the stand-in's.
struct Slow {
    under: Arc<StandIn>,
    meanwhile: Mutex<Option<Box<dyn FnOnce() + std::marker::Send>>>,
}

impl Slow {
    fn over(under: Arc<StandIn>) -> Arc<Slow> {
        Arc::new(Slow { under, meanwhile: Mutex::new(None) })
    }

    /// What is done while the next pick is judged.
    fn meanwhile(&self, work: impl FnOnce() + std::marker::Send + 'static) {
        *self.meanwhile.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Box::new(work));
    }
}

impl Tasks for Slow {
    fn find(&self, typed: &str, index: Option<&Index>, stop: &AtomicBool) -> Found {
        self.under.find(typed, index, stop)
    }

    fn open(&self, hit: &Hit) -> Result<Source, Gone> {
        let judged = self.under.open(hit);
        let work = self.meanwhile.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take();
        if let Some(work) = work {
            work();
        }
        judged
    }

    fn stamp(&self) -> u64 {
        self.under.stamp()
    }
}

/// The account of Claude is turned to `account` in the store at `store`.
fn turn(store: &Path, account: &str) {
    crate::accounts::use_profile_in(store, Product::Claude, account, NOW).unwrap();
}

/// A window of one tab that was given a door of the tasks answering every pick with `answer`, and was told that the Threads were read a moment ago in the folder of the first account (`stand.first`) for the work in
/// `work`, as the one search holds them. The first account is in use, and the one pane of the window is in `work`: that is how the window comes to list the project (`scope_projects`).
fn window_with(
    cx: &mut TestAppContext,
    stand: &TwoAccounts,
    work: &Path,
    index: Arc<Index>,
    answer: Result<Source, Gone>,
) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, Arc<Slow>) {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    let under = StandIn::new(Vec::new());
    under.opens_as(answer);
    let door = Slow::over(under);
    let given: Arc<dyn Tasks> = door.clone();
    let folder = work.to_path_buf();
    run(cx, handle, &workspace, move |ws, _, cx| {
        ws.goto.set_test_tasks(Some(given));
        ws.goto.set_test_words(index);
        ws.panes[&1].terminal.update(cx, |terminal, _| terminal.cwd = Some(folder));
    });
    reads_the_threads_in(cx, handle, &workspace, &[stand.first.clone()], work);
    (guard, handle, workspace, door)
}

/// The row of the task `task`, whose Thread said the words in the message `found`.
fn message_row(task: &str, found: &crate::session_index::Hit) -> Hit {
    Hit { source: Source::Message(Box::new(found.clone())), ..hit(task, "please clear the cache", Part::Reply) }
}

/// The row of a task that only its record says the words of: it points to no message of its Thread.
fn record_row(task: &str) -> Hit {
    hit(task, "look at the lighthouse", Part::Assignment)
}

/// The row is pressed for the agent's own screen (the key of the one search that goes to a Thread in a tab of its own), and everything that follows is done: the door judges and answers, and the window has the answer.
fn press_row(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, row: &Hit) {
    let row = row.clone();
    run(cx, handle, workspace, move |ws, window, cx| ws.open_found_task(&row, true, false, window, cx));
}
/// The words have rested in the field of the search and what they asked for has come.
fn rested(cx: &mut TestAppContext) {
    cx.executor().advance_clock(std::time::Duration::from_millis(500));
    cx.run_until_parked();
}

/// The pane that has the keyboard.
fn focused(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// What the pane in front was told to type when its tab was opened: the line that takes its agent back to a Thread, which names that Thread.
fn typed_in_front(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let pane = ws.tabs[ws.active].focused;
        ws.panes[&pane].terminal.read(cx).initial_command().unwrap_or_default().to_string()
    })
}

/// The message of pane `id` that is lit, with the words of it: where a pick of the search went to in a Thread that a pane holds.
fn lit_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Option<String> {
    cx.update(|cx| {
        let pane = &workspace.read(cx).panes[&id];
        let at = pane.chat.as_ref()?.read(cx).lit_item()?;
        match pane.terminal.read(cx).chat()?.items.get(at)? {
            Item::User { text, .. } | Item::Said(text) => Some(text.clone()),
            _ => None,
        }
    })
}

#[gpui_kit::test]
fn a_message_that_the_door_gave_back_is_not_opened_once_the_account_was_turned_in_the_meantime_and_the_next_pick_goes_to_the_account_in_use(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("task-message");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let (index, found) = thread_at(&stand.first, "thread-of-first", &cwd);
    let (_guard, handle, workspace, door) = window_with(cx, &stand, &work, index, Ok(Source::Message(Box::new(found.clone()))));
    let (heard, _listening) = tell_lines(cx, &workspace);

    // The row is pressed while the first account is in use: the door judges it under that account, and the account is turned to the second before the window has the answer.
    let store = stand.store.clone();
    door.meanwhile(move || turn(&store, "second"));
    press_row(cx, handle, &workspace, &message_row("task-1", &found));
    assert_eq!(door.under.opens(), ["task-1"], "the door judged the pick once");
    assert_eq!(tabs_of(cx, &workspace), 1, "the Thread of the account that was left is not opened");
    assert_eq!(*heard.borrow(), [not_looked_through()], "one line, the one for a Thread that this window does not look through");
    assert!(is_read_again(cx, &workspace), "the next search reads the Threads again");

    // The person looks again, as the line leaves them to: the Threads are read under the second account, and the pick of a row of its own opens its Thread.
    let (index_second, found_second) = thread_at(&stand.second(), "thread-of-second", &cwd);
    door.under.opens_as(Ok(Source::Message(Box::new(found_second.clone()))));
    run(cx, handle, &workspace, move |ws, _, _| ws.goto.set_test_words(index_second));
    reads_the_threads_in(cx, handle, &workspace, &[stand.second()], &work);
    press_row(cx, handle, &workspace, &message_row("task-2", &found_second));
    assert_eq!(tabs_of(cx, &workspace), 2, "the Thread of the account in use is opened");
    let typed = typed_in_front(cx, &workspace);
    assert!(typed.contains("thread-of-second") && !typed.contains("thread-of-first"), "the Thread that the door answered for the row is the one that was opened, and not the one of the account that was left: {typed}");
    assert_eq!(heard.borrow().len(), 1, "and nothing more is said");
}

#[gpui_kit::test]
fn a_thread_of_a_task_that_only_its_record_knows_is_not_opened_once_the_account_was_turned_in_the_meantime(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("task-record");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let (index, _) = thread_at(&stand.first, "thread-of-first", &cwd);
    let thread = Source::Thread { product: Product::Claude, id: "thread-of-first".to_string(), cwd, title: "Sweep the cache".to_string() };
    let (_guard, handle, workspace, door) = window_with(cx, &stand, &work, index, Ok(thread));
    let (heard, _listening) = tell_lines(cx, &workspace);

    // The row points to no message, and the Thread that the door gives back has no file of its own that says whose it is: the account of the pick is all that there is to hold it to.
    let store = stand.store.clone();
    door.meanwhile(move || turn(&store, "second"));
    press_row(cx, handle, &workspace, &record_row("task-1"));
    assert_eq!(door.under.opens(), ["task-1"]);
    assert_eq!(tabs_of(cx, &workspace), 1, "the Thread of the account that was left is not opened");
    assert_eq!(*heard.borrow(), [not_looked_through()]);
    assert!(is_read_again(cx, &workspace));

    // With the second account in use, a pick that nothing turns opens the Thread that the door gives back, which is what the person is left to do.
    press_row(cx, handle, &workspace, &record_row("task-1"));
    assert_eq!(tabs_of(cx, &workspace), 2, "a pick under the account that stays is gone to");
    assert!(typed_in_front(cx, &workspace).contains("thread-of-first"), "the Thread that the door gave back is the one that was opened");
    assert_eq!(heard.borrow().len(), 1);
}

#[gpui_kit::test]
fn an_account_that_was_turned_and_turned_back_before_the_answer_came_is_the_one_the_row_was_pressed_on(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("task-and-back");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let (index, found) = thread_at(&stand.first, "thread-of-first", &cwd);
    let (_guard, handle, workspace, door) = window_with(cx, &stand, &work, index, Ok(Source::Message(Box::new(found.clone()))));
    let (heard, _listening) = tell_lines(cx, &workspace);

    // The first account is turned to the second and back to the first while the door answers: the Thread is the first account's, and the first account is in use when it is gone to.
    let store = stand.store.clone();
    door.meanwhile(move || {
        turn(&store, "second");
        turn(&store, "first");
    });
    press_row(cx, handle, &workspace, &message_row("task-1", &found));
    assert_eq!(tabs_of(cx, &workspace), 2, "the Thread of the account in use is opened");
    assert!(typed_in_front(cx, &workspace).contains("thread-of-first"), "and it is the one that the row was pressed on");
    assert!(heard.borrow().is_empty(), "nothing is said: {:?}", heard.borrow());
    assert!(!is_read_again(cx, &workspace), "and what was read of the Threads is as good as it was");
}

#[gpui_kit::test]
fn the_account_that_a_project_was_given_is_the_one_that_its_threads_are_held_to_and_not_the_one_in_use(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("task-project");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let (index, found) = thread_at(&stand.first, "thread-of-first", &cwd);
    let (_guard, handle, workspace, door) = window_with(cx, &stand, &work, index, Ok(Source::Message(Box::new(found.clone()))));
    let (heard, _listening) = tell_lines(cx, &workspace);
    // The project works on the first account whichever is in use, and the second is the one in use.
    crate::accounts::use_for_project_in(&stand.store, Product::Claude, &work, Some("first")).unwrap();
    stand.turn_to("second");

    // The account in use is turned to the first while the door answers: the account of the project did not move, and the Thread is gone to.
    let store = stand.store.clone();
    door.meanwhile(move || turn(&store, "first"));
    press_row(cx, handle, &workspace, &message_row("task-1", &found));
    assert_eq!(tabs_of(cx, &workspace), 2, "the Thread of the project's account is opened though the account in use was turned");
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());

    // The project is given the second account while the door answers: its Threads are the first account's no more, and the Thread is not opened.
    let (store, folder) = (stand.store.clone(), work.clone());
    door.meanwhile(move || crate::accounts::use_for_project_in(&store, Product::Claude, &folder, Some("second")).unwrap());
    press_row(cx, handle, &workspace, &message_row("task-2", &found));
    assert_eq!(tabs_of(cx, &workspace), 2, "the Thread of the account that the project left is not opened");
    assert_eq!(*heard.borrow(), [not_looked_through()]);
}

#[gpui_kit::test]
fn a_task_picked_with_return_and_turned_away_leaves_the_person_where_they_were_and_the_search_asked_again_finds_the_account_in_use(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("task-return");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let (index, found) = thread_at(&stand.first, "thread-of-first", &cwd);
    let (_guard, handle, workspace, door) = window_with(cx, &stand, &work, index, Ok(Source::Message(Box::new(found.clone()))));
    let (heard, _listening) = tell_lines(cx, &workspace);
    let before = focused(cx, &workspace);
    door.under.finds(Found { hits: vec![message_row("task-1", &found)], ..Found::default() });

    // The words are typed after the prefix and rest, and the one row that they find is picked with Return while the first account is in use; the account is turned while the door answers.
    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("=cache", window, cx));
    rested(cx);
    let listed = said_by_the_search(cx, &workspace).unwrap_or_default();
    assert!(listed.contains("query \"=cache\", 1 result"), "the task is found for the words that were typed:\n{listed}");
    let store = stand.store.clone();
    door.meanwhile(move || turn(&store, "second"));
    press(cx, handle, "enter");
    assert_eq!(door.under.opens(), ["task-1"], "the door judged the pick once");
    assert_eq!(tabs_of(cx, &workspace), 1, "the Thread of the account that was left is not opened");
    assert_eq!(*heard.borrow(), [not_looked_through()], "one line says why");
    assert_eq!(focused(cx, &workspace), before, "the keyboard is where it was");

    // The search is opened again with the same words: it asks the door again, finds the task of the account in use, and Option and Return go to its Thread in a tab of its own.
    let (index_second, found_second) = thread_at(&stand.second(), "thread-of-second", &cwd);
    door.under.opens_as(Ok(Source::Message(Box::new(found_second.clone()))));
    door.under.finds(Found { hits: vec![message_row("task-2", &found_second)], ..Found::default() });
    run(cx, handle, &workspace, move |ws, _, _| ws.goto.set_test_words(index_second));
    reads_the_threads_in(cx, handle, &workspace, &[stand.second()], &work);
    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("=cache", window, cx));
    rested(cx);
    assert_eq!(door.under.asked(), ["cache", "cache"], "the words were looked for again");
    press(cx, handle, "alt-enter");
    assert_eq!(door.under.opens(), ["task-1", "task-2"]);
    assert_eq!(tabs_of(cx, &workspace), 2, "the Thread of the account in use is opened");
    let typed = typed_in_front(cx, &workspace);
    assert!(typed.contains("thread-of-second") && !typed.contains("thread-of-first"), "and it is the Thread of the row that the second search found: {typed}");
    assert_eq!(heard.borrow().len(), 1, "and nothing more is said");
}

/// A pane holds the Thread that did the task. A pick whose account was turned while the door answered brings neither that pane to the front nor any message of it to light: what the person was in stays as it
/// was, with no way back to make. With the account turned back the same pick goes to the pane that holds the very Thread that the door answered for, at the message that the row says, and Back is where the person was.
#[gpui_kit::test]
fn a_pane_that_holds_the_thread_of_the_account_that_was_left_is_not_brought_to_the_front_and_the_one_of_the_account_in_use_is_with_the_way_back(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("task-held");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let home = TestHome::new("task-held");
    let (_guard, handle, workspace) = window_of(cx, &home, &[(1, "claude"), (2, "claude")], false);
    begins_a_thread(&workspace, 1, "Claude Code", &home, cx);
    begins_a_thread(&workspace, 2, "Claude Code", &home, cx);
    // Pane 1 is in the Thread of the first account (its session is `agent-door-1`), which has said the two messages that the index of the words has of it; the person is in pane 2.
    let said = ["please clear the cache", "the cache is cleared"];
    let events = [Heard::User { text: said[0].to_string(), queued: false, files: Vec::new() }, Heard::Said { text: said[1].to_string(), fresh: true }];
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    });
    cx.run_until_parked();
    let cwd = home.project().to_string_lossy().into_owned();
    let (index, found) = thread_at(&stand.first, "agent-door-1", &cwd);
    let under = StandIn::new(Vec::new());
    under.opens_as(Ok(Source::Message(Box::new(found.clone()))));
    let door = Slow::over(under);
    let given: Arc<dyn Tasks> = door.clone();
    run(cx, handle, &workspace, move |ws, window, cx| {
        ws.goto.set_test_tasks(Some(given));
        ws.goto.set_test_words(index);
        ws.focus_pane(2, window, cx);
    });
    let (heard, _listening) = tell_lines(cx, &workspace);
    assert_eq!(focused(cx, &workspace), 2);

    // The account is turned to the second while the door answers: the pane of the Thread that is held is not brought to the front, nothing is lit in it, and there is no way back from a place that was not gone to.
    let store = stand.store.clone();
    door.meanwhile(move || turn(&store, "second"));
    press_row(cx, handle, &workspace, &message_row("task-1", &found));
    assert_eq!(focused(cx, &workspace), 2, "the person is where they were");
    assert_eq!(lit_in(cx, &workspace, 1), None, "nothing of the Thread of the account that was left is lit");
    assert_eq!(*heard.borrow(), [not_looked_through()]);
    assert!(!cx.update(|cx| workspace.read(cx).nav_can(false)), "there is no way back from a place that was not gone to");

    // The first account is in use again: the same row goes to the pane that holds that Thread, at the message that it says, and no second pane of it is opened.
    stand.turn_to("first");
    press_row(cx, handle, &workspace, &message_row("task-1", &found));
    assert_eq!(focused(cx, &workspace), 1, "the pane that holds the Thread is brought to the front");
    assert_eq!(lit_in(cx, &workspace, 1).as_deref(), Some(said[found.place]), "at the message that the row says");
    assert_eq!(tabs_of(cx, &workspace), 1, "a Thread that a pane holds is not opened a second time");
    assert_eq!(heard.borrow().len(), 1, "and nothing more is said");
    assert!(cx.update(|cx| workspace.read(cx).nav_can(false)), "there is a way back");
    run(cx, handle, &workspace, |ws, window, cx| ws.nav_go(false, window, cx));
    assert_eq!(focused(cx, &workspace), 2, "Back is where the person was");
}

/// The one search is opened with `typed` over the door that finds `row` and no other, and the row is picked with Option and Return: the Thread is gone to in a tab of its own and the search is put away. What the search said
/// of itself before the pick is given back.
fn picks_the_row_of(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, door: &Slow, typed: &str, row: &Hit) -> String {
    door.under.finds(Found { hits: vec![row.clone()], ..Found::default() });
    let typed = typed.to_string();
    run(cx, handle, workspace, move |ws, window, cx| ws.open_one(&typed, window, cx));
    rested(cx);
    let listed = said_by_the_search(cx, workspace).unwrap_or_default();
    press(cx, handle, "alt-enter");
    listed
}

/// The answer of the door for `row` comes as `source`, while the one pane of the window is in `folder`: the row was pressed when the pane was in the project (`window_with`), and what the window does with the answer is
/// what is asked.
fn answers(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, row: &Hit, source: &Source, folder: &Path) {
    let (row, source, folder) = (row.clone(), source.clone(), folder.to_path_buf());
    run(cx, handle, workspace, move |ws, window, cx| {
        let pressed = Pressed { at: ws.tabs.get(ws.active).map(|tab| (tab.id, tab.focused)), on: AccountAtPress::of(&row), search: None };
        ws.panes[&1].terminal.update(cx, |terminal, _| terminal.cwd = Some(folder));
        ws.task_opened(Ok(source), pressed, true, false, window, cx);
    });
}

#[gpui_kit::test]
fn back_after_a_task_was_gone_to_is_the_search_as_it_was_left_once_and_then_the_place_before(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("task-back");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let (index, found) = thread_at(&stand.first, "thread-of-first", &cwd);
    let (_guard, handle, workspace, door) = window_with(cx, &stand, &work, index, Ok(Source::Message(Box::new(found.clone()))));
    let (heard, _listening) = tell_lines(cx, &workspace);
    let before = focused(cx, &workspace);

    // The words and a filter are typed after the prefix, and the one row that they find is picked with Option and Return: its Thread is gone to in a tab of its own and the search is put away.
    let listed = picks_the_row_of(cx, handle, &workspace, &door, "=cache @Mira", &message_row("task-1", &found));
    assert!(listed.contains("query \"=cache @Mira\", 1 result"), "the task is found for the words and the filter that were typed:\n{listed}");
    assert_eq!(tabs_of(cx, &workspace), 2, "the Thread is gone to in a tab of its own");
    assert!(said_by_the_search(cx, &workspace).is_none(), "and the search is put away");

    // Back is the search as it was left, with its words, its filter and its row, and nothing is gone to again. The search reads again as it comes back (`reopen_search`), and its rows are there once it has rested.
    goes_back(cx, handle, &workspace);
    rested(cx);
    let back = said_by_the_search(cx, &workspace).expect("Back brings the search in front");
    assert!(back.contains("query \"=cache @Mira\", 1 result"), "the words, the filter and the row are as they were:\n{back}");
    assert_eq!(door.under.opens(), ["task-1"], "the door was asked where the row goes once");

    // Once: Escape puts the search away, and the next Back is the place that the person came from.
    press(cx, handle, "escape");
    assert!(said_by_the_search(cx, &workspace).is_none(), "Escape puts the search away");
    goes_back(cx, handle, &workspace);
    assert!(said_by_the_search(cx, &workspace).is_none(), "the search is brought back once");
    assert_eq!(focused(cx, &workspace), before, "Back is where the person was");
    assert!(heard.borrow().is_empty(), "nothing is said: {:?}", heard.borrow());
}

#[gpui_kit::test]
fn back_after_a_thread_that_only_the_record_of_a_task_knows_was_gone_to_is_the_search_as_it_was_left(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("task-back-record");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let (index, _) = thread_at(&stand.first, "thread-of-first", &cwd);
    let thread = Source::Thread { product: Product::Claude, id: "thread-of-first".to_string(), cwd, title: "Sweep the cache".to_string() };
    let (_guard, handle, workspace, door) = window_with(cx, &stand, &work, index, Ok(thread));
    let before = focused(cx, &workspace);

    // The row points to no message: its Thread is gone to in a tab of its own, which holds it, and Back is the search as it was left.
    let listed = picks_the_row_of(cx, handle, &workspace, &door, "=lighthouse #app", &record_row("task-1"));
    assert!(listed.contains("query \"=lighthouse #app\", 1 result"), "the task is found for the words and the filter that were typed:\n{listed}");
    assert_eq!(tabs_of(cx, &workspace), 2, "the Thread is gone to in a tab of its own");
    assert!(typed_in_front(cx, &workspace).contains("thread-of-first"), "and it is the one that the door gave back");
    goes_back(cx, handle, &workspace);
    rested(cx);
    let back = said_by_the_search(cx, &workspace).expect("Back brings the search in front");
    assert!(back.contains("query \"=lighthouse #app\", 1 result"), "the words, the filter and the row are as they were:\n{back}");
    press(cx, handle, "escape");
    goes_back(cx, handle, &workspace);
    assert!(said_by_the_search(cx, &workspace).is_none(), "the search is brought back once");
    assert_eq!(focused(cx, &workspace), before, "and then Back is where the person was");
}

#[gpui_kit::test]
fn back_after_a_task_was_gone_to_is_the_place_before_when_the_account_was_turned_since(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("task-back-turned");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let (index, found) = thread_at(&stand.first, "thread-of-first", &cwd);
    let (_guard, handle, workspace, door) = window_with(cx, &stand, &work, index, Ok(Source::Message(Box::new(found.clone()))));
    let before = focused(cx, &workspace);
    picks_the_row_of(cx, handle, &workspace, &door, "=cache", &message_row("task-1", &found));
    assert_eq!(tabs_of(cx, &workspace), 2, "the Thread is gone to in a tab of its own");

    // The account is turned to the second after the Thread was gone to: the search holds what the first said, so it is not brought in front, and Back is the place before.
    stand.turn_to("second");
    goes_back(cx, handle, &workspace);
    assert!(said_by_the_search(cx, &workspace).is_none(), "what the account that was left said is not brought in front");
    assert_eq!(focused(cx, &workspace), before, "Back is the place before");
    assert!(cx.update(|cx| workspace.read(cx).nav.search_return.is_none()), "and the search is let go of");
}

#[gpui_kit::test]
fn an_answer_for_a_project_that_the_window_does_not_list_any_more_is_not_opened_and_is_when_it_is_listed_again(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("task-listed");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let (index, found) = thread_at(&stand.first, "thread-of-first", &cwd);
    let (_guard, handle, workspace, _door) = window_with(cx, &stand, &work, index, Ok(Source::Message(Box::new(found.clone()))));
    let (heard, _listening) = tell_lines(cx, &workspace);
    let message = Source::Message(Box::new(found.clone()));
    let thread = Source::Thread { product: Product::Claude, id: "thread-of-first".to_string(), cwd, title: "Sweep the cache".to_string() };
    let row = message_row("task-1", &found);
    let away = work.with_file_name("elsewhere");

    // The row was pressed with the pane in the project, which the Threads were read for. The pane is in another folder when the answer comes: the project is not listed any more, and neither a message nor a Thread of
    // it is opened. One line says that the window does not look through it, and the next search reads again.
    answers(cx, handle, &workspace, &row, &message, &away);
    assert_eq!(tabs_of(cx, &workspace), 1, "a message of a project that is not listed is not gone to");
    assert_eq!(*heard.borrow(), [not_looked_through()], "one line, the one for a Thread that this window does not look through");
    assert!(is_read_again(cx, &workspace), "the next search reads the Threads again");
    answers(cx, handle, &workspace, &row, &thread, &away);
    assert_eq!(tabs_of(cx, &workspace), 1, "a Thread of a project that is not listed is not gone to");
    assert_eq!(*heard.borrow(), [not_looked_through(), not_looked_through()]);

    // The pane is in the project again: the same answer is gone to, which is what the person is left to do.
    answers(cx, handle, &workspace, &row, &thread, &work);
    assert_eq!(tabs_of(cx, &workspace), 2, "a Thread of the project that is listed again is gone to");
    assert!(typed_in_front(cx, &workspace).contains("thread-of-first"), "and it is the one that the door gave back");
    assert_eq!(heard.borrow().len(), 2, "and nothing more is said");
}
