//! What a message, a stop and a question do while a turn is at work, for each of the ten: the way that the view names for a key (`SessionActions::way`) held to the frames that the real
//! engine sends when the key is pressed, and what a person may answer to a request, read from the request that asked it. The frames are the engine's own; only the agent's words are given.

use super::*;
use crate::vendors::session_actions::ways::{Message, Want, Way as Travel};
use crate::vendors::session_actions::{Offers, Pending};

/// The message that is at work, and the one that waits behind it.
const WORKING: &str = "first";
const WAITING: &str = "later";

/// A Thread of one of the starts at work on its first message, with a second one that waits for it, and what a window that was told it all has of it.
struct AtWork {
    talk: Talk,
    log: ChatLog,
}

impl AtWork {
    fn of(line: &[String], answer: &Value) -> AtWork {
        let mut talk = open(line, answer, Some(WORKING));
        talk.says(chat::Input::Say { text: WAITING.into(), files: vec![] });
        let mut log = ChatLog::default();
        for event in talk.heard() {
            log.apply(event);
        }
        assert_eq!(prompts_sent(&talk), [WORKING], "{line:?}: the first message is at work and the second waits for it");
        AtWork { talk, log }
    }

    /// The view of the session as the window has it now.
    fn view(&self) -> SessionActions {
        self.log.session_actions(Target::default(), self.log.live(true, false, false))
    }

    /// What the engine sends for an input of the window, and what the window is told of it.
    fn press(&mut self, input: chat::Input) -> Vec<Value> {
        let before = self.talk.sent.len();
        self.talk.says(input);
        for event in self.talk.heard() {
            self.log.apply(event);
        }
        self.talk.sent[before..].to_vec()
    }
}

fn methods(sent: &[Value]) -> Vec<String> {
    sent.iter().map(|frame| frame["method"].as_str().unwrap_or("(answer)").to_string()).collect()
}

#[test]
fn a_plain_send_waits_for_the_turn_of_each_of_the_ten_and_asks_nothing_of_the_agent() {
    for (label, _, line, answer) in every_answer() {
        let work = AtWork::of(&line, &answer);
        assert_eq!(work.view().way(Want::Send), Travel::AfterTurn, "{label}");
        assert_eq!(cancels(&work.talk), 0, "{label}: {:?}", work.talk.sent_methods());
        assert!(!work.talk.sent_methods().iter().any(|method| method == "_session/steering"), "{label}: {:?}", work.talk.sent_methods());
        assert_eq!(work.talk.engine.waiting(), [WAITING], "{label}: the message waits in the queue of the engine");
    }
}

#[test]
fn send_now_goes_into_the_turn_where_the_view_says_so_and_stops_the_turn_where_it_does_not() {
    let mut into_the_turn = Vec::new();
    for (label, _, line, answer) in every_answer() {
        let mut work = AtWork::of(&line, &answer);
        let way = work.view().way(Want::SendNow(Message::default()));
        let sent = work.press(chat::Input::SendNow { at: 0, text: WAITING.into() });
        let stopped = sent.iter().any(|frame| frame["method"] == "session/cancel");
        let handed_over = sent.iter().any(|frame| matches!(frame["method"].as_str(), Some("session/prompt" | "_session/steering")) && frame["params"]["prompt"][0]["text"] == WAITING);
        match way {
            Travel::IntoTurn => {
                into_the_turn.push(label.clone());
                assert!(handed_over && !stopped, "{label}: the view says the message goes into the turn: {:?}", methods(&sent));
            }
            Travel::StopsThenSends => assert!(stopped && !handed_over, "{label}: the view says the turn is stopped for it: {:?}", methods(&sent)),
            other => panic!("{label}: a message that waits behind a turn is sent now by {other:?}"),
        }
    }
    // The agents that said (or whose bridge is audited to say) that a message goes into the turn that runs: OpenCode from its second line, Droid and Devin by a second prompt, and the two bridges.
    assert_eq!(into_the_turn, ["OpenCode 2.4.5", "@factory/cli 1.25.0", "affogato 3000.14.30821", "pi --mode rpc", "dsh --profile sdk"]);
}

#[test]
fn the_keys_that_steer_go_into_the_turn_only_with_the_whole_message_and_never_for_a_line_of_the_agents_own_screen() {
    for (label, _, started) in every_start() {
        let view = started.view(Live::at_work());
        let (words, files, slash) = (Message::default(), Message { files: true, slash: false }, Message { files: false, slash: true });
        // The ten that take words into a turn take the files with them: no agent here takes the one and not the other, so no message is split.
        assert_eq!(view.steer.confirmed_in_principle(), view.steer_files.confirmed_in_principle(), "{label}");
        let into = if view.steer.confirmed_in_principle() { Travel::IntoTurn } else { Travel::AfterTurn };
        assert_eq!(view.way(Want::Steer(words)), into, "{label}");
        assert_eq!(view.way(Want::Steer(files)), into, "{label}");
        assert_eq!(view.way(Want::Steer(slash)), Travel::AfterTurn, "{label}: a line of the agent's own screen is its next prompt and never words put into a turn");
        let now = if view.steer.confirmed_in_principle() { Travel::IntoTurn } else { Travel::StopsThenSends };
        assert_eq!(view.way(Want::SendNow(words)), now, "{label}");
        assert_eq!(view.way(Want::SendNow(files)), now, "{label}");
    }
}

#[test]
fn a_stop_reaches_the_agent_once_and_is_not_asked_twice_while_it_goes() {
    for (label, _, line, answer) in every_answer() {
        let mut work = AtWork::of(&line, &answer);
        let view = work.view();
        assert!(view.cancel.confirmed_in_principle() && view.stop_and_send.confirmed_in_principle(), "{label}: every one of the ten has a Stop that reaches it");
        let sent = work.press(chat::Input::Cancel);
        assert_eq!(sent.iter().filter(|frame| frame["method"] == "session/cancel").count(), 1, "{label}: {:?}", methods(&sent));
        // A Stop that is on its way is no Stop to press again, and a message sent now waits for it to end instead of stopping the turn a second time.
        let stopping = work.log.session_actions(Target::default(), work.log.live(true, true, false));
        assert_eq!(stopping.cancel.blocked_by(), Some(Block::Stopping), "{label}");
        assert_eq!(stopping.way(Want::SendNow(Message::default())), Travel::AfterTurn, "{label}");
        assert_eq!(stopping.way(Want::Steer(Message::default())), Travel::AfterTurn, "{label}");
    }
}

/// A request to let a command run, with the answers that the agent offers.
fn permission(offers: &[(&str, &str)]) -> Value {
    let options: Vec<Value> = offers.iter().map(|(id, kind)| json!({"optionId": id, "name": id, "kind": kind})).collect();
    json!({"jsonrpc": "2.0", "id": 77, "method": "session/request_permission", "params": {
        "sessionId": "s1",
        "toolCall": {"toolCallId": "call-1", "title": "Run ls", "kind": "execute", "status": "pending", "rawInput": {"command": "ls"}},
        "options": options,
    }})
}

#[test]
fn what_a_request_offers_is_what_the_view_lets_the_person_answer_whatever_the_card_usually_has() {
    let asks: [&[(&str, &str)]; 3] = [
        &[("once", "allow_once"), ("always", "allow_always"), ("no", "reject_once")],
        &[("once", "allow_once"), ("no", "reject_once")],
        &[("once", "allow_once")],
    ];
    for (label, _, line, answer) in every_answer() {
        for offered in asks {
            let mut work = AtWork::of(&line, &answer);
            let before = work.view();
            work.talk.hears(permission(offered));
            let told = work.talk.heard();
            assert!(told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "{label}: the Thread was asked: {told:?}");
            for event in told {
                work.log.apply(event);
            }
            let has = |kind: &str| offered.iter().any(|(_, offered)| *offered == kind);
            let offers = Offers { allow_once: has("allow_once"), allow_always: has("allow_always"), reject: has("reject_once") };
            assert_eq!(work.log.live(true, false, false).pending, Pending::Permission(offers), "{label}: {offered:?}");
            // The request's own word is the answer, and it is the agent's word in this run: an agent whose card says that it has no Always allow is offered one by a request that has it.
            let word = |on: bool| if on { Ability::Confirmed(Evidence::Said) } else { Ability::Unsupported(Evidence::Said) };
            let view = work.view();
            assert_eq!((view.allow_once, view.allow_always, view.deny), (word(offers.allow_once), word(offers.allow_always), word(offers.reject)), "{label}: {offered:?}");
            // And while it waits the question gives way: a message goes after it and is never put into the turn, whatever the agent takes into a turn.
            assert_eq!(view.way(Want::Steer(Message::default())), Travel::AfterTurn, "{label}");
            assert_eq!(view.way(Want::SendNow(Message::default())), Travel::AfterTurn, "{label}");
            assert_eq!(view.steer.blocked_by(), before.steer.is_confirmed().then_some(Block::Asked), "{label}: a steer is held back by the question where the agent takes one");
        }
    }
}

#[test]
fn without_a_request_that_waits_the_approvals_are_what_the_card_records_and_are_never_offered_before_they_are_asked() {
    for (label, _, started) in every_start() {
        for pending in [Pending::Nothing, Pending::Question, Pending::Plan] {
            let view = started.view(Live { pending, ..Live::idle() });
            for (name, ability) in [("allow once", view.allow_once), ("allow always", view.allow_always), ("deny", view.deny)] {
                assert!(!matches!(ability, Ability::Confirmed(_)), "{label}: {name} is not there to press while nothing asks ({pending:?}): {ability:?}");
                if let Ability::Blocked(block, evidence) = ability {
                    assert_eq!((block, evidence), (Block::NoPermissionAsked, Evidence::Recorded), "{label}: {name}: only the card says that the agent asks");
                }
            }
        }
    }
}

/// The program of a Thread is begun again, as it is when an account moves or a sign-in is done: what the window is told of it at once, before the agent says anything.
pub(super) fn begin_again(talk: &mut Talk) -> Vec<chat::Event> {
    for out in talk.engine.restart_start() {
        match out {
            Out::Agent(line) => talk.sent.push(serde_json::from_str(&line).expect("a line of JSON")),
            Out::Chat(event) => talk.chat.push(event),
            _ => {}
        }
    }
    assert_eq!(talk.sent.last().expect("a request")["method"], "initialize", "a program that is begun again is asked to introduce itself");
    talk.heard()
}

/// The agent introduces itself again with `answer`, and what the window is told of that.
pub(super) fn speaks_again(talk: &mut Talk, answer: &Value) -> Vec<chat::Event> {
    let id = talk.sent.iter().rev().find(|frame| frame["method"] == "initialize").expect("the request to introduce itself")["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": answer}));
    talk.heard()
}

#[test]
fn a_steer_that_the_agent_has_no_method_for_is_not_asked_again_in_that_run_and_a_new_start_forgets_it() {
    let mut by_request = Vec::new();
    for (label, _, line, answer) in every_answer() {
        let at_rest = begin(&line, &answer).at_rest();
        let mut work = AtWork::of(&line, &answer);
        let sent = work.press(chat::Input::SendNow { at: 0, text: WAITING.into() });
        // The two that take a second prompt into the turn have no method of their own that could be refused: what they are sent is a prompt.
        let Some(request) = sent.iter().find(|frame| !matches!(frame["method"].as_str(), Some("session/prompt" | "session/cancel"))).cloned() else { continue };
        by_request.push(label.clone());
        work.talk.hears(json!({"jsonrpc": "2.0", "id": request["id"], "error": {"code": crate::acp::wire::NO_SUCH_METHOD, "message": "Method not found"}}));
        for event in work.talk.heard() {
            work.log.apply(event);
        }
        assert!(work.log.said_now().refuses(Action::Steer), "{label}: the window is told that the agent has no such method");
        let view = work.view();
        assert_eq!((view.steer, view.steer_files), (Ability::Unsupported(Evidence::Seen), Ability::Unsupported(Evidence::Seen)), "{label}");
        assert_eq!(view.way(Want::SendNow(Message::default())), Travel::StopsThenSends, "{label}: the key now stops the turn");
        // What the view names is what the engine does: the refused request is not made a second time, and the turn is stopped for the message.
        work.press(chat::Input::Say { text: "again".into(), files: vec![] });
        let sent = work.press(chat::Input::SendNow { at: 1, text: "again".into() });
        assert!(sent.iter().any(|frame| frame["method"] == "session/cancel"), "{label}: {:?}", methods(&sent));
        assert!(!sent.iter().any(|frame| frame["method"] == request["method"]), "{label}: the request that was refused is not made again: {:?}", methods(&sent));
        // A start of its own forgets what the one before it refused, and what the agent then says is the only word.
        let starting = begin_again(&mut work.talk);
        let start = declared(&starting).pop().expect("the new start is told at once");
        assert!(!start.spoke && start.refused.is_empty(), "{label}: {start:?}");
        for event in starting {
            work.log.apply(event);
        }
        for event in speaks_again(&mut work.talk, &answer) {
            work.log.apply(event);
        }
        let said = work.log.said_now().into_owned();
        assert!(said.spoke && said.refused.is_empty(), "{label}: {said:?}");
        let again = work.log.session_actions(Target::default(), Live::idle());
        assert_eq!(row_of(&again), row_of(&at_rest), "{label}: the view is what it was before the refusal");
    }
    assert!(!by_request.is_empty(), "at least one of the ten takes a message into a turn by a request of its own");
}

#[test]
fn what_a_stop_leaves_at_work_is_what_the_card_says_and_not_over_the_bridge_of_dsh_where_it_ends_every_helper() {
    let mut leaving = Vec::new();
    for (label, card, line, answer) in every_answer() {
        let view = begin(&line, &answer).at_rest();
        let on_the_sdk = card == VendorId::Dsh && road_of(&line) == Road::Bridge;
        assert_eq!(view.stop.leaves_helpers, card.spec().acp_quirks.stop_leaves_helpers() && !on_the_sdk, "{label}");
        if view.stop.leaves_helpers {
            leaving.push(label.clone());
        }
    }
    assert_eq!(leaving, ["deepseek-harness-acp 0.0.1", "hermes-agent 0.23.2", "hermes-agent 1.0.0"], "dsh over its protocol and Hermes: a helper of theirs goes on through a Stop");
}
