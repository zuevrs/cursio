//! The list of panes (`panes`), the list of tabs (`tabs`) and the lock of a pane (`inner`) are taken in one order: a thread that has the lock of a pane in hand asks for the list of panes
//! (`Server::pane`: the pane that a helper's lead is, that a held key is pressed in, that a parent is told through) and never lets go of the pane's lock to do it, so a thread that holds a
//! list while it waits for a pane's lock stands in its own way: the one waits for the pane, the other for the list, and neither comes back. A list is copied first and let go of, and the panes
//! that were copied are looked at after it, as `Server::infos` does.
//!
//! The panes are the server's test panes (no program, no terminal).

use super::*;

/// The number of a pane and of the tab that has it, for tests of the server that no other test has.
const PANE: u32 = 4920;
const TAB: u32 = 4921;

#[test]
fn the_tabs_are_pruned_without_a_list_held_while_the_lock_of_a_pane_is_waited_for() {
    let server = Server::new_test_server();
    let _heard = server.add_test_pane(PANE, None, "zsh", None);
    lock(&server.tabs).push(TabGroup { id: TAB, name: None, layout: "h".to_string(), ratio: None, panes: vec![PANE], focus: false });
    let pane = server.pane(PANE).expect("the pane");

    // A thread has the lock of the pane, as the one that reads what the pane prints has it while it hears an agent and looks for its lead.
    let held = lock(&pane.inner);
    let (done, ended) = mpsc::channel();
    let pruning = {
        let server = server.clone();
        std::thread::spawn(move || {
            server.prune_tabs();
            let _ = done.send(());
        })
    };
    // Time to be inside the wait for the pane's lock.
    std::thread::sleep(Duration::from_millis(300));
    let looked = Instant::now();
    let free = loop {
        if server.panes.try_lock().is_ok() && server.tabs.try_lock().is_ok() {
            break true;
        }
        if looked.elapsed() > crate::testkit::slack_for(Duration::from_secs(1)) {
            break false;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    drop(held);
    assert!(ended.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5))).is_ok(), "the pruning did not end when the pane's lock was let go of");
    pruning.join().expect("the pruning ended");
    assert!(free, "the lists of panes and of tabs are held while the lock of a pane is waited for: whoever has that lock and asks for a list does not come back");
    // And what it did is done: the pane is there, so is its tab.
    assert_eq!(lock(&server.tabs).iter().map(|group| group.id).collect::<Vec<_>>(), [TAB]);
}

#[test]
fn a_tab_whose_panes_have_ended_or_are_gone_is_pruned_and_one_whose_pane_is_there_stays() {
    let server = Server::new_test_server();
    let _heard = server.add_test_pane(PANE, None, "zsh", None);
    let _ended = server.add_test_pane(PANE + 1, None, "zsh", None);
    lock(&server.pane(PANE + 1).expect("the pane").inner).exited = Some(0);
    for (id, panes) in [(TAB, vec![PANE, PANE + 1, PANE + 2]), (TAB + 1, vec![PANE + 1, PANE + 2])] {
        lock(&server.tabs).push(TabGroup { id, name: None, layout: "h".to_string(), ratio: None, panes, focus: false });
    }
    server.prune_tabs();
    let kept: Vec<(u32, Vec<u32>)> = lock(&server.tabs).iter().map(|group| (group.id, group.panes.clone())).collect();
    assert_eq!(kept, [(TAB, vec![PANE])], "the pane that ended and the one that is gone are taken out, and a tab with no pane left is gone");
}

/// The statements of the part of the server that is not a test, with the line that each begins on: what lies between two of `;`, `{` and `}`.
fn statements(source: &str) -> Vec<(usize, &str)> {
    let production = source.split("\n#[cfg(test)]\n#[path").next().unwrap_or(source);
    let mut line = 1;
    production
        .split([';', '{', '}'])
        .map(|statement| {
            let at = line + statement.chars().take_while(|ch| ch.is_whitespace()).filter(|ch| *ch == '\n').count();
            line += statement.matches('\n').count();
            (at, statement)
        })
        .collect()
}

#[test]
fn no_statement_of_the_server_holds_the_list_of_panes_and_asks_for_the_lock_of_a_pane() {
    let together: Vec<String> = statements(crate::testkit::tree::read("core/src/server.rs"))
        .into_iter()
        .filter(|(_, statement)| ["lock(&self.panes)", "lock(&server.panes)"].iter().any(|list| statement.contains(list)) && statement.contains(".inner)"))
        .map(|(at, statement)| format!("line {at}: {}", statement.trim().lines().next().unwrap_or_default().trim()))
        .collect();
    assert!(together.is_empty(), "a pane's lock is asked for in the statement that holds the list of panes: {together:#?}");
}
