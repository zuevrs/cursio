//! The briefing as a flag on the start line that Cursio makes (`briefing_flag`): which lines carry it, which go out as they are, and that the file it names holds the very bytes that the other channels
//! tell. Every row stands in a data folder of its own that the test gives, so nothing of whoever runs it is read or written.

use super::auto_nudge::shell_safe_word;
use super::briefing_flag::{FILE, guarded, guarded_in};
use super::VendorId;
use crate::config::Config;
use crate::testkit::scratch;
use serde_json::json;
use std::path::{Path, PathBuf};

/// The note of a config that lets agents be told, as the start hook prints it.
fn told() -> String {
    Config { tell_agents: true, ..Config::default() }.session_note().expect("with `tell_agents` on there is a note")
}

/// The file that the flag names, in the data folder `data`.
fn file_in(data: &Path) -> PathBuf {
    data.join("briefing").join(FILE)
}

/// The flag with the file as one word, as a line of this data folder carries it.
fn carried(data: &Path, flag: &str) -> String {
    format!("{flag} {}", shell_safe_word(&file_in(data)).expect("the folder of a test is a path that one word can name"))
}

#[test]
fn a_start_line_carries_the_flag_for_exactly_the_cards_that_name_one_and_the_file_holds_the_note() {
    let data = scratch::fresh("briefing-flag-cards");
    let note = told();
    let mut flagged = Vec::new();
    for agent in VendorId::ALL {
        let card = agent.spec();
        let program = card.tui_binary;
        if card.delivery.flag.flag().is_some() {
            flagged.push(card.key);
        }
        for line in [format!("{program}\n"), format!("{program} --model m 'fix  it'\n")] {
            let out = guarded_in(line.clone(), Some(&note), &data);
            match card.delivery.flag.flag() {
                Some(flag) => {
                    // Straight after the program; every other word stays where it was, and the prompt keeps its two spaces.
                    let (first, rest) = line.split_at(program.len());
                    assert_eq!(out, format!("{first} {}{rest}", carried(&data, flag)), "{}", card.key);
                }
                None => assert_eq!(out, line, "{}: its card names no flag, so its line goes out as it is", card.key),
            }
        }
    }
    assert_eq!(flagged, ["omp", "pi"], "a third card that names a flag has to be looked at here: the line is read by every start of its agent");
    assert_eq!(std::fs::read(file_in(&data)).unwrap(), note.as_bytes(), "the file holds the note and nothing else");
}

#[test]
fn the_file_holds_the_bytes_that_the_hook_of_another_agent_prints_and_follows_the_switches() {
    let data = scratch::fresh("briefing-flag-bytes");
    let config = Config { tell_agents: true, ..Config::default() };
    let note = config.session_note().unwrap();
    // One text on three channels: the config's note is what the start hook prints, and it is what `cursio hint` makes of the lines that are kept.
    assert_eq!(note, crate::hint::note_of(config.note_kept()));
    let report = json!({"hook_event_name": "SessionStart"});
    let reply = crate::hooks::session_start_note_reply("claude", Some(&report), true, || config.session_note()).expect("Claude Code's hook prints the note");
    let escaped = serde_json::to_string(&note).unwrap();
    assert!(reply.contains(&escaped[1..escaped.len() - 1]), "the hook does not carry the note: {reply}");
    guarded_in("omp\n".into(), Some(&note), &data);
    assert_eq!(std::fs::read(file_in(&data)).unwrap(), note.as_bytes());
    // A switch changes the words, and the next start finds the file as the new words say, never as it was.
    let fewer = Config::parse("tell_agents = true\nagents_name_tabs = true\ntell_plugins = false\n").unwrap().session_note().unwrap();
    assert_ne!(fewer, note);
    guarded_in("pi\n".into(), Some(&fewer), &data);
    assert_eq!(std::fs::read(file_in(&data)).unwrap(), fewer.as_bytes());
}

#[test]
fn with_agents_not_told_there_is_no_flag_and_no_file_and_the_naming_line_alone_is_still_a_note() {
    let data = scratch::fresh("briefing-flag-off");
    assert_eq!(Config::default().session_note(), None, "the switch is off by default");
    for line in ["omp\n", "pi --session abc\n", "omp 'fix it'\n"] {
        assert_eq!(guarded_in(line.into(), None, &data), line, "the way back: no note, no flag");
    }
    assert!(!data.join("briefing").exists(), "nothing is made for a start that carries no flag");
    // The hook says the one line that asks for a name while only that switch is on; the flag says the same, and nothing more.
    let name_only = Config { agents_name_tabs: true, ..Config::default() }.session_note().expect("the naming line alone is a note");
    let out = guarded_in("omp\n".into(), Some(&name_only), &data);
    assert_eq!(out, format!("omp {}\n", carried(&data, "--append-system-prompt")));
    assert_eq!(std::fs::read(file_in(&data)).unwrap(), name_only.as_bytes());
}

#[test]
fn a_file_that_was_taken_away_is_made_again_and_one_that_cannot_be_made_gives_no_flag() {
    let note = told();
    let data = scratch::fresh("briefing-flag-gone");
    let first = guarded_in("omp\n".into(), Some(&note), &data);
    std::fs::remove_file(file_in(&data)).unwrap();
    assert_eq!(guarded_in("omp\n".into(), Some(&note), &data), first, "a start makes the file again when it is gone");
    assert_eq!(std::fs::read(file_in(&data)).unwrap(), note.as_bytes());
    // A file where the folder should be: nothing can be made, and a flag that named no file would be taken for TEXT and told to the model.
    let blocked = scratch::fresh("briefing-flag-blocked");
    std::fs::write(blocked.join("briefing"), "not a folder").unwrap();
    assert_eq!(guarded_in("omp\n".into(), Some(&note), &blocked), "omp\n");
}

#[test]
fn a_line_that_is_not_one_plain_start_goes_out_as_it_is() {
    let data = scratch::fresh("briefing-flag-shapes");
    let note = told();
    for line in [
        // A command of the agent's own takes flags of its own.
        "omp login\n", "omp config list\n", "pi install some-extension\n", "pi list\n", "pi acp\n",
        // A flag of the person's own stays the only one.
        "omp --append-system-prompt=mine\n", "omp --model m --append-system-prompt mine 'x'\n", "pi --append-system-prompt mine\n",
        // More than one command, or another program in front: not plainly one start.
        "cd d && omp\n", "omp | cat\n", "omp 'x' > out\n", "echo omp\n", "env omp\n", "sudo omp\n", "(omp)\n", "omp &\n",
        // Cursio's own program, and a program of the agent's that is not its screen.
        "\"$CURSIO_BIN\" acp --name omp -- omp acp\n", "npx -y pi-acp\n", "pi-acp\n",
        // A word that nobody quoted is not the quoted prompt that Cursio writes.
        "omp fix the bug\n",
        // Nothing to start.
        "", "\n", "   \n", "claude\n", "opencode --model m\n", "droid --resume abc\n",
    ] {
        assert_eq!(guarded_in(line.into(), Some(&note), &data), line, "{line:?}");
    }
    assert!(!data.join("briefing").exists(), "a line that goes out as it is makes no file");
}

#[test]
fn the_flag_goes_straight_after_the_program_whatever_stands_in_front_of_it() {
    let data = scratch::fresh("briefing-flag-places");
    let note = told();
    let flag = carried(&data, "--append-system-prompt");
    for (line, becomes) in [
        ("FOO=1 pi --session abc\n", format!("FOO=1 pi {flag} --session abc\n")),
        ("FOO=1 BAR_2=x omp\n", format!("FOO=1 BAR_2=x omp {flag}\n")),
        ("/opt/homebrew/bin/omp 'it'\\''s'\n", format!("/opt/homebrew/bin/omp {flag} 'it'\\''s'\n")),
        ("omp \"two words\"\r", format!("omp {flag} \"two words\"\r")),
        ("C:/tools/omp.exe 'x'\n", format!("C:/tools/omp.exe {flag} 'x'\n")),
        ("pi\r\n", format!("pi {flag}\r\n")),
        ("OMP --thinking high\n", format!("OMP {flag} --thinking high\n")),
        ("pi -- 'a prompt that begins with a dash'\n", format!("pi {flag} -- 'a prompt that begins with a dash'\n")),
    ] {
        assert_eq!(guarded_in(line.into(), Some(&note), &data), becomes, "{line:?}");
    }
}

#[test]
fn a_folder_with_a_space_in_it_is_one_quoted_word_and_one_that_no_word_can_name_gives_no_flag_and_no_file() {
    let note = told();
    // The data folder of a Mac is `Application Support`.
    let spaced = scratch::fresh("briefing-flag-space").join("Application Support");
    let out = guarded_in("omp 'x'\n".into(), Some(&note), &spaced);
    let word = format!("\"{}\"", file_in(&spaced).to_string_lossy().replace('\\', "/"));
    assert_eq!(out, format!("omp --append-system-prompt {word} 'x'\n"));
    assert_eq!(std::fs::read(file_in(&spaced)).unwrap(), note.as_bytes());
    // A sign that a shell reads for itself: no word, so no flag, and no file that nothing names.
    let odd = scratch::fresh("briefing-flag-odd").join("a$b");
    assert_eq!(guarded_in("omp 'x'\n".into(), Some(&note), &odd), "omp 'x'\n");
    assert!(!odd.exists(), "the folder is not made for a flag that cannot be said");
}

#[test]
fn a_line_that_names_no_agent_that_takes_the_flag_is_not_given_a_look_at_the_settings() {
    // `guarded` reads the config only for a line that names such an agent; a line of any other program is returned as it came, whatever the config of this machine says.
    for line in ["claude --resume abc\n", "codex\n", "ls -la\n", "\n", "cursor-agent\n", "droid\n", "opencode\n"] {
        assert_eq!(guarded(line.into()), line);
    }
}

#[test]
fn the_guard_names_no_agent_and_no_word_of_an_agent_its_card_is_what_it_reads() {
    // What a card can take is data of its slice (`delivery.flag`); a branch on an agent here would be a second table that no test holds.
    let source = include_str!("briefing_flag.rs");
    let code: String = source.lines().filter(|line| !line.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
    for banned in ["VendorId::", "\"omp\"", "\"pi\"", "\"opencode\"", "\"droid\"", "\"claude\"", "\"codex\"", "append-system-prompt\""] {
        assert!(!code.contains(banned), "the guard has {banned} in its code: that is a fact of a card");
    }
}
