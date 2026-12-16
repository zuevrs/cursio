//! How a message travels: an answer that is not "does it exist".

use super::*;

fn way(said: &Said, live: Live, want: Want) -> Way {
    view_of(said, &live).way(want)
}

const PLAIN: Message = Message { files: false, slash: false };
const WITH_FILES: Message = Message { files: true, slash: false };
const SLASH: Message = Message { files: false, slash: true };

#[test]
fn with_no_turn_at_work_every_key_sends_a_turn_of_its_own() {
    for want in [Want::Send, Want::Steer(PLAIN), Want::SendNow(PLAIN), Want::Steer(WITH_FILES), Want::SendNow(WITH_FILES)] {
        assert_eq!(way(&claude_said(), Live::idle(), want), Way::NewTurn, "{want:?}");
    }
}

#[test]
fn return_waits_for_the_turn_and_the_steer_keys_go_into_it_where_the_agent_takes_the_message() {
    let said = claude_said();
    assert_eq!(way(&said, Live::at_work(), Want::Send), Way::AfterTurn);
    assert_eq!(way(&said, Live::at_work(), Want::Steer(PLAIN)), Way::IntoTurn);
    assert_eq!(way(&said, Live::at_work(), Want::SendNow(PLAIN)), Way::IntoTurn);
    // Claude says it takes the whole message in, so files go with it.
    assert_eq!(way(&said, Live::at_work(), Want::Steer(WITH_FILES)), Way::IntoTurn);
}

#[test]
fn an_agent_that_takes_words_into_a_turn_and_no_more_gets_a_message_with_files_after_it() {
    // Codex's `turn/steer` and omp's follow-up carry words only.
    for said in [codex_said(), omp_said()] {
        assert_eq!(way(&said, Live::at_work(), Want::Steer(PLAIN)), Way::IntoTurn, "{}", said.agent);
        assert_eq!(way(&said, Live::at_work(), Want::Steer(WITH_FILES)), Way::AfterTurn, "{}", said.agent);
    }
    // A Send now with files stops the turn instead, where Stop reaches the agent.
    assert_eq!(way(&codex_said(), Live::at_work(), Want::SendNow(WITH_FILES)), Way::StopsThenSends);
}

#[test]
fn a_command_of_the_agents_screen_is_never_put_into_a_turn() {
    assert_eq!(way(&claude_said(), Live::at_work(), Want::Steer(SLASH)), Way::AfterTurn);
    assert_eq!(way(&claude_said(), Live::at_work(), Want::SendNow(SLASH)), Way::StopsThenSends);
}

#[test]
fn an_agent_that_has_not_said_it_takes_a_message_in_never_gets_one_put_into_a_turn() {
    let before = Said::starting(1, "claude", Route::Acp);
    assert_eq!(way(&before, Live::at_work(), Want::Steer(PLAIN)), Way::AfterTurn);
    assert_eq!(way(&before, Live::at_work(), Want::SendNow(PLAIN)), Way::StopsThenSends);
    // And an agent that spoke and did not say it, the same.
    assert_eq!(way(&silent("claude"), Live::at_work(), Want::Steer(PLAIN)), Way::AfterTurn);
    // And one that refused it in this run, the same.
    let refused = Said { refused: vec![Action::Steer], ..claude_said() };
    assert_eq!(way(&refused, Live::at_work(), Want::Steer(PLAIN)), Way::AfterTurn);
}

#[test]
fn an_agent_whose_stop_does_not_reach_it_has_no_way_that_stops_the_turn() {
    let said = Said { refused: vec![Action::Steer, Action::Cancel], ..claude_said() };
    assert_eq!(way(&said, Live::at_work(), Want::SendNow(PLAIN)), Way::AfterTurn);
}

#[test]
fn a_question_that_waits_or_a_stop_on_its_way_keeps_a_message_out_of_the_turn() {
    for live in [Live { pending: Pending::Question, ..Live::at_work() }, Live { pending: Pending::Plan, ..Live::at_work() }, Live { stopping: true, ..Live::at_work() }] {
        for want in [Want::Send, Want::Steer(PLAIN), Want::SendNow(PLAIN)] {
            assert_eq!(way(&claude_said(), live, want), Way::AfterTurn, "{live:?} {want:?}");
        }
    }
}

#[test]
fn a_message_for_an_agent_that_is_not_up_waits_for_it_and_one_for_a_line_that_is_down_is_refused() {
    for live in [Live { ready: false, ..Live::idle() }, Live { asleep: true, line: false, ..Live::idle() }, Live { waking: true, line: false, ..Live::idle() }] {
        assert_eq!(way(&claude_said(), live, Want::Send), Way::WhenUp, "{live:?}");
    }
    assert_eq!(way(&claude_said(), Live { line: false, ..Live::idle() }, Want::Send), Way::Refused(Block::Line));
    assert_eq!(way(&claude_said(), Live { over: true, ..Live::idle() }, Want::Send), Way::Refused(Block::Over));
    assert_eq!(way(&claude_said(), Live { agentless: true, ..Live::idle() }, Want::Send), Way::Refused(Block::NoAgent));
}

#[test]
fn a_message_after_a_switch_of_account_goes_in_a_new_session_and_is_not_a_prompt_of_this_one() {
    let live = Live { account_moved: true, ..Live::idle() };
    assert_eq!(way(&claude_said(), live, Want::Send), Way::InNewSession);
    assert_eq!(way(&claude_said(), Live { working: true, ..live }, Want::Steer(PLAIN)), Way::InNewSession, "not into the turn of a session that the account would replace");
}

#[test]
fn whether_it_exists_and_how_it_travels_are_two_answers() {
    // A steer that is confirmed in principle but blocked now travels after the turn: what is there and how it goes are not the same word.
    let live = Live { working: true, pending: Pending::Question, ..Live::idle() };
    let view = view_of(&claude_said(), &live);
    assert!(view.steer.confirmed_in_principle() && !view.steer.is_confirmed());
    assert_eq!(view.way(Want::Steer(PLAIN)), Way::AfterTurn);
}
