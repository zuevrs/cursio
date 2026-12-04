//! What the line under `Starting` says once the agent has been silent (`silent_words`) for an agent that a launcher starts (b107): the launcher
//! is named once, before the door, because what it runs is fetched first and the silence may only be the download. The words of an agent's
//! card still win, and a program on the disk has no such clause. `silent_words` is a plain function of the agent's name and the pane's
//! command, so no window is opened; the clock and the drawing of the line are `window_tests/silent_start.rs`'s.

use super::*;

/// The command that a pane keeps for a Thread of `who` run by `program`, as `Product::chat` writes it.
fn pane(who: &str, program: &str) -> String {
    format!("\"$CURSIO_BIN\" acp --name \"{who}\" -- {program}")
}

const ASKED: &str = "It has not answered yet.";
const DOOR: &str = "Its Terminal may show why.";

#[test]
fn a_launcher_that_starts_the_agent_is_named_before_the_door() {
    let claude = pane("Claude Code", "npx -y @agentclientprotocol/claude-agent-acp");
    assert_eq!(silent_words("Claude Code", Some(&claude), true), "It has not answered yet. npx may still be downloading it. Its Terminal may show why.");
    let codex = pane("Codex", "bunx @agentclientprotocol/codex-acp");
    assert_eq!(silent_words("Codex", Some(&codex), true), "It has not answered yet. bunx may still be downloading it. Its Terminal may show why.");
}

#[test]
fn the_clause_is_there_for_the_programs_that_fetch_what_they_run_and_for_no_other() {
    // The test is `asked::fetches`'s, the engine's own (`Engine::launcher`): the line and the program's screen agree on who is a launcher.
    for program in ["npx", "bunx", "pnpx", "uvx", "pipx", "/opt/homebrew/bin/npx", "/usr/local/bin/uvx", "node", "python3", "npm", "yarn", "deno", "/opt/agents/claude-acp", "npxx", "my-npx"] {
        let command = pane("Claude Code", &format!("{program} -y some-agent-acp"));
        let words = silent_words("Claude Code", Some(&command), true);
        let name = program.rsplit('/').next().unwrap();
        let clause = format!(" {name} may still be downloading it.");
        assert_eq!(words.contains("downloading"), crate::asked::fetches(program), "{program}: {words}");
        if crate::asked::fetches(program) {
            // The launcher's own name and not the path it was found by, once, in the place before the door.
            assert_eq!(words, format!("{ASKED}{clause} {DOOR}"), "{program}");
        } else {
            assert_eq!(words, format!("{ASKED} {DOOR}"), "{program}");
        }
    }
}

#[test]
fn a_program_on_the_disk_has_no_clause_and_nor_has_a_pane_with_no_command() {
    for program in ["/opt/agents/claude-acp --stdio", "python3 /tmp/never.py 12", "claude-agent-acp"] {
        let command = pane("Claude Code", program);
        assert_eq!(silent_words("Claude Code", Some(&command), true), format!("{ASKED} {DOOR}"), "{program}");
    }
    assert_eq!(silent_words("Claude Code", None, true), format!("{ASKED} {DOOR}"));
    // A command that is not a Thread's (`cursio acp` is not in it) says nothing of any agent's program.
    assert_eq!(silent_words("Claude Code", Some("npx -y some-agent-acp"), true), format!("{ASKED} {DOOR}"));
}

#[test]
fn a_launcher_whose_agent_has_no_screen_names_the_download_and_no_door() {
    // An agent that no card knows has no screen to name. Grok was the one that had none, until its card gave it the door to its own screen (81a15745e).
    let alone = pane("A program of its own", "npx -y its-agent --acp");
    assert_eq!(silent_words("A program of its own", Some(&alone), true), "It has not answered yet. npx may still be downloading it.");
    let own = pane("A program of its own", "uvx its-agent --acp");
    assert_eq!(silent_words("A program of its own", Some(&own), false), "It has not answered yet. uvx may still be downloading it.");
    // The same agent with a program on the disk says what it said before this clause.
    let disk = pane("A program of its own", "/opt/agents/its-agent");
    assert_eq!(silent_words("A program of its own", Some(&disk), true), ASKED);
    // Grok has its screen now, and is told the door as the agents that had one before it.
    let grok = pane("Grok", "npx -y grok-acp");
    assert_eq!(silent_words("Grok", Some(&grok), true), format!("{ASKED} npx may still be downloading it. {DOOR}"));
    let on_disk = pane("Grok", "/opt/agents/grok-acp");
    assert_eq!(silent_words("Grok", Some(&on_disk), true), format!("{ASKED} {DOOR}"));
}

#[test]
fn the_words_of_an_agents_card_still_win_over_the_download() {
    // OpenCode may be run by a launcher of a person's own: its card knows why it would be silent, and says that and nothing of a download.
    // Mended to the new fact (fix164, A3): pi was in this list, because its card said `This pi may be too old to start` for EVERY pi, a pi 1.3.0 that
    // starts at once included. Those words are now a row of its `known_bad` (a window of versions) and come only with the version: the next test.
    let (who, program) = ("OpenCode", "npx -y opencode-ai acp");
    let command = pane(who, program);
    let card = crate::vendors::acp_vendor(&program.split_whitespace().map(str::to_string).collect::<Vec<_>>(), who, false).expect("a card");
    let note = card.acp_quirks.silent_start_note().expect("this card has words of its own");
    assert_eq!(silent_words(who, Some(&command), true), note, "{who}");
    assert!(!note.contains("downloading"), "{who}: {note}");
}

#[test]
fn pi_says_the_row_of_its_card_only_when_its_version_is_in_the_window_and_the_general_words_otherwise() {
    let pi = pane("pi", "npx -y pi-acp");
    let row = crate::vendors::VendorId::Pi.spec().known_bad[0].words;
    // A pi whose version is not known to be bad is told what is true of every agent, with the download that npx may be doing.
    let general = "It has not answered yet. npx may still be downloading it. Its Terminal may show why.";
    assert_eq!(silent_words("pi", Some(&pi), true), general);
    assert_eq!(silent_words_for("pi", Some(&pi), true, None), general);
    // One that is: the row's words and nothing of a download, whatever starts it.
    assert_eq!(silent_words_for("pi", Some(&pi), true, Some(row)), row);
    assert_eq!(silent_words_for("pi", None, false, Some(row)), row);
}

#[test]
fn a_command_that_a_line_names_is_held_together_at_its_spaces_and_the_words_are_otherwise_as_they_were() {
    // Every card that signs in by a command of more than one word: the command stays one piece for the wrap of the line, and with the no-break spaces put back it is the sentence it was (b4751).
    let mut commands = 0;
    for id in crate::testkit::vendors::all() {
        let line = id.spec().sign_in;
        if !line.contains(' ') {
            continue;
        }
        commands += 1;
        let sentence = format!("Set one up in its Terminal with {line}, then come back.");
        let drawn = held_together(sentence.clone());
        assert!(!drawn.contains(line), "{line}: its spaces are no-break spaces");
        assert_eq!(drawn.replace('\u{a0}', " "), sentence, "{line}");
        assert_eq!(drawn.matches('\u{a0}').count(), line.matches(' ').count(), "{line}: nothing else is held");
    }
    assert!(commands > 0, "some card signs in by a command of several words");
    // A line with no command of a card in it is as it was, and so are the words that a script is told, which are never held.
    assert_eq!(held_together("It has not answered yet. Its Terminal may show why.".to_string()), "It has not answered yet. Its Terminal may show why.");
    let command = pane("OpenCode", "opencode acp");
    let note = crate::vendors::VendorId::OpenCode.spec().acp_quirks.silent_start_note().expect("OpenCode's card has a note of its silence");
    assert_eq!(silent_words("OpenCode", Some(&command), true), note);
    assert!(held_together(note.to_string()).contains("opencode\u{a0}auth\u{a0}login."), "the command of OpenCode's note is one piece when it is drawn");
}
