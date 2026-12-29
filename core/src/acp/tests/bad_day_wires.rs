//! The bad days that no real run has recorded, said to a Thread through the engine by a stand-in that sends the error the way the agents send theirs, card by card. The owed lists held a
//! cell for each of them for one reason: no program had been run on the flash route to say it. What the Thread does with the words does not need a program, only the frame, and
//! there are three shapes of frame in the table, each row saying which:
//!  - `recorded`: the refusal that a program really sent when it was signed out (`real_signed_out/*.json`, 2026-12-08 and 2026-12-09), put where the end of a turn goes, which is where a
//!    program that is signed out in the middle of a turn would say it;
//!  - `shape`: a sentence or a body that a provider says (`chat_states/error_shapes/*.tsv`, the files that the table of the Thread's words is pinned with), under the one code and in the
//!    two places that agents put their words (the message of the error, and `data.details` under the protocol's own `Internal error`);
//!  - `printed`: what a launcher prints when its helper is not there, and the code it ends with.
//!
//! A row of the first two holds three things: the turn ends once and as a failure, the Thread tells it as the cause it is (the line, and the one thing to do where it is a sign-in or a
//! model that is gone), and it is NOT sent again by itself though the switch that sends a failed turn again is on (a sign-in, a cap and a model that is gone are the same answer a
//! second time, and each try is one more request on the person's account). A row of the third is read through the log that the window reads (`ended_from_log`, `stopped_line`).
//! What the real agents say on these days stays owed where it was never recorded (`owed_runs.tsv`); what is proved here is the Thread's side. No agent runs.
//!
//! Hermes Agent is not in the first table on purpose: its adapter does not answer a failed turn with an error alone. It says the failure as the text of its answer and ends the turn well (its own
//! failure copy, `agent/turn_failure_copy.py`): the two tests at the end of this file say that to the Thread, the card reading it (`failure_in_answer`); the words are another client's reading of
//! Hermes, and what Hermes says on a real day is owed (`owed_runs.tsv`). The bare `Internal error` that follows an answer is read by `hermes_signed_out.rs`.

use super::dialect_helpers::{say, thread_of};
use super::*;
use crate::testkit::small::log_of;
use crate::thread_states::ended::{Why, ended_details_in, ended_from_log, ended_line, stopped_line};
use crate::thread_states::{Action, Plain, plain_error, words};
use crate::vendors::VendorId;
use std::time::Duration;

/// What the person says, and the one time the agent is sent it.
const MESSAGE: &str = "fix the build";

/// The files of what providers say, one for each provider (`chat_states/error_shapes/`).
const SHAPES: [(&str, &str); 9] = [
    ("anthropic", include_str!("../../../../src/chat_states/error_shapes/anthropic.tsv")),
    ("openai", include_str!("../../../../src/chat_states/error_shapes/openai.tsv")),
    ("google", include_str!("../../../../src/chat_states/error_shapes/google.tsv")),
    ("xai", include_str!("../../../../src/chat_states/error_shapes/xai.tsv")),
    ("zai", include_str!("../../../../src/chat_states/error_shapes/zai.tsv")),
    ("moonshot", include_str!("../../../../src/chat_states/error_shapes/moonshot.tsv")),
    ("openrouter", include_str!("../../../../src/chat_states/error_shapes/openrouter.tsv")),
    ("local_router", include_str!("../../../../src/chat_states/error_shapes/local_router.tsv")),
    ("codex", include_str!("../../../../src/chat_states/error_shapes/codex.tsv")),
];

/// The providers that an agent which takes the models of several of them may have its model from.
const ANY: &[&str] = &["anthropic", "openai", "google", "xai", "zai", "moonshot", "openrouter", "local_router"];

/// The rows of `cause` in the files of `topics`: the file each is from, and what was said (`<NL>` is a line break).
fn said_as(cause: &str, topics: &[&str]) -> Vec<(&'static str, String)> {
    let mut rows = Vec::new();
    for (topic, text) in SHAPES {
        if !topics.contains(&topic) {
            continue;
        }
        for line in text.lines().map(|line| line.trim_end_matches('\r')).filter(|line| !line.starts_with('#')) {
            if let Some((name, said)) = line.split_once('\t')
                && name == cause
            {
                rows.push((topic, said.replace("<NL>", "\n")));
            }
        }
    }
    rows
}

/// The two places that agents put the words of a failure: the message of the error itself, and, under the protocol's own `Internal error`, `data.details`.
fn wrapped(said: &str) -> [Value; 2] {
    [json!({"code": -32603, "message": said}), json!({"code": -32603, "message": "Internal error", "data": {"details": said}})]
}

// ---- the three causes of the turn, and what the Thread tells of each

/// What the Thread tells of a failed turn.
#[derive(Clone, Copy, Debug)]
enum Tells {
    /// The agent wants signing in: the line, and the sign-in as the one thing to do.
    SignedOut,
    /// The account is at the end of what its plan allows.
    PlanLimit,
    /// The model that was asked for is not to be had: the line, and the agent's own menu of models as the one thing to do.
    NoModel,
}

impl Tells {
    fn is(self, plain: &Plain) -> bool {
        match self {
            Tells::SignedOut => plain.line == words::NOT_SIGNED_IN && plain.action == Some(Action::SignIn),
            Tells::PlanLimit => plain.line.starts_with(words::PLAN_LIMIT),
            Tells::NoModel => plain.line == words::MODEL_NOT_AVAILABLE && plain.action == Some(Action::SwitchModel),
        }
    }
}

/// One cell of the owed lists whose words are a provider's: the agent, the day, what the Thread must tell, and the rows of `chat_states/error_shapes/` that stand in for what the agent says.
struct Cell {
    vendor: VendorId,
    day: &'static str,
    tells: Tells,
    cause: &'static str,
    topics: &'static [&'static str],
}

const CELLS: [Cell; 11] = [
    // Codex's own sentences for a refresh token that is used up, revoked or expired (from its source; no capture) and its 401.
    Cell { vendor: VendorId::Codex, day: "signed_out_mid_turn", tells: Tells::SignedOut, cause: "signed_out", topics: &["codex"] },
    Cell { vendor: VendorId::Pi, day: "signed_out_mid_turn", tells: Tells::SignedOut, cause: "signed_out", topics: ANY },
    Cell { vendor: VendorId::OpenCode, day: "signed_out_mid_turn", tells: Tells::SignedOut, cause: "signed_out", topics: ANY },
    Cell { vendor: VendorId::Droid, day: "signed_out_mid_turn", tells: Tells::SignedOut, cause: "signed_out", topics: ANY },
    Cell { vendor: VendorId::Devin, day: "signed_out_mid_turn", tells: Tells::SignedOut, cause: "signed_out", topics: ANY },
    Cell { vendor: VendorId::Droid, day: "usage_cap", tells: Tells::PlanLimit, cause: "plan_limit", topics: ANY },
    Cell { vendor: VendorId::Devin, day: "usage_cap", tells: Tells::PlanLimit, cause: "plan_limit", topics: ANY },
    Cell { vendor: VendorId::Cursor, day: "model_gone", tells: Tells::NoModel, cause: "no_model", topics: ANY },
    Cell { vendor: VendorId::Dsh, day: "model_gone", tells: Tells::NoModel, cause: "no_model", topics: ANY },
    Cell { vendor: VendorId::Droid, day: "model_gone", tells: Tells::NoModel, cause: "no_model", topics: ANY },
    Cell { vendor: VendorId::Devin, day: "model_gone", tells: Tells::NoModel, cause: "no_model", topics: ANY },
];

// ---- the Thread, and the day

/// A Thread of `vendor` that is up and has been told `MESSAGE`, with the switch that sends a failed turn again by itself ON: a failure that the engine reads as one that may pass is then
/// sent a second time, which a row that is wrongly read shows as.
fn at_work(vendor: VendorId) -> Talk {
    let mut talk = Talk::new(thread_of(vendor));
    talk.engine.tries_again_by(|| true, None);
    talk.up();
    talk.heard();
    say(&mut talk, MESSAGE);
    talk.heard();
    talk
}

/// The agent fails the turn with `error`, and what the Thread was told from then to three minutes later, the clock going in steps of five seconds (every wait of the tries, 8, 16 and 32
/// seconds, lies inside it).
fn fails_with(talk: &mut Talk, error: &Value) -> Vec<chat::Event> {
    let id = last_prompt(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": error}));
    for _ in 0..36 {
        talk.later(Duration::from_secs(5));
        talk.ev(Ev::Tick);
    }
    talk.heard()
}

/// The one end that a turn had, and its words.
fn the_end(told: &[chat::Event]) -> (chat::How, String) {
    let ends: Vec<(chat::How, String)> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::Done { how, words, .. } => Some((*how, words.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(ends.len(), 1, "the turn had one end: {told:?}");
    ends[0].clone()
}

/// The tries that a window was told of: none where the turn is not sent again.
fn tries_told(told: &[chat::Event]) -> Vec<(u32, u32, Option<u64>)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Retrying { attempt, of, left } => Some((*attempt, *of, *left)),
            _ => None,
        })
        .collect()
}

/// What must hold after any failed turn that is not to be tried again: it ended once, as a failure, with the Thread still there, and the agent was sent the message once.
fn ended_for_good(name: &str, talk: &Talk, told: &[chat::Event]) -> String {
    let (how, said) = the_end(told);
    assert_eq!(how, chat::How::Failed, "{name}: {told:?}");
    assert!(tries_told(told).is_empty(), "{name}: the window was told of a try: {told:?}");
    assert_eq!(prompts_sent(talk), [MESSAGE], "{name}: the message went once and no more");
    assert_eq!(talk.exit, None, "{name}: the Thread stays, so that what is mended can be tried at once");
    said
}

#[test]
fn a_bad_day_that_a_provider_says_in_the_middle_of_a_turn_ends_it_once_as_the_cause_it_is_and_is_not_sent_again() {
    let mut rows = 0;
    for cell in &CELLS {
        let said = said_as(cell.cause, cell.topics);
        assert!(!said.is_empty(), "{:?} {}: the table has rows of `{}` for it", cell.vendor, cell.day, cell.cause);
        for (topic, said) in said {
            for error in wrapped(&said) {
                let name = format!("{:?} {} (shape {topic}) {error}", cell.vendor, cell.day);
                let mut talk = at_work(cell.vendor);
                let told = fails_with(&mut talk, &error);
                let words = ended_for_good(&name, &talk, &told);
                let plain = plain_error(&words);
                assert!(cell.tells.is(&plain), "{name}: told as {plain:?}, from the words {words:?}");
                rows += 1;
            }
        }
    }
    assert!(rows >= 60, "the table is read: {rows} rows");
}

/// The same stand-in with a failure that may pass: the turn IS sent again, so that the rows above are not green for want of a way to see a second try.
#[test]
fn the_stand_in_sees_a_turn_that_is_sent_again_when_the_failure_may_pass() {
    let busy = said_as("busy", &["anthropic"]);
    assert!(!busy.is_empty(), "the table has rows of `busy`");
    for (topic, said) in busy {
        let name = format!("busy (shape {topic}) {said}");
        let mut talk = at_work(VendorId::Droid);
        let told = fails_with(&mut talk, &wrapped(&said)[0]);
        assert!(!tries_told(&told).is_empty(), "{name}: the window was told of no try: {told:?}");
        assert_eq!(prompts_sent(&talk), [MESSAGE, MESSAGE], "{name}: the message went again after the wait");
    }
}

// ---- the refusals that real programs sent

/// The refusals that the programs sent to `session/new` when they were signed out (`real_signed_out/`): the error as it stood on the wire.
const RECORDED: [(VendorId, &str); 6] = [
    (VendorId::Gemini, include_str!("real_signed_out/gemini-0.72.1.json")),
    (VendorId::Grok, include_str!("real_signed_out/grok-1.0.106.json")),
    (VendorId::Droid, include_str!("real_signed_out/droid-1.25.0.json")),
    (VendorId::Antigravity, include_str!("real_signed_out/antigravity-1.5.14.json")),
    (VendorId::Codex, include_str!("real_signed_out/codex-adapter-2.13.0.json")),
    (VendorId::Pi, include_str!("real_signed_out/pi-acp-0.0.35.json")),
];

/// The first error that the program in `recording` sent.
fn refusal_in(recording: &str) -> Value {
    let file: Value = serde_json::from_str(recording).expect("a recording");
    file["frames"]
        .as_array()
        .expect("its frames")
        .iter()
        .filter(|line| line["from"] == "agent")
        .find_map(|line| line["frame"].get("error").cloned())
        .expect("the error that the program sent")
}

#[test]
fn the_refusal_that_a_signed_out_program_really_sent_is_told_as_a_sign_in_when_it_comes_in_the_middle_of_a_turn() {
    for (vendor, recording) in RECORDED {
        let error = refusal_in(recording);
        let name = format!("{vendor:?} (recorded) {error}");
        let mut talk = at_work(vendor);
        let told = fails_with(&mut talk, &error);
        let words = ended_for_good(&name, &talk, &told);
        let plain = plain_error(&words);
        assert!(Tells::SignedOut.is(&plain), "{name}: told as {plain:?}, from the words {words:?}");
    }
}

// ---- a program that could not start for want of what it runs on

/// What a program that ended at its start is told as.
#[derive(Clone, Copy, Debug)]
enum Stopped {
    /// A launcher found no Node.js.
    NoNode,
    /// A launcher found no Bun.
    NoBun,
    /// Nothing in its words says what is missing: the band says that it stopped, with its code, and what it printed is behind `Details`.
    Honest,
}

/// One program that ended at its start: the agent, what it printed, the code it ended with, and what the Thread must tell.
struct Stop {
    vendor: VendorId,
    printed: &'static [&'static str],
    code: i32,
    tells: Stopped,
}

const STOPS: [Stop; 7] = [
    // The words of the `env` of a Mac for a launcher that asks for a program that is not there, and of a shell of GNU (the ones that `says_no_node` is pinned with).
    Stop { vendor: VendorId::Gemini, printed: &["env: node: No such file or directory"], code: 127, tells: Stopped::NoNode },
    Stop { vendor: VendorId::Grok, printed: &["/usr/bin/env: \u{2018}node\u{2019}: No such file or directory"], code: 127, tells: Stopped::NoNode },
    Stop { vendor: VendorId::Dsh, printed: &["sh: 1: node: not found"], code: 127, tells: Stopped::NoNode },
    Stop { vendor: VendorId::Omp, printed: &["env: bun: No such file or directory"], code: 127, tells: Stopped::NoBun },
    // Hermes Agent with its own Python gone from under it: the shell's words for a program whose interpreter is not there, and the traceback of an interpreter that has lost a module.
    Stop {
        vendor: VendorId::Hermes,
        printed: &["zsh: /Users/user/.local/bin/hermes: bad interpreter: /Users/user/.hermes/hermes-agent/venv/bin/python3: no such file or directory"],
        code: 126,
        tells: Stopped::Honest,
    },
    Stop {
        vendor: VendorId::Hermes,
        printed: &[
            "Traceback (most recent call last):",
            "  File \"/Users/user/.hermes/hermes-agent/venv/bin/hermes\", line 5, in <module>",
            "ModuleNotFoundError: No module named 'acp'",
        ],
        code: 1,
        tells: Stopped::Honest,
    },
    // pi's adapter when the `pi` that it runs is not on the computer: no recording of its words exists, so this is the shape that Node.js gives a program that it could not spawn, and the
    // band must not say that Node.js is what is missing, for it is not.
    Stop { vendor: VendorId::Pi, printed: &["Error: spawn pi ENOENT"], code: 1, tells: Stopped::Honest },
];

#[test]
fn a_program_that_ended_at_its_start_for_want_of_its_helper_is_told_by_what_the_engine_kept_of_its_words() {
    for stop in &STOPS {
        let who = stop.vendor.spec().display_name;
        let name = format!("{who} (exit {}) {:?}", stop.code, stop.printed);
        let mut talk = Talk::new(thread_of(stop.vendor));
        talk.ev(Ev::Start);
        for line in stop.printed {
            talk.ev(Ev::Log((*line).to_string()));
        }
        talk.ev(Ev::Gone(Some(stop.code)));
        let log = log_of(talk.heard());
        // No command: whether the program is on the computer that runs this test is no part of what is read here.
        let ended = ended_from_log(&log, None);
        assert_eq!((ended.code, ended.why), (Some(stop.code), Why::Stopped), "{name}: it ran and is gone");
        let details = ended_details_in(&log);
        assert!(details.iter().any(|line| line == stop.printed[0]), "{name}: what it printed first is behind Details: {details:?}");
        let line = stopped_line(who, &ended, &details);
        match stop.tells {
            Stopped::NoNode => assert_eq!(line, crate::welcome::plan::node_words(&[who]), "{name}"),
            Stopped::NoBun => assert_eq!(line, crate::welcome::plan::bun_words(who), "{name}"),
            Stopped::Honest => assert_eq!(line, ended_line(who, ended.code, Why::Stopped), "{name}: the band says what is known and no more"),
        }
    }
}

// ---- Hermes Agent: the failure that it says as its answer

/// The agent streams `said` as its answer and then answers the prompt with `end` (the fields of a JSON-RPC answer: `result` or `error`); what the Thread was told from then to three minutes later.
fn answers_then(talk: &mut Talk, said: &str, end: Value) -> Vec<chat::Event> {
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": said}}));
    let id = last_prompt(talk);
    let mut frame = json!({"jsonrpc": "2.0", "id": id});
    frame.as_object_mut().expect("an object").extend(end.as_object().expect("an object").clone());
    talk.hears(frame);
    for _ in 0..36 {
        talk.later(Duration::from_secs(5));
        talk.ev(Ev::Tick);
    }
    talk.heard()
}

#[test]
fn the_sentences_of_the_failure_copy_of_hermes_end_the_turn_once_as_a_failure_and_are_not_sent_again() {
    let notices = [
        "Your request was not processed. Send it again if you still want me to carry it out.",
        "This turn did not complete. Some actions may already have run; verify their effects before resending.",
        "An automated delivery was interrupted and was not run again. Some actions may already have run; verify their effects.",
    ];
    let well = json!({"result": {"stopReason": "end_turn"}});
    for notice in notices {
        for said in [notice.to_string(), format!("I began on the build.\n\n{notice}")] {
            let name = format!("Hermes (shape of its failure copy) {said:?}");
            let mut talk = at_work(VendorId::Hermes);
            let told = answers_then(&mut talk, &said, well.clone());
            let words = ended_for_good(&name, &talk, &told);
            assert!(words.contains(notice), "{name}: the failure says the sentence: {words:?}");
        }
    }
}

#[test]
fn an_answer_of_hermes_that_only_mentions_its_failure_copy_ends_the_turn_well() {
    let mut talk = at_work(VendorId::Hermes);
    let said = "The message says: Your request was not processed. That is the text I put in the log.";
    let told = answers_then(&mut talk, said, json!({"result": {"stopReason": "end_turn"}}));
    let (how, _) = the_end(&told);
    assert_eq!(how, chat::How::Fine, "{told:?}");
}
