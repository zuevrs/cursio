//! What the Thread draws of the reviews that Codex's default mode, `Auto review`, makes of each command. A REAL Codex adapter 2.13.0 (2026-12-08, `real_asks/codex-2.13.0-guardian.json`) said, for a
//! command it was asked to run, TWO calls: the command's own, and beside it a call of the kind `think` titled `Guardian Review` whose id begins `guardian_assessment:`, in progress for six seconds and
//! then completed with the verdict `approved`. Drawn as it was said, that is a row of a thought under EVERY command. The Thread draws none for an approved review and none while the verdict is awaited,
//! the row of the command is as it was, and a review of any other verdict is drawn as the adapter worded it. No frame of a refused review was ever seen: the tests of one change the word of the verdict in
//! the real frame, and say so. The frames are the recorded ones and no agent runs.

use super::dialect_helpers::{say, setting, state_of, thread_of};
use super::*;
use crate::vendors::{CallReview, ModeKind, Review, VendorId};
use crate::wire::AgentState;

const REAL: &str = include_str!("real_asks/codex-2.13.0-guardian.json");

/// The id of the call of the command and of the review of it, as the adapter said them.
const COMMAND: &str = "call_9c4fdeec91f84824a86a74e4";
const REVIEW: &str = "guardian_assessment:a6eacad6-46be-4e02-9d89-356ce344c1a6";

/// Where the frames of the recording stand: the command begins, its review begins and the review is decided. The title and the usage frames are between, and the command and the turn end after.
const COMMAND_BEGINS: usize = 0;
const REVIEW_BEGINS: usize = 1;
const REVIEW_ENDS: usize = 3;

fn recording() -> Value {
    serde_json::from_str(REAL).expect("a recording")
}

/// The frames that the adapter sent, in order.
fn frames() -> Vec<Value> {
    recording()["frames"].as_array().expect("its frames").iter().map(|line| line["frame"].clone()).collect()
}

/// The `update` of each frame that is one, in order.
fn updates_of(frames: &[Value]) -> Vec<Value> {
    frames.iter().filter_map(|frame| frame["params"].get("update").cloned()).collect()
}

/// The frames of the recording with the verdict of the review changed to `word`: in `rawOutput.review.status` and in the line of the text that says it (`Status: Approved`).
fn judged(word: &str) -> Vec<Value> {
    let mut frames = frames();
    let update = &mut frames[REVIEW_ENDS]["params"]["update"];
    update["rawOutput"]["review"]["status"] = json!(word);
    let text = update["content"][0]["content"]["text"].as_str().expect("the text of the review").replacen("Status: Approved", &format!("Status: {word}"), 1);
    update["content"][0]["content"]["text"] = json!(text);
    frames
}

/// What a Thread of Codex tells of these frames, heard in the recording's session after a message of the person's: the events and the Thread itself. The end of the turn carries the number of this
/// Thread's own prompt.
fn heard_by_a_thread(frames: &[Value]) -> (Talk, Vec<chat::Event>) {
    let mut talk = Talk::new(thread_of(VendorId::Codex));
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": {}, "authMethods": []}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": frames[0]["params"]["sessionId"], "configOptions": [recording()["mode_option"].clone()]}}));
    let mut told = talk.heard();
    say(&mut talk, "run it");
    for frame in frames {
        let mut frame = frame.clone();
        if frame.get("method").is_none() && frame.get("result").is_some() {
            frame["id"] = json!(last_prompt(&talk));
        }
        talk.hears(frame);
    }
    told.extend(talk.heard());
    (talk, told)
}

/// Every draw that these updates make, in order, for a Transcript whose card is `vendor`'s.
fn drawn_for(vendor: VendorId, updates: &[Value]) -> Vec<Draw> {
    let mut transcript = Transcript::default();
    transcript.quirks = Some(vendor.spec().acp_quirks);
    updates.iter().flat_map(|update| transcript.update(update)).collect()
}

/// The call that a draw is about, where it is about one.
fn call_of(draw: &Draw) -> Option<&str> {
    match draw {
        Draw::Began { id, .. } | Draw::Info { id, .. } | Draw::Ended { id, .. } | Draw::Output { id, .. } | Draw::Assigned { id, .. } | Draw::Made { id, .. } | Draw::Ink { id, .. } | Draw::Filed { id, .. } => Some(id),
        Draw::Said { .. } | Draw::Thought(_) | Draw::Plan(_) | Draw::Asked(..) => None,
    }
}

/// The draws of the call `id`, in order.
fn of_call<'a>(draws: &'a [Draw], id: &str) -> Vec<&'a Draw> {
    draws.iter().filter(|draw| call_of(draw) == Some(id)).collect()
}

/// A review as the card is asked of it: the id, the status, and what the call was given and gave back.
fn asked_of(id: &str, status: &str, input: Option<&Value>, output: Option<&Value>) -> Review {
    VendorId::Codex.spec().acp_quirks.review_of(&CallReview { id, status, input, output })
}

#[test]
fn a_command_that_was_reviewed_and_approved_is_one_row_of_the_thread_and_the_review_is_none() {
    let (talk, told) = heard_by_a_thread(&frames());
    let began: Vec<&str> = told.iter().filter_map(|event| if let chat::Event::ToolBegan { id, .. } = event { Some(id.as_str()) } else { None }).collect();
    let ended: Vec<(&str, bool)> = told.iter().filter_map(|event| if let chat::Event::ToolEnded { id, ok, .. } = event { Some((id.as_str(), *ok)) } else { None }).collect();
    assert_eq!(began, [COMMAND], "{told:?}");
    assert_eq!(ended, [(COMMAND, true)], "{told:?}");
    assert!(!format!("{told:?} {:?}", talk.told).to_lowercase().contains("guardian"), "nothing of the review is told to the window: {told:?}");
    let mut log = chat::ChatLog::default();
    for event in told.iter().cloned() {
        log.apply(event);
    }
    let rows: Vec<(&str, &str, chat::ToolState)> =
        log.items.iter().filter_map(|item| if let chat::Item::Tool(tool) = item { Some((tool.id.as_str(), tool.kind.as_str(), tool.state)) } else { None }).collect();
    assert_eq!(rows, [(COMMAND, "execute", chat::ToolState::Done)], "the command is the one row of the Thread");
    assert_eq!(state_of(&talk), Some(AgentState::Done), "the turn ended as it did");
}

#[test]
fn the_row_of_the_command_is_what_it_was_with_a_review_beside_it_and_without() {
    let all = frames();
    let without: Vec<Value> = all.iter().enumerate().filter(|(at, _)| ![REVIEW_BEGINS, REVIEW_ENDS].contains(at)).map(|(_, frame)| frame.clone()).collect();
    let with = drawn_for(VendorId::Codex, &updates_of(&all));
    let alone = drawn_for(VendorId::Codex, &updates_of(&without));
    assert_eq!(of_call(&with, COMMAND), of_call(&alone, COMMAND), "the command's rows do not change for the review");
    assert!(matches!(of_call(&with, COMMAND).as_slice(), [Draw::Began { kind, .. }, .., Draw::Ended { ok: true, .. }] if kind == "execute"), "{with:?}");
    assert!(of_call(&with, REVIEW).is_empty(), "an approved review has no row: {with:?}");
    // The same frames in the Thread of an agent that is not Codex: the id says nothing there, and the review is the row that the agent worded.
    let elsewhere = drawn_for(VendorId::Claude, &updates_of(&all));
    assert!(matches!(of_call(&elsewhere, REVIEW).as_slice(), [Draw::Began { title, kind, .. }, .., Draw::Ended { .. }] if title == "Guardian Review" && kind == "think"), "{elsewhere:?}");
}

#[test]
fn a_review_that_is_awaited_has_no_row_and_one_that_was_never_decided_has_no_end() {
    let all = frames();
    let mut transcript = Transcript::default();
    transcript.quirks = Some(VendorId::Codex.spec().acp_quirks);
    let mut drawn = Vec::new();
    for at in [COMMAND_BEGINS, REVIEW_BEGINS] {
        drawn.extend(transcript.update(&all[at]["params"]["update"]));
    }
    assert!(of_call(&drawn, REVIEW).is_empty(), "no row while the verdict is awaited: {drawn:?}");
    assert_eq!(of_call(&drawn, COMMAND).len(), 1, "the command's row has begun");
    // The turn is stopped before the review is decided: the command's row is stopped, and nothing is told of a row that was never begun.
    let stopped = transcript.cancel_all_but(&[]);
    assert!(of_call(&stopped, REVIEW).is_empty(), "{stopped:?}");
    assert!(matches!(of_call(&stopped, COMMAND).as_slice(), [Draw::Ended { ok: false, .. }]), "{stopped:?}");
}

#[test]
fn a_review_of_any_other_verdict_is_a_row_in_the_adapters_words_that_begins_when_the_verdict_is_told() {
    // Not one of these was seen: each is the real frame with the word of the verdict changed (the protocol's `denied`, `timedOut` and `aborted`, and one that no list has).
    for word in ["denied", "timedOut", "aborted", "somethingNew"] {
        let all = judged(word);
        let mut transcript = Transcript::default();
        transcript.quirks = Some(VendorId::Codex.spec().acp_quirks);
        let mut drawn = Vec::new();
        for (at, frame) in all.iter().enumerate() {
            if let Some(update) = frame["params"].get("update") {
                let told = transcript.update(update);
                if at == REVIEW_BEGINS {
                    assert!(of_call(&told, REVIEW).is_empty(), "{word}: nothing yet, the verdict is awaited: {told:?}");
                }
                if at == REVIEW_ENDS {
                    // Told at the telling that says the verdict: the beginning and the end, in that order, with the adapter's own title, kind and lines.
                    let own = of_call(&told, REVIEW);
                    assert!(
                        matches!(own.as_slice(), [Draw::Began { title, kind, .. }, Draw::Ended { ok: true, details, .. }]
                            if title == "Guardian Review" && kind == "think"
                                && details.contains(&Detail::Output(format!("Status: {word}")))
                                && details.contains(&Detail::Output("Risk: low".to_string()))),
                        "{word}: {told:?}"
                    );
                }
                drawn.extend(told);
            }
        }
        let command = drawn_for(VendorId::Codex, &updates_of(&frames()));
        assert_eq!(of_call(&drawn, COMMAND), of_call(&command, COMMAND), "{word}: the command's rows are what they were");
    }
}

#[test]
fn a_review_that_failed_or_that_says_no_verdict_is_a_row_too() {
    let words = |draws: &[Draw]| of_call(draws, REVIEW).len();
    // The call says `failed` with the verdict approved: it did not, in the end.
    let mut failed = frames();
    failed[REVIEW_ENDS]["params"]["update"]["status"] = json!("failed");
    assert_eq!(words(&drawn_for(VendorId::Codex, &updates_of(&failed))), 2, "a beginning and an end");
    // The review that ends with no verdict in what it gave back, as no real frame did.
    let mut bare = frames();
    bare[REVIEW_ENDS]["params"]["update"].as_object_mut().expect("an update").remove("rawOutput");
    assert_eq!(words(&drawn_for(VendorId::Codex, &updates_of(&bare))), 2, "a review that was decided and says not how is shown, not hidden");
    // A review that begins with no word of how it stands is not one that is awaited: its row is told at once.
    let mut unsaid = frames();
    unsaid[REVIEW_BEGINS]["params"]["update"].as_object_mut().expect("an update").remove("rawInput");
    let drawn = drawn_for(VendorId::Codex, &updates_of(&unsaid[..=REVIEW_BEGINS]));
    assert!(matches!(of_call(&drawn, REVIEW).as_slice(), [Draw::Began { .. }]), "{drawn:?}");
}

#[test]
fn the_card_says_what_a_review_is_from_its_id_its_status_and_the_word_of_the_verdict() {
    let beginning = &frames()[REVIEW_BEGINS]["params"]["update"];
    let ending = &frames()[REVIEW_ENDS]["params"]["update"];
    let (given, gave) = (&beginning["rawInput"], &ending["rawOutput"]);
    assert_eq!(given["review"]["status"], "inProgress", "the word of the real frame");
    assert_eq!(gave["review"]["status"], "approved", "the word of the real frame");
    assert_eq!(asked_of(COMMAND, "in_progress", None, None), Review::NotOne, "the command's call is no review");
    assert_eq!(asked_of("guardian_assessment", "completed", None, Some(gave)), Review::NotOne, "the id is the start and the id of the review after it");
    assert_eq!(asked_of(REVIEW, "in_progress", Some(given), None), Review::Awaiting);
    assert_eq!(asked_of(REVIEW, "completed", Some(given), Some(gave)), Review::Approved, "what it gave back is read before what it was given");
    assert_eq!(asked_of(REVIEW, "in_progress", Some(given), Some(gave)), Review::Approved);
    for word in ["in_progress", "In progress", "inprogress", "INPROGRESS"] {
        assert_eq!(asked_of(REVIEW, "in_progress", Some(&json!({"review": {"status": word}})), None), Review::Awaiting, "{word}");
    }
    assert_eq!(asked_of(REVIEW, "completed", Some(&json!({"review": {"status": "Approved"}})), None), Review::Approved, "the case of the word does not matter");
    for (status, gave) in [("completed", json!({"review": {"status": "denied"}})), ("completed", json!({"review": {}})), ("completed", json!({})), ("failed", gave.clone())] {
        assert_eq!(asked_of(REVIEW, status, Some(given), Some(&gave)), Review::NotApproved, "{status} {gave}");
    }
    assert_eq!(asked_of(REVIEW, "completed", Some(given), None), Review::NotApproved, "over, and no verdict said");
    assert_eq!(asked_of(REVIEW, "in_progress", None, None), Review::NotApproved, "no word of how it stands");
    assert_eq!(asked_of(REVIEW, "in_progress", Some(&json!("a string")), None), Review::NotApproved);
    // No other card has reviews of this kind.
    for vendor in VendorId::ALL {
        if vendor != VendorId::Codex {
            assert_eq!(vendor.spec().acp_quirks.review_of(&CallReview { id: REVIEW, status: "completed", input: Some(given), output: Some(gave) }), Review::NotOne, "{vendor:?}");
        }
    }
}

#[test]
fn the_default_mode_of_codex_is_still_auto_review_in_the_words_the_adapter_said_it() {
    let (_, told) = heard_by_a_thread(&frames());
    let items = settings_told(&told);
    let mode = setting(&items, "mode");
    assert_eq!((mode.current.as_str(), mode.current_name()), ("agent", "Auto review"), "the mode that a Thread begins in");
    let auto = mode.choices.iter().find(|choice| choice.value == "agent").expect("the choice");
    assert_eq!((auto.name.as_str(), auto.note.as_str()), ("Auto review", "Only ask for actions detected as potentially unsafe"));
    assert_eq!(VendorId::Codex.spec().mode_look.mode_kind("agent"), Some(ModeKind::Auto), "the mode that has the judge draws as the judge's");
}
