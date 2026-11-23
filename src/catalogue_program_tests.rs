//! A built-in agent whose program the person says (`[agent_program]`): the line is the whole command that starts it, its first word is what has to be here for the agent to be, and a line
//! that is not a program and its words is told and not used. An agent with no line, an agent of the person's own and a key that is no card are as they were.

use super::*;

/// A program that every machine has: `sh` on a Unix, `cmd` on Windows. `testkit::PROGRAM_HERE` is the window build's only and this file is compiled in the headless one too.
const PROGRAM_HERE: &str = if cfg!(windows) { "cmd" } else { "sh" };

fn table(lines: &[(&str, &str)]) -> Config {
    let mut config = Config::default();
    config.agent_program = lines.iter().map(|(agent, line)| (agent.to_string(), line.to_string())).collect();
    config
}

/// The built-in entry of the agent whose card has this key.
fn entry_of<'a>(merged: &'a Merged, key: &str) -> &'a Entry {
    merged.entries.iter().find(|entry| crate::vendors::by_name(&entry.name).is_some_and(|card| card.spec().key == key)).unwrap_or_else(|| panic!("no entry for {key}"))
}

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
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
