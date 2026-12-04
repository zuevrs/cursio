//! Keys that a person types into a Terminal pane before its agent's screen is up reach the agent, in the order they were typed (`fix213`, pack B of
//! `research32`).
//!
//! A Terminal pane that starts an agent is a login shell and a start line (`Spawn.input`) that the server types into it once the shell is at its
//! prompt (`Server::start_carrying` waits for the shell's echo to go off, up to 2.5 s). A person who types into the new pane at once (the window
//! sends each key as an `Input` frame the moment the pane is there) wrote into the pseudo-terminal BEFORE that line: the shell read the keys as a
//! line of its own and ran them (`command not found`), and the agent came up with an empty field. The Thread has its hold for this
//! (`takes_words_while_starting`, kept by `chat_ui/held.rs`) and a plain shell has one in the window (`held_input`, b510), but a pane with a start
//! line had none, and the window cannot know when the shell has read the line. The server holds the keys of a window for such a pane until the
//! line is typed AND its program has the terminal in front, and then types them, in order (`Server::early`, `window_typed`, `type_start_line`,
//! `release_early_keys`). Typed straight behind the line they were not given to the program under bash (and fish): its line editor takes whatever
//! stands in the terminal's queue while it takes the line, and keeps it for its next prompt (seen on a hosted Linux runner, bash 5.2).
//!
//! The test is real: the server opens a pseudo-terminal for the pane and types the line into a stand-in shell that is slow to start (`slow_shell`: a
//! script that does nothing for two seconds, and then is a real interactive shell with no startup files), and the line runs a stand-in agent, a
//! script that writes down each line it is given, never an agent. It runs once for each of zsh and bash that the computer has. It opens a
//! pseudo-terminal, so it needs a real pseudo-terminal, which a Mac that cannot open one in a test skips.

#[cfg(unix)]
use super::slow_shell_tests::{slow_shells, with_shell};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::{scratch, stage};

/// How long the stand-in shell takes to start, in seconds: the keys are typed while it does nothing, as a person types into a pane that has just opened.
#[cfg(unix)]
const SLOW_START: u64 = 2;

/// How many looks the test takes at what the agent was given, 50 ms apart: a count and not a stretch of the clock, so that a process that is not
/// run for seconds (a Mac mini under its load) does not run it out. About 20 seconds when nothing is slow, and only a fault takes that long.
#[cfg(unix)]
const LOOKS: u32 = 400;

#[cfg(unix)]
#[test]
fn keys_typed_before_the_agents_screen_reach_it_in_order() {
    let shells = slow_shells("early-keys", SLOW_START);
    if shells.is_empty() {
        println!("SKIPPED: this computer has neither zsh nor bash to be the shell after the wait");
        return;
    }
    // One server for every shell: a pane's number is the key of stores that the tests of the binary share, and the server counts them on.
    let server = Server::new_test_server();
    for (program, shell) in shells {
        let dir = scratch::fresh(&format!("early-keys-agent-{program}"));
        let heard = dir.join("heard");
        // The stand-in agent has a screen of its own as far as the pane goes: it says it is up, and writes down each line that is typed to it.
        let body = format!("#!/bin/sh\nprintf 'AGENT-UP\\n'\nwhile IFS= read -r line; do printf '%s\\n' \"$line\" >> '{}'; done\n", heard.display());
        let agent = stage::executable(&dir.join("agent"), body);
        stage::first_run(&agent);
        let launch = Launch { cwd: None, name: Some("early".into()), input: Some(format!("{}\r", agent.display())), parent_pane: None, idem: None, tab: false };
        let pane = with_shell(&shell, || server.launch(launch)).expect("the pane is started");
        // What a person types into the pane at once: in pieces, as the window sends keys, and a line that ends with Return across two of them.
        for piece in ["one\r", "tw", "o\r", "three\r"] {
            server.window_typed(pane, piece.as_bytes().to_vec());
            std::thread::sleep(Duration::from_millis(30));
        }
        let lines = || std::fs::read_to_string(&heard).unwrap_or_default().lines().map(str::to_string).collect::<Vec<_>>();
        for _ in 0..LOOKS {
            if lines().len() >= 3 {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let screen = server.read(pane, 0, false).unwrap_or_default();
        server.close_subtree(pane);
        assert_eq!(lines(), ["one", "two", "three"], "{program}: the agent is given what was typed before it was up, in order; its pane showed:\n{screen}");
    }
}
