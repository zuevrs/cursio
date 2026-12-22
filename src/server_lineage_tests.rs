//! `server_lineage`: who started whom, kept by the server in `lineage.json`, and the helpers that are over told to their Manager's windows. The
//! panes are the server's test panes (no program, no terminal) and each test has a folder of its own: nothing here starts a shell or an agent.

use super::*;
use crate::lineage::{End, Kin, NoWay};
use crate::sessions::Product;
use crate::testkit::{hostile, scratch};
use std::path::Path;

const FAMILY: &str = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";

fn server_in(dir: &Path) -> Arc<Server> {
    let server = Server::new_test_server();
    server.remember_in(dir);
    server
}

fn said(state: AgentState, agent: &str, session: Option<&str>, message: Option<&str>) -> Said {
    Said {
        state: Some(state),
        agent: Some(agent.into()),
        session: session.map(str::to_string),
        message: message.map(str::to_string),
        ..Said::nothing()
    }
}

fn hear(server: &Server, pane: u32, said: Said) {
    let pane = server.pane(pane).expect("the pane");
    server.apply_said(&pane, &mut lock(&pane.inner), said);
}

/// A Manager (pane `id`, which a pane with no parent is) whose agent said its session, when it has one.
fn manager(server: &Server, id: u32, session: Option<&str>) {
    let _rx = server.add_test_pane(id, None, "claude", None);
    hear(server, id, said(AgentState::Done, "Claude Code", session, None));
}

/// A helper (pane `id`) under `parent` that the line made, called `name`.
fn helper(server: &Server, id: u32, parent: u32, name: &str, line: &str) -> Arc<Pane> {
    let _rx = server.add_test_pane(id, Some(parent), "sh", None);
    let pane = server.pane(id).expect("the pane");
    lock(&pane.inner).name = Some(name.into());
    server.lineage_began(&pane, parent, Some(line));
    pane
}

fn kin_of(server: &Server, pane: u32) -> Kin {
    let lineage = server.lineage_snapshot();
    lineage.kin().iter().find(|kin| kin.run == lineage.run() && kin.pane == pane).cloned().expect("an entry for the pane")
}

fn has_entry(server: &Server, pane: u32) -> bool {
    server.lineage_snapshot().knows(pane)
}

fn names(rows: &[wire::Closed]) -> Vec<&str> {
    rows.iter().map(|row| row.name.as_str()).collect()
}

fn as_chat(session: &str) -> String {
    Product::Claude.resume_pane(session, true, true).expect("a line").0
}

// ---- the line that starts a pane ---------------------------------------------------------------------------------------------

#[test]
fn every_agents_own_way_back_is_read_back_into_the_same_agent_and_session() {
    for &product in Product::all() {
        for as_chat in [false, true] {
            let Some((line, session)) = product.resume_pane("sess-0001", as_chat, true) else { continue };
            let start = server_lineage::start_of(&format!("{line}\r"));
            let vendor = crate::vendors::VendorId::from(product);
            assert_eq!(start.agent.as_deref().and_then(crate::vendors::by_key), Some(vendor), "{line}");
            assert_eq!(start.session.as_deref(), Some(session.as_str()), "{line}");
        }
    }
}

#[test]
fn the_flag_of_antigravitys_screen_is_read_back_as_the_session_and_an_option_after_it_is_no_id() {
    // Its screen is typed `agy --conversation <id>` (`Product::resume`), and the session of a pane that was started so is that id; the agent is named by its card's key.
    let start = server_lineage::start_of("agy --conversation 9a1b2c3d-4e5f\r");
    assert_eq!((start.agent.as_deref().and_then(crate::vendors::by_key), start.session.as_deref()), (Some(crate::vendors::VendorId::Antigravity), Some("9a1b2c3d-4e5f")));
    assert_eq!(server_lineage::start_of("agy --conversation --model m\r").session, None, "an option is not an id");
}

#[test]
fn a_line_that_is_no_agents_says_nothing_and_a_session_is_only_one_that_can_be_typed() {
    let start = |line: &str| server_lineage::start_of(line);
    let said = |agent: Option<&str>, session: Option<&str>| server_lineage::Start { agent: agent.map(str::to_string), session: session.map(str::to_string) };
    assert_eq!(start("claude"), said(Some("claude"), None), "an agent with no session to go back to");
    assert_eq!(start("FOO=1 BAR=\"a b\" claude --resume abc-1\r"), said(Some("claude"), Some("abc-1")), "variables before the program are not the program");
    assert_eq!(start("\"/opt/bin/codex\" resume 019a-77"), said(Some("codex"), Some("019a-77")), "a quoted path to the program");
    assert_eq!(start("npm test"), said(None, None));
    assert_eq!(start("echo --resume abc"), said(None, Some("abc")), "a session is read, but no agent is made up for it");
    assert_eq!(start("claude --resume --dangerously-skip-permissions"), said(Some("claude"), None), "an option is not an id");
    assert_eq!(start("claude --resume ../../etc"), said(Some("claude"), None), "nor is a path");
    assert_eq!(start("claude --resume"), said(Some("claude"), None));
    assert_eq!(start(""), said(None, None));
    assert_eq!(start("   \r\n"), said(None, None));
    // The adapter's own line, after `--`, is not the start of the session.
    assert_eq!(
        start("\"$CURSIO_BIN\" acp --name \"Claude Code\" -- npx claude-agent-acp --resume decoy"),
        said(Some("Claude Code"), None)
    );
}

#[test]
fn a_hostile_line_is_read_in_its_first_words_and_never_breaks() {
    let long = format!("claude --resume {}", "a".repeat(100_000));
    let start = server_lineage::start_of(&long);
    assert_eq!((start.agent.as_deref(), start.session), (Some("claude"), None), "an id that long is no id, and the line is not read to its end");
    for (_label, text) in hostile::texts() {
        let _ = server_lineage::start_of(&text);
        let _ = server_lineage::start_of(&format!("claude --resume {text}"));
        let _ = server_lineage::start_of(&format!("\"$CURSIO_BIN\" acp --name \"{text}\" -- x"));
    }
    let family = server_lineage::start_of(&format!("\"$CURSIO_BIN\" acp --name \"{FAMILY}\" -- x"));
    assert_eq!(family.agent.as_deref(), Some(FAMILY), "a name that is a family of emoji is read whole");
}

// ---- a helper starts, speaks and ends ----------------------------------------------------------------------------------------

#[test]
fn a_helper_that_starts_under_a_manager_is_kept_with_its_agent_its_session_and_who_started_it() {
    let dir = scratch::fresh("lineage-start");
    let server = server_in(&dir);
    manager(&server, 1, Some("mgr-0001"));
    helper(&server, 2, 1, "builder", "claude --resume aaaa-1111\r");
    let kin = kin_of(&server, 2);
    assert_eq!((kin.name.as_str(), kin.agent.as_deref(), kin.session.as_deref()), ("builder", Some("claude"), Some("aaaa-1111")));
    assert_eq!(kin.folder.as_deref(), Some("/tmp/project"));
    assert_eq!((kin.lead.pane, kin.lead.session.as_deref(), kin.lead.agent.as_deref()), (1, Some("mgr-0001"), Some("claude")));
    assert_eq!((kin.ended, kin.thread), (None, false));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_shell_that_a_manager_started_is_not_a_helper_and_an_agent_that_says_so_later_is_one_from_then() {
    let dir = scratch::fresh("lineage-shell");
    let server = server_in(&dir);
    manager(&server, 1, Some("mgr-0001"));
    helper(&server, 2, 1, "tests", "npm test\r");
    assert!(!has_entry(&server, 2), "a line that is no agent's is not a helper to bring back");
    // The program in it says what agent it is, with a session: it is a helper from there.
    hear(&server, 2, said(AgentState::Working, "Codex", Some("bbbb-2222"), None));
    let kin = kin_of(&server, 2);
    assert_eq!((kin.agent.as_deref(), kin.session.as_deref(), kin.lead.pane), (Some("codex"), Some("bbbb-2222"), 1));
    // A pane that has no Manager is nobody's helper: what it says changes nothing in who started whom.
    let _rx = server.add_test_pane(3, None, "claude", None);
    hear(&server, 3, said(AgentState::Working, "Claude Code", Some("cccc-3333"), None));
    assert!(!has_entry(&server, 3));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_helper_ends_by_how_its_turn_ended_and_otherwise_by_how_its_pane_went() {
    let dir = scratch::fresh("lineage-ends");
    let server = server_in(&dir);
    manager(&server, 1, Some("mgr-0001"));
    for id in 2..=8 {
        helper(&server, id, 1, &format!("h{id}"), &format!("claude --resume sess-{id:04}\r"));
    }
    // Its program ended by itself: 0 is done, anything else failed.
    server.lineage_ended(2, false, Some(0));
    server.lineage_ended(3, false, Some(3));
    server.lineage_ended(4, false, Some(-1));
    // It was closed while it had something to do, and when it had finished.
    server.lineage_ended(5, true, None);
    hear(&server, 6, said(AgentState::Done, "Claude Code", Some("sess-0006"), Some("all green")));
    server.lineage_ended(6, true, None);
    // A turn that failed decides over an exit code of 0, and one that works again takes back what the last turn said.
    hear(&server, 7, said(AgentState::Error, "Claude Code", Some("sess-0007"), Some("the build broke")));
    server.lineage_ended(7, false, Some(0));
    hear(&server, 8, said(AgentState::Done, "Claude Code", Some("sess-0008"), None));
    hear(&server, 8, said(AgentState::Working, "Claude Code", Some("sess-0008"), Some("one more thing")));
    server.lineage_ended(8, true, None);
    let how = |id: u32| kin_of(&server, id).ended.expect("over").how;
    assert_eq!([2, 3, 4, 5, 6, 7, 8].map(how), [End::Done, End::Failed, End::Failed, End::Closed, End::Done, End::Failed, End::Closed]);
    assert_eq!(kin_of(&server, 6).said.as_deref(), Some("all green"), "its last words are kept");
    // What is over is over: a pane that is closed after its program ended, or twice, changes nothing.
    let before = kin_of(&server, 2);
    server.lineage_ended(2, true, None);
    server.lineage_ended(2, false, Some(9));
    assert_eq!(kin_of(&server, 2), before);
    // A pane the memory does not know is nothing to it.
    server.lineage_ended(99, true, None);
    assert!(!has_entry(&server, 99));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn closing_a_pane_through_the_server_ends_its_entry_and_so_does_the_end_of_its_program() {
    let dir = scratch::fresh("lineage-close");
    let server = server_in(&dir);
    manager(&server, 1, Some("mgr-0001"));
    let closing = helper(&server, 2, 1, "closing", "claude --resume aaaa-1111\r");
    let going = helper(&server, 3, 1, "going", "codex resume bbbb-2222\r");
    // The programs here are not real: they are over already, so that the server has no process to hang up.
    lock(&closing.inner).exited = Some(0);
    lock(&going.inner).exited = Some(7);
    assert!(server.close_one(2));
    assert_eq!(kin_of(&server, 2).ended.expect("over").how, End::Closed, "it was closed on purpose");
    server.lineage_ended(3, false, Some(7));
    assert_eq!(kin_of(&server, 3).ended.expect("over").how, End::Failed, "its program ended with a fault");
    assert!(server.close_one(3));
    assert_eq!(kin_of(&server, 3).ended.expect("over").how, End::Failed, "closing a pane that is over says nothing new of it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_pane_that_takes_the_place_of_another_goes_on_the_entry_it_had_and_what_it_started() {
    let dir = scratch::fresh("lineage-replace");
    let server = server_in(&dir);
    manager(&server, 1, Some("mgr-0001"));
    let old = helper(&server, 2, 1, "builder", "claude --resume aaaa-1111\r");
    let _kid = helper(&server, 3, 2, "kid", "codex resume bbbb-2222\r");
    let _new = server.add_test_pane(5, None, "claude", None);
    lock(&old.inner).exited = Some(0);
    assert!(server.replace_pane_on_server(2, Some(5)));
    let kin = kin_of(&server, 5);
    assert_eq!((kin.name.as_str(), kin.ended), ("builder", None), "the helper is the same helper in another form, and not one that was closed");
    assert!(!has_entry(&server, 2));
    assert_eq!(kin_of(&server, 3).lead.pane, 5, "what it started is started by the new pane");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_pane_put_under_a_manager_by_hand_is_kept_under_it() {
    let dir = scratch::fresh("lineage-adopt");
    let server = server_in(&dir);
    manager(&server, 1, Some("mgr-0001"));
    manager(&server, 4, Some("mgr-0004"));
    helper(&server, 2, 1, "builder", "claude --resume aaaa-1111\r");
    let _rx = server.add_test_pane(6, None, "codex", None);
    hear(&server, 6, said(AgentState::Working, "Codex", Some("dddd-4444"), None));
    assert!(!has_entry(&server, 6), "nobody started it: it is no helper yet");
    let config = config::Config::default();
    server.adopt(6, 4, &config).expect("adopted");
    assert_eq!(kin_of(&server, 6).lead.pane, 4);
    server.adopt(2, 4, &config).expect("moved");
    assert_eq!(kin_of(&server, 2).lead.pane, 4, "an entry follows its pane to the Manager that has it now");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- what the windows are told -----------------------------------------------------------------------------------------------

#[test]
fn the_windows_of_a_manager_are_told_the_helpers_that_are_over_with_a_way_back_or_the_cause_of_none() {
    let dir = scratch::fresh("lineage-told");
    let server = server_in(&dir);
    manager(&server, 1, Some("mgr-0001"));
    helper(&server, 2, 1, "fix-ci", "claude --resume aaaa-1111\r");
    // A Thread that was started to go back to a session has it from its line, and goes back as a Thread.
    let _rx = server.add_test_pane(3, Some(1), "cursio", Some("chat"));
    let thread = server.pane(3).expect("the pane");
    lock(&thread.inner).name = Some("docs".into());
    server.lineage_began(&thread, 1, Some(&as_chat("bbbb-2222")));
    // An agent that was started with no session to go back to, and never said which it is in, has no way back and says why.
    helper(&server, 4, 1, "mystery", "claude\r");
    assert!(server.closed_told(1).is_empty(), "nothing is over yet");
    server.lineage_ended(2, true, None);
    server.lineage_ended(3, false, Some(0));
    server.lineage_ended(4, true, None);
    let told = server.closed_told(1);
    assert_eq!(names(&told), vec!["mystery", "docs", "fix-ci"], "newest end first, and the entry number breaks a tie");
    let by = |name: &str| told.iter().find(|row| row.name == name).expect("a row").clone();
    assert_eq!(by("fix-ci").way.as_deref(), Some("claude --resume aaaa-1111\r"), "the line that brings it back, with its Return");
    assert_eq!((by("fix-ci").how, by("fix-ci").no_way), (End::Closed, None));
    assert_eq!(by("docs").way.as_deref(), Some(format!("{}\r", as_chat("bbbb-2222")).as_str()), "a Thread goes back as a Thread");
    assert_eq!((by("mystery").way, by("mystery").no_way), (None, Some(NoWay::Session)), "the cause is told with the row");
    assert_eq!(by("fix-ci").folder.as_deref(), Some("/tmp/project"));
    assert_eq!(by("fix-ci").agent.as_deref(), Some("Claude Code"));
    // The same words are what a window reads in the reply that carries them.
    let pane = server.pane(1).expect("the pane");
    let Reply::Info { closed, .. } = pane.info_reply(&lock(&pane.inner)) else { panic!("not an info") };
    assert_eq!(closed, told);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_a_manager_is_told_and_only_its_own_helpers_and_at_most_fifty() {
    let dir = scratch::fresh("lineage-own");
    let server = server_in(&dir);
    manager(&server, 1, Some("mgr-0001"));
    manager(&server, 4, Some("mgr-0004"));
    helper(&server, 2, 1, "one", "claude --resume aaaa-0001\r");
    helper(&server, 3, 4, "four", "claude --resume aaaa-0004\r");
    server.lineage_ended(2, true, None);
    server.lineage_ended(3, true, None);
    assert_eq!(names(&server.closed_told(1)), vec!["one"], "a helper of another Manager does not show under this one");
    assert_eq!(names(&server.closed_told(4)), vec!["four"]);
    // A pane that is no Manager is told none, whatever it started.
    let pane = server.pane(1).expect("the pane");
    pane.manager.store(false, Ordering::Release);
    helper(&server, 5, 1, "five", "claude --resume aaaa-0005\r");
    server.lineage_ended(5, true, None);
    assert!(server.closed_told(1).iter().all(|row| row.name != "five"), "it was told when it was a Manager; a pane that is none is not told more");
    server.set_manager(1, true).expect("marked");
    assert_eq!(names(&server.closed_told(1)), vec!["five", "one"], "the mark brings the list");
    server.set_manager(1, false).expect("unmarked");
    assert!(server.closed_told(1).is_empty(), "and taking the mark away takes it");
    // Sixty helpers that are over: fifty are told, newest first.
    server.set_manager(1, true).expect("marked");
    for id in 100..160 {
        helper(&server, id, 1, &format!("many-{id}"), &format!("claude --resume many-{id:04}\r"));
        server.lineage_ended(id, true, None);
    }
    let told = server.closed_told(1);
    assert_eq!(told.len(), server_lineage::TOLD_MOST);
    assert_eq!(told[0].name, "many-159");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_agent_that_is_the_manager_in_two_panes_has_both_told_when_a_helper_ends_and_when_one_is_back() {
    let dir = scratch::fresh("lineage-two-panes");
    let server = server_in(&dir);
    manager(&server, 1, Some("mgr-0001"));
    helper(&server, 2, 1, "builder", "claude --resume aaaa-1111\r");
    helper(&server, 4, 1, "tester", "codex resume bbbb-2222\r");
    // The same session is resumed in a second pane: the agent is the Manager there too, and its helpers are found by the session.
    manager(&server, 3, Some("mgr-0001"));
    server.lineage_ended(2, true, None);
    assert_eq!(names(&server.closed_told(1)), vec!["builder"]);
    assert_eq!(names(&server.closed_told(3)), vec!["builder"], "the second pane is told when the first is, not when it next speaks");
    // The line that Bring back sends from one of the two takes the row from both.
    server.lineage_took_way(Some(1), Some("claude --resume aaaa-1111\r"));
    assert!(server.closed_told(1).is_empty() && server.closed_told(3).is_empty());
    // A worker that is heard of again in the session of one that was over: the same.
    server.lineage_ended(4, true, None);
    assert_eq!((names(&server.closed_told(1)), names(&server.closed_told(3))), (vec!["tester"], vec!["tester"]));
    helper(&server, 8, 1, "tester", "codex resume bbbb-2222\r");
    assert!(server.closed_told(1).is_empty() && server.closed_told(3).is_empty());
    // A pane under them is no Manager and is told none.
    assert!(server.closed_told(8).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_agent_that_works_in_the_session_of_a_helper_that_is_over_takes_its_row_away_whatever_pane_it_is_in() {
    let dir = scratch::fresh("lineage-session-back");
    let server = server_in(&dir);
    manager(&server, 1, Some("mgr-0001"));
    helper(&server, 2, 1, "builder", "claude --resume aaaa-1111\r");
    helper(&server, 3, 1, "tester", "codex resume bbbb-2222\r");
    server.lineage_ended(2, true, None);
    server.lineage_ended(3, true, None);
    assert_eq!(names(&server.closed_told(1)), vec!["tester", "builder"]);
    // A tab that a window resumed on a new server and could not put under the Manager: a pane with no parent that is no Manager, whose
    // agent says its session. Another agent's session, or another one of the same agent, is not it.
    let alone = |id: u32| {
        let rx = server.add_test_pane(id, None, "claude", None);
        server.pane(id).expect("the pane").manager.store(false, Ordering::Release);
        rx
    };
    let _nine = alone(9);
    hear(&server, 9, said(AgentState::Working, "Claude Code", Some("bbbb-2222"), None));
    hear(&server, 9, said(AgentState::Working, "Claude Code", Some("someone-else"), None));
    assert_eq!(names(&server.closed_told(1)), vec!["tester", "builder"], "the codex helper's session is not Claude Code's");
    let _ten = alone(10);
    hear(&server, 10, said(AgentState::Working, "Claude Code", Some("aaaa-1111"), None));
    assert_eq!(names(&server.closed_told(1)), vec!["tester"], "the helper is back in the session it was in: its row goes from its Manager's windows");
    assert!(!has_entry(&server, 10), "it is no helper of the Manager: nothing is kept of the pane");
    // Told again by every word it says, it takes nothing more; the entry that stays is read back by the next server.
    hear(&server, 10, said(AgentState::Done, "Claude Code", Some("aaaa-1111"), Some("done")));
    assert_eq!(names(&server.closed_told(1)), vec!["tester"]);
    server.lineage_flush().expect("written");
    let read = Server::new_test_server();
    read.remember_in(&dir);
    assert_eq!(read.lineage_snapshot().kin().iter().map(|kin| kin.name.as_str()).collect::<Vec<_>>(), vec!["tester"]);
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- a restart ---------------------------------------------------------------------------------------------------------------

#[test]
fn a_server_that_starts_over_the_same_folder_loses_what_was_open_and_keeps_the_rest() {
    let dir = scratch::fresh("lineage-restart");
    let first = server_in(&dir);
    manager(&first, 1, Some("mgr-0001"));
    helper(&first, 2, 1, "working", "claude --resume aaaa-1111\r");
    helper(&first, 3, 1, "finished", "codex resume bbbb-2222\r");
    hear(&first, 3, said(AgentState::Done, "Codex", Some("bbbb-2222"), Some("merged")));
    first.lineage_ended(3, true, None);
    first.lineage_flush().expect("written");
    assert!(dir.join(crate::lineage::FILE).exists());
    // The server goes without a word (it was killed): the one that starts next reads the file.
    let second = Server::new_test_server();
    assert_eq!(second.remember_in(&dir), crate::lineage::Read::Whole);
    let lineage = second.lineage_snapshot();
    assert_eq!(lineage.run(), 2, "a new run: a pane number of the old one means nothing now");
    let by_name = |name: &str| lineage.kin().iter().find(|kin| kin.name == name).cloned().expect("an entry");
    assert_eq!(by_name("working").ended.map(|ended| ended.how), Some(End::Lost), "it was open when the server went");
    assert_eq!(by_name("finished").ended.map(|ended| ended.how), Some(End::Done), "what was over stays as it was");
    assert_eq!(by_name("finished").said.as_deref(), Some("merged"));
    // And once more: a restart that did nothing in between changes nothing but the run.
    second.lineage_flush().expect("written");
    let third = Server::new_test_server();
    third.remember_in(&dir);
    assert_eq!(third.lineage_snapshot().run(), 3);
    assert_eq!(third.lineage_snapshot().kin().len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_manager_that_comes_back_in_a_new_pane_has_its_mark_and_its_list_by_its_session_and_by_nothing_else() {
    let dir = scratch::fresh("lineage-manager");
    let first = server_in(&dir);
    manager(&first, 1, Some("mgr-0001"));
    first.set_manager(1, true).expect("marked");
    helper(&first, 2, 1, "builder", "claude --resume aaaa-1111\r");
    helper(&first, 3, 1, "tester", "codex resume bbbb-2222\r");
    first.lineage_ended(2, true, None);
    first.lineage_flush().expect("written");

    // The server is new, and the person's tab is resumed: the agent comes back in pane 7, which nobody has marked.
    let second = server_in(&dir);
    let _rx = second.add_test_pane(7, None, "claude", None);
    second.pane(7).expect("the pane").manager.store(false, Ordering::Release);
    lock(&second.pane(7).expect("the pane").inner).name = Some("builder".into());
    assert!(!second.pane(7).expect("the pane").is_manager());
    assert!(second.closed_told(7).is_empty(), "before it says who it is, nothing says that it is the Manager");
    // Another session in the same folder and with the same name is another agent.
    hear(&second, 7, said(AgentState::Working, "Claude Code", Some("someone-else"), None));
    assert!(!second.pane(7).expect("the pane").is_manager() && second.closed_told(7).is_empty());
    // Its own session says that it is the one: the mark and what its helpers did come back, the one that was open as Lost.
    hear(&second, 7, said(AgentState::Working, "Claude Code", Some("mgr-0001"), None));
    assert!(second.pane(7).expect("the pane").is_manager(), "the mark came back by the session");
    let told = second.closed_told(7);
    assert_eq!(names(&told), vec!["tester", "builder"]);
    assert_eq!((told[0].how, told[1].how), (End::Lost, End::Closed));
    assert_eq!(told[0].way.as_deref(), Some("codex resume bbbb-2222\r"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_helpers_of_the_old_manager_are_not_under_a_pane_that_only_has_its_number_or_its_name() {
    let dir = scratch::fresh("lineage-number");
    let first = server_in(&dir);
    manager(&first, 1, Some("mgr-0001"));
    helper(&first, 2, 1, "builder", "claude --resume aaaa-1111\r");
    first.lineage_ended(2, true, None);
    first.lineage_flush().expect("written");
    // The new server gives pane number 1 to another Manager, in the same folder.
    let second = server_in(&dir);
    manager(&second, 1, Some("mgr-other"));
    second.set_manager(1, true).expect("marked");
    assert!(second.closed_told(1).is_empty(), "a pane number is the run's: the old Manager's helper is not this one's");
    // A Manager that never said its session is not found again by anything.
    manager(&second, 5, None);
    second.set_manager(5, true).expect("marked");
    assert!(second.closed_told(5).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_mark_is_kept_by_the_agents_session_when_it_is_known_and_when_it_is_learned_and_goes_with_the_mark() {
    let dir = scratch::fresh("lineage-mark");
    let server = server_in(&dir);
    // A Manager whose session is not known yet is marked: the mark is kept as soon as the agent says it.
    let _rx = server.add_test_pane(1, None, "claude", None);
    server.set_manager(1, true).expect("marked");
    assert!(!server.lineage_snapshot().is_marked("mgr-0001"));
    hear(&server, 1, said(AgentState::Working, "Claude Code", Some("mgr-0001"), None));
    assert!(server.lineage_snapshot().is_marked("mgr-0001"));
    // And when the person takes it away, the memory forgets it: the agent that comes back is no Manager.
    server.set_manager(1, false).expect("unmarked");
    assert!(!server.lineage_snapshot().is_marked("mgr-0001"));
    // A Manager whose session is known when it is marked is kept at once.
    manager(&server, 2, Some("mgr-0002"));
    server.set_manager(2, false).expect("unmarked");
    server.set_manager(2, true).expect("marked");
    assert!(server.lineage_snapshot().is_marked("mgr-0002"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_thread_is_found_again_by_the_session_that_it_said_when_it_came_up() {
    let dir = scratch::fresh("lineage-hello");
    let server = server_in(&dir);
    manager(&server, 1, Some("mgr-0001"));
    let _rx = server.add_test_pane(2, Some(1), "cursio", Some("chat"));
    let pane = server.pane(2).expect("the pane");
    lock(&pane.inner).name = Some("docs".into());
    // The pane prints what `cursio acp` says, with the pane's own key: the first word of the agent, and then the session it began.
    let key = pane.chat.as_ref().expect("a Thread has a key").reveal().to_string();
    let frame = |json: &str| format!("\u{1b}]7700;{key};{json}\u{7}").into_bytes();
    {
        let mut inner = lock(&pane.inner);
        server.hear_output(&pane, &mut inner, &frame(r#"{"t":"hello","who":"Claude Code","cwd":"/work/app","ready":false}"#));
    }
    assert!(!has_entry(&server, 2), "an agent that has said no session is not kept yet");
    {
        let mut inner = lock(&pane.inner);
        server.hear_output(&pane, &mut inner, &frame(r#"{"t":"hello","who":"Claude Code","cwd":"/work/app","ready":true,"session":"eeee-5555"}"#));
    }
    let kin = kin_of(&server, 2);
    assert_eq!((kin.agent.as_deref(), kin.session.as_deref(), kin.folder.as_deref(), kin.thread), (Some("claude"), Some("eeee-5555"), Some("/work/app"), true));
    assert_eq!((kin.name.as_str(), kin.lead.pane), ("docs", 1));
    // A word that carries another key is nobody's: it changes nothing.
    {
        let mut inner = lock(&pane.inner);
        let other = format!("\u{1b}]7700;{};{}\u{7}", "0".repeat(32), r#"{"t":"hello","who":"Codex","cwd":"/x","ready":true,"session":"ffff-6666"}"#);
        server.hear_output(&pane, &mut inner, other.as_bytes());
    }
    assert_eq!(kin_of(&server, 2).session.as_deref(), Some("eeee-5555"));
    server.lineage_ended(2, true, None);
    let told = server.closed_told(1);
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].way.as_deref(), Some(format!("{}\r", as_chat("eeee-5555")).as_str()));
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- the way back ------------------------------------------------------------------------------------------------------------

#[test]
fn a_helper_that_is_back_takes_its_row_away_and_so_does_the_line_that_brought_it() {
    let dir = scratch::fresh("lineage-back");
    let server = server_in(&dir);
    manager(&server, 1, Some("mgr-0001"));
    helper(&server, 2, 1, "builder", "claude --resume aaaa-1111\r");
    helper(&server, 3, 1, "tester", "codex resume bbbb-2222\r");
    server.lineage_ended(2, true, None);
    server.lineage_ended(3, true, None);
    assert_eq!(names(&server.closed_told(1)), vec!["tester", "builder"]);
    // The line that Bring back sends starts the helper again: its entry begins, and the one that was over is gone.
    helper(&server, 8, 1, "builder", "claude --resume aaaa-1111\r");
    assert_eq!(names(&server.closed_told(1)), vec!["tester"], "the helper is back: its row is not shown twice");
    assert!(kin_of(&server, 8).ended.is_none());
    // The exact line that is a row's way back takes that row, also when what starts it is not one that the memory read.
    server.lineage_took_way(Some(1), Some("codex resume bbbb-2222\r"));
    assert!(server.closed_told(1).is_empty());
    // A line that is not a way back, or one under another Manager, takes nothing.
    helper(&server, 9, 1, "late", "claude --resume cccc-3333\r");
    server.lineage_ended(9, true, None);
    server.lineage_took_way(Some(4), Some("claude --resume cccc-3333\r"));
    server.lineage_took_way(Some(1), Some("claude --resume cccc-3333"));
    server.lineage_took_way(None, Some("claude --resume cccc-3333\r"));
    assert_eq!(names(&server.closed_told(1)), vec!["late"]);
    // A restored tab that a window resumed and put under its Manager is the same: it is a helper again, and its old row goes.
    let _rx = server.add_test_pane(10, None, "claude", None);
    hear(&server, 10, said(AgentState::Working, "Claude Code", Some("cccc-3333"), None));
    server.adopt(10, 1, &config::Config::default()).expect("adopted");
    assert!(server.closed_told(1).is_empty(), "the helper is back by the session it was in");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_works_when_the_server_ends_is_lost_with_it_and_its_programs_that_end_after_say_nothing_else() {
    let dir = scratch::fresh("lineage-shutdown");
    let server = server_in(&dir);
    manager(&server, 1, Some("mgr-0001"));
    helper(&server, 2, 1, "builder", "claude --resume aaaa-1111\r");
    server.lineage_shutdown();
    assert_eq!(kin_of(&server, 2).ended.map(|ended| ended.how), Some(End::Lost));
    // The programs are hung up next and end: it was not they that ended it.
    server.lineage_ended(2, false, Some(1));
    server.lineage_ended(2, true, None);
    assert_eq!(kin_of(&server, 2).ended.map(|ended| ended.how), Some(End::Lost));
    // It was written before the programs were hung up.
    let read = Server::new_test_server();
    assert_eq!(read.remember_in(&dir), crate::lineage::Read::Whole);
    assert_eq!(read.lineage_snapshot().kin().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- the file ----------------------------------------------------------------------------------------------------------------

#[test]
fn a_server_with_no_folder_keeps_the_memory_and_writes_nothing() {
    let server = Server::new_test_server();
    manager(&server, 1, Some("mgr-0001"));
    helper(&server, 2, 1, "builder", "claude --resume aaaa-1111\r");
    server.lineage_ended(2, true, None);
    server.lineage_flush().expect("nothing to write is no fault");
    assert_eq!(names(&server.closed_told(1)), vec!["builder"], "the Board is told all the same");
}

#[test]
fn a_damaged_or_newer_file_is_read_as_empty_kept_beside_and_the_server_goes_on() {
    let dir = scratch::fresh("lineage-bad");
    std::fs::write(dir.join(crate::lineage::FILE), b"{\"version\":1,\"kin\":[{\"id\":").expect("a file cut in the middle");
    let server = Server::new_test_server();
    assert_eq!(server.remember_in(&dir), crate::lineage::Read::Damaged);
    assert!(dir.join("lineage.json.bad").exists(), "the file is kept beside, not taken away");
    manager(&server, 1, Some("mgr-0001"));
    helper(&server, 2, 1, "builder", "claude --resume aaaa-1111\r");
    server.lineage_flush().expect("written");
    let newer = Server::new_test_server();
    std::fs::write(dir.join(crate::lineage::FILE), br#"{"version":99,"kin":[]}"#).expect("a newer file");
    assert_eq!(newer.remember_in(&dir), crate::lineage::Read::Newer(99));
    assert!(newer.lineage_snapshot().kin().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_the_writes_do_not_hold_up_is_a_pane_a_hundred_helpers_in_one_file_come_back_whole() {
    let dir = scratch::fresh("lineage-many");
    let server = server_in(&dir);
    manager(&server, 1, Some("mgr-0001"));
    for id in 10..110 {
        helper(&server, id, 1, &format!("{FAMILY}-{id}"), &format!("claude --resume many-{id:04}\r"));
        server.lineage_ended(id, id % 2 == 0, Some(0));
    }
    server.lineage_flush().expect("written");
    let again = Server::new_test_server();
    again.remember_in(&dir);
    assert_eq!(again.lineage_snapshot().kin().len(), 100);
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- the wire ----------------------------------------------------------------------------------------------------------------

#[test]
fn the_list_travels_in_the_reply_and_a_reply_without_it_reads_as_none_and_says_nothing_of_it() {
    let row = wire::Closed {
        id: 12,
        name: "fix-ci".into(),
        agent: Some("Claude Code".into()),
        how: End::Lost,
        at: 100,
        told_at: 160,
        said: Some("two tests left".into()),
        folder: Some("/work/app".into()),
        way: None,
        no_way: Some(NoWay::Session),
    };
    let info = |closed: Vec<wire::Closed>| Reply::Info {
        pane: 1,
        process: "claude".into(),
        cwd: None,
        status: None,
        ports: Vec::new(),
        chat: None,
        pid: None,
        parent: None,
        quiet: None,
        same_file: None,
        closed,
        password: false,
        wake_mode: None,
        front: None,
    };
    let said = wire::control(&info(vec![row.clone()]));
    let text = String::from_utf8_lossy(&said).into_owned();
    assert!(text.contains(r#""how":"lost""#) && text.contains(r#""no_way":"session""#), "{text}");
    assert!(!text.contains("\"way\""), "a way that is none is not said: {text}");
    let wire::Outgoing::Reply(read) = wire::read_raw(&mut &said[..]).expect("a frame").into_outgoing().expect("a reply") else { panic!("not a reply") };
    assert_eq!(read, info(vec![row.clone()]));
    assert_eq!(row.ago(), 60);
    // A pane with none says nothing of it, and a server from before never said it.
    assert!(!String::from_utf8_lossy(&wire::control(&info(Vec::new()))).contains("closed"));
    let old = br#"{"Info":{"pane":1,"process":"claude","cwd":null}}"#;
    let Reply::Info { closed, .. } = serde_json::from_slice(old).expect("an old reply") else { panic!("not an info") };
    assert!(closed.is_empty());
    // A window from before reads the pane and passes over the new key.
    #[derive(serde::Deserialize)]
    enum Before {
        Info { pane: u32, process: String },
    }
    let value = serde_json::to_value(info(vec![row])).expect("a value");
    let Before::Info { pane, process } = serde_json::from_value(value).expect("an older window reads the pane");
    assert_eq!((pane, process.as_str()), (1, "claude"));
}
