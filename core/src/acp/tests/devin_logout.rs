//! Devin's `/logout` in a Thread, as a real run of 2026-12-12 said it on the wire: the agent sends `_cognition.ai/agent_stopped` with the cause `shutdown`, then says `Logged out. Use /login to
//! authenticate again.`, and the turn ends `end_turn`. That is no failure, so nothing of the Thread's own said that the agent was signed out or how to sign in again; the Thread says it once when the
//! turn ends, and the message after it goes to the agent as every message does. What the next message does on a real day was not run, so a stand-in sends what the agent says to a prompt when it
//! is signed out (the recording of 2026-12-08: the code of "authentication is required" and `Please log in to use Devin.`). No agent runs here.

use super::dialect_helpers::{ends_turn, say, thread_of};
use super::*;
use crate::thread_states::{Action, plain_error, words};
use crate::vendors::VendorId;

/// What the agent says after the notice.
const LOGGED_OUT: &str = "Logged out. Use /login to authenticate again.";

/// The notice that Devin sends when it stops, with the cause (`complete`, `cancelled`, `shutdown`, `auth_required`, `error`).
fn stopped(cause: &str) -> Value {
    json!({"jsonrpc": "2.0", "method": "_cognition.ai/agent_stopped", "params": {"cause": cause, "sessionId": "s1"}})
}

/// A Thread of `vendor` whose first turn began with `first`, with what it was told so far taken.
fn begun(vendor: VendorId, first: &str) -> Talk {
    let mut talk = Talk::new(Options { prompt: Some(first.into()), ..thread_of(vendor) });
    talk.up();
    talk.heard();
    talk
}

/// What the Thread was told: its messages, its notes with whether each is a bad one, and how its turns ended.
#[derive(Default)]
struct Heard {
    messages: Vec<String>,
    notes: Vec<(String, bool)>,
    ends: Vec<(chat::How, String)>,
}

fn heard(talk: &mut Talk) -> Heard {
    let mut heard = Heard::default();
    for event in talk.heard() {
        match event {
            chat::Event::Said { text, .. } => heard.messages.push(text),
            chat::Event::Note { text, bad } => heard.notes.push((text, bad)),
            chat::Event::Done { how, words, .. } => heard.ends.push((how, words)),
            _ => {}
        }
    }
    heard
}

impl Heard {
    /// The notes that say the agent is signed out: they name the card's own line to sign in with.
    fn sign_in_notes(&self, vendor: VendorId) -> Vec<&(String, bool)> {
        self.notes.iter().filter(|(text, _)| text.contains(vendor.spec().sign_in)).collect()
    }
}

/// The turn that began with `first`, in which the agent said the notice of `cause` (none where it said no notice) and `LOGGED_OUT` after it, and ended it well.
fn after(vendor: VendorId, first: &str, cause: Option<&str>) -> (Heard, Talk) {
    let mut talk = begun(vendor, first);
    if let Some(cause) = cause {
        talk.hears(stopped(cause));
    }
    talk.update(said(LOGGED_OUT));
    ends_turn(&mut talk, "end_turn");
    (heard(&mut talk), talk)
}

#[test]
fn a_thread_that_ran_devins_logout_says_that_the_agent_is_signed_out_and_the_line_that_signs_in_again() {
    let (told, _) = after(VendorId::Devin, "/logout", Some("shutdown"));
    assert_eq!(told.messages.concat(), LOGGED_OUT, "the agent's words are shown as they came");
    let ours = told.sign_in_notes(VendorId::Devin);
    assert_eq!(ours.len(), 1, "one line, once: {:?}", told.notes);
    let (line, bad) = ours[0];
    assert!(line.contains(VendorId::Devin.spec().display_name), "{line}");
    assert!(!bad, "the person asked for it: it is not a failure: {line}");
    assert_eq!(told.ends.iter().map(|(how, _)| *how).collect::<Vec<_>>(), [chat::How::Fine], "the turn ended well, as the agent said");
}

#[test]
fn nothing_is_said_where_the_turn_was_not_the_logout_or_the_agent_did_not_stop_for_a_shutdown() {
    // Where the turn is not the command, whatever the notice says.
    for first in ["hello", "please /logout", "/logout-all", "/status"] {
        let (told, _) = after(VendorId::Devin, first, Some("shutdown"));
        assert!(told.sign_in_notes(VendorId::Devin).is_empty(), "{first}: {:?}", told.notes);
    }
    // Where the agent stopped for another cause, or did not stop.
    for cause in [Some("complete"), Some("cancelled"), Some("auth_required"), Some("error"), Some(""), None] {
        let (told, _) = after(VendorId::Devin, "/logout", cause);
        assert!(told.sign_in_notes(VendorId::Devin).is_empty(), "{cause:?}: {:?}", told.notes);
    }
    // The same wire in the Thread of an agent that is not Devin.
    for vendor in [VendorId::Claude, VendorId::Gemini, VendorId::Grok] {
        let (told, _) = after(vendor, "/logout", Some("shutdown"));
        assert!(told.sign_in_notes(vendor).is_empty(), "{vendor:?}: {:?}", told.notes);
    }
}

#[test]
fn a_shutdown_that_comes_when_no_turn_is_open_says_nothing_and_does_not_wait_for_the_next_turn() {
    let (told, mut talk) = after(VendorId::Devin, "/logout", None);
    assert!(told.sign_in_notes(VendorId::Devin).is_empty(), "no notice, no line: {:?}", told.notes);
    // The agent going away after the turn ended is the end of its program, not the sign-out of the person.
    talk.hears(stopped("shutdown"));
    say(&mut talk, "hello");
    talk.update(said("Hi."));
    ends_turn(&mut talk, "end_turn");
    let later = heard(&mut talk);
    assert!(later.sign_in_notes(VendorId::Devin).is_empty(), "{:?}", later.notes);
}

#[test]
fn the_message_after_the_logout_goes_to_the_agent_and_a_signed_out_agent_that_fails_it_is_told_as_a_sign_in() {
    let (_, mut talk) = after(VendorId::Devin, "/logout", Some("shutdown"));
    say(&mut talk, "fix the build");
    let id = last_prompt(&talk);
    assert_eq!(prompts_sent(&talk), ["/logout", "fix the build"], "the message is sent, and not held back or dropped");
    // What a signed-out Devin answers to a prompt (the recording of 2026-12-08).
    let error = json!({"code": -32000, "message": "Please log in to use Devin. Use `/login` to authenticate again."});
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": error}));
    for _ in 0..36 {
        talk.later(std::time::Duration::from_secs(5));
        talk.ev(Ev::Tick);
    }
    let told = heard(&mut talk);
    assert_eq!(told.ends.len(), 1, "the turn had one end: {:?}", told.ends);
    assert_eq!(told.ends[0].0, chat::How::Failed, "{:?}", told.ends);
    let plain = plain_error(&told.ends[0].1);
    assert!(plain.line == words::NOT_SIGNED_IN && plain.action == Some(Action::SignIn), "told as {plain:?}, from the words {:?}", told.ends[0].1);
    assert_eq!(prompts_sent(&talk), ["/logout", "fix the build"], "and it was not sent again by itself");
}
