//! The code that a Windows program ends with is 32 bits wide, and an agent that is written in JavaScript says it as the unsigned number that it is: a crash
//! (0xC0000005, an access violation) is 3221225477 there and -1073741819 for a program of Rust. A row says how a command ended with either, and the
//! terminal that this program keeps for an agent (`terminal/create`) tells the agent the unsigned one, which is what the protocol's `exitCode` is (a `uint32`).

use super::*;
#[cfg(windows)]
use super::client_terminal::Run;

/// What a command that an agent says ended with `raw` is told to have ended with.
fn code_of(raw: Value) -> Option<i32> {
    dialect::shown_of(&[], Some(&raw), None, "failed").exit
}

#[test]
fn the_code_of_a_program_that_crashed_is_read_whether_the_agent_says_it_signed_or_not() {
    for said in [json!(-1_073_741_819), json!(3_221_225_477_u64), json!(3_221_225_477.0)] {
        for raw in [json!({"exitCode": said}), json!({"exit_code": said}), json!({"returnCode": said}), json!({"metadata": {"exit": said}})] {
            assert_eq!(code_of(raw.clone()), Some(-1_073_741_819), "{raw}");
        }
    }
    // The 32 bits of a program that ended with -1, and the first of those that are signed negative.
    assert_eq!(code_of(json!({"exitCode": 4_294_967_295_u64})), Some(-1));
    assert_eq!(code_of(json!({"exitCode": 2_147_483_648_u64})), Some(i32::MIN));
    // What 32 bits do not hold is no code.
    for odd in [json!(4_294_967_296_u64), json!(-2_147_483_649_i64), json!(1e12), json!(u64::MAX)] {
        assert_eq!(code_of(json!({"exitCode": odd})), None, "{odd}");
    }
}

#[test]
fn a_crash_that_the_terminal_of_a_command_ends_with_is_told_with_its_code() {
    let mut transcript = Transcript::default();
    transcript.update(&json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "cargo test", "kind": "execute", "status": "in_progress"}));
    let done = json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "failed",
        "_meta": {"terminal_output_delta": "boom\n", "terminal_exit": {"exit_code": 3_221_225_477_u64}}});
    let ended: Vec<Vec<Detail>> = transcript
        .update(&done)
        .into_iter()
        .filter_map(|draw| match draw {
            Draw::Ended { details, .. } => Some(details),
            _ => None,
        })
        .collect();
    assert_eq!(ended, [vec![Detail::Output("boom".to_string()), Detail::Exit(-1_073_741_819)]]);
}

/// A crash is how a command of the client's terminal ends where a program is missing a library or reads what is not its own, and Rust hands the code of
/// it over as a negative number: it is told to the agent as the 32 bits that it is, and never as nothing (`null` is what a signal says, and Windows has none).
#[cfg(windows)]
#[test]
fn a_command_of_the_clients_terminal_that_a_crash_ended_is_told_with_its_code_and_not_with_none() {
    let mut run = Run::new();
    let made = run.call("terminal/create", json!({"command": "cmd", "args": ["/c", "exit 3221225477"]}));
    let terminal = made["result"]["terminalId"].as_str().unwrap_or_else(|| panic!("no terminal was made: {made}")).to_string();
    let ended = run.call("terminal/wait_for_exit", json!({"terminalId": terminal}));
    assert_eq!(ended["result"], json!({"exitCode": 3_221_225_477_u64, "signal": null}), "{ended}");
    let said = run.call("terminal/output", json!({"terminalId": terminal}));
    assert_eq!(said["result"]["exitStatus"], json!({"exitCode": 3_221_225_477_u64, "signal": null}), "{said}");
    // One that ended well, and one that ended with a small code, are told as they were.
    for (script, code) in [("exit 0", 0), ("exit 3", 3)] {
        let made = run.call("terminal/create", json!({"command": "cmd", "args": ["/c", script]}));
        let terminal = made["result"]["terminalId"].as_str().unwrap_or_else(|| panic!("no terminal was made: {made}")).to_string();
        let ended = run.call("terminal/wait_for_exit", json!({"terminalId": terminal}));
        assert_eq!(ended["result"], json!({"exitCode": code, "signal": null}), "{script}: {ended}");
    }
}
