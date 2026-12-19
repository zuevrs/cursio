//! A built-in agent whose program the person says (`[agent_program]`): the line is the whole command that starts it, its first word is what has to be here for the agent to be, and a line
//! that is not a program and its words is told and not used. An agent with no line, an agent of the person's own and a key that is no card are as they were.

use super::*;
use crate::testkit::small::strings;

/// A program that every machine has: `sh` on a Unix, `cmd` on Windows. `testkit::PROGRAM_HERE` is the window build's only and this file is compiled in the headless one too.
const PROGRAM_HERE: &str = if cfg!(windows) { "cmd" } else { "sh" };

fn table(lines: &[(&str, &str)]) -> Config {
    Config { agent_program: lines.iter().map(|(agent, line)| (agent.to_string(), line.to_string())).collect(), ..Config::default() }
}

/// The built-in entry of the agent whose card has this key.
fn entry_of<'a>(merged: &'a Merged, key: &str) -> &'a Entry {
    merged.entries.iter().find(|entry| crate::vendors::by_name(&entry.name).is_some_and(|card| card.spec().key == key)).unwrap_or_else(|| panic!("no entry for {key}"))
}

#[test]
fn a_config_with_no_line_is_the_catalogue_as_it_was() {
    assert_eq!(merged(&Config::default()), merged(&table(&[])));
    let before = merged(&Config::default());
    assert!(before.problems.is_empty(), "{:?}", before.problems);
}

#[test]
fn a_line_is_the_command_of_the_agent_and_its_program_is_what_it_needs_and_nothing_else_moves() {
    let before = merged(&Config::default());
    let after = merged(&table(&[("gemini", "/opt/tools/gemini --experimental-acp \"two words\"")]));
    let (was, is) = (entry_of(&before, "gemini"), entry_of(&after, "gemini"));
    assert_eq!(is.command, strings(&["/opt/tools/gemini", "--experimental-acp", "two words"]));
    assert_eq!(is.needs, "/opt/tools/gemini");
    assert!(!is.own, "it is still the built-in agent: nothing of it is the person's own to remove");
    assert_eq!((&is.id, &is.name, &is.kind, &is.homepage, &is.how_to_install), (&was.id, &was.name, &was.kind, &was.homepage, &was.how_to_install));
    let line = is.start_line();
    assert!(line.starts_with("\"$CURSIO_BIN\" acp --name \"") && line.ends_with(" -- /opt/tools/gemini --experimental-acp 'two words'"), "{line}");
    // The agents that have no line are the entries they were, in the places they were.
    let others = |merged: &Merged| merged.entries.iter().filter(|entry| entry.id != is.id).cloned().collect::<Vec<_>>();
    assert_eq!(others(&before), others(&after));
    assert!(after.problems.is_empty(), "{:?}", after.problems);
}

#[test]
fn the_agent_is_here_when_the_program_that_is_said_is_and_not_when_it_is_not() {
    let dirs = agents::search_dirs();
    let none = HashSet::new();
    // `grok` is no preset: it is here by its program, and the program is the one that the line says.
    let here = merged(&table(&[("grok", &format!("{} --acp", PROGRAM_HERE))]));
    assert_eq!(probe(entry_of(&here, "grok"), &dirs, &none), State::Found);
    let missing = merged(&table(&[("grok", "no-such-agent-anywhere-1f3a --acp")]));
    assert_eq!(probe(entry_of(&missing, "grok"), &dirs, &none), State::NotFound, "the program of the line is not found, whatever this computer has of the agent");
    // A path is looked at where it points: a file that is not there is not found.
    let path = merged(&table(&[("grok", "/no/such/folder/grok --acp")]));
    assert_eq!(probe(entry_of(&path, "grok"), &dirs, &none), State::NotFound);
    assert_eq!(entry_of(&path, "grok").program_in(&dirs), None);
}

#[test]
fn a_line_that_is_not_a_program_and_its_words_is_told_and_the_agent_starts_as_it_did() {
    let before = merged(&Config::default());
    for line in ["gemini | tee log", "gemini $HOME", "gemini \"not closed", "--acp", "key=value gemini", "../gemini --acp"] {
        let after = merged(&table(&[("gemini", line)]));
        assert_eq!(after.entries, before.entries, "{line:?} is not used");
        assert_eq!(after.problems.len(), 1, "{line:?}: {:?}", after.problems);
        assert!(after.problems[0].starts_with("agent_program \"gemini\": "), "{}", after.problems[0]);
    }
}

#[test]
fn a_key_that_is_no_card_and_an_agent_of_the_persons_own_are_not_changed() {
    let before = merged(&Config::default());
    let nobody = merged(&table(&[("no-such-card", "something --acp"), ("", "x")]));
    assert_eq!(nobody, before, "a key that no card has says nothing, and nothing is told of it");
    let mut config = table(&[("gemini", "/opt/tools/gemini --experimental-acp")]);
    config.own_acp = vec![AcpAgentConfig { name: "Gemini CLI".to_string(), command: "my-gemini".to_string(), args: vec!["--acp".to_string()], ..Default::default() }];
    let own = merged(&config);
    let mine = own.entries.iter().find(|entry| entry.name == "Gemini CLI").expect("the agent of the person's own is listed");
    assert!(mine.own && mine.command == strings(&["my-gemini", "--acp"]), "{mine:?}: the entry that is the person's own takes the place of the card's, and the line is not its");
}

/// A way in the line that no file answers to is not found and is not kept as found either, whatever its ending is or is not: nothing is made of a way that is not there.
#[test]
fn a_way_in_the_line_that_no_file_answers_to_is_not_found_and_is_not_said_to_be_here_either() {
    let way = if cfg!(windows) { r"C:\cursio-no-such-folder\npm\grok" } else { "/cursio-no-such-folder/npm/grok" };
    for said in [way.to_string(), format!("{way}.cmd"), format!("{way}.exe")] {
        let after = merged(&table(&[("grok", &format!("{said} --acp"))]));
        assert!(after.problems.is_empty(), "{said}: {:?}", after.problems);
        let entry = entry_of(&after, "grok");
        assert_eq!(entry.needs, said);
        assert_eq!(entry.program_in(&[]), None, "{said}");
        assert!(!entry.program_kept(), "{said}");
        assert_eq!(probe(entry, &[], &HashSet::new()), State::NotFound, "{said}");
    }
}

/// The line names a way into npm's own folder on a PC: `where` names the file that has no ending first (the script that a shell of Unix runs), and `NAME.cmd` is beside it with `NAME.ps1`. Where
/// programs are run by their ending a way that has none is the file that an ending makes of it, as the bare name is found (`os_exec::way_with_ending`), so the agent is here by either way of saying
/// so; and the files that no ending makes a program of (the script with no ending and the one for PowerShell, left alone) are not.
#[cfg(windows)]
#[test]
fn a_way_in_the_line_that_has_no_ending_is_the_cmd_that_npm_left_beside_it_as_the_bare_name_is_found() {
    use crate::testkit::scratch::Scratch;
    let scratch = Scratch::new("agent-program-no-ending");
    let dir = scratch.create().join("Иван Петров").join("npm global");
    std::fs::create_dir_all(&dir).unwrap();
    let none = HashSet::new();
    let say = |file: &str| merged(&table(&[("grok", &format!("\"{}\" --acp", dir.join(file).display()))]));
    for file in ["grok", "grok.cmd", "grok.ps1"] {
        std::fs::write(dir.join(file), "").unwrap();
    }
    let by_name = agents::find("grok", std::slice::from_ref(&dir));
    assert_eq!(by_name, Some(dir.join("grok.cmd")));
    // The way with no ending, with its ending, and with it in capitals (which is the file in the case that it was said).
    for (said, wanted) in [("grok", "grok.cmd"), ("grok.cmd", "grok.cmd"), ("GROK.CMD", "GROK.CMD")] {
        let after = say(said);
        assert!(after.problems.is_empty(), "{said}: {:?}", after.problems);
        let entry = entry_of(&after, "grok");
        assert_eq!(entry.needs, dir.join(said).to_string_lossy().into_owned(), "{said}: the program of the line is the way as it was said");
        assert_eq!(entry.program_in(&[]), Some(dir.join(wanted)), "{said}");
        assert_eq!(probe(entry, &[], &none), State::Found, "{said}");
        assert!(entry.program_kept(), "{said}");
    }
    assert_eq!(entry_of(&say("grok"), "grok").program_in(&[]), by_name, "the way and the name are one file");
    // An `.exe` beside them is the program of the same name that comes first, for the way as for the name.
    std::fs::write(dir.join("grok.exe"), "").unwrap();
    assert_eq!(entry_of(&say("grok"), "grok").program_in(&[]), Some(dir.join("grok.exe")));
    assert_eq!(entry_of(&say("grok.cmd"), "grok").program_in(&[]), Some(dir.join("grok.cmd")), "a way that says its ending is that file");
    // With no `.cmd` and no `.exe` what is left is no program of a PC.
    std::fs::remove_file(dir.join("grok.exe")).unwrap();
    std::fs::remove_file(dir.join("grok.cmd")).unwrap();
    let after = say("grok");
    let entry = entry_of(&after, "grok");
    assert_eq!(entry.program_in(&[]), None, "the script with no ending and the one for PowerShell are no program of a PC");
    assert_eq!(probe(entry, &[], &none), State::NotFound);
    assert!(!entry.program_kept());
}

#[test]
fn the_rules_of_the_line_are_those_of_the_form_of_an_agent_of_ones_own() {
    assert_eq!(program_words("  /opt/tools/gemini   --acp  ").unwrap(), strings(&["/opt/tools/gemini", "--acp"]));
    assert_eq!(program_words("gemini --name \"two words\" 'and three'").unwrap(), strings(&["gemini", "--name", "two words", "and three"]));
    for refused in ["", "   ", "-x", "a=b", "a | b", "a; b", "a `b`", "a \"b", "..", "a/../b"] {
        assert!(program_words(refused).is_err(), "{refused:?}");
    }
    let most = ["--word"; MOST_ARGS].join(" ");
    assert_eq!(program_words(&format!("gemini {most}")).unwrap().len(), MOST_ARGS + 1, "forty words after the program are held");
    assert!(program_words(&format!("gemini {most} --one-more")).is_err(), "and one more is not");
    // What the form of an agent of one's own makes of the same line is what this makes of it.
    let form = from_form("Mine", "my-agent --acp \"two words\"", "", &[]).unwrap();
    assert_eq!(program_words("my-agent --acp \"two words\"").unwrap(), std::iter::once(form.command).chain(form.args).collect::<Vec<_>>());
}

/// An agent with a preset (Gemini CLI is the one that has a card, so the one that a line can be said for) is here by the program that the line says and by no other. The preset's own binary being on
/// this computer is no word for a path of the line that no file answers to (the agent would be said to be here and the Thread that starts it would find nothing to run), and no word against one
/// that was mended. The folders and the files are a test's own, and nothing is run.
#[cfg(unix)]
#[test]
fn an_agent_with_a_preset_is_here_by_the_program_that_the_line_says_and_not_by_the_binary_of_the_preset() {
    use crate::testkit::scratch::Scratch;
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = Scratch::new("agent-program-preset");
    let root = scratch.create();
    let (preset_dir, mine) = (root.join("bin"), root.join("mine"));
    std::fs::create_dir_all(&preset_dir).unwrap();
    std::fs::create_dir_all(&mine).unwrap();
    let stand_in = |file: &std::path::Path| {
        std::fs::write(file, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    // This computer has the preset's binary, in a folder that programs are looked for in.
    stand_in(&preset_dir.join("gemini"));
    let dirs = [preset_dir];
    let none = HashSet::new();

    // With no line the preset's binary is the agent's program, as it was.
    assert_eq!(probe(entry_of(&merged(&table(&[])), "gemini"), &dirs, &none), State::Found);
    // A line that names a path with no file at it: the agent is not here, though the binary of the preset is.
    let wrong = merged(&table(&[("gemini", &format!("{} --acp", mine.join("gemini").display()))]));
    assert_eq!(probe(entry_of(&wrong, "gemini"), &dirs, &none), State::NotFound, "the program of the line is not there, whatever this computer has of the agent");
    // The path is mended, a file is there now: the agent is here by it, with none of the preset's folders looked in.
    stand_in(&mine.join("gemini"));
    assert_eq!(probe(entry_of(&wrong, "gemini"), &[], &none), State::Found);
    // A line that names the preset's binary by its name is the preset's program as it was: here where a folder has it, and not where none does.
    let named = merged(&table(&[("gemini", "gemini --acp")]));
    assert_eq!(probe(entry_of(&named, "gemini"), &dirs, &none), State::Found);
    assert_eq!(probe(entry_of(&named, "gemini"), &[], &none), State::NotFound);
}

/// What the first screen asks of a line (`said_program`) is the file that the Thread that starts the agent needs (`Entry::program_in`): the same file, or none, for a name, a path, a file that cannot
/// be run and a path with nothing at it. The folders and the files are a test's own, and nothing is run.
#[cfg(unix)]
#[test]
fn what_the_first_screen_asks_of_a_line_is_the_file_that_the_thread_of_the_agent_needs() {
    use crate::testkit::scratch::Scratch;
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = Scratch::new("agent-program-said");
    let root = scratch.create();
    let (bin, mine) = (root.join("bin"), root.join("mine"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&mine).unwrap();
    let stand_in = |file: &std::path::Path, mode: u32| {
        std::fs::write(file, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    stand_in(&bin.join("grok"), 0o755);
    stand_in(&mine.join("grok"), 0o755);
    stand_in(&mine.join("not-run"), 0o644);
    let dirs = [bin.clone()];
    let cases = [
        // A name is the first folder's that has it; a path is where it points, and no folder is looked in for it.
        ("grok --acp".to_string(), SaidProgram::At(bin.join("grok"))),
        (format!("{} --acp", mine.join("grok").display()), SaidProgram::At(mine.join("grok"))),
        // A file that cannot be run, a path with nothing at it and a name that no folder has are not there.
        (format!("{} --acp", mine.join("not-run").display()), SaidProgram::Gone),
        (format!("{} --acp", mine.join("nothing").display()), SaidProgram::Gone),
        ("no-such-agent-anywhere-1f3a".to_string(), SaidProgram::Gone),
    ];
    for (line, said) in cases {
        let config = table(&[("grok", &line)]);
        assert_eq!(said_program(&config.agent_program, "grok", &dirs), said, "{line}");
        let needed = entry_of(&merged(&config), "grok").program_in(&dirs);
        assert_eq!(needed, if let SaidProgram::At(file) = &said { Some(file.clone()) } else { None }, "{line}: the Thread of the agent needs the file that the first screen looks at");
    }
}

#[test]
fn a_line_that_is_not_a_program_and_its_words_says_nothing_to_the_first_screen_as_it_does_to_the_thread() {
    let dirs = agents::search_dirs();
    for line in ["gemini | tee log", "gemini $HOME", "gemini \"not closed", "--acp", "key=value gemini", "../gemini --acp", "touch x; gemini", "gemini > x", "$(gemini)", "", "   "] {
        let config = table(&[("gemini", line)]);
        assert_eq!(said_program(&config.agent_program, "gemini", &dirs), SaidProgram::Nothing, "{line:?}");
        assert_eq!(merged(&config).problems.len(), 1, "{line:?} is told, and the agent starts as it did");
    }
    assert_eq!(said_program(&table(&[]).agent_program, "gemini", &dirs), SaidProgram::Nothing, "no line says nothing");
    assert_eq!(said_program(&table(&[("codex", "my-codex")]).agent_program, "gemini", &dirs), SaidProgram::Nothing, "the line of another agent says nothing of this one");
}

#[test]
fn a_word_with_a_place_in_it_is_a_path_and_a_name_is_looked_for_in_the_folders_that_are_given_and_in_no_other() {
    let dirs = agents::search_dirs();
    assert!(program_word_in(PROGRAM_HERE, &dirs).is_some(), "a name that a folder has");
    assert_eq!(program_word_in(PROGRAM_HERE, &[]), None, "a name is looked for in the folders that are given and nowhere else");
    assert_eq!(program_word_in("no-such-agent-anywhere-1f3a", &dirs), None);
    let nowhere = if cfg!(windows) { r"C:\cursio-no-such-folder\grok" } else { "/cursio-no-such-folder/grok" };
    assert_eq!(program_word_in(nowhere, &dirs), None, "a path is looked at where it points, and the folders are not asked for it");
    assert_eq!(program_word_in("~/cursio-no-such-folder-1f3a/grok", &dirs), None, "a path from the home folder is looked at there");
}
