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

fn here_of(accounts: Vec<(Product, PathBuf)>, projects: Vec<(PathBuf, Vec<PathBuf>)>) -> Here {
    Here { accounts, projects, begun: std::collections::HashSet::new() }
}

fn tell_lines(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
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

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    let keystroke = crate::testkit::keys::parse(keys).expect("a key");
    handle.update(cx, move |_, window, cx| window.dispatch_keystroke(keystroke, cx)).expect("the window is open");
    cx.run_until_parked();
}

fn tabs_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> usize {
    cx.update(|cx| workspace.read(cx).tabs.len())
}

fn said_by_the_search(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<String> {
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
