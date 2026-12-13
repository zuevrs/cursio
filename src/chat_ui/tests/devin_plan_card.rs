//! What the Thread makes of Devin's approval of a plan. In plan mode (the `mode` option set to `plan`) the real agent ends its plan with a call of the kind `switch_mode` titled `Exit plan mode`
//! and a `session/request_permission` that offers `plan_accept_edits` and `plan_bypass` (both `allow_once`) and `reject_once`, and the plan is in the call's `rawInput`. The recording is the
//! real one, run through the engine as the table of the recordings runs it (`capture_rows`), and cut where the person answers; what is held against it is what the card is made of, the line that the Thread keeps
//! of the answer, and the mode that its chip says. The answer of a no is not in the recordings (both of them say yes), so its lines are the agent's as the run that said no told them: the call
//! fails, the agent says that the plan was not approved, the mode stays `plan` and the turn ends.

use crate::chat;
use crate::chat_ui::ask_card::{Foot, Spec, line_texts, spec_of};
use crate::testkit::acp::capture_rows::{Rig, Step, read, steps_of};
use crate::vendors::VendorId;
use serde_json::{Value, json};

const RECORDING: &str = "devin-2026-12-11-plan-mode-approve";

/// The id that the agent gave the request to leave plan mode on its wire: the one that the person's answer is for.
const REQUEST: &str = "S3";

/// The recording's steps up to the request to leave plan mode, and the rest of them from the person's answer on.
fn cut_at_the_answer() -> (Vec<Step>, Vec<Step>) {
    let mut rest = steps_of(&read(RECORDING));
    let at = rest.iter().position(|step| matches!(step, Step::Answer { request, .. } if request == REQUEST)).expect("the person answers the plan in the recording");
    let before = rest.drain(..at).collect();
    (before, rest)
}

/// What the agent said after a no, as the run that said no told it.
fn after_a_no() -> Vec<Step> {
    let update = |update: Value| Step::Agent(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "S1", "update": update}}));
    vec![
        Step::Answer { request: json!(REQUEST), option: "reject_once".into() },
        update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "T3", "status": "failed"})),
        update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "The plan was not approved. What should change in it?"}})),
        Step::Reply { method: "session/prompt".into(), nth: 0, body: json!({"jsonrpc": "2.0", "id": 0, "result": {"stopReason": "end_turn"}}) },
    ]
}

/// A Thread on Devin that has played `steps`.
fn played(steps: &[Step]) -> Rig {
    let mut rig = Rig::new(VendorId::Devin, None);
    rig.run(steps);
    rig
}

/// The answers of the recording that the replay did not use, but the ones to a change of an option that a person made: the replay makes no move of the person's, so those have no request to meet.
fn unexplained(rig: &Rig) -> Vec<&String> {
    rig.left_out.iter().filter(|left| !left.starts_with("an answer to session/set_")).collect()
}

/// The newest ask of the Thread.
fn asked(log: &chat::ChatLog) -> chat::Ask {
    log.items.iter().rev().find_map(|item| if let chat::Item::Ask(ask) = item { Some((**ask).clone()) } else { None }).expect("an ask in the Thread")
}

/// The row of the call `id`.
fn call_of<'a>(log: &'a chat::ChatLog, id: &str) -> &'a chat::Tool {
    log.items.iter().find_map(|item| if let chat::Item::Tool(tool) = item { Some(tool).filter(|tool| tool.id == id) } else { None }).expect("the row of the call")
}

/// The words of the mode that the Thread's chip says.
fn mode_of(log: &chat::ChatLog) -> String {
    let setting = log.settings.iter().find(|setting| setting.category == "mode" || setting.id == "mode").expect("the mode option");
    setting.current_name().to_string()
}

/// Every offer of the agent that the card can send, in a button or in a row, in the order of the offers.
fn answerable(spec: &Spec) -> Vec<usize> {
    let mut offers: Vec<usize> = spec.rows.iter().map(|row| row.offer).collect();
    if let Foot::Permit { allow, reject, always } = &spec.foot {
        offers.push(allow.offer);
        offers.extend(reject.iter().map(|verb| verb.offer));
        offers.extend(always.iter().filter_map(|always| always.offer));
    }
    offers.sort_unstable();
    offers
}

#[test]
fn the_ask_to_leave_plan_mode_is_the_card_of_the_plan_and_every_offer_of_the_agent_is_on_it() {
    let (before, _) = cut_at_the_answer();
    let rig = played(&before);
    assert!(unexplained(&rig).is_empty(), "{:?}", unexplained(&rig));
    let ask = asked(&rig.log);
    assert_eq!(ask.what, chat::AskKind::Permission);
    assert_eq!(ask.offers, ["Yes, implement plan and accept edits", "Yes, implement plan and bypass permissions", "No, plan needs changes"]);
    assert_eq!(ask.shape.ways, ["allow_once", "allow_once", "reject_once"]);
    let plan = ask.shape.plan.clone().expect("the plan comes in the ask, whole");
    assert!(plan.contains("PLAN_CHECK.txt"), "{plan}");
    // The call that the ask is about is the one that the agent called `Exit plan mode`, of the kind that every plan's card is made for.
    let call = call_of(&rig.log, "T3");
    assert_eq!((ask.call(), call.kind.as_str(), call.title.as_str()), (Some("T3"), "switch_mode", "Exit plan mode"));
    let spec = spec_of(&ask, &call.kind, None, None);
    assert_eq!(spec.plan.as_deref(), Some(plan.as_str()), "the plan is set in the well of the card");
    assert!(spec.code.is_empty(), "and the lines of the call are not drawn beside it");
    assert_eq!(answerable(&spec), [0, 1, 2], "no offer of the agent is left off the card, and none is on it twice");
    // The mode is `Plan` while the plan waits.
    assert_eq!(mode_of(&rig.log), "Plan");
}

#[test]
fn a_yes_to_the_plan_is_a_line_that_says_plan_and_approved_and_the_chip_says_code_again() {
    let (before, after) = cut_at_the_answer();
    let mut rig = played(&before);
    rig.run(&after);
    assert!(unexplained(&rig).is_empty(), "{:?}", unexplained(&rig));
    let ask = asked(&rig.log);
    let answer = ask.answer.clone().expect("the answer is kept on the ask");
    assert!(answer.ok, "{answer:?}");
    assert_eq!(answer.label.as_deref(), Some("Yes, implement plan and accept edits"));
    let call = call_of(&rig.log, "T3");
    assert_eq!(line_texts(&ask, &answer, &call.kind, None), ("Plan".to_string(), "Approved \u{b7} Yes, implement plan and accept edits".to_string()));
    // The agent's two `config_option_update`s after the yes say `accept-edits`, which its own list calls `Code`.
    assert_eq!(mode_of(&rig.log), "Code");
}

#[test]
fn a_no_to_the_plan_is_a_line_that_says_plan_and_not_approved_and_the_chip_stays_at_plan() {
    let (before, _) = cut_at_the_answer();
    let mut rig = played(&before);
    rig.run(&after_a_no());
    assert!(unexplained(&rig).is_empty(), "{:?}", unexplained(&rig));
    let ask = asked(&rig.log);
    let answer = ask.answer.clone().expect("the answer is kept on the ask");
    assert!(!answer.ok, "{answer:?}");
    assert_eq!(answer.label.as_deref(), Some("No, plan needs changes"));
    let call = call_of(&rig.log, "T3");
    assert_eq!(line_texts(&ask, &answer, &call.kind, None), ("Plan".to_string(), "Not approved \u{b7} No, plan needs changes".to_string()));
    assert_eq!(mode_of(&rig.log), "Plan");
}
