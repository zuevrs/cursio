//! A helper of dsh over its SDK that goes on after the turn that began it, with the engine of the Thread, the bridge and the log of the window joined: it is the same helper, in the same state, as the one that dsh's ACP
//! profile launches (`dsh_helpers_held.rs`). It runs apart from the turn, so the parent's turn ends done for now and not done while it works, the helper's row and card stay at work through the turns that pass (the
//! server says its end, `subagent.finished`, so no turn is a bound for it) and what ends them is that word; a Stop ends the process and every helper with it, and says nothing of a helper that goes on. The frames are the
//! shapes that the program's own packages build; no real dsh is run.

use super::*;
use crate::acp::plan::AgentStatus;

const CHILD: &str = "child-1";

/// A Thread of dsh on its SDK, and the log that the window keeps of what the engine told.
struct Thread {
    wired: DshWired,
    session: String,
    log: chat::ChatLog,
    turns: usize,
}

impl Thread {
    /// The Thread at the end of the turn that began the helper `scout` (session `child-1`), which runs on.
    fn after_the_turn_that_began_a_helper() -> Thread {
        let mut wired = DshWired::start(Server::new());
        let session = wired.session();
        wired.server_says(&user_message(&session, "m1", "go"));
        wired.server_says(&calls(&session, "c7", "subagent", json!({"name": "scout", "task": "find the loaders"})));
        wired.server_says(&server_notice("subagent.started", json!({"parentSessionId": session, "childSessionId": CHILD})));
        wired.server_says(&turn_end(&session, "completed"));
        let mut thread = Thread { wired, session, log: chat::ChatLog::default(), turns: 1 };
        thread.news();
        thread
    }

    /// What the window was told since, kept in its log and returned.
    fn news(&mut self) -> Vec<chat::Event> {
        let told = self.wired.heard();
        for event in &told {
            self.log.apply(event.clone());
        }
        told
    }

    /// The person writes, the server reads it and the turn ends well.
    fn another_turn(&mut self) {
        self.turns += 1;
        let (id, words) = (format!("m{}", self.turns), format!("and now, turn {}?", self.turns));
        self.wired.say(&words);
        self.wired.server_says(&user_message(&self.session, &id, &words));
        self.wired.server_says(&turn_end(&self.session, "completed"));
        self.news();
    }

    /// The server says that the helper's run is over, as it ended.
    fn finishes(&mut self, status: &str, reason: &str) {
        self.wired.server_says(&server_notice("subagent.finished", json!({"parentSessionId": self.session, "childSessionId": CHILD, "status": status, "stopReason": reason})));
        self.news();
    }

    /// What the log of the window has of the helper: where it is, and whether it runs apart from the turn.
    fn helper(&self) -> Option<(AgentStatus, bool)> {
        self.log.subagents.iter().find(|sub| sub.id == CHILD).map(|sub| (sub.status, sub.detached))
    }

    /// How the helper's card stands in the log of the window.
    fn card(&self) -> Option<chat::ToolState> {
        self.log.items.iter().find_map(|item| match item {
            chat::Item::Tool(tool) if tool.id == CHILD => Some(tool.state),
            _ => None,
        })
    }

    /// What the Manager was last told when a turn ended well: none where no turn ended, and how many tasks were left (`None` for none) where one did.
    fn background(&self) -> Option<Option<u32>> {
        self.wired.talk.told.iter().rev().find(|told| told.state == Some(crate::wire::AgentState::Done)).map(|told| told.background)
    }
}

#[test]
fn a_helper_that_goes_on_after_its_turn_is_at_work_apart_from_it_and_its_parent_is_done_for_now() {
    let thread = Thread::after_the_turn_that_began_a_helper();
    assert_eq!(thread.helper(), Some((AgentStatus::Running, true)), "the roster has it running apart from the turn: {:?}", thread.log.subagents);
    assert_eq!(thread.card(), Some(chat::ToolState::Running), "its card is at work while it is, not stopped with the turn: {:?}", thread.log.items);
    assert_eq!(thread.background(), Some(Some(1)), "the Manager is told that the agent is done for now, with one task left: {:?}", thread.wired.talk.told);
}

#[test]
fn the_turns_that_pass_while_the_server_says_the_helper_runs_do_not_close_it() {
    let mut thread = Thread::after_the_turn_that_began_a_helper();
    // The turn after the one that began it, and two more: no turn is a bound for a helper whose end the server says (the helper of dsh's ACP profile is closed by the second).
    for _ in 0..3 {
        thread.another_turn();
        assert_eq!(thread.helper(), Some((AgentStatus::Running, true)), "{:?}", thread.log.subagents);
        assert_eq!(thread.card(), Some(chat::ToolState::Running), "{:?}", thread.log.items);
        assert_eq!(thread.background(), Some(Some(1)), "every turn that ends leaves the one task: {:?}", thread.wired.talk.told);
    }
}

#[test]
fn the_end_that_the_server_says_ends_the_row_and_the_card_and_the_next_turn_leaves_nothing() {
    let mut thread = Thread::after_the_turn_that_began_a_helper();
    thread.another_turn();
    thread.finishes("ok", "end_turn");
    assert_eq!(thread.helper(), Some((AgentStatus::Completed, true)), "{:?}", thread.log.subagents);
    assert_eq!(thread.card(), Some(chat::ToolState::Done), "{:?}", thread.log.items);
    thread.another_turn();
    assert_eq!(thread.background(), Some(None), "nothing is left at the end of this turn: {:?}", thread.wired.talk.told);
    assert_eq!(thread.helper(), Some((AgentStatus::Completed, true)), "it stays as it ended: {:?}", thread.log.subagents);
}

#[test]
fn a_helper_that_ended_in_a_failure_is_a_failed_helper_and_is_no_task_that_is_left() {
    let mut thread = Thread::after_the_turn_that_began_a_helper();
    thread.finishes("error", "the model could not be reached");
    assert_eq!(thread.helper().map(|(status, _)| status), Some(AgentStatus::Failed), "{:?}", thread.log.subagents);
    thread.another_turn();
    assert_eq!(thread.background(), Some(None), "{:?}", thread.wired.talk.told);
}

#[test]
fn a_stop_ends_every_helper_with_the_process_and_none_is_said_to_go_on() {
    let mut wired = DshWired::start(Server::new());
    let session = wired.session();
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.server_says(&calls(&session, "c7", "subagent", json!({"name": "scout", "task": "find the loaders"})));
    wired.server_says(&server_notice("subagent.started", json!({"parentSessionId": session, "childSessionId": CHILD})));
    let mut log = chat::ChatLog::default();
    for event in wired.heard() {
        log.apply(event);
    }
    wired.says(chat::Input::Cancel);
    let told = wired.heard();
    for event in &told {
        log.apply(event.clone());
    }
    let helper = log.subagents.iter().find(|sub| sub.id == CHILD).map(|sub| sub.status);
    assert_eq!(helper, Some(AgentStatus::Aborted), "the process that ran it is gone: {:?}", log.subagents);
    assert!(!said_notes(&told).iter().any(|note| note.contains("goes on") || note.contains("Ask dsh")), "{told:?}");
    assert!(said_notes(&told).iter().any(|note| note.contains("its subagents end with it: scout")), "it is said before they end: {told:?}");
    assert!(dones(&told).iter().any(|(how, _)| *how == chat::How::Stopped), "{told:?}");
    let card = log.items.iter().find_map(|item| match item {
        chat::Item::Tool(tool) if tool.id == CHILD => Some(tool.state),
        _ => None,
    });
    assert_ne!(card, Some(chat::ToolState::Running), "no card is left at work: {:?}", log.items);
    let background = wired.talk.told.iter().rev().find(|told| told.state == Some(crate::wire::AgentState::Done)).map(|told| told.background);
    assert_ne!(background, Some(Some(1)), "a Stop leaves no task: {:?}", wired.talk.told);
}
