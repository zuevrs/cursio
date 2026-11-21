//! The README of the recorded wires (`fix128_recorded_wires`, w6): the way to record another agent, and the table of the agents that
//! says which have a wire and why the others do not. The table is read here, so that it cannot say a file that is not there, or leave out one
//! that is: a person who adds a wire to the folder adds a row to the table in the same change, or this fails and says which. (The heading, the messages
//! and the name of the first test say no number: the count is the cards', and the next card needs a row and no pass over the words.)

use super::cassette::wire_names;
use super::wires_guard::wires_folder;

fn readme() -> String {
    let path = wires_folder().join("README.md");
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("the README of the wires is not read ({}): {error}", path.display()))
}

/// The rows of the first table under the heading `## NAME`, each as its cells with the spaces taken off (the head of the table and the line of
/// dashes are not rows).
fn table_under(text: &str, name: &str) -> Vec<Vec<String>> {
    let heading = format!("## {name}");
    let mut rows = Vec::new();
    let mut seen = 0;
    for line in text.lines().skip_while(|line| line.trim_end() != heading).skip(1) {
        let line = line.trim();
        if line.starts_with('|') {
            seen += 1;
            let cells: Vec<String> = line.trim_matches('|').split('|').map(|cell| cell.trim().to_string()).collect();
            // The head and the line of dashes come first.
            if seen > 2 {
                rows.push(cells);
            }
        } else if seen > 0 || line.starts_with("## ") {
            // The table ends at the first line that is no row, and a heading with no table ends the search.
            break;
        }
    }
    rows
}

/// The words in backticks of a cell: `a`, `b` is [a, b]; a cell with none is no word.
fn words_in_backticks(cell: &str) -> Vec<String> {
    cell.split('`').skip(1).step_by(2).map(str::to_string).collect()
}

/// What is wrong between the README and the files, in words, for the keys of the agents (the cards') and the names of the files that are there.
/// None is wrong when the list is empty.
fn problems(text: &str, keys: &[(&str, &str)], files: &[String]) -> Vec<String> {
    let mut problems = Vec::new();
    let agents = table_under(text, "The agents");
    let listed: Vec<(String, String)> = agents.iter().map(|row| (row.first().cloned().unwrap_or_default(), words_in_backticks(row.get(1).map_or("", String::as_str)).first().cloned().unwrap_or_default())).collect();
    let wanted: Vec<(String, String)> = keys.iter().map(|(name, key)| (name.to_string(), key.to_string())).collect();
    if listed != wanted {
        problems.push(format!("the table of the agents has the agents {listed:?}, the cards of Cursio are {wanted:?}"));
    }
    let mut in_the_table = Vec::new();
    for row in &agents {
        let (name, key) = (row.first().map_or("", String::as_str), words_in_backticks(row.get(1).map_or("", String::as_str)).first().cloned().unwrap_or_default());
        let (wires, reason) = (row.get(2).map_or("", String::as_str), row.get(3).map_or("", String::as_str));
        let named = words_in_backticks(wires);
        if named.is_empty() && wires != "none" {
            problems.push(format!("{name}: the column of wires says neither a file nor `none`: {wires:?}"));
        }
        if named.is_empty() && reason.is_empty() {
            problems.push(format!("{name}: it has no wire and the table does not say why"));
        }
        for wire in &named {
            if !wire.starts_with(&format!("{key}-")) {
                problems.push(format!("{name}: the wire {wire} is not named for the agent {key}"));
            }
        }
        in_the_table.extend(named);
    }
    for file in files {
        if !in_the_table.contains(file) {
            problems.push(format!("the file {file}.jsonl is in the folder and not in the table of the agents"));
        }
    }
    for wire in &in_the_table {
        if !files.contains(wire) {
            problems.push(format!("the table of the agents names {wire}, and there is no such file"));
        }
    }
    let table = table_under(text, "The files");
    let named: Vec<String> = table.iter().filter_map(|row| words_in_backticks(row.first().map_or("", String::as_str)).first().cloned()).collect();
    for file in files {
        if !named.contains(file) {
            problems.push(format!("the file {file}.jsonl is in the folder and not in the table of the files"));
        }
    }
    for wire in &named {
        if !files.contains(wire) {
            problems.push(format!("the table of the files names {wire}, and there is no such file"));
        }
    }
    for row in &table {
        let day = row.get(3).map_or("", String::as_str);
        let digits = |part: &str, count: usize| part.len() == count && part.bytes().all(|byte| byte.is_ascii_digit());
        let parts: Vec<&str> = day.split('-').collect();
        if parts.len() != 3 || !digits(parts[0], 4) || !digits(parts[1], 2) || !digits(parts[2], 2) {
            problems.push(format!("{}: the day it was recorded is {day:?}, and it is not a day (YYYY-MM-DD)", row.first().map_or("", String::as_str)));
        }
    }
    problems
}

/// The agents as the cards of Cursio say them: the name of the card and its key, in the order of the Settings page.
fn the_cards() -> Vec<(&'static str, &'static str)> {
    crate::vendors::all().iter().map(|id| (id.spec().display_name, id.spec().key)).collect()
}

#[test]
fn the_table_of_the_agents_is_the_cards_and_names_the_files_that_are_there() {
    let found = problems(&readme(), &the_cards(), &wire_names());
    assert!(found.is_empty(), "the README of the wires and the folder do not say the same:\n{}", found.join("\n"));
}

#[test]
fn an_agent_that_is_not_recorded_has_its_reason_and_the_two_that_the_owner_has_not_allowed_are_named() {
    let agents = table_under(&readme(), "The agents");
    assert_eq!(agents.len(), the_cards().len(), "a row for each card: {agents:?}");
    let row = |key: &str| agents.iter().find(|row| row.get(1).is_some_and(|cell| cell == &format!("`{key}`"))).unwrap_or_else(|| panic!("no row for {key}: {agents:?}"));
    for key in ["cursor", "opencode"] {
        let (wires, why) = (&row(key)[2], &row(key)[3]);
        assert_eq!(wires, "none", "{key} is not recorded");
        assert!(why.contains("store that only it can edit"), "{key}: the reason is the store of its sessions: {why:?}");
    }
    // Mended to the NEW fact (pack_gemini_real_look_card_m): Gemini CLI was run for real once (0.68.0, 2026-11-21), but not under the tap: the row says so and where its answers are typed, and no longer says that it was not installed.
    assert_eq!(&row("gemini")[2], "none", "gemini is not recorded");
    assert!(row("gemini")[3].contains("not under the tap") && row("gemini")[3].contains("gemini_real_wires.rs"), "gemini: {:?}", row("gemini")[3]);
    // Mended to the NEW fact (pack_grok_real_look_card_m): Grok was run for real once (2026-11-21) and nothing was recorded with the tap, so its row says where its answers are typed and no longer says that it is not installed.
    assert_eq!(&row("grok")[2], "none", "no wire of grok is kept");
    assert!(row("grok")[3].contains("grok_real_wire.rs") && row("grok")[3].contains("no tap"), "grok: {:?}", row("grok")[3]);
    // Hermes Agent has a capture of a stand-in and no wire of the program: the table says that, so that nobody takes the capture for a recording.
    assert_eq!(&row("hermes")[2], "none", "no wire of the real program is kept");
    assert!(row("hermes")[3].contains("stand-in") && row("hermes")[3].contains("not a recording"), "{:?}", row("hermes")[3]);
    // Antigravity: its `initialize` was answered by a real `agy acp`, and a turn waits for a Google sign-in that only a person can give.
    assert_eq!(&row("antigravity")[2], "none", "no frame of it is kept here");
    assert!(row("antigravity")[3].contains("sign-in"), "{:?}", row("antigravity")[3]);
}

#[test]
fn a_table_that_and_the_files_do_not_say_the_same_is_a_failure_that_says_where() {
    let text = readme();
    let (keys, files) = (the_cards(), wire_names());
    assert!(problems(&text, &keys, &files).is_empty());
    // A file that is in the folder and that the table does not know.
    let mut more = files.clone();
    more.push("claude-9.9.9-turn".to_string());
    let found = problems(&text, &keys, &more).join("\n");
    assert!(found.contains("claude-9.9.9-turn.jsonl is in the folder and not in the table of the agents"), "{found}");
    assert!(found.contains("not in the table of the files"), "{found}");
    // A file that the table names and that is not there.
    let found = problems(&text.replace("`dsh-0.0.1-cancel`", "`dsh-0.0.1-cancelled`"), &keys, &files).join("\n");
    assert!(found.contains("names dsh-0.0.1-cancelled, and there is no such file"), "{found}");
    assert!(found.contains("dsh-0.0.1-cancel.jsonl is in the folder and not in the table"), "{found}");
    // A wire under the name of another agent, an agent with no word on why it has none, a day that is no day.
    let found = problems(&text.replace("| `claude` | `claude-0.99.0-handshake` |", "| `claude` | `codex-2.3.0-handshake` |"), &keys, &files).join("\n");
    assert!(found.contains("codex-2.3.0-handshake is not named for the agent claude"), "{found}");
    let found = problems(&text.replace("| `cursor` | none | its sessions are kept in a store that only it can edit, and the owner has not said yes |", "| `cursor` | none | |"), &keys, &files).join("\n");
    assert!(found.contains("Cursor Agent: it has no wire and the table does not say why"), "{found}");
    let found = problems(&text.replace("| 2026-10-29 |", "| yesterday |"), &keys, &files).join("\n");
    assert!(found.contains("is \"yesterday\", and it is not a day"), "{found}");
    // An agent that the cards have and the table has not (the table of the cards is longer by one).
    let mut longer = keys.clone();
    longer.push(("Another", "another"));
    assert!(problems(&text, &longer, &files).join("\n").contains("the cards of Cursio are"));
}
