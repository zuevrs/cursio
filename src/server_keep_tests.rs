//! Keeping the programs of a closed tab on the server (`Request::Keep`, `server_keep.rs`): what the server says of a pane that is kept, that nothing else of the pane changes, when the
//! pane is let go of (its seconds are over, its program ended, a window attaches, a close comes), and that a kept pane is as light as a quiet one. The windows' part is
//! `workspace/closed_tab_kept_tests.rs`. The server is told what time it is, so nothing waits for the ten minutes.

use super::light_tests::{AFTER, feed, heard, later, numbers, pane_of, window};
use super::*;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// A window of the test server, with what it was told before this moment forgotten.
fn joined(server: &Arc<Server>, id: u64) -> (Arc<Client>, mpsc::Receiver<Frame>) {
    let (client, queue) = window(id);
    lock(&server.clients).push(client.clone());
    let _ = heard(&queue);
    (client, queue)
}

/// The numbers of the panes that a window was told are gone, in the order it was told.
fn gone_of(told: &[Reply]) -> Vec<u32> {
    told.iter().filter_map(|reply| if let Reply::Gone { pane } = reply { Some(*pane) } else { None }).collect()
}

#[test]
fn a_pane_that_is_kept_says_the_seconds_that_are_left_and_one_that_is_not_says_nothing() {
    let server = Server::new_test_server();
    let _kept = server.add_test_pane(1, None, "zsh", None);
    let _other = server.add_test_pane(2, None, "zsh", None);
    assert!(server.infos().iter().all(|info| info.kept_secs.is_none()));
    let now = Instant::now();
    server.keep_pane(1, 600, now).expect("a pane of this server");
    let pane = server.pane(1).expect("the pane");
    assert_eq!(pane.kept_secs(now), Some(600));
    assert_eq!(pane.kept_secs(now + secs(120)), Some(480), "the seconds that are left");
    assert_eq!(pane.kept_secs(now + secs(5000)), Some(1), "a pane that is kept at all never says 0: that word is the news that it was taken back");
    let infos = server.infos();
    assert!(infos.iter().find(|info| info.id == 1).unwrap().kept_secs.is_some_and(|left| (1..=600).contains(&left)));
    // A pane that is not kept says nothing: what an older reader sees of the list is what it saw.
    let plain = serde_json::to_string(infos.iter().find(|info| info.id == 2).unwrap()).unwrap();
    assert!(!plain.contains("kept_secs"), "{plain}");
    server.keep_pane(1, 0, now).expect("and the word goes again");
    assert!(server.infos().iter().all(|info| info.kept_secs.is_none()));
    assert!(server.keep_pane(99, 600, now).is_err(), "a pane that is nobody's cannot be kept");
}

#[test]
fn keeping_a_pane_tells_every_window_with_the_seconds_and_taking_it_back_tells_them_with_a_zero() {
    let server = Server::new_test_server();
    let _inputs = server.add_test_pane(1, None, "zsh", None);
    let (asker, first) = joined(&server, 1);
    let (_other, second) = joined(&server, 2);
    assert!(server.handle(&asker, Request::Keep { pane: 1, secs: 600 }));
    let told = heard(&second);
    assert!(
        matches!(told.as_slice(), [Reply::Appeared(info)] if info.id == 1 && info.kept_secs.is_some_and(|left| (1..=600).contains(&left))),
        "the window that did not ask is told the pane with its seconds: {told:?}"
    );
    let told = heard(&first);
    assert!(matches!(told.as_slice(), [Reply::Appeared(info), Reply::Ok] if info.kept_secs.is_some_and(|left| left > 0)), "the asker is told as the others are, and answered: {told:?}");
    // Asking again with the same seconds is the same word again, and a new count.
    assert!(server.handle(&asker, Request::Keep { pane: 1, secs: 300 }));
    assert!(matches!(heard(&second).as_slice(), [Reply::Appeared(info)] if info.kept_secs.is_some_and(|left| (1..=300).contains(&left))));
    let _ = heard(&first);
    // Taken back: not new, and not kept: the word is 0, which no pane that is kept says.
    assert!(server.handle(&asker, Request::Keep { pane: 1, secs: 0 }));
    let told = heard(&second);
    assert!(matches!(told.as_slice(), [Reply::Appeared(info)] if info.id == 1 && info.kept_secs == Some(0)), "{told:?}");
    assert!(server.infos().iter().all(|info| info.kept_secs.is_none()), "the list says nothing of it again");
    let _ = heard(&first);
    // A pane that is not kept and is asked to be taken back has no change to tell.
    assert!(server.handle(&asker, Request::Keep { pane: 1, secs: 0 }));
    assert_eq!(heard(&first), vec![Reply::Ok]);
    assert!(heard(&second).is_empty());
}

#[test]
fn keeping_a_pane_nobody_has_is_answered_in_words_and_the_connection_goes_on() {
    let server = Server::new_test_server();
    let (client, queue) = joined(&server, 1);
    assert!(server.handle(&client, Request::Keep { pane: 99, secs: 600 }), "the connection goes on");
    assert!(matches!(heard(&queue).as_slice(), [Reply::Error { pane: Some(99), message }] if message == "no such pane"));
}

#[test]
fn a_kept_pane_is_ended_when_its_seconds_are_over_with_the_panes_it_started_and_every_window_is_told() {
    let server = Server::new_test_server();
    let _lead = server.add_test_pane(1, None, "zsh", None);
    let _helper = server.add_test_pane(2, Some(1), "zsh", None);
    let _other = server.add_test_pane(3, None, "zsh", None);
    let (_client, queue) = joined(&server, 1);
    let now = Instant::now();
    server.keep_pane(1, 600, now).unwrap();
    let _ = heard(&queue);
    // Its helper is not touched while it is kept: nothing but the one word of the pane that was asked.
    assert!(server.infos().iter().find(|info| info.id == 2).unwrap().kept_secs.is_none());
    server.end_kept(now + secs(300));
    assert!(server.pane(1).is_some() && server.pane(2).is_some(), "not before its seconds are over");
    assert!(heard(&queue).is_empty());
    server.end_kept(now + secs(601));
    assert!(server.pane(1).is_none() && server.pane(2).is_none(), "the pane goes as a close ends it, and the pane it started with it");
    assert!(server.pane(3).is_some(), "a pane that was not kept is not touched");
    let mut told = gone_of(&heard(&queue));
    told.sort_unstable();
    assert_eq!(told, vec![1, 2], "every window is told what is gone");
    server.end_kept(now + secs(1200));
    assert!(heard(&queue).is_empty(), "and nothing is told twice");
}

#[test]
fn a_kept_pane_whose_program_ends_by_itself_is_ended_at_the_next_look_and_one_that_runs_on_is_not() {
    let server = Server::new_test_server();
    let _runs = server.add_test_pane(1, None, "zsh", None);
    let _ends = server.add_test_pane(2, None, "zsh", None);
    let (_client, queue) = joined(&server, 1);
    let now = Instant::now();
    server.keep_pane(1, 600, now).unwrap();
    server.keep_pane(2, 600, now).unwrap();
    let _ = heard(&queue);
    lock(&server.pane(2).unwrap().inner).exited = Some(0);
    server.end_kept(now + secs(60));
    assert!(server.pane(2).is_none(), "there is nothing to keep of a program that is over");
    assert!(server.pane(1).is_some(), "the one that runs on is kept");
    assert_eq!(gone_of(&heard(&queue)), vec![2]);
}

#[test]
fn a_window_that_attaches_takes_the_pane_back_and_is_not_let_go_of_when_the_seconds_are_over() {
    let server = Server::new_test_server();
    let _inputs = server.add_test_pane(1, None, "zsh", None);
    let (client, queue) = joined(&server, 1);
    let now = Instant::now();
    server.keep_pane(1, 600, now).unwrap();
    let _ = heard(&queue);
    assert!(server.handle(&client, Request::Attach { pane: 1, cols: 0, rows: 0, cell_w: 0, cell_h: 0 }));
    let told = heard(&queue);
    assert!(
        told.iter().any(|reply| matches!(reply, Reply::Appeared(info) if info.id == 1 && info.kept_secs == Some(0))),
        "every window is told it is taken back: {told:?}"
    );
    assert!(server.infos().iter().all(|info| info.kept_secs.is_none()));
    server.end_kept(now + secs(5000));
    assert!(server.pane(1).is_some(), "a pane that a window shows is nobody's to let go of");
}

#[test]
fn a_close_that_comes_while_the_pane_is_kept_ends_it_at_once_with_the_panes_it_started() {
    let server = Server::new_test_server();
    let _lead = server.add_test_pane(1, None, "zsh", None);
    let _helper = server.add_test_pane(2, Some(1), "zsh", None);
    let (client, queue) = joined(&server, 1);
    server.keep_pane(1, 600, Instant::now()).unwrap();
    let _ = heard(&queue);
    assert!(server.handle(&client, Request::Close { pane: 1 }));
    assert!(server.pane(1).is_none() && server.pane(2).is_none(), "a close ends a kept pane as it ends any pane, and the window sends it for a tab that falls off the list of the closed");
    let mut told = gone_of(&heard(&queue));
    told.sort_unstable();
    assert_eq!(told, vec![1, 2]);
}

#[test]
fn a_window_that_comes_up_while_a_pane_is_kept_finds_it_in_the_list_with_its_seconds() {
    let server = Server::new_test_server();
    let _inputs = server.add_test_pane(1, None, "zsh", None);
    server.keep_pane(1, 600, Instant::now()).unwrap();
    let (late, queue) = joined(&server, 7);
    assert!(server.handle(&late, Request::List));
    let listed = heard(&queue).into_iter().find_map(|reply| if let Reply::Panes(panes) = reply { Some(panes) } else { None }).expect("the list");
    let info = listed.iter().find(|info| info.id == 1).expect("the pane");
    assert!(info.kept_secs.is_some_and(|left| (1..=600).contains(&left)), "it says that it is kept and for how long: {info:?}");
    assert!(info.tab.is_none() && !info.parked, "and nothing else of it changed");
}

#[test]
fn keeping_changes_nothing_else_of_a_pane_its_agent_and_its_helpers_go_on() {
    let server = Server::new_test_server();
    let _lead = server.add_test_pane(1, None, "claude", None);
    let _helper = server.add_test_pane(2, Some(1), "claude", None);
    server.say_test_pane(1, AgentState::Working, Some("claude"), Some("on it"));
    server.keep_pane(1, 600, Instant::now()).unwrap();
    server.say_test_pane(1, AgentState::Waiting, Some("claude"), Some("May I run the tests?"));
    let infos = server.infos();
    let lead = infos.iter().find(|info| info.id == 1).unwrap();
    assert!(lead.kept_secs.is_some());
    assert_eq!(lead.status.as_ref().map(|status| status.state), Some(AgentState::Waiting), "the server hears it as it hears any pane");
    assert_eq!(lead.children, vec![2], "its helpers are still under it");
    assert!(infos.iter().find(|info| info.id == 2).is_some_and(|info| info.parent == Some(1) && info.kept_secs.is_none()));
}

#[test]
fn a_kept_pane_that_nobody_looks_at_lets_go_of_its_old_history_as_a_quiet_pane_does() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 20_000, 110, 32);
    feed(&pane, &numbers(5_000));
    server.keep_pane(1, 600, Instant::now()).unwrap();
    assert!(!lock(&pane.inner).is_light(), "it is whole while it is new");
    assert_eq!(server.lighten_idle_panes(later(), AFTER), 1, "the look at every pane finds it: it has no window and nothing was printed");
    assert!(lock(&pane.inner).is_light(), "its old rows are packed, and come back when a window attaches to it");
    assert!(server.pane(1).is_some_and(|kept| kept.kept_secs(Instant::now()).is_some()), "and it is kept as before");
}

#[test]
fn the_word_keep_keeps_its_place_in_the_list_and_the_request_needs_it() {
    assert_eq!(wire::READS_KEEP, "keep");
    // Mended to the new fact (this test was `the_word_keep_is_the_last_word_of_the_list_and_the_request_needs_it`): `keep` was the last word when it was put there, and the list has gained
    // `automation`, `arrange_more` and `events_more` after it (each pinned on its own), so a test of the last place breaks with every word that is added. A word is only ever put at the end and
    // never moves, so what stays true is its place counted from the front: twelve words before it (`float` to `arrange`), then `keep`.
    assert_eq!(wire::reads().iter().position(|word| word == wire::READS_KEEP), Some(12), "a word is put at the end of the list and never moves, so `keep` stays after the twelve that came before it");
    assert_eq!(Request::Keep { pane: 1, secs: 600 }.needs_read(), Some(wire::READS_KEEP));
    assert_eq!(Request::Keep { pane: 1, secs: 0 }.needs_read(), Some(wire::READS_KEEP));
}
