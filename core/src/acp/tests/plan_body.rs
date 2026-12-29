//! b723 (the engine's part): the plan that a call to leave planning brings reaches a window WHOLE and as the agent wrote it, whoever the agent is.
//! Claude Code's adapter gives it as the text of the call and as `rawInput.plan`; Codex gives it only as `rawInput.plan` (the call has no content) and
//! says the same words as a message just before (line 3 of the real wire of 2026-11-03 is copied here word
//! for word). The lines that the printed screen is made of (`details`, which drop the blank lines) stay as they were. No real agent runs here.

use super::*;

/// A plan as an agent writes one for a person: a heading, a blank line between the parts, a list, a fence.
const PLAN: &str = "# Tidy the parser\n\n## Steps\n\n1. Read `src/parse.rs`\n2. Split `parse` in two\n\n```rust\nfn parse() {}\n```\n\n- keep the tests green\n- run them\n";

/// What Codex said of its plan on the wire, and then asked about (line 3 of the real wire).
const CODEX_PLAN: &str = "1. Open a terminal in the current folder.\n2. Run `printf 'ok\\n' > plan.txt`.\n3. Verify `plan.txt` contains `ok`.\n";

/// The permission as Claude Code's adapter sends it for `ExitPlanMode`: the call with the plan in its content and in its `rawInput`, and three offers.
fn claude_asks(request: u64, plan: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": request, "method": "session/request_permission", "params": {
        "sessionId": "s1",
        "toolCall": {
            "toolCallId": "toolu_plan", "title": "Approve Plan", "kind": "switch_mode", "status": "pending",
            "rawInput": {"plan": plan},
            "content": [{"type": "content", "content": {"type": "text", "text": plan}}],
        },
        "options": [
            {"optionId": "acceptEdits", "name": "Yes, and auto-accept edits", "kind": "allow_always"},
            {"optionId": "default", "name": "Yes, and manually approve edits", "kind": "allow_once"},
            {"optionId": "plan", "name": "No, keep planning", "kind": "reject_once"},
        ],
    }})
}

/// The permission as Codex's adapter sends it: no content, the plan in `rawInput` (the line of the wire, with another session).
fn codex_asks(request: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": request, "method": "session/request_permission", "params": {
        "sessionId": "s1",
        "toolCall": {
            "toolCallId": "plan-review:01a1a231-84c7-7252-bda7-ee47382bae10-plan", "kind": "switch_mode", "status": "pending",
            "title": "Implement this plan?", "rawInput": {"plan": CODEX_PLAN},
        },
        "options": [
            {"optionId": "implement_plan", "name": "Yes, implement this plan", "kind": "allow_once"},
            {"optionId": "revise_plan", "name": "No, and tell Codex what to do differently", "kind": "reject_once"},
        ],
    }})
}

/// The permission as Droid's spec mode sends it for `ExitSpecMode`: the call is titled with the name of its tool, has no content, and carries the plan and its own title in
/// `rawInput`; the offers are five, three of them levels of what the agent may run alone afterwards (the shape of the real wire of 2026-12-06).
fn droid_asks(request: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": request, "method": "session/request_permission", "params": {
        "sessionId": "s1",
        "toolCall": {
            "toolCallId": "spec-1", "title": "ExitSpecMode", "kind": "switch_mode", "status": "pending",
            "rawInput": {"title": "Approve Spec", "plan": PLAN},
        },
        "options": [
            {"optionId": "proceed_once", "name": "Allow", "kind": "allow_once"},
            {"optionId": "proceed_auto_run_low", "name": "Allow & auto-run (low)", "kind": "allow_always"},
            {"optionId": "proceed_auto_run_medium", "name": "Allow & auto-run (medium)", "kind": "allow_always"},
            {"optionId": "proceed_auto_run_high", "name": "Allow & auto-run (high)", "kind": "allow_always"},
            {"optionId": "cancel", "name": "No, keep iterating on spec", "kind": "reject_once"},
        ],
    }})
}

/// A conversation that is up, with `request` heard, and what the window was told of it.
fn told_of(request: Value) -> (Talk, Vec<chat::Event>) {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.hears(request);
    let told = talk.heard();
    (talk, told)
}

/// The last ask among what a window was told: its shape and the lines of its details.
fn the_ask(told: &[chat::Event]) -> (chat::Shape, Vec<Detail>) {
    told.iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Ask { shape, details, .. } => Some((shape.clone(), details.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("an ask in {told:?}"))
}

#[test]
fn a_plan_that_claude_asks_to_approve_reaches_the_window_whole_as_written() {
    let (mut talk, told) = told_of(claude_asks(70, PLAN));
    let (ask, what, title, offers) = ask_of(&told);
    assert_eq!((what, title.as_str()), (chat::AskKind::Permission, "Approve Plan"));
    assert!(offers.contains(&"No, keep planning".to_string()), "{offers:?}");
    let (shape, details) = the_ask(&told);
    // As the agent wrote it: the blank lines, the fence and the list are kept; only the end of the last line is let go.
    assert_eq!(shape.plan.as_deref(), Some(PLAN.trim_end()));
    // The lines that the screen is printed from are as they were: one `Output` for each line that has words, no blank one.
    assert!(details.iter().all(|detail| matches!(detail, Detail::Output(_))), "{details:?}");
    assert!(details.contains(&Detail::Output("## Steps".into())), "{details:?}");
    assert!(!details.contains(&Detail::Output(String::new())), "{details:?}");
    assert!(talk.plain().contains("Split `parse` in two"), "the screen still has the plan's lines: {}", talk.plain());
    // The buttons are the agent's own and their answers go as before.
    talk.says(chat::Input::Answer { ask, choice: Some(2) });
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "plan");
}

#[test]
fn the_plan_that_codex_asks_to_implement_is_read_from_its_raw_input_and_the_card_has_it_once() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    // Codex says the plan as a message, then asks about it.
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "messageId": "01a1a231-84c7-7252-bda7-ee47382bae10-plan", "content": {"type": "text", "text": CODEX_PLAN}}));
    talk.hears(codex_asks(0));
    let told = talk.heard();
    let (ask, what, title, offers) = ask_of(&told);
    assert_eq!((what, title.as_str()), (chat::AskKind::Permission, "Implement this plan?"));
    assert_eq!(offers, ["Yes, implement this plan", "No, and tell Codex what to do differently"]);
    let (shape, details) = the_ask(&told);
    assert_eq!(shape.plan.as_deref(), Some(CODEX_PLAN.trim_end()), "the call has no content: the plan is in its raw input");
    assert!(details.is_empty(), "and there were never lines of it: {details:?}");
    // The message is told too, as the Thread's own answer: the window sees that it is the plan and does not set it a second time (`ask_card::said_above`).
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text.trim() == CODEX_PLAN.trim())), "{told:?}");
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "implement_plan");
}

#[test]
fn the_spec_that_droid_asks_to_approve_has_its_plan_from_the_raw_input_and_each_of_its_five_offers_answers_with_its_own_id() {
    let (_, told) = told_of(droid_asks(5));
    let (_, what, title, offers) = ask_of(&told);
    assert_eq!((what, title.as_str()), (chat::AskKind::Permission, "ExitSpecMode"), "the call's title is told as the agent gave it: the card words the question");
    assert_eq!(offers, ["Allow", "Allow & auto-run (low)", "Allow & auto-run (medium)", "Allow & auto-run (high)", "No, keep iterating on spec"]);
    let (shape, details) = the_ask(&told);
    assert_eq!(shape.plan.as_deref(), Some(PLAN.trim_end()), "the call has no content: the plan is in its raw input");
    assert_eq!(shape.ways, ["allow_once", "allow_always", "allow_always", "allow_always", "reject_once"]);
    assert!(details.is_empty(), "{details:?}");
    // Each offer is its own answer: the three levels of auto-run are told apart by the id that goes back, not by their way.
    let ids = ["proceed_once", "proceed_auto_run_low", "proceed_auto_run_medium", "proceed_auto_run_high", "cancel"];
    for (choice, id) in ids.iter().enumerate() {
        let (mut talk, told) = told_of(droid_asks(5));
        let (ask, ..) = ask_of(&told);
        talk.says(chat::Input::Answer { ask, choice: Some(choice) });
        assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], *id, "offer {choice}");
    }
}

#[test]
fn the_plan_is_one_text_whichever_place_the_agent_puts_it_in() {
    // Only in the content of the call (an adapter that sends no `rawInput`).
    let call = |input: Value, content: Value| {
        let mut request = claude_asks(71, PLAN);
        request["params"]["toolCall"]["rawInput"] = input;
        request["params"]["toolCall"]["content"] = content;
        request
    };
    let said = json!([{"type": "content", "content": {"type": "text", "text": PLAN}}]);
    let (_, told) = told_of(call(Value::Null, said.clone()));
    assert_eq!(the_ask(&told).0.plan.as_deref(), Some(PLAN.trim_end()), "the text of the call");
    // A `rawInput` with no words in its plan falls back to the content, and the agent's own plan is read first.
    let (_, told) = told_of(call(json!({"plan": "  \n"}), said.clone()));
    assert_eq!(the_ask(&told).0.plan.as_deref(), Some(PLAN.trim_end()), "an empty plan is no plan");
    let (_, told) = told_of(call(json!({"plan": "The agent's own."}), said));
    assert_eq!(the_ask(&told).0.plan.as_deref(), Some("The agent's own."), "its own plan first");
    // Neither: no plan, and the ask is what it was.
    let (_, told) = told_of(call(Value::Null, json!([])));
    assert_eq!(the_ask(&told).0.plan, None);
}

#[test]
fn a_call_that_is_not_a_leave_to_stop_planning_has_no_plan_whatever_its_input_says() {
    let mut request = claude_asks(72, PLAN);
    request["params"]["toolCall"]["kind"] = json!("edit");
    request["params"]["toolCall"]["title"] = json!("Edit `notes.md`");
    let (_, told) = told_of(request);
    assert_eq!(the_ask(&told).0.plan, None, "a file that is called `plan` or an input with a key `plan` is not a plan to approve");
    // And the plan of Cursor's own call (`cursor/create_plan`) is told with its ask as the plan of a permission is, so that its card is the card of every plan (it was a card with no
    // body, and the message above it is the plan as well: the window sets it once, `ask_card::said_above`; mended to this fact).
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 60, "method": "cursor/create_plan", "params": {
        "toolCallId": "p1", "name": "Tidy up", "overview": "Two small steps.", "plan": "1. Look\n2. Change",
    }}));
    let told = talk.heard();
    assert_eq!(the_ask(&told).0.plan.as_deref(), Some("1. Look\n2. Change"));
}

#[test]
fn a_plan_longer_than_a_card_is_opened_to_is_cut_at_the_end_of_a_line_and_says_so_and_the_event_stays_within_what_a_window_takes() {
    let lines: Vec<String> = (1..=400).map(|n| format!("{n}. {}", "word ".repeat(10).trim_end())).collect();
    let plan = lines.join("\n");
    let (_, told) = told_of(claude_asks(73, &plan));
    let shape = the_ask(&told).0;
    let kept = shape.plan.expect("a plan");
    assert!(kept.starts_with("1. word word"), "{kept:.40}");
    let (head, tail) = kept.rsplit_once("\n\n").expect("a line that says how many are left");
    assert!(tail.starts_with('\u{2026}') && tail.ends_with("more lines"), "{tail}");
    let left: usize = tail.split_whitespace().nth(1).and_then(|n| n.parse().ok()).expect("a number");
    assert_eq!(head.lines().count() + left, 400, "every line is either kept or counted");
    assert!(head.lines().all(|line| line.starts_with(|c: char| c.is_ascii_digit())), "cut at the end of a whole line");
    for event in &told {
        let size = serde_json::to_string(event).unwrap().len();
        assert!(size < crate::osc::REPORT_LIMIT, "an event of {size} bytes is more than a window takes");
    }
}

#[test]
fn a_plan_that_is_one_huge_line_is_cut_at_a_whole_letter() {
    use unicode_segmentation::UnicodeSegmentation;
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    let (_, told) = told_of(claude_asks(74, &family.repeat(5000)));
    let kept = the_ask(&told).0.plan.expect("a plan");
    let words = kept.strip_suffix('\u{2026}').unwrap_or_else(|| panic!("it says it is cut: {:.20}", kept));
    assert!(words.graphemes(true).all(|letter| letter == family), "only whole families are left");
    for event in &told {
        assert!(serde_json::to_string(event).unwrap().len() < crate::osc::REPORT_LIMIT);
    }
}
