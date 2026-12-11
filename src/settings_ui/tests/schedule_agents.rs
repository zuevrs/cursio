//! The chips of the form of an Automation (build140, t2): which agents there are, in what order, with what word, and which one a typed word lights.
//! Nothing here reads this computer: the states are the test's own, and the entries are the catalogue's.

use super::*;
use crate::catalogue::{self, Entry, State};
use crate::settings_ui::schedule_agents::{AgentChip, chips, is_chosen};

fn all() -> Vec<Entry> {
    catalogue::merged(&Config::default()).entries
}

/// How each stands, by name; an agent that is not named is not here.
fn here(states: &[(&'static str, State)]) -> impl Fn(&Entry) -> State + use<> {
    let states: Vec<(&'static str, State)> = states.to_vec();
    move |entry| states.iter().find(|(name, _)| *name == entry.name).map_or(State::NotFound, |(_, state)| state.clone())
}

fn said(list: &[AgentChip]) -> Vec<(&str, &str, &str)> {
    list.iter().map(|chip| (chip.name.as_str(), chip.word, chip.state)).collect()
}

#[test]
fn the_agents_that_are_here_are_chips_with_the_program_that_starts_each_and_the_word_the_plus_menu_says() {
    let entries = all();
    let state = here(&[
        ("Claude Code", State::Ready),
        ("Codex", State::NeedsSignIn),
        ("Cursor Agent", State::Found),
        ("omp", State::Ready),
        ("Gemini CLI", State::Failed("it did not answer".into())),
        ("OpenCode", State::NotFound),
    ]);
    let list = chips(&entries, None, &state);
    let names: Vec<&str> = list.iter().map(|chip| chip.name.as_str()).collect();
    assert!(names.iter().all(|name| *name != "OpenCode"), "an agent that is not here is no chip: {names:?}");
    let mut set = names.clone();
    set.sort_unstable();
    assert_eq!(set, ["Claude Code", "Codex", "Cursor Agent", "Gemini CLI", "omp"]);
    let word_of = |name: &str| list.iter().find(|chip| chip.name == name).map(|chip| (chip.word, chip.state)).unwrap();
    assert_eq!(word_of("Claude Code"), ("claude", "Ready"));
    assert_eq!(word_of("Codex"), ("codex", "Sign in"));
    assert_eq!(word_of("omp"), ("omp", "Ready"));
    // MENDED to the new fact: a program that was only found says `Installed`, as the Agents list does.
    assert_eq!(word_of("Cursor Agent"), ("cursor-agent", "Installed"), "the program of Cursor's own screen, not its name");
    assert_eq!(word_of("Gemini CLI"), ("gemini", "Failed"));
    // The order is the `+` menu's: ready, then waiting for a sign-in, then found, then the rest, and where two stand the same, the catalogue's order.
    let rank = |chip: &AgentChip| match chip.state {
        "Ready" => 0,
        "Sign in" => 1,
        "Installed" => 2,
        _ => 3,
    };
    assert!(list.windows(2).all(|two| rank(&two[0]) <= rank(&two[1])), "{:?}", said(&list));
    let place = |name: &str| entries.iter().position(|entry| entry.name == name).unwrap();
    assert!(place("Claude Code") < place("omp"), "the test reads the catalogue's order");
    let ready: Vec<&str> = list.iter().filter(|chip| chip.state == "Ready").map(|chip| chip.name.as_str()).collect();
    assert_eq!(ready, ["Claude Code", "omp"]);
}

#[test]
fn one_program_that_has_two_names_is_one_chip() {
    // Cursor Agent and Grok are one file where Grok Build's updater has run: the form offers it once, as Grok Build.
    let entries = all();
    let state = here(&[("Cursor Agent", State::Ready), ("Grok Build", State::Ready)]);
    let names = || {
        let mut names: Vec<String> = chips(&entries, None, &state).into_iter().map(|chip| chip.name).collect();
        names.sort();
        names
    };
    assert_eq!(names(), ["Cursor Agent", "Grok Build"], "two files, two chips");
    let _same = crate::testkit::vendors::cursor::kind::forced_twins(true);
    assert_eq!(names(), ["Grok Build"]);
}

#[test]
fn the_chips_say_each_state_in_the_one_word_of_the_catalogue() {
    // MENDED (`build162_agent_list_plain`): this was named for the words that the Thread's list of agents had for the same states, and it has none now but `Sign in` and
    // `Failed`, where something is to be done (`agent_switch::word_of`). The chips keep the table of the catalogue, `State::short_word`.
    let entries = all();
    for (state, word) in [(State::Ready, "Ready"), (State::NeedsSignIn, "Sign in"), (State::Found, "Installed"), (State::Failed("x".into()), "Failed")] {
        let alone = here(&[("Claude Code", state.clone())]);
        let list = chips(&entries, None, &alone);
        assert_eq!(said(&list), [("Claude Code", "claude", word)], "{state:?}");
        assert_eq!(state.short_word(), word);
    }
}

#[test]
fn the_default_agent_leads_where_it_is_here_and_is_not_a_chip_where_it_is_not() {
    let entries = all();
    let state = here(&[("Claude Code", State::Ready), ("Codex", State::Found), ("omp", State::Ready)]);
    let list = chips(&entries, Some("Codex"), &state);
    assert_eq!(list.first().map(|chip| chip.name.as_str()), Some("Codex"), "a Thread starts with it, so it is the first: {:?}", said(&list));
    assert_eq!(list.len(), 3);
    let gone = chips(&entries, Some("OpenCode"), &state);
    assert!(gone.iter().all(|chip| chip.name != "OpenCode"), "a default that is not here has no place at the head of what can be chosen");
    assert_eq!(gone.first().map(|chip| chip.name.as_str()), Some("Claude Code"));
}

#[test]
fn an_agent_that_no_card_names_is_no_chip_because_no_word_of_it_is_an_agents() {
    let mut config = Config::default();
    config.own_acp.push(crate::config::AcpAgentConfig { name: "My agent".into(), command: "my-agent".into(), ..Default::default() });
    let entries = catalogue::merged(&config).entries;
    assert!(entries.iter().any(|entry| entry.name == "My agent"), "the agent of your own is in the catalogue");
    assert!(entries.iter().any(|entry| entry.name == "Aider"), "and so is one with a screen and no card");
    let state = |entry: &Entry| if matches!(entry.name.as_str(), "My agent" | "Aider" | "Claude Code") { State::Ready } else { State::NotFound };
    let list = chips(&entries, None, &state);
    assert_eq!(said(&list), [("Claude Code", "claude", "Ready")], "only the agent that a card names");
}

#[test]
fn two_entries_for_one_card_are_one_chip() {
    let mut config = Config::default();
    config.own_acp.push(crate::config::AcpAgentConfig { name: "Codex (work)".into(), command: "codex-acp".into(), ..Default::default() });
    let entries = catalogue::merged(&config).entries;
    let state = |entry: &Entry| if matches!(entry.name.as_str(), "Codex (work)" | "Codex") { State::Ready } else { State::NotFound };
    let list = chips(&entries, None, &state);
    assert_eq!(list.iter().filter(|chip| chip.word == "codex").count(), 1, "one word, one chip: {:?}", said(&list));
    assert_eq!(list.first().map(|chip| chip.name.as_str()), Some("Codex"), "the first of the two, which is the catalogue's own: {:?}", said(&list));
}

#[test]
fn no_agent_here_is_no_chip_and_no_entry_at_all_is_none() {
    let entries = all();
    assert!(chips(&entries, None, &here(&[])).is_empty());
    assert!(chips(&[], Some("Codex"), &here(&[("Codex", State::Ready)])).is_empty());
}

#[test]
fn a_typed_word_lights_the_chip_of_the_card_that_names_it_however_it_is_spelled() {
    let chip = AgentChip { word: "claude", name: "Claude Code".into(), state: "Ready" };
    for typed in ["claude", " claude ", "CLAUDE", "Claude Code", "claude-code", "/usr/local/bin/claude", "claude --model opus"] {
        assert!(is_chosen(typed, &chip), "{typed}");
    }
    for typed in ["", "   ", "claud", "claudee", "codex", "cursor-agent", "make", "bash -lc claude", "\u{0}", "claude\u{0}x"] {
        assert!(!is_chosen(typed, &chip), "{typed:?}");
    }
    let cursor = AgentChip { word: "cursor-agent", name: "Cursor Agent".into(), state: "Installed" };
    assert!(is_chosen("cursor-agent", &cursor) && is_chosen("Cursor Agent", &cursor) && !is_chosen("claude", &cursor));
}

#[test]
fn a_hostile_word_lights_nothing_and_is_read_in_a_moment() {
    let chip = AgentChip { word: "claude", name: "Claude Code".into(), state: "Ready" };
    let long = "claude".repeat(30_000);
    let spaced = format!("{} claude", " x".repeat(50_000));
    let began = std::time::Instant::now();
    for typed in [long.as_str(), spaced.as_str(), "\u{202e}claude", "クロード", "😀😀😀"] {
        assert!(!is_chosen(typed, &chip), "{:?}", typed.chars().take(12).collect::<String>());
    }
    assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(2)));
}
