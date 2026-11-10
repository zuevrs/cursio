//! A held adapter that does not work (`build226`, `acp/warm.rs`): what the Thread that took it says, and what the window does next. A Thread must say what a cold start
//! would have said, in the words of the Thread's own states (`chat_states`: loading, failed and empty, each with its way to the agent's own screen), and never a word
//! about the holding; and the agent is left cold for a while (`code::cools`), so that the next switch starts as it always did (`workspace::warm_watch_tests` reads
//! each ending of a holder the way the window does).
//!
//! Each case runs one stand-in twice, cold and taken from a holder, through a real engine (`drive`: the engine is given every line and every end of the agent as
//! `cli::run` gives them), and what the engine did, line by line, must be the same list. The stand-ins are shells in a folder of the test's own; none is a real agent.

use super::drive::{Drive, drive, script};
use super::warm::{ANSWER, adapter, hold, keeps, options_for, scratch};
use super::*;
use crate::acp::warm::code;

/// The Thread's options for the agent `command`, going back to the session `sess-1`.
fn resuming(command: Vec<String>) -> Options {
    Options { resume: Some("sess-1".to_string()), ..options_for(command) }
}

/// What the Thread said that has the words `what` in it.
fn says(said: &[String], what: &str) -> bool {
    said.iter().any(|line| line.contains(what))
}

/// An agent that has no such session: it answers `initialize`, and answers a request for a session with an error that carries the request's own number.
const REFUSES_THE_SESSION: &str = r#"IFS= read -r first || exit 1
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":true}}}'
while IFS= read -r line; do
  case "$line" in
    *'"method":"session/load"'*)
      id=$(printf '%s' "$line" | sed 's/.*"id":\([0-9]*\).*/\1/')
      printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32002,"message":"Resource not found: sess-1"}}\n' "$id" ;;
  esac
done
"#;

/// An adapter that has been taken and that answers the request for a session with an error is not a failure of the holding: the Thread has the error as a cold start has
/// it (the agent has no such session, which is what the Thread's own states are for), and the holder says that a Thread took it and that the load failed, so that the
/// window leaves the agent cold for a while.
#[test]
fn a_taken_adapter_that_cannot_load_the_session_says_so_as_a_cold_start_does_and_leaves_the_agent_cold() {
    let command = script("refuses", REFUSES_THE_SESSION);
    let cold = drive(resuming(command.clone()), Drive::default());
    let holder = hold(options_for(command.clone()));
    holder.ready().expect("the adapter answered");
    let taken = drive(resuming(command.clone()), Drive { socket: Some(&holder.socket), ..Drive::default() });
    assert_eq!(taken, cold, "the Thread says the same whether the adapter was held or started for it");
    assert!(says(&cold, "to the agent: {\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"session/load\""), "the Thread asked for the session: {cold:?}");
    assert!(says(&cold, "Resource not found: sess-1"), "the agent's own error is what the Thread tells: {cold:?}");
    assert_eq!(holder.ended_with(), code::LOAD_FAILED, "the holder was taken and the session did not load");
    assert!(code::cools(code::LOAD_FAILED), "the next switch starts the agent cold");
    let _ = std::fs::remove_file(&command[1]);
}

/// An agent that answers `initialize` and dies when the Thread says its next word.
const DIES_AT_THE_NEXT_WORD: &str = r#"IFS= read -r first || exit 1
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{}}}'
IFS= read -r second
exit 3
"#;

/// An adapter that dies in the first second after it was taken ends the Thread as it ends one that was started cold: the same end, with the code the adapter had. The holder
/// says that it died at once, and the agent is left cold.
#[test]
fn a_taken_adapter_that_dies_in_its_first_second_ends_the_thread_as_a_cold_one_does_and_leaves_the_agent_cold() {
    let command = script("dies", DIES_AT_THE_NEXT_WORD);
    let cold = drive(options_for(command.clone()), Drive::default());
    let holder = hold(options_for(command.clone()));
    holder.ready().expect("the adapter answered");
    let taken = drive(options_for(command.clone()), Drive { socket: Some(&holder.socket), ..Drive::default() });
    assert_eq!(taken, cold, "the Thread ends the same way whether the adapter was held or started for it");
    assert!(says(&cold, "Gone") || says(&cold, "Exit") || says(&cold, "Ended"), "the end of the agent reaches the Thread: {cold:?}");
    assert_eq!(holder.ended_with(), code::DIED_AT_ONCE);
    assert!(code::cools(code::DIED_AT_ONCE), "the next switch starts the agent cold");
    let _ = std::fs::remove_file(&command[1]);
}

/// What an adapter that speaks another version of the protocol answers to `initialize`.
const ANOTHER_VERSION: &str = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":2,"agentCapabilities":{}}}"#;

/// An adapter that says another protocol version than Cursio speaks is never held: the holder ends without a socket (`NO_START`), and the Thread starts the agent as
/// it always did, so what it tells is the cold start's own sentence about the version.
#[test]
fn an_adapter_that_says_another_protocol_version_is_never_held_and_the_thread_tells_what_a_cold_start_tells() {
    assert_ne!(ANOTHER_VERSION, ANSWER);
    let log = scratch("version", "log");
    let command = adapter("0", ANOTHER_VERSION, &log, &keeps(&log));
    let cold = drive(options_for(command.clone()), Drive::default());
    let holder = hold(options_for(command.clone()));
    assert!(holder.ready().is_none(), "the holder ended without ever being offered");
    let socket = holder.socket.clone();
    assert_eq!(holder.ended_with(), code::NO_START);
    assert!(!socket.exists());
    let offered = drive(options_for(command), Drive { socket: Some(&socket), ..Drive::default() });
    assert_eq!(offered, cold, "a Thread that was told of a holder that never was starts cold, and says what that says");
    assert!(says(&cold, "speaks version 2 of the Agent Client Protocol; Cursio speaks 1"), "{cold:?}");
    assert!(code::cools(code::NO_START), "and the agent is left cold for a while");
    let _ = std::fs::remove_file(&log);
}
