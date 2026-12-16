//! What a window makes of what the program told of the agent's run (`ChatLog::session_actions`): one piece for each start, taken back by the next, and a view that is made when it is asked.

use super::*;
use crate::vendors::session_actions::ways::{Message, Want, Way};
use crate::vendors::session_actions::{Ability, Action, Block, Evidence, Fork, Offers, Route, Said, SessionActions};
use crate::vendors::VendorId;

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/work/project".into(), ready: true, session: Some("s1".into()) }
}

/// What the program tells at the beginning of a connection of `agent`: nothing of the agent's own yet.
fn start(agent: &str, run: u32) -> Event {
    Event::Declared { said: Said::starting(run, agent, Route::Acp) }
}

/// What it tells once the agent has answered `initialize`.
fn spoke(agent: &str, run: u32) -> Event {
    let said = Said { spoke: true, load: true, resume: true, fork: Fork::Session, image: true, steering: true, whole_in_turn: agent == "claude", ..Said::starting(run, agent, Route::Acp) };
    Event::Declared { said }
}

/// The view of the log as a window makes it for a Thread whose program has been begun `restarts` times.
fn view_at(log: &ChatLog, restarts: u32) -> SessionActions {
    log.session_actions(log.target("", restarts), log.live(true, false, false))
}

fn view(log: &ChatLog) -> SessionActions {
    view_at(log, 1)
}

#[test]
fn a_thread_that_goes_from_one_agent_to_another_and_back_has_the_view_of_the_start_that_is_in_front() {
    let mut log = ChatLog::default();
    log.apply(hello("Claude Code"));
    log.apply(start("claude", 1));
    log.apply(spoke("claude", 1));
    let first = view_at(&log, 1);
    assert_eq!((first.fork, first.steer), (Ability::Confirmed(Evidence::Said), Ability::Confirmed(Evidence::Said)));
    // Another agent begins, in the same Thread: nothing that the first said is in the view, and what stands is its own card.
    log.apply(start("codex", 1));
    let second = view_at(&log, 2);
    assert_eq!(second.target.agent, "codex");
    assert_eq!(second.fork, Ability::Unknown, "the first agent's word about forking is not the second's");
    assert_eq!(second.steer, Ability::Confirmed(Evidence::Recorded));
    log.apply(spoke("codex", 1));
    assert_eq!(view_at(&log, 2).fork, Ability::Confirmed(Evidence::Said));
    // And the first again: a new connection, which has said nothing yet, whatever it said the first time.
    log.apply(start("claude", 1));
    let third = view_at(&log, 3);
    assert_eq!(third.target.agent, "claude");
    assert_eq!((third.fork, third.steer), (Ability::Unknown, Ability::Unknown));
    assert_ne!(third.target, first.target, "the same agent, and not the same start: the generation tells them apart");
    assert_eq!(third.target.agent, first.target.agent);
}

#[test]
fn a_refusal_in_one_connection_is_not_held_against_the_next() {
    let mut log = ChatLog::default();
    log.apply(hello("Codex"));
    log.apply(start("codex", 1));
    log.apply(spoke("codex", 1));
    assert!(view(&log).steer.confirmed_in_principle());
    let mut said = log.declared.clone().unwrap();
    assert!(said.refuse(Action::Steer));
    log.apply(Event::Declared { said });
    let refused = view(&log);
    assert_eq!((refused.steer, refused.steer_files), (Ability::Unsupported(Evidence::Seen), Ability::Unsupported(Evidence::Seen)));
    assert!(log.send_now_tip().is_some(), "Send now is honest about it");
    // The program is begun again: what it refused is not what the next one is asked.
    log.apply(start("codex", 2));
    assert!(view(&log).steer.confirmed_in_principle(), "{:?}", view(&log).steer);
    assert!(log.send_now_tip().is_none());
}

#[test]
fn a_permission_that_is_gone_takes_its_answers_with_it() {
    let mut log = ChatLog::default();
    log.apply(hello("Claude Code"));
    log.apply(start("claude", 1));
    log.apply(spoke("claude", 1));
    log.apply(Event::Started);
    // It offers one Allow and one Reject and no Always allow (reduced permissions): that is the request's word, whatever the card says of the agent.
    let shape = Shape { ways: vec!["allow_once".into(), "reject_once".into()], ..Shape::default() };
    log.apply(Event::Ask { id: 4, what: AskKind::Permission, title: "Run cargo test".into(), details: Vec::new(), offers: vec!["Allow".into(), "Reject".into()], shape });
    let asked = view(&log);
    assert_eq!(asked.live.pending, crate::vendors::session_actions::Pending::Permission(Offers { allow_once: true, allow_always: false, reject: true }));
    assert_eq!(asked.allow_once, Ability::Confirmed(Evidence::Said));
    assert_eq!(asked.allow_always, Ability::Unsupported(Evidence::Said));
    // The question is withdrawn (answered elsewhere, or let go of): the answers are no more, and a way that would have steered stops being held back by it.
    log.apply(Event::Answered { id: 4, label: None, ok: false });
    let after = view(&log);
    assert_eq!(after.allow_once.blocked_by(), Some(Block::NoPermissionAsked));
    assert!(!after.live.pending.waits());
}

#[test]
fn a_question_and_a_plan_are_asked_as_what_they_are() {
    use crate::vendors::session_actions::Pending;
    for (what, pending) in [(AskKind::Question, Pending::Question), (AskKind::Plan, Pending::Plan)] {
        let mut log = ChatLog::default();
        log.apply(hello("Claude Code"));
        log.apply(Event::Started);
        log.apply(Event::Ask { id: 9, what, title: "Which?".into(), details: Vec::new(), offers: vec!["A".into()], shape: Shape::default() });
        assert_eq!(view(&log).live.pending, pending);
    }
}

#[test]
fn an_ask_that_names_none_of_its_ways_offers_what_the_card_draws() {
    let mut log = ChatLog::default();
    log.apply(hello("Codex"));
    log.apply(Event::Started);
    log.apply(Event::Ask { id: 5, what: AskKind::Permission, title: "Run it".into(), details: Vec::new(), offers: vec!["Allow".into(), "Reject".into()], shape: Shape::default() });
    assert_eq!(view(&log).live.pending, crate::vendors::session_actions::Pending::Permission(Offers::UNSAID));
}

#[test]
fn the_piece_survives_the_telling_again_that_begins_with_a_reset() {
    let mut log = ChatLog::default();
    log.apply(hello("Claude Code"));
    log.apply(spoke("claude", 1));
    let before = log.declared.clone();
    assert!(before.is_some());
    log.apply(Event::Reset);
    assert_eq!(log.declared, before, "what the agent can do is no part of what was said, and is not taken away with it");
}

#[test]
fn a_log_that_was_told_nothing_stands_on_the_card_of_the_agent_it_names_and_the_single_facts() {
    // What a program of an older build tells: the single facts, and no piece. The old reading of them was `takes_in_turn || steers_in_turn(who)` for the words and `takes_in_turn`
    // for the whole message.
    for id in VendorId::ALL {
        let who = id.spec().display_name;
        for told_takes_in_turn in [false, true] {
            let mut log = ChatLog::default();
            log.who = who.to_string();
            log.takes_in_turn = told_takes_in_turn;
            let (words, whole) = log.steering();
            let by_name = crate::vendors::steers_in_turn(who);
            assert_eq!(words.confirmed_in_principle(), told_takes_in_turn || by_name, "{who}: the words ({told_takes_in_turn})");
            assert_eq!(whole.confirmed_in_principle(), told_takes_in_turn, "{who}: the whole message ({told_takes_in_turn})");
            assert_eq!(log.send_now_tip().is_none(), told_takes_in_turn || by_name, "{who}: the tip of Send now ({told_takes_in_turn})");
            assert_eq!(log.send_now_tip(), if told_takes_in_turn { None } else { crate::vendors::send_now_tip(who) }, "{who}: the same tip as before");
        }
    }
}

#[test]
fn the_view_is_what_the_log_holds_and_asking_it_changes_nothing() {
    let mut log = ChatLog::default();
    log.apply(hello("Claude Code"));
    log.apply(start("claude", 1));
    log.apply(spoke("claude", 1));
    let held = log.declared.clone();
    let items = log.items.len();
    let (a, b) = (view(&log), view(&log));
    assert_eq!(a, b);
    assert_eq!((log.declared.clone(), log.items.len()), (held, items), "nothing is told or written by asking");
}

#[test]
fn the_target_names_the_folder_the_session_the_agent_and_the_account_of_the_run() {
    let mut log = ChatLog::default();
    log.apply(hello("Codex"));
    let mut said = Said::starting(1, "codex", Route::Acp);
    said.on_account(Some(std::path::Path::new("/home/someone/.cursio/accounts/work")), true);
    log.apply(Event::Declared { said });
    let target = log.target("another-computer", 2);
    assert_eq!((target.host.as_str(), target.project.as_str(), target.agent.as_str()), ("another-computer", "/work/project", "codex"));
    assert_eq!(target.account, "work", "the name of the folder and nothing of the path");
    assert_eq!(target.session.as_deref(), Some("s1"));
    assert_eq!(target.generation, crate::vendors::session_actions::Target::generation_of(2, Some("s1")));
}

#[test]
fn an_account_that_moved_is_one_that_the_engine_would_begin_the_agent_again_for() {
    let mut log = ChatLog::default();
    log.apply(hello("Codex"));
    // A program of an older build told nothing of its account: nothing moves.
    assert!(!log.account_moved_by(Some("work")));
    let mut said = Said::starting(1, "codex", Route::Acp);
    said.on_account(Some(std::path::Path::new("/accounts/personal")), true);
    log.apply(Event::Declared { said: said.clone() });
    assert!(!log.account_moved_by(Some("personal")), "the same one");
    assert!(!log.account_moved_by(None), "the store names none: the agent stays as it is");
    assert!(log.account_moved_by(Some("work")));
    // Not looked at by the engine: a change in the store is nothing to this run.
    said.account_watched = false;
    log.apply(Event::Declared { said });
    assert!(!log.account_moved_by(Some("work")));
    // A run that began on none and the store now names one: the engine begins it again.
    let mut none = Said::starting(1, "codex", Route::Acp);
    none.on_account(None, true);
    log.apply(Event::Declared { said: none });
    assert!(log.account_moved_by(Some("work")));
}

#[test]
fn the_view_after_an_account_moved_sends_words_to_a_new_session_and_nothing_into_the_old_one() {
    let mut log = ChatLog::default();
    log.apply(hello("Codex"));
    log.apply(start("codex", 1));
    log.apply(spoke("codex", 1));
    let moved = log.session_actions(log.target("", 1), log.live(true, false, true));
    assert_eq!(moved.way(Want::Send), Way::InNewSession);
    assert_eq!(moved.way(Want::Steer(Message::default())), Way::InNewSession, "not into the turn of a session that the account would replace either");
    assert_eq!(moved.resume.blocked_by(), Some(Block::AccountMoved));
}
