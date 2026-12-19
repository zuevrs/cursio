//! The search of the words from the window's side: where it may look (the accounts in use, the places of the projects), a message that is gone to after its Thread went or the window was told not to look
//! through it any more, the very message when a phrase was said again and again, and Back, which brings the search itself back as it was left. The panes are stand-ins: no agent runs and no file of
//! an agent is read.

use super::super::agent_door_tests::{begins_a_thread, window_of};
use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::float_window_tests::run;
use super::super::popover_kit::{drawn, window};
use super::*;
use crate::chat::{Event as Heard, Item};
use crate::session_index::{Hit, Index, Record, Said as Spoken, Who, Words, anchor_of};
use crate::sessions::Product;
use crate::testkit::agent_sheet::test_home::TestHome;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::{cell::RefCell, rc::Rc};

const ASK: &str = "continue the cache work";

fn spoken(who: Who, text: &str) -> Spoken {
    Spoken { who, at: None, text: text.into() }
}

/// A Thread of Claude Code in `cwd`, whose file is one that is there (a hit is only found while it is).
fn record(id: &str, cwd: &str, messages: Vec<Spoken>) -> Record {
    Record {
        product: Product::Claude,
        id: id.to_string(),
        cwd: cwd.to_string(),
        title: format!("Thread {id}"),
        at: 1_700_000_000,
        file: std::env::current_exe().unwrap_or_else(|_| PathBuf::from("/bin/sh")),
        len: 1,
        stamp: 1,
        messages,
    }
}

fn hit_for(index: &Index, query: &str) -> Hit {
    index.search(&Words::parse(query).unwrap(), 8).hits.into_iter().next().expect("a Thread says the words")
}

pub(super) fn here_of(accounts: Vec<(Product, PathBuf)>, projects: Vec<(PathBuf, Vec<PathBuf>)>) -> Here {
    Here { accounts, projects, begun: std::collections::HashSet::new() }
}

pub(super) fn tell_lines(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::<String>::new()));
    let ears = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                ears.borrow_mut().push(words.clone());
            }
        })
    });
    (heard, listening)
}

pub(super) fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    let keystroke = crate::testkit::keys::parse(keys).expect("a key");
    handle.update(cx, move |_, window, cx| window.dispatch_keystroke(keystroke, cx)).expect("the window is open");
    cx.run_until_parked();
}

pub(super) fn tabs_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> usize {
    cx.update(|cx| workspace.read(cx).tabs.len())
}

pub(super) fn said_by_the_search(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| workspace.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx)))
}

#[test]
fn each_read_of_the_threads_is_counted_and_the_scope_is_kept_by_the_count() {
    let mut goto = Goto::new(&[]);
    assert!(goto.here.is_none(), "no read has come: nothing is known of where the Threads are");
    goto.set_here(here_of(vec![(Product::Claude, PathBuf::from("/home/a/.claude"))], Vec::new()));
    let first = goto.here.clone().unwrap();
    goto.set_here(here_of(vec![(Product::Claude, PathBuf::from("/home/b/.claude"))], Vec::new()));
    let second = goto.here.clone().unwrap();
    assert!(!Arc::ptr_eq(&first, &second));
    assert_eq!(goto.here_made, 2, "each read is its own: the count is what the scope is kept by, and no address that another read may come to stand at");
}

#[gpui_kit::test]
fn the_scope_follows_the_read_and_is_the_same_scope_while_nothing_changed(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let none = run(cx, handle, &workspace, |ws, _, _| ws.words_scope());
    assert!(none.is_none(), "until a read has come the window has no scope to give");
    let dir = std::env::temp_dir();
    let (first, again) = run(cx, handle, &workspace, |ws, _, _| {
        ws.goto.set_here(here_of(vec![(Product::Claude, PathBuf::from("/home/a/.claude"))], vec![(dir.clone(), vec![dir.clone()])]));
        (ws.words_scope().expect("a scope"), ws.words_scope().expect("a scope"))
    });
    assert!(Arc::ptr_eq(&first, &again), "asked again, the scope that was made is the one that is given");
    assert!(first.fenced && first.accounts.len() == 1 && first.projects.len() == 1);
    let next = run(cx, handle, &workspace, |ws, _, _| {
        ws.goto.set_here(here_of(Vec::new(), Vec::new()));
        ws.words_scope().expect("a scope")
    });
    assert!(!Arc::ptr_eq(&first, &next), "a read that came since is another scope");
    assert!(next.accounts.is_empty() && next.projects.is_empty());
}

#[gpui_kit::test]
fn a_message_of_a_thread_that_is_gone_or_that_the_window_may_not_look_through_any_more_opens_nothing_and_a_line_says_so(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("cursio-search-gone-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("thread.jsonl");
    std::fs::write(&file, "x").unwrap();
    let cwd = dir.to_string_lossy().into_owned();
    let thread = Record { file: file.clone(), ..record("g1", &cwd, vec![spoken(Who::You, "please clear the cache")]) };
    let hit = hit_for(&Index::build(vec![Arc::new(thread)]), "cache");
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    let (heard, _listening) = tell_lines(cx, &workspace);
    let opened = |cx: &mut TestAppContext, hit: &Hit| {
        let hit = hit.clone();
        run(cx, handle, &workspace, move |ws, window, cx| {
            ws.open_found_words(&hit, true, false, window, cx);
            ws.goto.found_in
        })
    };

    // The account that is in use keeps its Threads somewhere else: the row that was in the list when that changed opens nothing.
    run(cx, handle, &workspace, |ws, _, _| ws.goto.set_here(here_of(vec![(Product::Claude, PathBuf::from("/another/account"))], Vec::new())));
    assert_eq!(opened(cx, &hit), None);
    assert_eq!((tabs_of(cx, &workspace), heard.borrow().len()), (1, 1), "no Thread was opened and one line said so");

    // The project was taken out of the lists: the same.
    let account = (Product::Claude, dir.clone());
    run(cx, handle, &workspace, |ws, _, _| ws.goto.set_here(here_of(vec![account.clone()], vec![(PathBuf::from("/some/other/project"), vec![PathBuf::from("/some/other/project")])])));
    assert_eq!(opened(cx, &hit), None);
    assert_eq!((tabs_of(cx, &workspace), heard.borrow().len()), (1, 2));
    assert!(!heard.borrow()[0].is_empty());

    // The account and the project are as they were: the Thread is opened, and no line is said.
    run(cx, handle, &workspace, |ws, _, _| ws.goto.set_here(here_of(vec![account.clone()], vec![(dir.clone(), vec![dir.clone()])])));
    assert!(opened(cx, &hit).is_some(), "the pane that was opened is told to Back");
    assert_eq!((tabs_of(cx, &workspace), heard.borrow().len()), (2, 2));

    // The file of the Thread is not there any more: the same as the others, and the pane that was in front stays.
    std::fs::remove_file(&file).unwrap();
    assert_eq!(opened(cx, &hit), None);
    assert_eq!((tabs_of(cx, &workspace), heard.borrow().len()), (2, 3));
    let lines = heard.borrow().clone();
    assert_ne!(lines[0], lines[2], "a Thread that the window may not look through and one that is gone are not said alike");
    std::fs::remove_dir_all(&dir).ok();
}

/// What the Thread of pane `id` says, as the pane has it: the person's words and the agent's, in this order.
fn tells(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId, told: &[(bool, &str)]) {
    let events: Vec<Heard> = told
        .iter()
        .map(|(by_person, text)| {
            if *by_person { Heard::User { text: text.to_string(), queued: false, files: Vec::new() } } else { Heard::Said { text: text.to_string(), fresh: true } }
        })
        .collect();
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&id].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    });
    cx.run_until_parked();
}

/// The item of pane `id` that is lit, by its place in the Thread.
fn lit_at(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Option<usize> {
    cx.update(|cx| workspace.read(cx).panes[&id].chat.as_ref()?.read(cx).lit_item())
}

#[gpui_kit::test]
fn a_phrase_that_was_said_again_and_again_is_gone_to_by_its_own_place_and_not_by_the_count_of_those_that_say_the_words(cx: &mut TestAppContext) {
    let home = TestHome::new("search-exact");
    let (_guard, handle, workspace) = window_of(cx, &home, &[(1, "claude"), (2, "claude")], false);
    begins_a_thread(&workspace, 1, "Claude Code", &home, cx);
    begins_a_thread(&workspace, 2, "Claude Code", &home, cx);
    // The Thread draws a note that says the words and that the index does not have, and then the same ask three times.
    tells(cx, &workspace, 1, &[(false, "an old note: continue cache"), (true, ASK), (false, "which part?"), (true, ASK), (false, "the cache work, then"), (true, ASK)]);
    let index = Arc::new(Index::build(vec![Arc::new(record(
        "agent-door-1",
        &home.project().to_string_lossy(),
        vec![
            spoken(Who::You, ASK),
            spoken(Who::Agent, "which part?"),
            spoken(Who::You, ASK),
            spoken(Who::Agent, "the cache work, then"),
            spoken(Who::You, ASK),
        ],
    ))]));
    // The hit is the third ask: the count of the messages that say the words before it is two, which is the second ask of the Thread as it is drawn (the note is the first that says them).
    let mut hit = hit_for(&index, "continue cache");
    (hit.place, hit.nth) = (4, 2);
    assert_eq!(index.occurrence(&hit), Some(2));
    assert_eq!(hit.anchor, anchor_of(ASK));

    let held = index.clone();
    run(cx, handle, &workspace, move |ws, _, _| ws.goto.set_test_words(held));
    run(cx, handle, &workspace, move |ws, window, cx| ws.open_found_words(&hit, false, false, window, cx));
    assert_eq!(cx.update(|cx| workspace.read(cx).tabs[workspace.read(cx).active].focused), 1, "the pane that holds the Thread comes to the front");
    let items = cx.update(|cx| workspace.read(cx).panes[&1].terminal.read(cx).chat().map(|log| log.items.clone()).unwrap_or_default());
    let asks: Vec<usize> = items.iter().enumerate().filter(|(_, item)| matches!(item, Item::User { text, .. } if text == ASK)).map(|(at, _)| at).collect();
    assert_eq!(asks.len(), 3, "the Thread has said the ask three times");
    let lit = lit_at(cx, &workspace, 1);
    assert_eq!(lit, Some(asks[2]), "the third ask is lit: the one that was found");
    assert_ne!(lit, Some(asks[1]), "and not the second, which is where the count of the messages that say the words would have gone");
    assert_eq!(tabs_of(cx, &workspace), 1, "a Thread that a pane holds is not opened a second time");
}

/// A palette over the three Threads that say `cache`, in the window: the keys of the chips are used as a hand does.
fn search_threads() -> Arc<Index> {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    Arc::new(Index::build(vec![
        Arc::new(record("t1", &cwd, vec![spoken(Who::You, "please clear the cache"), spoken(Who::Agent, "the cache is cleared")])),
        Arc::new(record("t2", &cwd, vec![spoken(Who::You, "the cache keeps growing"), spoken(Who::Agent, "I will look at the cache")])),
        Arc::new(record("t3", &cwd, vec![spoken(Who::Agent, "cache warmed")])),
    ]))
}

#[gpui_kit::test]
fn back_after_a_message_was_gone_to_brings_the_search_back_as_it_was_left_and_only_once(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    run(cx, handle, &workspace, |ws, _, _| ws.goto.set_test_words(search_threads()));
    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("\"cache", window, cx));
    drawn(cx, handle, "palette-");
    // The chip of the author, and the light on the second row: what the person did before picking.
    press(cx, handle, "alt-3");
    press(cx, handle, "down");
    let before = said_by_the_search(cx, &workspace).expect("the search is open");
    assert!(before.contains("filters: author=you"), "{before}");
    let lit = cx.update(|cx| workspace.read(cx).palette.as_ref().map(|palette| palette.read(cx).lit_of())).expect("the search is open");
    assert_eq!(lit, (1, 2), "two Threads are left by the chip, and the light is on the second");

    // Option and Return opens the Thread on the agent's own screen: no Thread view, and no agent started by the test.
    press(cx, handle, "alt-enter");
    assert!(said_by_the_search(cx, &workspace).is_none(), "the pick put the search away");
    assert_eq!(tabs_of(cx, &workspace), 2, "the Thread was gone to in a tab of its own");
    assert!(cx.update(|cx| workspace.read(cx).nav_can(false)), "there is a way back");

    run(cx, handle, &workspace, |ws, window, cx| ws.nav_go(false, window, cx));
    let after = said_by_the_search(cx, &workspace).expect("Back brought the search in front");
    assert!(after.contains("query \"\\\"cache\"") && after.contains("filters: author=you"), "its words and its chip are as they were:\n{after}");
    let lit = cx.update(|cx| workspace.read(cx).palette.as_ref().map(|palette| palette.read(cx).lit_of())).expect("the search is open");
    assert_eq!(lit, (1, 2), "and so is the row that was lit");
    assert!(
        drawn(cx, handle, "palette-").iter().any(|name| name == "palette-filter-reset"),
        "the chip that is on is drawn as on: `Reset` is there"
    );

    // Once: the search is put away again, and Back is no longer the search.
    press(cx, handle, "escape");
    assert!(said_by_the_search(cx, &workspace).is_none());
    assert!(cx.update(|cx| workspace.read(cx).nav.search_return.is_none()), "what was left is let go of when it was come back to");
}

#[gpui_kit::test]
fn the_search_that_is_kept_for_back_is_let_go_of_by_a_new_search_and_by_forgetting_the_words(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    run(cx, handle, &workspace, |ws, _, _| ws.goto.set_test_words(search_threads()));
    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("\"cache", window, cx));
    press(cx, handle, "alt-enter");
    assert!(cx.update(|cx| workspace.read(cx).nav.search_return.is_some()), "a message was gone to: the search is kept for Back");
    // The search is opened anew: what was kept is not come back to, and Back is the history of the places as it was.
    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("", window, cx));
    assert!(cx.update(|cx| workspace.read(cx).nav.search_return.is_none()));
    press(cx, handle, "escape");
    // The words of the Threads are let go of (the search of them is off): a search that was kept holds them in its list, and goes too.
    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("\"cache", window, cx));
    press(cx, handle, "alt-enter");
    assert!(cx.update(|cx| workspace.read(cx).nav.search_return.is_some()));
    run(cx, handle, &workspace, |ws, _, _| ws.forget_thread_words());
    assert!(cx.update(|cx| workspace.read(cx).nav.search_return.is_none()), "nothing of what was said in a Thread stays in the window's memory");
}

const ACCOUNTS_AT: i64 = 1_790_000_000;

/// Claude with the accounts `first` (in use) and `second` in a store of the test's own, a Thread kept in the folder of the first, and one that lies with no account: the login's own. The store is the one that a thread
/// asks while the guard of `accounts_dir_for_test` is held, and the folders go with the stand. No agent is started and no account is signed in.
pub(super) struct TwoAccounts {
    top: PathBuf,
    pub(super) store: PathBuf,
    pub(super) first: PathBuf,
    pub(super) own: PathBuf,
}

impl TwoAccounts {
    pub(super) fn new(tag: &str) -> TwoAccounts {
        let top = std::env::temp_dir().join(format!("cursio-search-account-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        let store = top.join("accounts");
        std::fs::create_dir_all(&store).unwrap();
        for name in ["first", "second"] {
            crate::accounts::add_in_a_click(&store, Product::Claude, name, ACCOUNTS_AT).unwrap();
        }
        crate::accounts::use_profile_in(&store, Product::Claude, "first", ACCOUNTS_AT).unwrap();
        let kept_in = |home: PathBuf| {
            std::fs::create_dir_all(&home).unwrap();
            let file = home.join("thread.jsonl");
            std::fs::write(&file, "x").unwrap();
            file
        };
        let first = kept_in(crate::accounts::profile_dir_in(&store, Product::Claude, "first"));
        let own = kept_in(top.join("own").join(".claude"));
        TwoAccounts { top, store, first, own }
    }

    pub(super) fn turn_to(&self, account: &str) {
        crate::accounts::use_profile_in(&self.store, Product::Claude, account, ACCOUNTS_AT).unwrap();
    }

    /// `Remove` of the account in use on the Agents page, the one way that Claude is on its own login again (the folder of the account goes with it).
    pub(super) fn back_to_the_login(&self, account: &str) {
        crate::accounts::remove_in_a_click(&self.store, Product::Claude, account).unwrap();
    }

    /// A Thread file kept in the folder of the second account.
    pub(super) fn second(&self) -> PathBuf {
        let home = crate::accounts::profile_dir_in(&self.store, Product::Claude, "second");
        std::fs::create_dir_all(&home).unwrap();
        let file = home.join("thread.jsonl");
        std::fs::write(&file, "x").unwrap();
        file
    }

    /// A folder for the work of the Threads, and its name as a record has it.
    pub(super) fn work(&self) -> (PathBuf, String) {
        let work = self.top.join("work");
        std::fs::create_dir_all(&work).unwrap();
        let name = work.to_string_lossy().into_owned();
        (work, name)
    }
}

impl Drop for TwoAccounts {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.top);
    }
}

/// The Thread kept in `file`, begun in `cwd`, as the index of the words has it, and its message that says `cache`.
pub(super) fn thread_at(file: &Path, id: &str, cwd: &str) -> (Arc<Index>, Hit) {
    let thread = Record { file: file.to_path_buf(), ..record(id, cwd, vec![spoken(Who::You, "please clear the cache"), spoken(Who::Agent, "the cache is cleared")]) };
    let index = Arc::new(Index::build(vec![Arc::new(thread)]));
    let hit = hit_for(&index, "cache");
    (index, hit)
}

/// What an index that several accounts left behind holds: one Thread in each of `threads` (its file and its id), all begun in `cwd`.
pub(super) fn threads_at(threads: &[(&Path, &str)], cwd: &str) -> Arc<Index> {
    let records = threads
        .iter()
        .map(|(file, id)| Arc::new(Record { file: file.to_path_buf(), ..record(id, cwd, vec![spoken(Who::You, "please clear the cache"), spoken(Who::Agent, "the cache is cleared")]) }))
        .collect();
    Arc::new(Index::build(records))
}

/// Goes to the message of `hit` as a pick of the search does (`open_found_words`): the pane that it came to, and none where nothing was opened.
fn goes_to(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, hit: &Hit) -> Option<PaneId> {
    let hit = hit.clone();
    run(cx, handle, workspace, move |ws, window, cx| {
        ws.open_found_words(&hit, true, false, window, cx);
        ws.goto.found_in
    })
}

/// The window is told that the Threads were read a moment ago in the folders of `files`, for the work in `work`: the scope that it goes by, whichever account is in use when a message is gone to.
pub(super) fn reads_the_threads_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, files: &[PathBuf], work: &Path) {
    let homes: Vec<(Product, PathBuf)> = files.iter().map(|file| (Product::Claude, file.parent().unwrap().to_path_buf())).collect();
    let place = work.to_path_buf();
    run(cx, handle, workspace, move |ws, _, _| {
        ws.goto.set_here(here_of(homes, vec![(place.clone(), vec![place])]));
        ws.goto.words_at = Some(std::time::Instant::now());
        ws.goto.accounts_read = Some(accounts_in_use());
    });
}

/// Whether the next search reads the Threads again at once: what a message that was turned away for its account says of the scope that it was turned away by.
pub(super) fn is_read_again(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).goto.words_at.is_none())
}

/// The search of the words opened over `index`, and its one message picked with Option and Return: the Thread is gone to in a tab of its own, and the search is kept for Back.
pub(super) fn picks_the_message_of(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, index: Arc<Index>) {
    run(cx, handle, workspace, move |ws, _, _| ws.goto.set_test_words(index));
    run(cx, handle, workspace, |ws, window, cx| ws.open_one("\"cache", window, cx));
    drawn(cx, handle, "palette-");
    press(cx, handle, "alt-enter");
    assert_eq!(tabs_of(cx, workspace), 2, "the Thread was gone to in a tab of its own");
    assert!(cx.update(|cx| workspace.read(cx).nav.search_return.is_some()), "a message was gone to: the search is kept for Back");
}

pub(super) fn goes_back(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    run(cx, handle, workspace, |ws, window, cx| ws.nav_go(false, window, cx));
}

/// How many rows the search in front lists, and None where no search is in front.
pub(super) fn results_of_the_search(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<usize> {
    said_by_the_search(cx, workspace)?.lines().next()?.rsplit(", ").next()?.split(' ').next()?.parse().ok()
}

/// A little time on, as long as it takes the open search to have asked the store of accounts.
fn a_moment_on(cx: &mut TestAppContext) {
    cx.executor().advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
}

/// The folder of an account: a message of the account that was in use when the Threads were read is turned away once another account is in use, and gone to again when the first is.
#[gpui_kit::test]
fn a_message_of_the_account_that_was_in_use_when_the_threads_were_read_opens_nothing_once_the_person_turned_to_another(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("pick");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let (_, hit) = thread_at(&stand.first, "a1", &cwd);
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    let (heard, _listening) = tell_lines(cx, &workspace);
    // What the window read of the Threads while the first account was in use: its folder and the place of the work. A switch of account is not told to the window, so its scope goes on saying this.
    reads_the_threads_in(cx, handle, &workspace, &[stand.first.clone()], &work);
    // The first account is in use, as the scope says: the message is gone to, and nothing is put off.
    assert!(goes_to(cx, handle, &workspace, &hit).is_some());
    assert_eq!((tabs_of(cx, &workspace), heard.borrow().len(), is_read_again(cx, &workspace)), (2, 0, false));
    // The person turns to the second account. The scope still lists the first account's Thread, and the store says it is another's: nothing opens, a line says so, and the next search reads the Threads again.
    stand.turn_to("second");
    assert_eq!(goes_to(cx, handle, &workspace, &hit), None);
    assert_eq!((tabs_of(cx, &workspace), heard.borrow().len(), is_read_again(cx, &workspace)), (2, 1, true));
    // And back to the first account: the same message is its own again, and is gone to.
    stand.turn_to("first");
    assert!(goes_to(cx, handle, &workspace, &hit).is_some());
    assert_eq!(heard.borrow().len(), 1, "no other line was said");
}

/// The login of the agent after an account was in use: the account is removed, so that no account is in use, and what lies in the folder of an account is no more the login's than another account's is.
#[gpui_kit::test]
fn a_message_of_an_account_opens_nothing_once_the_agent_is_back_on_its_own_login(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("pick-login");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let (_, hit) = thread_at(&stand.first, "l1", &cwd);
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    let (heard, _listening) = tell_lines(cx, &workspace);
    reads_the_threads_in(cx, handle, &workspace, &[stand.first.clone()], &work);
    assert!(goes_to(cx, handle, &workspace, &hit).is_some(), "the first account is in use, and the message is its own");
    // The account in use is removed: Claude is on its own login, which is no folder of an account. The scope still lists the Thread of the account that was left.
    stand.back_to_the_login("first");
    assert_eq!(goes_to(cx, handle, &workspace, &hit), None);
    assert_eq!(
        (tabs_of(cx, &workspace), heard.borrow().len(), is_read_again(cx, &workspace)),
        (2, 1, true),
        "no Thread was opened, a line said so, and it was the account that turned the message away and not the file that is gone"
    );
}

/// The login's own Thread lies with no account: a message of it is gone to whichever account is in use, and with none.
#[gpui_kit::test]
fn a_message_that_lies_with_no_account_is_gone_to_whichever_account_is_in_use_or_none(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("pick-own");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let (_, hit) = thread_at(&stand.own, "o1", &cwd);
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    let (heard, _listening) = tell_lines(cx, &workspace);
    // The Threads were read while an account that had none of its own yet was in use: the login's own were looked through with it (`sessions::Homes::here_for`).
    reads_the_threads_in(cx, handle, &workspace, &[stand.first.clone(), stand.own.clone()], &work);
    assert!(goes_to(cx, handle, &workspace, &hit).is_some(), "the first account is in use");
    stand.turn_to("second");
    assert!(goes_to(cx, handle, &workspace, &hit).is_some(), "the second account is in use");
    stand.back_to_the_login("second");
    assert!(goes_to(cx, handle, &workspace, &hit).is_some(), "no account is in use");
    assert_eq!((heard.borrow().len(), is_read_again(cx, &workspace)), (0, false), "nothing was turned away, and nothing was put off");
}

/// The folder of an account: the search that a message of the first account was picked in is not brought back once the second account is in use.
#[gpui_kit::test]
fn back_does_not_bring_a_search_in_front_when_the_message_that_was_picked_in_it_is_of_another_account_than_the_one_in_use_now(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("back");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (_, cwd) = stand.work();
    let (index, _) = thread_at(&stand.first, "b1", &cwd);
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    // The first account is in use, and the message is its own: Option and Return opens the Thread, and the search is kept for Back.
    picks_the_message_of(cx, handle, &workspace, index);
    // The person turns to the second account: the search holds what the first said, so Back does not bring it in front, and it is let go of.
    stand.turn_to("second");
    goes_back(cx, handle, &workspace);
    assert!(said_by_the_search(cx, &workspace).is_none(), "the search of the other account is not brought back");
    assert!(cx.update(|cx| workspace.read(cx).nav.search_return.is_none()), "and what was kept for Back is let go of");
    assert!(is_read_again(cx, &workspace), "the next search reads the Threads again");
}

/// The login of the agent after an account was in use: the search that a message of that account was picked in is not brought back once the agent is on its own login.
#[gpui_kit::test]
fn back_does_not_bring_a_search_in_front_when_the_agent_is_back_on_its_own_login_and_the_message_was_an_account_s(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("back-login");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (_, cwd) = stand.work();
    let (index, _) = thread_at(&stand.first, "l2", &cwd);
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    picks_the_message_of(cx, handle, &workspace, index);
    stand.back_to_the_login("first");
    goes_back(cx, handle, &workspace);
    assert!(said_by_the_search(cx, &workspace).is_none(), "the search of the account that was left is not brought back");
    assert!(cx.update(|cx| workspace.read(cx).nav.search_return.is_none()), "and what was kept for Back is let go of");
    assert!(is_read_again(cx, &workspace), "the next search reads the Threads again");
}

/// The search stands open on a message of the first account, and the person turns to the second while it does. The search asks the store by itself: the row of the first account goes, a press on what is left
/// opens nothing, and once the Threads are read for the second account its message is listed and gone to.
#[gpui_kit::test]
fn an_open_search_takes_away_the_messages_of_the_account_that_was_left_and_lists_those_of_the_account_in_use_once_they_are_read(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("open");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let (first_words, _) = thread_at(&stand.first, "w1", &cwd);
    let second = stand.second();
    let (second_words, _) = thread_at(&second, "w2", &cwd);
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    let (heard, _listening) = tell_lines(cx, &workspace);
    // The Threads were read while the first account was in use, and the search stands open on its message.
    reads_the_threads_in(cx, handle, &workspace, &[stand.first.clone()], &work);
    run(cx, handle, &workspace, move |ws, _, _| ws.goto.set_test_words(first_words));
    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("\"cache", window, cx));
    drawn(cx, handle, "palette-");
    assert_eq!(results_of_the_search(cx, &workspace), Some(1));
    // Time goes by and the first account is still in use: nothing moves.
    a_moment_on(cx);
    assert_eq!((results_of_the_search(cx, &workspace), is_read_again(cx, &workspace)), (Some(1), false));
    // The person turns to the second account, which no window is told: the search has asked the store a moment on, and the row of the first account is gone while the Threads are to be read again.
    stand.turn_to("second");
    a_moment_on(cx);
    assert_eq!((results_of_the_search(cx, &workspace), is_read_again(cx, &workspace)), (Some(0), true));
    // Option and Return on what is left of the list opens nothing, and no line is said for a row that is not there.
    press(cx, handle, "alt-enter");
    assert_eq!((tabs_of(cx, &workspace), heard.borrow().len()), (1, 0));
    // The read has come: the window knows where the Threads of the second account are and has the words of them.
    reads_the_threads_in(cx, handle, &workspace, &[second.clone()], &work);
    run(cx, handle, &workspace, move |ws, _, cx| {
        ws.goto.set_test_words(second_words);
        ws.refresh_palette(cx);
    });
    assert_eq!(results_of_the_search(cx, &workspace), Some(1));
    press(cx, handle, "alt-enter");
    assert_eq!((tabs_of(cx, &workspace), heard.borrow().len()), (2, 0), "the message of the second account is gone to, and no line turned it away");
}

/// Back refused to bring the search of the first account in front, and a search is opened again before the Threads were read for the second account, which is in use now: it holds the words and the scope
/// of the read before the turn, and lists nothing of them. Once the read has come it lists the message of the second account, and that is the one gone to.
#[gpui_kit::test]
fn a_search_opened_again_before_the_threads_are_read_for_the_account_in_use_lists_nothing_of_the_one_that_was_left(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("again");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let (first_words, _) = thread_at(&stand.first, "w3", &cwd);
    let second = stand.second();
    let (second_words, _) = thread_at(&second, "w4", &cwd);
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    let (heard, _listening) = tell_lines(cx, &workspace);
    reads_the_threads_in(cx, handle, &workspace, &[stand.first.clone()], &work);
    picks_the_message_of(cx, handle, &workspace, first_words);
    stand.turn_to("second");
    goes_back(cx, handle, &workspace);
    assert!(said_by_the_search(cx, &workspace).is_none(), "the search of the account that was left is not brought back");
    let told = heard.borrow().len();
    // Opened again before the read: no row of the first account, and the Threads are to be read.
    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("\"cache", window, cx));
    drawn(cx, handle, "palette-");
    assert_eq!((results_of_the_search(cx, &workspace), is_read_again(cx, &workspace)), (Some(0), true));
    press(cx, handle, "alt-enter");
    assert_eq!(tabs_of(cx, &workspace), 2, "nothing was opened by a row that is not listed");
    // The read has come.
    reads_the_threads_in(cx, handle, &workspace, &[second.clone()], &work);
    run(cx, handle, &workspace, move |ws, _, cx| {
        ws.goto.set_test_words(second_words);
        ws.refresh_palette(cx);
    });
    assert_eq!(results_of_the_search(cx, &workspace), Some(1));
    press(cx, handle, "alt-enter");
    assert_eq!(tabs_of(cx, &workspace), 3, "the message of the second account is gone to");
    assert_eq!(heard.borrow().len(), told, "and no line turned it away");
}

/// The account is turned and turned back while the search stays open: what the search lists was never of another account at the moment anyone looked, and it is not read again for nothing.
#[gpui_kit::test]
fn an_open_search_that_the_account_left_and_came_back_to_is_not_read_again(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("back-and-forth");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let (first_words, _) = thread_at(&stand.first, "w5", &cwd);
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    reads_the_threads_in(cx, handle, &workspace, &[stand.first.clone()], &work);
    run(cx, handle, &workspace, move |ws, _, _| ws.goto.set_test_words(first_words));
    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("\"cache", window, cx));
    stand.turn_to("second");
    stand.turn_to("first");
    a_moment_on(cx);
    assert_eq!((results_of_the_search(cx, &workspace), is_read_again(cx, &workspace)), (Some(1), false));
}

/// The search was put away with the first account in use, the person turned to the second, and the search is opened again before the Threads were read for it: nothing of the first account is listed, however
/// young what the window read of the Threads is, and the message of the second account is listed once they are read.
#[gpui_kit::test]
fn a_search_opened_after_the_account_was_turned_lists_nothing_of_the_one_that_was_left(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("reopened");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, cwd) = stand.work();
    let (first_words, _) = thread_at(&stand.first, "w6", &cwd);
    let second = stand.second();
    let (second_words, _) = thread_at(&second, "w7", &cwd);
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    reads_the_threads_in(cx, handle, &workspace, &[stand.first.clone()], &work);
    run(cx, handle, &workspace, move |ws, _, _| ws.goto.set_test_words(first_words));
    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("\"cache", window, cx));
    assert_eq!(results_of_the_search(cx, &workspace), Some(1));
    press(cx, handle, "escape");
    stand.turn_to("second");
    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("\"cache", window, cx));
    drawn(cx, handle, "palette-");
    assert_eq!((results_of_the_search(cx, &workspace), is_read_again(cx, &workspace)), (Some(0), true));
    reads_the_threads_in(cx, handle, &workspace, &[second.clone()], &work);
    run(cx, handle, &workspace, move |ws, _, cx| {
        ws.goto.set_test_words(second_words);
        ws.refresh_palette(cx);
    });
    assert_eq!(results_of_the_search(cx, &workspace), Some(1));
}

/// The Threads that the search offers as rows of their own are read for the account in use as well: once the person turned to another account none of the first account's is offered while they are read
/// again, and they are offered once more if the person turns back.
#[gpui_kit::test]
fn the_search_offers_no_thread_of_the_account_that_was_left_while_the_sessions_are_read_again(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("threads");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (work, _) = stand.work();
    let past = crate::sessions::Past {
        product: Product::Claude,
        id: "s1".into(),
        title: "Sweep the cache".into(),
        cwd: work.clone(),
        at: std::time::SystemTime::now(),
        file: Some(stand.first.clone()),
        archived: false,
        named: false,
    };
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    run(cx, handle, &workspace, move |ws, _, _| {
        ws.goto.set_test_heard(vec![super::Heard { past, root: work }]);
        ws.goto.sessions_accounts = Some(accounts_in_use());
    });
    let offered = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).session_entries(cx).len());
    assert_eq!(offered(cx), 1, "the first account is in use, as the sessions were read");
    stand.turn_to("second");
    assert_eq!(offered(cx), 0, "nothing of the first account is offered once the second is in use");
    stand.turn_to("first");
    assert_eq!(offered(cx), 1, "and the first account's Thread is offered again once it is the one in use");
}

/// The login's own Thread lies with no account: the search that a message of it was picked in is brought back whatever the accounts did since, and once.
#[gpui_kit::test]
fn back_brings_the_search_in_front_when_the_message_that_was_picked_in_it_lies_with_no_account(cx: &mut TestAppContext) {
    let stand = TwoAccounts::new("back-own");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let (_, cwd) = stand.work();
    let (index, _) = thread_at(&stand.own, "o2", &cwd);
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    picks_the_message_of(cx, handle, &workspace, index);
    // Another account is turned to, and then the agent is on its own login: the Thread lies with none of them, so it is as much the login's own as it was.
    stand.turn_to("second");
    stand.back_to_the_login("second");
    goes_back(cx, handle, &workspace);
    assert!(said_by_the_search(cx, &workspace).is_some(), "Back brought the search in front");
    assert!(cx.update(|cx| workspace.read(cx).nav.search_return.is_none()), "once");
    assert!(!is_read_again(cx, &workspace), "and nothing was put off");
}
