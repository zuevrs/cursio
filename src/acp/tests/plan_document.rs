//! The plan as a document (b747; the study `research28`, gap 10). An agent that is told that the client takes `plan` sends its plan in ONE typed update,
//! `plan_update`, whose `plan` is of a kind: `markdown` (Claude Code's adapter 0.99.0 after an approved `ExitPlanMode`, `exit-plan.js`: `planId: "plan-mode"`,
//! `content` the plan, and each approval replaces the plan before it), `items` (entries, as the older `plan` has them) or `file` (a URI). Nothing read it: it
//! was dropped, and the plan was seen in the card of the permission only (b723), or as the message that Codex says it as.
//!
//! What a Thread does now: a markdown plan is the agent's words in the Thread (the card of a permission that comes after it does not set it a second time,
//! `ask_card::said_above`), told again with more in it it goes on from where it was, and a plan of items is the card of steps. Only Claude Code and Codex
//! are told that the client takes it (`VendorAcpQuirks::wants_plan_document`). The permission is the agent's and goes as it did. No real agent runs here.

use super::*;

/// A plan as an agent writes one for a person: a heading, a blank line between the parts, a list, a fence.
const PLAN: &str = "# Tidy the parser\n\n## Steps\n\n1. Read `src/parse.rs`\n2. Split `parse` in two\n\n```rust\nfn parse() {}\n```\n\n- keep the tests green\n- run them\n";

/// What Codex says of its plan on the wire (the real wire of 2026-11-03, line 3): the message, and then the question.
const CODEX_PLAN: &str = "1. Open a terminal in the current folder.\n2. Run `printf 'ok\\n' > plan.txt`.\n3. Verify `plan.txt` contains `ok`.\n";

/// What the adapter sends of an approved plan (`planModeUpdate`): one markdown plan with an id of its own.
fn typed(id: &str, content: &str) -> Value {
    json!({"sessionUpdate": "plan_update", "plan": {"type": "markdown", "planId": id, "content": content}})
}

/// A Thread that is up and in a turn.
fn in_a_turn() -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// The agent's words as a window is told them, in order: the words and whether they begin a message.
fn said_told(told: &[chat::Event]) -> Vec<(String, bool)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Said { text, fresh } => Some((text.clone(), *fresh)),
            _ => None,
        })
        .collect()
}

/// The steps of the card of a plan, as a window is told them: the words and how far each is.
fn steps_told(told: &[chat::Event]) -> Vec<Vec<(String, chat::StepStatus)>> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Plan { steps } => Some(steps.iter().map(|step| (step.what.clone(), step.status)).collect()),
            _ => None,
        })
        .collect()
}

/// The lists of tasks that a window is told (the Todos over the field): how many tasks each has.
fn todos_told(told: &[chat::Event]) -> Vec<usize> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Todos { phases } => Some(phases.iter().map(|phase| phase.tasks.len()).sum()),
            _ => None,
        })
        .collect()
}

/// The permission as Claude Code's adapter sends it for `ExitPlanMode`: the plan in the call, and three offers.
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

/// The permission as Codex's adapter sends it: no content, the plan in `rawInput`.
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

// ---- the document

#[test]
fn a_plan_that_the_agent_sends_as_markdown_is_the_agent_s_words_in_the_thread() {
    let mut talk = in_a_turn();
    talk.update(typed("plan-mode", PLAN));
    let told = talk.heard();
    // As the agent wrote it, whole: the heading, the blank lines, the fence and the list are kept; only the end of the last line is let go.
    assert_eq!(said_told(&told), [(PLAN.trim_end().to_string(), true)], "{told:?}");
    assert!(talk.plain().contains("Split `parse` in two"), "the screen of the Thread has the plan too: {}", talk.plain());
}

#[test]
fn the_same_plan_told_again_is_not_drawn_again_and_a_longer_one_goes_on_from_where_it_was() {
    let mut talk = in_a_turn();
    let first = "# Plan\n\n1. Read the parser\n";
    let longer = "# Plan\n\n1. Read the parser\n2. Split it in two\n";
    talk.update(typed("p", first));
    assert_eq!(said_told(&talk.heard()), [("# Plan\n\n1. Read the parser".to_string(), true)]);
    // The plan of that id is told again with more in it: what is new goes on from the words that are there, as words that stream do.
    talk.update(typed("p", longer));
    assert_eq!(said_told(&talk.heard()), [("\n2. Split it in two".to_string(), false)]);
    // Told once more as it is: nothing.
    talk.update(typed("p", longer));
    assert!(said_told(&talk.heard()).is_empty());
    // Another plan under the same id is not made of the first: it is a message of its own, whole.
    talk.update(typed("p", "# Another plan\n\n1. Something else"));
    assert_eq!(said_told(&talk.heard()), [("# Another plan\n\n1. Something else".to_string(), true)]);
    // And a plan of another id is one of its own, though its words begin with the last.
    talk.update(typed("q", "# Another plan\n\n1. Something else\n2. And more"));
    assert_eq!(said_told(&talk.heard()), [("# Another plan\n\n1. Something else\n2. And more".to_string(), true)]);
}

#[test]
fn what_the_agent_does_between_two_tellings_of_a_plan_makes_the_second_a_message_of_its_own_and_whole() {
    let mut talk = in_a_turn();
    let first = "# Plan\n\n1. Read the parser\n";
    talk.update(typed("p", first));
    talk.heard();
    talk.update(call("t1", "Read `src/parse.rs`", "read", "pending"));
    talk.heard();
    // A line that goes on from the plan above the call would be a few words alone under it: it is the whole plan again, as a message.
    talk.update(typed("p", "# Plan\n\n1. Read the parser\n2. Split it in two\n"));
    assert_eq!(said_told(&talk.heard()), [("# Plan\n\n1. Read the parser\n2. Split it in two".to_string(), true)]);
}

#[test]
fn a_plan_that_the_agent_just_said_as_its_message_is_not_drawn_a_second_time() {
    let mut talk = in_a_turn();
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "messageId": "01a1a231-plan", "content": {"type": "text", "text": CODEX_PLAN}}));
    assert_eq!(said_told(&talk.heard()).len(), 1);
    talk.update(typed("01a1a231-plan", CODEX_PLAN));
    let told = talk.heard();
    assert!(said_told(&told).is_empty(), "the Thread has these words as the agent's message already: {told:?}");
    // The same words with the lines set a little otherwise (a blank line more, a space less) are the same words.
    talk.update(typed("again", &CODEX_PLAN.replace('\n', "\n\n")));
    assert!(said_told(&talk.heard()).is_empty());
    // Other words of the same agent are drawn.
    talk.update(typed("other", PLAN));
    assert_eq!(said_told(&talk.heard()).len(), 1);
}

#[test]
fn what_the_agent_says_after_its_plan_is_a_message_of_its_own_whether_or_not_it_names_one() {
    let mut talk = in_a_turn();
    talk.update(typed("plan-mode", PLAN));
    talk.heard();
    // An agent that gives its messages no id would have these words go on in the plan's row.
    talk.update(said("Now I will start with the parser."));
    assert_eq!(said_told(&talk.heard()), [("Now I will start with the parser.".to_string(), true)]);
    // And the words that follow them go on in theirs, as they always did.
    talk.update(said(" Then the tests."));
    assert_eq!(said_told(&talk.heard()), [(" Then the tests.".to_string(), false)]);
}

#[test]
fn a_message_that_has_an_id_and_follows_a_plan_is_one_message_and_not_two() {
    let mut talk = in_a_turn();
    talk.update(typed("plan-mode", PLAN));
    talk.heard();
    let piece = |words: &str| json!({"sessionUpdate": "agent_message_chunk", "messageId": "m-after", "content": {"type": "text", "text": words}});
    talk.update(piece("Now I will"));
    talk.update(piece(" start with the parser"));
    talk.update(piece(" and then the tests."));
    // The first piece begins a message and the pieces that follow go on in it: the plan's own row is not what they go on in, and they are not apart.
    assert_eq!(
        said_told(&talk.heard()),
        [("Now I will".to_string(), true), (" start with the parser".to_string(), false), (" and then the tests.".to_string(), false)]
    );
}

#[test]
fn a_plan_of_items_is_the_card_of_steps_as_the_older_plan_update_always_was() {
    let mut talk = in_a_turn();
    let entries = json!([
        {"content": "Read the parser", "priority": "high", "status": "completed"},
        {"content": "Split it in two", "priority": "medium", "status": "in_progress"},
        {"content": "Run the tests", "priority": "low", "status": "pending"},
    ]);
    talk.update(json!({"sessionUpdate": "plan_update", "plan": {"type": "items", "planId": "todo", "entries": entries}}));
    let told = talk.heard();
    assert_eq!(
        steps_told(&told),
        [vec![
            ("Read the parser".to_string(), chat::StepStatus::Done),
            ("Split it in two".to_string(), chat::StepStatus::Doing),
            ("Run the tests".to_string(), chat::StepStatus::Pending),
        ]],
        "{told:?}"
    );
    assert!(said_told(&told).is_empty(), "{told:?}");
    // The shapes that were read before it are read still: entries beside the kind of the update, in `plan` and in `plan_update`.
    for kind in ["plan", "plan_update"] {
        let mut talk = in_a_turn();
        talk.update(json!({"sessionUpdate": kind, "entries": [{"content": "Only step", "priority": "high", "status": "pending"}]}));
        assert_eq!(steps_told(&talk.heard()), [vec![("Only step".to_string(), chat::StepStatus::Pending)]], "{kind}");
    }
}

#[test]
fn the_checklist_that_claude_s_adapter_0_102_0_sends_as_a_plan_operation_is_the_card_of_steps_and_an_empty_one_takes_it_away() {
    // The shapes of `plans.js` of that adapter, which a client that says `plan` is sent in place of the older `plan` update: the list whole as an `items` plan
    // with the id `plan`, and `plan_removed` for `plan` where the list is empty (and, after a reset, for `plan-mode` too).
    let list = |entries: &[(&str, &str)]| {
        let entries: Vec<Value> = entries.iter().map(|(what, status)| json!({"content": what, "priority": "medium", "status": status})).collect();
        json!({"sessionUpdate": "plan_update", "plan": {"type": "items", "planId": "plan", "entries": entries}})
    };
    let mut talk = in_a_turn();
    talk.update(list(&[("Read the parser", "completed"), ("Split it in two", "in_progress"), ("Run the tests", "pending")]));
    assert_eq!(steps_told(&talk.heard()).len(), 1);
    // A shorter list comes in the same turn: the agent said it whole, so it replaces the one on screen at once. (The older `plan` update is held to the end of
    // the turn when it shrinks, `plan_hold`; a plan operation is not one of those.)
    talk.update(list(&[("Run the tests", "in_progress")]));
    assert_eq!(steps_told(&talk.heard()), [vec![("Run the tests".to_string(), chat::StepStatus::Doing)]]);
    let mut older = in_a_turn();
    older.update(json!({"sessionUpdate": "plan", "entries": [{"content": "A", "priority": "high", "status": "pending"}, {"content": "B", "priority": "high", "status": "pending"}]}));
    older.heard();
    older.update(json!({"sessionUpdate": "plan", "entries": [{"content": "B", "priority": "high", "status": "pending"}]}));
    assert!(steps_told(&older.heard()).is_empty(), "the older update is held while the turn runs, as it was");
    // An empty list is `plan_removed` for `plan`: the card of steps goes, and nothing is said.
    talk.update(json!({"sessionUpdate": "plan_removed", "planId": "plan"}));
    let told = talk.heard();
    let cleared = steps_told(&told);
    assert!(!cleared.is_empty() && cleared.iter().all(Vec::is_empty) && said_told(&told).is_empty(), "{told:?}");
    // A reset also removes `plan-mode`, which this Thread never drew: it breaks nothing and says nothing.
    talk.update(json!({"sessionUpdate": "plan_removed", "planId": "plan-mode"}));
    let told = talk.heard();
    assert!(said_told(&told).is_empty() && steps_told(&told).iter().all(Vec::is_empty), "{told:?}");
    // The list that comes after it is a new one and is drawn.
    talk.update(list(&[("Again", "pending")]));
    assert_eq!(steps_told(&talk.heard()), [vec![("Again".to_string(), chat::StepStatus::Pending)]]);
}

#[test]
fn a_plan_that_is_a_file_or_of_a_kind_that_nothing_here_knows_draws_nothing_and_breaks_nothing() {
    let mut talk = in_a_turn();
    for update in [
        json!({"sessionUpdate": "plan_update", "plan": {"type": "file", "planId": "f", "uri": "file:///tmp/plan.md"}}),
        json!({"sessionUpdate": "plan_update", "plan": {"type": "hologram", "planId": "h", "content": "words"}}),
        json!({"sessionUpdate": "plan_update", "plan": {"type": "markdown", "planId": "e", "content": ""}}),
        json!({"sessionUpdate": "plan_update", "plan": {"type": "markdown", "planId": "w", "content": " \n\n  "}}),
        json!({"sessionUpdate": "plan_update", "plan": {"type": "markdown", "planId": "n", "content": 7}}),
        json!({"sessionUpdate": "plan_update", "plan": null}),
        json!({"sessionUpdate": "plan_update"}),
    ] {
        talk.update(update.clone());
        let told = talk.heard();
        assert!(said_told(&told).is_empty() && steps_told(&told).is_empty() && todos_told(&told).is_empty(), "{update}: {told:?}");
    }
    // A plan with words and no id is the agent's words all the same: the id is how it says which plan it replaces, and it said none.
    talk.update(json!({"sessionUpdate": "plan_update", "plan": {"type": "markdown", "content": "words with no id"}}));
    assert_eq!(said_told(&talk.heard()), [("words with no id".to_string(), true)]);
}

#[test]
fn a_plan_that_is_a_document_is_no_list_of_tasks_and_the_older_shape_of_omp_is_one_still() {
    let mut talk = in_a_turn();
    // The plan has a list in it, and a heading: the Todos over the field are not made of its lines.
    talk.update(typed("plan-mode", PLAN));
    let told = talk.heard();
    assert_eq!(said_told(&told).len(), 1, "{told:?}");
    assert!(todos_told(&told).is_empty() && steps_told(&told).is_empty(), "a document is no list of tasks: {told:?}");
    // omp tells its plan as a string of markdown in the update, and that is what it was: the steps of the card, and the Todos.
    let mut talk = in_a_turn();
    talk.update(json!({"sessionUpdate": "plan_update", "plan": "1. First\n2. Second\n"}));
    let told = talk.heard();
    assert!(said_told(&told).is_empty(), "{told:?}");
    assert_eq!(todos_told(&told), [2], "{told:?}");
    assert_eq!(
        steps_told(&told),
        [vec![("First".to_string(), chat::StepStatus::Pending), ("Second".to_string(), chat::StepStatus::Pending)]],
        "{told:?}"
    );
}

#[test]
fn a_plan_that_is_longer_than_the_most_is_cut_at_the_end_of_a_line_and_the_cut_is_said() {
    let mut talk = in_a_turn();
    let long: String = (1..=4000).map(|n| format!("{n}. A step of the plan that goes on a little\n")).collect();
    talk.update(typed("plan-mode", &long));
    let told = talk.heard();
    let said = said_told(&told);
    assert!(said.first().is_some_and(|(_, fresh)| *fresh) && said.iter().skip(1).all(|(_, fresh)| !fresh), "one message, told in pieces: {}", said.len());
    let whole: String = said.iter().map(|(text, _)| text.as_str()).collect();
    assert!(whole.chars().count() < 61_000, "{} characters", whole.chars().count());
    assert!(whole.starts_with("1. A step of the plan") && whole.ends_with("more lines"), "{:?}", &whole[whole.len().saturating_sub(80)..]);
    // The cut is at the end of a line: the line before the note is a whole step.
    let before = whole.rsplit_once("\n\n\u{2026}").map(|(plan, _)| plan.to_string()).expect("the note");
    assert!(before.lines().last().is_some_and(|line| line.ends_with("goes on a little")), "{:?}", before.lines().last());
}

#[test]
fn removing_a_plan_leaves_what_the_thread_said_and_lets_the_same_words_be_told_as_a_new_plan() {
    let mut talk = in_a_turn();
    talk.update(typed("plan-mode", PLAN));
    talk.heard();
    talk.update(json!({"sessionUpdate": "plan_removed", "planId": "plan-mode"}));
    let told = talk.heard();
    assert!(said_told(&told).is_empty() && steps_told(&told).is_empty() && todos_told(&told).is_empty(), "the Thread is a record: nothing of it is taken back: {told:?}");
    talk.update(typed("plan-mode", PLAN));
    assert_eq!(said_told(&talk.heard()), [(PLAN.trim_end().to_string(), true)], "a plan that was removed and comes again is a new one");
}

#[test]
fn the_removal_of_a_plan_that_is_a_document_leaves_the_steps_of_the_agent_where_they_are() {
    let mut talk = in_a_turn();
    talk.update(json!({"sessionUpdate": "plan", "entries": [{"content": "Only step", "priority": "high", "status": "pending"}]}));
    assert_eq!(steps_told(&talk.heard()).len(), 1);
    talk.update(typed("plan-mode", PLAN));
    talk.heard();
    talk.update(json!({"sessionUpdate": "plan_removed", "planId": "plan-mode"}));
    let told = talk.heard();
    assert!(steps_told(&told).is_empty() && todos_told(&told).is_empty(), "the steps are not the document's: {told:?}");
    // The removal of a plan that is no document of the Thread is what it always was: the list of steps is cleared.
    talk.update(json!({"sessionUpdate": "plan_removed", "planId": "another"}));
    let cleared = steps_told(&talk.heard());
    assert!(!cleared.is_empty() && cleared.iter().all(Vec::is_empty), "{cleared:?}");
}

/// A checklist as an agent sends it once the plan is typed: the list whole, with the id of its plan.
fn list_of(id: &str, entries: &[(&str, &str)]) -> Value {
    let entries: Vec<Value> = entries.iter().map(|(what, status)| json!({"content": what, "priority": "medium", "status": status})).collect();
    json!({"sessionUpdate": "plan_update", "plan": {"type": "items", "planId": id, "entries": entries}})
}

/// SDK 2.12.0 (`PlanUpdate`): the `plan` of an update "replaces the whole plan with this `planId`, even if its `type` changes". A checklist that the agent sends again as a document under its
/// id is not the checklist any more, so its card of steps goes, as it does for a plan of a kind that is not read, and the document is drawn as any other. Another id is another plan.
#[test]
fn a_plan_that_comes_as_a_document_replaces_the_checklist_with_its_id() {
    let mut talk = in_a_turn();
    talk.update(list_of("plan", &[("Read the parser", "in_progress")]));
    assert_eq!(steps_told(&talk.heard()).len(), 1);
    talk.update(typed("plan-mode", PLAN));
    let told = talk.heard();
    assert!(steps_told(&told).is_empty() && said_told(&told).len() == 1, "another id is another plan, and the card of steps stays: {told:?}");
    talk.update(typed("plan", "# Instead\n\n1. Do it\n"));
    let told = talk.heard();
    let cleared = steps_told(&told);
    assert!(!cleared.is_empty() && cleared.iter().all(Vec::is_empty), "the card of steps goes: {told:?}");
    assert_eq!(said_told(&told), [("# Instead\n\n1. Do it".to_string(), true)], "{told:?}");
    // A document with no words in it replaces the list all the same: the card goes and nothing is said.
    talk.update(list_of("plan", &[("Again", "pending")]));
    assert_eq!(steps_told(&talk.heard()).len(), 1);
    talk.update(typed("plan", ""));
    let told = talk.heard();
    let cleared = steps_told(&told);
    assert!(said_told(&told).is_empty() && !cleared.is_empty() && cleared.iter().all(Vec::is_empty), "{told:?}");
}

/// SDK 2.12.0 (`PlanRemoved`): "Clients MUST ignore a removal for an unknown ID". The card of steps is the checklist of one plan: the removal of a plan that the Thread does not have under that id
/// leaves it where it is, and the removal of its own takes it away. (A list that the older `plan` update told has no id, and any removal clears it, as it did.)
#[test]
fn the_removal_of_a_plan_that_the_thread_does_not_have_leaves_the_checklist_it_has() {
    let mut talk = in_a_turn();
    talk.update(list_of("plan", &[("Read the parser", "in_progress"), ("Run the tests", "pending")]));
    assert_eq!(steps_told(&talk.heard()).len(), 1);
    for unknown in ["plan-mode", "another"] {
        talk.update(json!({"sessionUpdate": "plan_removed", "planId": unknown}));
        let told = talk.heard();
        assert!(steps_told(&told).is_empty() && said_told(&told).is_empty(), "{unknown}: the card of steps stays: {told:?}");
    }
    talk.update(json!({"sessionUpdate": "plan_removed", "planId": "plan"}));
    let cleared = steps_told(&talk.heard());
    assert!(!cleared.is_empty() && cleared.iter().all(Vec::is_empty), "the removal of its own plan takes it away: {cleared:?}");
}

// ---- the permission is the agent's, and goes as it did

#[test]
fn codex_says_its_plan_as_a_document_and_then_asks_and_the_card_is_the_question_with_its_buttons_as_before() {
    let mut talk = in_a_turn();
    talk.update(typed("01a1a231-84c7-7252-bda7-ee47382bae10-plan", CODEX_PLAN));
    talk.hears(codex_asks(0));
    let told = talk.heard();
    assert_eq!(said_told(&told), [(CODEX_PLAN.trim_end().to_string(), true)], "the plan first: {told:?}");
    let (ask, what, title, offers) = ask_of(&told);
    assert_eq!((what, title.as_str()), (chat::AskKind::Permission, "Implement this plan?"));
    assert_eq!(offers, ["Yes, implement this plan", "No, and tell Codex what to do differently"]);
    // The card still has the plan as the agent put it in its call (the window does not set it twice: it is said above).
    let shape = told.iter().rev().find_map(|event| match event { chat::Event::Ask { shape, .. } => Some(shape.clone()), _ => None }).unwrap();
    assert_eq!(shape.plan.as_deref(), Some(CODEX_PLAN.trim_end()));
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "implement_plan");
}

#[test]
fn claude_asks_first_and_publishes_the_plan_after_it_is_approved_and_both_go_as_they_came() {
    let mut talk = in_a_turn();
    talk.hears(claude_asks(70, PLAN));
    let told = talk.heard();
    let (ask, what, title, offers) = ask_of(&told);
    assert_eq!((what, title.as_str()), (chat::AskKind::Permission, "Approve Plan"));
    assert!(said_told(&told).is_empty(), "nothing is said before it is approved: {told:?}");
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "default", "{offers:?}");
    talk.heard();
    // The adapter's update, with the plan as it was approved: the document, after the answer.
    talk.update(typed("plan-mode", PLAN.trim()));
    assert_eq!(said_told(&talk.heard()), [(PLAN.trim_end().to_string(), true)]);
}

// ---- who is told

fn said_of_the_client(command: &[&str]) -> Value {
    let command: Vec<String> = command.iter().map(|word| word.to_string()).collect();
    let mut talk = Talk::new(Options { command, ..chatty() });
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize");
    talk.sent[0]["params"]["clientCapabilities"].clone()
}

#[test]
fn claude_code_and_codex_are_told_that_the_client_takes_the_plan_and_no_other_agent_is() {
    for command in [
        &["npx", "-y", "@agentclientprotocol/claude-agent-acp"][..],
        &["npx", "-y", "@agentclientprotocol/claude-agent-acp@0.99.0"][..],
        &["/opt/fake/claude-agent-acp", "--acp"][..],
        &["claude-code-acp"][..],
        &["codex-acp"][..],
        &["npx", "-y", "@zed-industries/codex-acp"][..],
        &["/opt/fake/codex-acp", "--acp"][..],
    ] {
        assert_eq!(said_of_the_client(command)["plan"], json!({}), "{command:?}");
    }
    for command in [
        &["/opt/fake/agent", "--acp"][..],
        &["cursor-agent", "acp"][..],
        &["opencode", "acp"][..],
        &["pi-acp"][..],
        &["omp", "acp"][..],
        &["dsh", "--acp"][..],
        &["gemini", "--acp"][..],
    ] {
        let said = said_of_the_client(command);
        assert!(said.get("plan").is_none(), "{command:?} is told of the plan: {said}");
        // What else is said stays said.
        assert_eq!(said["terminal"], json!(false), "{command:?}");
        assert_eq!(said["subagents"], json!({}), "{command:?}");
    }
}

#[test]
fn only_the_cards_of_claude_code_and_codex_ask_for_the_plan_as_a_document() {
    for id in crate::vendors::all() {
        let wants = id.spec().acp_quirks.wants_plan_document();
        let should = matches!(id, crate::vendors::VendorId::Claude | crate::vendors::VendorId::Codex);
        assert_eq!(wants, should, "{id:?}: another agent that is told `plan` may send what nothing here has read");
    }
}
