//! omp's second mode of its own protocol, `omp --mode rpc-ui` (fix187, backlog b772). In `--mode rpc` omp has no `ask` tool; in `rpc-ui` it
//! sends the question as an `extension_ui_request` of the method `ask` once it was told `set_ask_dialog`. Every place that read the words
//! `--mode rpc` to know that a line is omp's own protocol took `--mode rpc-ui` for another agent's flag, so a Thread that was started in it was
//! taken for an ACP agent. These tests say what a start line is, in every spelling, in the places that ask (t1); the rest of the pack's tests
//! are in the files beside this one.

use crate::acp::omp_rpc::{fallback_omp_acp_command, resolve_omp_rpc_command, resumed_command};
use crate::sessions::Product;

fn line(words: &str) -> Vec<String> {
    words.split_whitespace().map(str::to_string).collect()
}

/// Every spelling of omp's protocol that a start line can have, and the line that `resolve` makes of it (the mode in two words).
const SPELLINGS: [(&str, &str); 4] = [
    ("omp --mode rpc", "omp --mode rpc"),
    ("omp --mode=rpc", "omp --mode rpc"),
    ("omp --mode rpc-ui", "omp --mode rpc-ui"),
    ("omp --mode=rpc-ui", "omp --mode rpc-ui"),
];

/// Lines that begin with the letters of a mode and are none of them, and modes of omp that are not the protocol.
const NOT_THE_PROTOCOL: [&str; 8] = [
    "omp --mode rpcx",
    "omp --mode=rpcx",
    "omp --mode rpc-uix",
    "omp --mode=rpc-ui2",
    "omp --mode rpc_ui",
    "omp --mode RPC-UI",
    "omp --mode json",
    "omp --mode=text",
];

#[test]
fn every_spelling_of_the_two_modes_is_omps_protocol_and_is_written_with_two_words() {
    for (spelling, made) in SPELLINGS {
        assert_eq!(resolve_omp_rpc_command(&line(spelling), false), Some(line(made)), "{spelling}");
        // The flag that the window puts on a Thread of omp says the same and adds no second mode.
        assert_eq!(resolve_omp_rpc_command(&line(spelling), true), Some(line(made)), "{spelling} with --omp-rpc");
        // Behind other words, and with the program given by its path.
        let (with_flags, expected) = (spelling.replace("omp ", "/opt/bin/omp --no-tools ") + " --model x", made.replace("omp ", "/opt/bin/omp --no-tools ") + " --model x");
        assert_eq!(resolve_omp_rpc_command(&line(&with_flags), false), Some(line(&expected)), "{with_flags}");
    }
}

#[test]
fn omp_by_itself_and_the_old_acp_line_still_become_the_plain_mode() {
    // What `default_acp_command` is, and what the window writes for a Thread of omp: the config's default stays `--mode rpc` (t2 chooses at the start).
    assert_eq!(resolve_omp_rpc_command(&line("omp"), false), Some(line("omp --mode rpc")));
    assert_eq!(resolve_omp_rpc_command(&line("omp acp"), false), Some(line("omp --mode rpc")));
    assert_eq!(resolve_omp_rpc_command(&line("omp --model x"), false), Some(line("omp --mode rpc --model x")));
    assert_eq!(resolve_omp_rpc_command(&line("omp config"), false), None);
}

#[test]
fn omp_by_the_name_of_its_file_is_taken_over_as_omp_by_the_bare_name_is() {
    // `omp.exe` and `omp.cmd` are what bun and npm make of omp on Windows, and a person may write the name in capitals: the card of the agent knows the program by
    // these names (`vendors::by_binary`), so the start does too, and a Thread of `omp.exe` is not left to speak ACP to a program that begins its own screen.
    for program in ["omp.exe", "OMP.EXE", "omp.cmd", "Omp.Bat", "/opt/bin/omp.exe", "/opt/bin/OMP"] {
        assert_eq!(resolve_omp_rpc_command(&line(program), false), Some(line(&format!("{program} --mode rpc"))), "{program}");
        assert_eq!(resolve_omp_rpc_command(&line(&format!("{program} acp")), false), Some(line(&format!("{program} --mode rpc"))), "{program} acp");
        assert_eq!(resolve_omp_rpc_command(&line(&format!("{program} config")), false), None, "{program} config is no agent");
    }
    // A program that only has the letters in its name is another program.
    for other in ["omp2.exe", "gomp.exe", "omp-tool.cmd", "omp.exe.bak", "omp.py"] {
        assert_eq!(resolve_omp_rpc_command(&line(other), false), None, "{other}");
    }
}

#[test]
fn a_line_that_only_begins_with_the_letters_of_a_mode_is_not_omps_protocol() {
    for spelling in NOT_THE_PROTOCOL {
        assert_eq!(resolve_omp_rpc_command(&line(spelling), false), None, "{spelling}: a mode that is not the protocol is not taken over");
        assert_eq!(fallback_omp_acp_command(&line(spelling)), None, "{spelling}: there is no mode word to put `acp` in the place of");
        assert_eq!(resumed_command(&line(spelling), "abc"), line(spelling), "{spelling}: no --resume goes into a line that is not the protocol");
    }
}

#[test]
fn the_fallback_to_omp_acp_replaces_the_words_of_either_mode() {
    assert_eq!(fallback_omp_acp_command(&line("omp --mode rpc")), Some(line("omp acp")));
    assert_eq!(fallback_omp_acp_command(&line("omp --mode=rpc")), Some(line("omp acp")));
    assert_eq!(fallback_omp_acp_command(&line("omp --mode rpc-ui --no-tools")), Some(line("omp acp --no-tools")));
    assert_eq!(fallback_omp_acp_command(&line("/opt/bin/omp --mode=rpc-ui --model x")), Some(line("/opt/bin/omp acp --model x")));
    assert_eq!(fallback_omp_acp_command(&line("omp acp")), None, "a line that has no mode is not changed");
}

#[test]
fn a_session_is_resumed_right_after_the_mode_words_of_either_mode() {
    assert_eq!(resumed_command(&line("omp --mode rpc --no-tools"), "abc"), line("omp --mode rpc --resume abc --no-tools"));
    assert_eq!(resumed_command(&line("omp --mode=rpc --no-tools"), "abc"), line("omp --mode=rpc --resume abc --no-tools"));
    assert_eq!(resumed_command(&line("omp --mode rpc-ui --no-tools"), "abc"), line("omp --mode rpc-ui --resume abc --no-tools"));
    assert_eq!(resumed_command(&line("omp --mode=rpc-ui --no-tools"), "abc"), line("omp --mode=rpc-ui --resume abc --no-tools"));
    // A line that names a session already is left as it is, in either mode.
    assert_eq!(resumed_command(&line("omp --mode rpc-ui --resume other"), "abc"), line("omp --mode rpc-ui --resume other"));
}

#[test]
fn the_screen_of_omp_is_never_given_a_mode_of_the_protocol_among_the_flags_that_are_carried_over() {
    for (spelling, _) in SPELLINGS {
        assert!(Product::Omp.preserve_native_args(&line(spelling)).is_empty(), "{spelling}: the screen would start in a mode that has no screen");
        assert_eq!(Product::Omp.preserve_native_args(&line(&format!("{spelling} --model x"))), line("--model x"), "{spelling} --model x");
    }
    // Every other mode is the person's own word and goes over; and another agent's `--mode rpc-ui` is its own flag.
    for spelling in NOT_THE_PROTOCOL {
        assert_eq!(Product::Omp.preserve_native_args(&line(spelling)), line(spelling).split_off(1), "{spelling}");
    }
    assert_eq!(Product::Claude.preserve_native_args(&line("claude --mode rpc-ui")), line("--mode rpc-ui"));
}
