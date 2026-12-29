//! The plan that Gemini CLI's `plan` mode asks to approve, through the engine. A real Gemini CLI (the run of 2026-12-09, the model `gemini-3-flash-preview`) writes its plan with `write_file` into a `plans` folder of its
//! own session and then asks to leave plan mode with `exit_plan_mode`: a permission titled `Requesting plan approval for: PATH` that has no content and no input and the offers `Allow` and `Reject`, so the card was
//! a bare Allow and Reject over a path. The card of the agent names the file (`VendorAcpQuirks::plan_file_of_approval`) and the Thread draws the plan that the session's own last write to that file left, as it
//! draws the plan of every other agent (`Shape::plan`), with a title that says no path. The frames are stand-ins that follow the shape of that run (no real agent is run): its call kinds, its ids, its titles and the
//! two offers are the ones it sent; the ids of the offers are a guess, and nothing here depends on them.

use super::helper_card_support::at_work;
use super::*;
use crate::vendors::VendorId;

const PLAN_FILE: &str = "/tmp/someone/.gemini/tmp/work-plan-gemini/e9eb86e3/plans/create-plan-txt.md";
const SHORT_TITLE: &str = "Writing to ../.../plans/create-plan-txt.md";
const ASKED: &str = "Requesting plan approval for: ";
const EXIT: &str = "exit_plan_mode__exit_plan_mode_1796824744421_0";
const PLAN: &str = "# Plan: Create plan.txt containing \"ok\"\n\n**Objective:** Create a file named `plan.txt` with the single word `ok`.\n\n## Steps\n\n1. **Write the file.** `plan.txt` gets `ok`.\n2. **Read it back** to check.\n";

/// The call that writes `path` with `words`, as a real Gemini CLI tells one that it needs no leave for: the call and its end, both with the diff.
fn writes(talk: &mut Talk, call: &str, path: &str, words: &str) {
    let diff = json!([{"type": "diff", "path": path, "oldText": null, "newText": words}]);
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": call, "title": SHORT_TITLE, "kind": "edit", "status": "in_progress", "content": diff, "locations": [{"path": path}]}));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": call, "status": "completed", "content": diff}));
}

/// The ask to leave plan mode, as that run sent it: a call of the kind `other` titled with the file and a permission with the two offers. What the window was told of it.
fn asks_to_leave(talk: &mut Talk, title: &str) -> Vec<chat::Event> {
    let call = json!({"toolCallId": EXIT, "title": title, "kind": "other", "status": "pending", "content": []});
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": EXIT, "title": title, "kind": "other", "status": "pending", "content": []}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 7, "method": "session/request_permission", "params": {
        "sessionId": "s1", "toolCall": call,
        "options": [{"optionId": "proceed_once", "name": "Allow", "kind": "allow_once"}, {"optionId": "cancel", "name": "Reject", "kind": "reject_once"}],
    }}));
    talk.heard()
}

/// The ask that the window was told last: its title, its offers and what its card is drawn from.
fn asked(told: &[chat::Event]) -> (String, Vec<String>, chat::Shape) {
    told.iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Ask { title, offers, shape, .. } => Some((title.clone(), offers.clone(), shape.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("an ask in {told:?}"))
}

#[test]
fn the_approval_to_leave_plan_mode_is_the_plan_that_the_session_wrote_to_the_file_it_names_and_its_title_says_no_path() {
    let mut talk = at_work(VendorId::Gemini);
    writes(&mut talk, "write_file__write_file_1796824741582_0", PLAN_FILE, PLAN);
    let told = asks_to_leave(&mut talk, &format!("{ASKED}{PLAN_FILE}"));
    let (title, offers, shape) = asked(&told);
    assert_eq!(shape.plan.as_deref(), Some(PLAN.trim_end()), "the plan, whole as the model wrote it, as the plan of any agent is told: {told:?}");
    assert_eq!(title, "Requesting plan approval", "no path in the title: {told:?}");
    assert_eq!(offers, ["Allow", "Reject"], "the agent's own offers are what the card answers with: {told:?}");
    assert_eq!(shape.ways, ["allow_once", "reject_once"], "{told:?}");
    assert!(!std::path::Path::new(PLAN_FILE).exists(), "the words are the session's own write: this file is on no disk");
}

#[test]
fn a_plan_that_the_model_wrote_again_is_the_words_of_its_last_write_and_not_of_an_earlier_one() {
    let mut talk = at_work(VendorId::Gemini);
    let drafts: Vec<String> = (1..=8).map(|n| format!("# Plan, draft {n}\n\n1. Step {n}\n")).collect();
    for (n, draft) in drafts.iter().enumerate() {
        writes(&mut talk, &format!("write_file__write_file_17968247415{n:02}_0"), PLAN_FILE, draft);
    }
    let told = asks_to_leave(&mut talk, &format!("{ASKED}{PLAN_FILE}"));
    assert_eq!(asked(&told).2.plan.as_deref(), Some(drafts[7].trim_end()), "the eighth write: {told:?}");
}

#[test]
fn an_approval_of_a_file_that_no_call_of_the_session_wrote_is_the_card_it_was() {
    let mut talk = at_work(VendorId::Gemini);
    let title = format!("{ASKED}{PLAN_FILE}");
    let told = asks_to_leave(&mut talk, &title);
    let (shown, offers, shape) = asked(&told);
    assert_eq!((shown.as_str(), shape.plan), (title.as_str(), None), "nothing of the session's own to draw, and the disk is not asked: {told:?}");
    assert_eq!(offers, ["Allow", "Reject"]);
}

#[test]
fn the_write_of_another_file_is_not_the_plan_that_the_approval_names() {
    let mut talk = at_work(VendorId::Gemini);
    writes(&mut talk, "write_file__write_file_1796824741582_0", "/tmp/someone/notes.md", PLAN);
    let title = format!("{ASKED}{PLAN_FILE}");
    let told = asks_to_leave(&mut talk, &title);
    let (shown, _, shape) = asked(&told);
    assert_eq!((shown.as_str(), shape.plan), (title.as_str(), None), "{told:?}");
}

#[test]
fn a_call_that_asks_in_other_words_is_no_approval_of_a_plan_file() {
    let others = ["Requesting plan approval".to_string(), format!("Approving the plan of {PLAN_FILE}"), format!("Plan approved: {PLAN_FILE}")];
    for title in &others {
        let mut talk = at_work(VendorId::Gemini);
        writes(&mut talk, "write_file__write_file_1796824741582_0", PLAN_FILE, PLAN);
        let told = asks_to_leave(&mut talk, title);
        let (shown, _, shape) = asked(&told);
        assert_eq!((shown.as_str(), shape.plan), (title.as_str(), None), "{title}: {told:?}");
    }
}

#[test]
fn no_other_card_reads_such_a_title_as_a_plan_file() {
    for vendor in [VendorId::Devin, VendorId::Antigravity, VendorId::Hermes, VendorId::Grok] {
        let mut talk = at_work(vendor);
        writes(&mut talk, "write_file__write_file_1796824741582_0", PLAN_FILE, PLAN);
        let told = asks_to_leave(&mut talk, &format!("{ASKED}{PLAN_FILE}"));
        for event in &told {
            if let chat::Event::Ask { title, shape, .. } = event {
                assert_eq!(shape.plan, None, "{vendor:?}: no plan from a title: {told:?}");
                assert_ne!(title, "Requesting plan approval", "{vendor:?}: the title is as the agent said it: {told:?}");
            }
        }
    }
}
