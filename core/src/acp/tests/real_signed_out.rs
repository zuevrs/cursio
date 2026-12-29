//! What the Thread does with an agent that is signed out, from the frames that twelve real programs sent on 2026-12-08, 2026-12-09 and 2026-12-11 (`real_signed_out/*.json`). Each program was started in an empty home with
//! nothing that signs it in, and asked over ACP by a bare client: `initialize`, `session/new` and, where that was answered, one first message. A file holds what the client asked and what the
//! program sent, in order, and says what was scrubbed or left out; nothing else is changed. What is read off the frames is the Thread's side and never a look:
//!  - the seven that refuse `session/new` (Gemini CLI, Grok, Droid, Antigravity, the adapters of Codex and of pi, Hermes Agent): the card that asks to sign in, with its question, the ways in the
//!    agent's own names, what each of them does (`Shape::ways`) and the agent's own words under it, and where a way goes to the terminal what choosing it runs;
//!  - the five that answer `session/new` and refuse the first message (Devin on two versions, the adapter of Claude Code, omp, OpenCode): a Thread that opens ready and asks nobody anything, and a first
//!    message that ends as `not signed in` and carries the action that signs in; for OpenCode, whose refusal is the allowance of its free model used up (and not a sign-in), as a refusal of its provider in the
//!    agent's own sentence with the two ways out of one (another model, another agent).
//!
//! The probe was a bare client. It did not say what a Thread says (that it takes a sign-in at a terminal), so what a program lists only for such a client is not in these files: the card
//! in a window had one way more for Antigravity (five) and for Codex (three) than the four and two that are listed here. The pairing code in Droid's words is masked in the recording. Devin's older
//! refusal, of `session/new` itself, stays pinned in `devin_signed_out.rs`; Hermes Agent's refusal is pinned there too, in `hermes_never_set_up.rs`, from the same words. No agent runs.

use super::dialect_helpers::{ready, say, thread_of};
use super::*;
use crate::thread_states::{Action, plain_error, plain_error_for, words};
use crate::vendors::VendorId;

const GEMINI: &str = include_str!("real_signed_out/gemini-0.72.1.json");
const GROK: &str = include_str!("real_signed_out/grok-1.0.106.json");
const DROID: &str = include_str!("real_signed_out/droid-1.25.0.json");
const ANTIGRAVITY: &str = include_str!("real_signed_out/antigravity-1.5.14.json");
const CODEX: &str = include_str!("real_signed_out/codex-adapter-2.13.0.json");
const PI: &str = include_str!("real_signed_out/pi-acp-0.0.35.json");
const HERMES: &str = include_str!("real_signed_out/hermes-0.23.2.json");
const DEVIN_OLDER: &str = include_str!("real_signed_out/devin-3000.14.30821.json");
const DEVIN_NEWER: &str = include_str!("real_signed_out/devin-3000.16.16.json");
const CLAUDE: &str = include_str!("real_signed_out/claude-adapter-0.115.1.json");
const OMP: &str = include_str!("real_signed_out/omp-19.4.9.json");
const OPENCODE: &str = include_str!("real_signed_out/opencode-2.4.5.json");

/// Every recording, with the card of the agent it is of.
const ALL: [(&str, VendorId); 12] = [
    (GEMINI, VendorId::Gemini),
    (GROK, VendorId::Grok),
    (DROID, VendorId::Droid),
    (ANTIGRAVITY, VendorId::Antigravity),
    (CODEX, VendorId::Codex),
    (PI, VendorId::Pi),
    (HERMES, VendorId::Hermes),
    (DEVIN_OLDER, VendorId::Devin),
    (DEVIN_NEWER, VendorId::Devin),
    (CLAUDE, VendorId::Claude),
    (OMP, VendorId::Omp),
    (OPENCODE, VendorId::OpenCode),
];

/// One recording: the frames in order, each with whether the program sent it (the others are what the probe asked).
struct Real {
    vendor: VendorId,
    version: String,
    frames: Vec<(bool, Value)>,
}

impl Real {
    fn of(vendor: VendorId, text: &str) -> Real {
        let file: Value = serde_json::from_str(text).expect("a recording");
        let frames = file["frames"].as_array().expect("its frames").iter().map(|line| (line["from"] == "agent", line["frame"].clone())).collect();
        Real { vendor, version: file["version"].as_str().expect("the version that the file says").to_string(), frames }
    }

    /// The place of the first request that the probe made with `method`.
    fn asked_at(&self, method: &str) -> Option<usize> {
        self.frames.iter().position(|(agent, frame)| !agent && frame["method"] == method)
    }

    /// The method of the request that the probe numbered `id`.
    fn method_of(&self, id: &Value) -> Option<&str> {
        self.frames.iter().find(|(agent, frame)| !agent && frame["id"] == *id).and_then(|(_, frame)| frame["method"].as_str())
    }

    /// The version that the program itself gave in its answer to `initialize`.
    fn said_version(&self) -> String {
        let answer = &self.frames.iter().find(|(agent, frame)| *agent && frame["id"] == 1).expect("its answer to initialize").1["result"];
        answer["agentInfo"]["version"].as_str().or_else(|| answer["_meta"]["agentVersion"].as_str()).expect("a version in its answer").to_string()
    }
}

/// A frame as the Thread hears it: an answer carries the number that this Thread's own request of that method had, which is not always the probe's.
fn hear(talk: &mut Talk, real: &Real, frame: &Value) {
    let mut frame = frame.clone();
    if frame.get("method").is_none()
        && let Some(method) = real.method_of(&frame["id"])
        && let Some(own) = talk.sent.iter().rev().find(|sent| sent["method"] == method).map(|sent| sent["id"].clone())
    {
        frame["id"] = own;
    }
    talk.hears(frame);
}

/// What the card that asks to sign in says.
struct Card {
    title: String,
    offers: Vec<String>,
    ways: Vec<String>,
    said: Vec<String>,
}

fn card_of(told: &[chat::Event]) -> Card {
    told.iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Ask { what: chat::AskKind::Question, title, offers, details, shape, .. } if shape.sign_in => Some(Card {
                title: title.clone(),
                offers: offers.clone(),
                ways: shape.ways.clone(),
                said: details.iter().filter_map(|detail| if let chat::Detail::Output(said) = detail { Some(said.clone()) } else { None }).collect(),
            }),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the card that asks to sign in, in {told:?}"))
}

/// A Thread of the agent that has heard what the program sent, from its answer to `initialize` to its refusal of `session/new`, and what the window was told.
fn refused(real: &Real) -> (Talk, Vec<chat::Event>) {
    let mut talk = Talk::new(thread_of(real.vendor));
    talk.ev(Ev::Start);
    for (agent, frame) in &real.frames {
        if *agent {
            hear(&mut talk, real, frame);
        }
    }
    let told = talk.heard();
    (talk, told)
}

/// A Thread of the agent that was given its session, the person's first message (the probe's words) and what the program said to it: what the window was told when the session was
/// there, and what it was told from the message to the end.
fn first_message(real: &Real) -> (Talk, Vec<chat::Event>, Vec<chat::Event>) {
    let mut talk = Talk::new(thread_of(real.vendor));
    // A failure that says a sign-in is wanted is not asked for again by the Thread; the harness is told so, as the other tests of failed turns are.
    talk.engine.tries_again_by(|| false, None);
    talk.ev(Ev::Start);
    let message_at = real.asked_at("session/prompt").expect("the probe's first message");
    for (agent, frame) in &real.frames[..message_at] {
        if *agent {
            hear(&mut talk, real, frame);
        }
    }
    let opened = talk.heard();
    let first = real.frames[message_at].1["params"]["prompt"][0]["text"].as_str().expect("its words").to_string();
    say(&mut talk, &first);
    for (agent, frame) in &real.frames[message_at..] {
        if *agent {
            hear(&mut talk, real, frame);
        }
    }
    let ended = talk.heard();
    (talk, opened, ended)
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

#[test]
fn each_recording_is_of_the_version_it_says_and_carries_nothing_of_the_run_that_made_it() {
    for (text, vendor) in ALL {
        let real = Real::of(vendor, text);
        assert_eq!(real.said_version(), real.version, "{vendor:?}: the file says the version that the program gave");
        for left_in in ["192.168.", "/tmp/", "/private/", "/home/", "signedout"] {
            assert!(!text.contains(left_in), "{vendor:?} {}: {left_in}", real.version);
        }
        // The one home folder that may be named is the stand-in the files were scrubbed to, never the account of the one who recorded them.
        for (at, _) in text.match_indices("/Users/") {
            assert!(text[at + "/Users/".len()..].starts_with("user/"), "{vendor:?} {}: a home folder that was not scrubbed", real.version);
        }
    }
}

#[test]
fn a_signed_out_gemini_cli_asks_to_sign_in_by_the_four_ways_it_lists_the_first_at_the_terminal_and_says_the_words_it_said() {
    let (mut talk, told) = refused(&Real::of(VendorId::Gemini, GEMINI));
    assert_eq!(talk.exit, None, "a person is there and Gemini lists ways: the Thread asks and does not end");
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "nothing is sent until the person chooses");
    let card = card_of(&told);
    assert_eq!(card.title, "Gemini CLI is not signed in");
    assert_eq!(card.offers, ["Log in with Google", "Gemini API key", "Vertex AI", "AI API Gateway"]);
    assert_eq!(card.ways, [chat::WAY_AT_TERMINAL, chat::WAY_AUTHENTICATE, chat::WAY_AUTHENTICATE, chat::WAY_AUTHENTICATE]);
    // Not the protocol's `Authentication required`: the real program worded the refusal as what it lacks, under the same code, and the Thread reads the code.
    assert_eq!(card.said, ["Gemini API key is missing or not configured."]);
    // The first way is the card's own line at the terminal, and the agent is never asked to authenticate for it.
    let (ask, ..) = ask_of(&told);
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!((talk.logins.len(), talk.login_programs[0].as_deref()), (1, Some("gemini")));
    assert!(!talk.sent_methods().iter().any(|method| method == "authenticate"), "{:?}", talk.sent_methods());
}

#[test]
fn a_signed_out_grok_asks_to_sign_in_by_its_one_way_at_the_terminal_with_the_data_of_the_refusal_in_its_words() {
    let (mut talk, told) = refused(&Real::of(VendorId::Grok, GROK));
    assert_eq!(talk.exit, None);
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "the progress notices that Grok sends before it refuses are not a reason to ask again");
    let card = card_of(&told);
    assert_eq!(card.title, "Grok Build is not signed in");
    assert_eq!(card.offers, ["Grok"]);
    assert_eq!(card.ways, [chat::WAY_AT_TERMINAL]);
    // The code and the message are the protocol's own; what Grok adds in `data` (a sentence of its own) goes behind them in brackets.
    assert_eq!(card.said, ["Authentication required (no auth method id provided)"]);
    let (ask, ..) = ask_of(&told);
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!((talk.logins.clone(), talk.login_programs.clone()), (vec![(vec!["login".to_string()], Vec::new())], vec![Some("grok".to_string())]));
    assert!(!talk.sent_methods().iter().any(|method| method == "authenticate"), "{:?}", talk.sent_methods());
}

#[test]
fn a_signed_out_droid_asks_to_sign_in_by_the_two_ways_the_agent_drives_and_the_pairing_code_is_in_its_words() {
    let (mut talk, told) = refused(&Real::of(VendorId::Droid, DROID));
    assert_eq!(talk.exit, None);
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    let card = card_of(&told);
    assert_eq!(card.title, "Droid is not signed in");
    assert_eq!(card.offers, ["Login", "Factory API Key"]);
    assert!(card.ways.is_empty(), "no way of Droid's goes to the terminal: {:?}", card.ways);
    // The code that the person is to match in the browser stands in the sentence of the refusal, and nowhere else in the frame.
    assert_eq!(card.said.len(), 1, "{:?}", card.said);
    assert!(card.said[0].starts_with("Authentication required: "), "{:?}", card.said);
    assert!(card.said[0].contains("Your code: "), "{:?}", card.said);
    // The first way is the agent's to drive: it is asked to authenticate by the id of the way.
    let (ask, ..) = ask_of(&told);
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    let sent = talk.sent.last().expect("a request");
    assert_eq!((&sent["method"], &sent["params"]["methodId"]), (&json!("authenticate"), &json!("device-pairing")));
}

#[test]
fn a_signed_out_antigravity_asks_to_sign_in_by_the_four_ways_it_lists_the_first_at_the_terminal() {
    let (mut talk, told) = refused(&Real::of(VendorId::Antigravity, ANTIGRAVITY));
    assert_eq!(talk.exit, None);
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    let card = card_of(&told);
    assert_eq!(card.title, "Antigravity is not signed in");
    assert_eq!(card.offers, ["Log in with Google", "Log in with Gemini Enterprise", "Gemini API key", "Gemini Enterprise Agent Platform"]);
    assert_eq!(card.ways, [chat::WAY_AT_TERMINAL, chat::WAY_AUTHENTICATE, chat::WAY_AUTHENTICATE, chat::WAY_AUTHENTICATE]);
    assert_eq!(card.said, ["Authentication required"]);
    let (ask, ..) = ask_of(&told);
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!((talk.logins.len(), talk.login_programs[0].as_deref()), (1, Some("agy")));
    assert!(!talk.sent_methods().iter().any(|method| method == "authenticate"), "{:?}", talk.sent_methods());
}

#[test]
fn a_signed_out_codex_adapter_asks_to_sign_in_by_its_key_or_by_chatgpt_and_both_are_the_agents_to_drive() {
    let (mut talk, told) = refused(&Real::of(VendorId::Codex, CODEX));
    assert_eq!(talk.exit, None);
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    let card = card_of(&told);
    assert_eq!(card.title, "Codex is not signed in");
    assert_eq!(card.offers, ["API Key", "ChatGPT"]);
    assert!(card.ways.is_empty(), "no way of Codex's goes to the terminal: {:?}", card.ways);
    assert_eq!(card.said, ["Authentication required"]);
    let (ask, ..) = ask_of(&told);
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let sent = talk.sent.last().expect("a request");
    assert_eq!((&sent["method"], &sent["params"]["methodId"]), (&json!("authenticate"), &json!("chat-gpt")));
}

#[test]
fn a_signed_out_pi_adapter_asks_to_sign_in_by_its_one_terminal_way_said_as_a_sign_in_in_a_terminal() {
    let (mut talk, told) = refused(&Real::of(VendorId::Pi, PI));
    assert_eq!(talk.exit, None);
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    let card = card_of(&told);
    assert_eq!(card.title, "pi is not signed in");
    // The agent calls the way a command (`Launch pi in the terminal`); the person is offered what they do. The refusal lists the same way again in `data`, and the card has it once.
    assert_eq!(card.offers, ["Sign in in a terminal"]);
    assert!(card.ways.is_empty(), "a way that the agent names as its own terminal line is not one of the card's: {:?}", card.ways);
    assert_eq!(card.said, ["Authentication required: Configure an API key or log in with an OAuth provider."]);
    let (ask, ..) = ask_of(&told);
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!((talk.logins.clone(), talk.login_programs.clone()), (vec![(vec!["--terminal-login".to_string()], Vec::new())], vec![None]));
    assert!(!talk.sent_methods().iter().any(|method| method == "authenticate"), "{:?}", talk.sent_methods());
}

#[test]
fn a_hermes_agent_that_was_never_set_up_asks_to_run_its_setup_from_the_frames_it_really_sent() {
    let (mut talk, told) = refused(&Real::of(VendorId::Hermes, HERMES));
    assert_eq!(talk.exit, None, "a person is there and Hermes lists a way: the Thread asks and does not end");
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "the session is not asked for again");
    let card = card_of(&told);
    assert_eq!(card.title, "Hermes Agent is not signed in");
    assert_eq!(card.offers, ["Configure Hermes provider"]);
    assert!(card.ways.is_empty(), "{:?}", card.ways);
    // An internal error with a code of its own, read as a want of sign-in by the ways that came with it (`hermes_never_set_up.rs`).
    assert_eq!(card.said, ["Internal error (storage_unavailable)"]);
    let (ask, ..) = ask_of(&told);
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!((talk.logins.clone(), talk.login_programs.clone()), (vec![(vec!["--setup".to_string()], Vec::new())], vec![None]));
}

#[test]
fn a_signed_out_devin_opens_ready_and_asks_nobody_and_its_first_message_ends_as_not_signed_in_with_the_action_that_signs_in() {
    for text in [DEVIN_OLDER, DEVIN_NEWER] {
        let real = Real::of(VendorId::Devin, text);
        let version = real.version.clone();
        let (talk, opened, ended) = first_message(&real);
        // The session was answered, with its five modes and no model, so the Thread is ready and nothing asks to sign in.
        assert!(ready(&opened), "{version}: {opened:?}");
        assert!(!opened.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "{version}: nobody is asked before a message: {opened:?}");
        // The first message is the one that is refused, and the turn ends as a want of sign-in, in the agent's own words, whatever it sent before them.
        let (how, said) = the_end(&ended);
        assert_eq!(how, chat::How::Failed, "{version}: {said}");
        assert_eq!(said, "Devin is not signed in: Please log in to use Devin. Use `/login` to authenticate again.", "{version}");
        let plain = plain_error(&said);
        assert_eq!((plain.line.as_str(), plain.action.clone()), (words::NOT_SIGNED_IN, Some(Action::SignIn)), "{version}: {plain:?}");
        assert_eq!(talk.exit, None, "{version}: the Thread stays, for a person to sign in");
    }
}

#[test]
fn a_signed_out_claude_adapter_opens_ready_and_its_first_message_ends_as_not_signed_in_with_the_action_that_signs_in() {
    let real = Real::of(VendorId::Claude, CLAUDE);
    let (talk, opened, ended) = first_message(&real);
    // The adapter listed no way to sign in to a client that did not say it takes one at a terminal, and answered the session: the Thread is ready and asks nobody.
    assert!(ready(&opened), "{opened:?}");
    assert!(!opened.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "{opened:?}");
    let (how, said) = the_end(&ended);
    assert_eq!(how, chat::How::Failed, "{said}");
    assert_eq!(said, "Claude Code is not signed in: Authentication required");
    let plain = plain_error(&said);
    assert_eq!((plain.line.as_str(), plain.action.clone()), (words::NOT_SIGNED_IN, Some(Action::SignIn)), "{plain:?}");
    assert_eq!(talk.exit, None);
}

#[test]
fn a_signed_out_omp_opens_ready_and_its_first_message_ends_as_not_signed_in_with_the_action_that_signs_in() {
    let real = Real::of(VendorId::Omp, OMP);
    let (talk, opened, ended) = first_message(&real);
    // omp listed one way in (the credentials already under its folder) and answered the session with its two modes and no model: the Thread is ready and asks nobody.
    assert!(ready(&opened), "{opened:?}");
    assert!(!opened.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "nobody is asked before a message: {opened:?}");
    // The first message is refused as an internal error whose details say that no model is chosen, and the turn ends as a want of sign-in in the one plain line of omp's card, not in omp's own words.
    let (how, said) = the_end(&ended);
    assert_eq!(how, chat::How::Failed, "{said}");
    assert_eq!(said, "omp is not signed in: start omp in a pane and use /login, or set the provider's key");
    assert!(!said.contains("Internal error") && !said.contains("No model selected"), "{said}");
    let plain = plain_error(&said);
    assert_eq!((plain.line.as_str(), plain.action.clone()), (words::NOT_SIGNED_IN, Some(Action::SignIn)), "{plain:?}");
    assert_eq!(talk.exit, None, "the Thread stays, for a person to sign in");
}

/// The time that the window's reading of a failure is asked at: a refusal of a provider has no time in it.
const NOW: i64 = 1_760_000_000;

/// The words that OpenCode 2.4.5 gave in the error that refused the first message, and what the Thread ends the turn with: its sentence as it stands, in the name of the agent whose provider refused it.
const OPENCODE_SENTENCE: &str = "Free usage limit reached. Connect a provider or subscribe to OpenCode Go to keep going, or switch models.";

#[test]
fn a_signed_out_opencode_opens_ready_and_its_first_message_ends_as_the_refusal_of_its_provider_in_the_agents_own_sentence_with_the_ways_out_of_a_refusal() {
    let real = Real::of(VendorId::OpenCode, OPENCODE);
    let (talk, opened, ended) = first_message(&real);
    // The session was answered (the free model `big-pickle` and two modes), so the Thread is ready and nobody is asked: the one way in that it lists, `opencode auth login`, is not put before a message.
    assert!(ready(&opened), "{opened:?}");
    assert!(!opened.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "nobody is asked before a message: {opened:?}");
    // The first message is refused with -32603 and `Internal error: Free usage limit reached. ...`, `errorName` `provider.free-limit`, status 429. That is the allowance of the free model used up, and no want of a
    // sign-in: the turn ends as the refusal of the agent's provider with the sentence that the agent said, and not as the words of the code, nor as a plan that a person with no plan is told to check.
    let (how, said) = the_end(&ended);
    assert_eq!(how, chat::How::Failed, "{said}");
    assert_eq!(said, format!("it failed: OpenCode's provider refused it: {OPENCODE_SENTENCE}"));
    assert!(!said.contains("Internal error"), "the name of the code is no part of what a person reads: {said}");
    // The window reads it as such a refusal: the agent's whole sentence is the line, with nothing behind `more`, and the ways out are another model and the agent that is ready.
    let plain = plain_error_for(&said, None, Some(VendorId::Codex), NOW);
    assert_eq!(plain.line, format!("OpenCode's provider refused it: {}", OPENCODE_SENTENCE.trim_end_matches('.')));
    assert_eq!((plain.action.clone(), plain.also.clone()), (Some(Action::SwitchModel), Some(Action::ContinueWith(VendorId::Codex))), "{plain:?}");
    assert!(plain.details.is_empty(), "{plain:?}");
    assert!(!plain.line.contains("Plan limit"), "{}", plain.line);
    assert_eq!(talk.exit, None, "the Thread stays, for a person to choose a way out");
}

#[test]
fn only_the_refusal_that_opencode_names_by_the_field_of_its_error_is_told_as_one_of_its_provider_and_every_other_failure_is_read_as_it_always_was() {
    let card = VendorId::OpenCode.spec().acp_quirks;
    let said = format!("Internal error: {OPENCODE_SENTENCE}");
    let free = json!({"service": "session", "errorName": "provider.free-limit", "status": 429, "retryAfterMs": 15_535_000});
    // The name of the code that stands in front of the sentence is left out, and the sentence is not changed; where it has no such name, it is whole.
    assert_eq!(card.provider_refusal(&free, &said).as_deref(), Some(OPENCODE_SENTENCE));
    assert_eq!(card.provider_refusal(&free, OPENCODE_SENTENCE).as_deref(), Some(OPENCODE_SENTENCE));
    // What the agent adds behind the sentence (`Failure::said`) stays with it.
    assert_eq!(card.provider_refusal(&free, &format!("{said} (try later)")).as_deref(), Some(format!("{OPENCODE_SENTENCE} (try later)").as_str()));
    // No other name of an error was seen, no field at all is none, and a refusal that has no words is no sentence to give.
    assert_eq!(card.provider_refusal(&json!({"errorName": "provider.other"}), &said), None);
    assert_eq!(card.provider_refusal(&json!({"status": 429}), &said), None);
    assert_eq!(card.provider_refusal(&json!({"errorName": 7}), &said), None);
    assert_eq!(card.provider_refusal(&free, "Internal error:"), None);
    assert_eq!(card.provider_refusal(&free, "  "), None);
    // The card of no other agent knows such a failure, whatever its data says.
    for id in VendorId::ALL.into_iter().filter(|id| *id != VendorId::OpenCode) {
        assert_eq!(id.spec().acp_quirks.provider_refusal(&free, &said), None, "{id:?}");
    }
}
