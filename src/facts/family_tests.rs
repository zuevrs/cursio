//! A Manager and its helpers in the hover card (his A1146e/f), as logic: what a pane that runs a program named by its version is called, what an agent that has said no
//! state says in its row, which row the head of a Manager's card already is, and how the `Last` of a Manager tells whose words they are and about whom. Nothing here pins a
//! size, a colour or a gap.

use super::*;

fn line(pane: u32, called: Option<&str>, program: Option<&str>, agent: Option<(&str, Option<AgentState>)>, parent: Option<u32>) -> PaneLine<()> {
    PaneLine {
        pane,
        mark: (),
        program: program.map(str::to_string),
        agent: agent.map(|(name, state)| AgentLine { name: name.to_string(), state, said: None, held: None, how: None }),
        folder: Some("/Users/me/work/app".to_string()),
        exited: None,
        parent,
        called: called.map(str::to_string),
    }
}

#[test]
fn a_program_named_by_its_version_is_a_terminal_and_a_name_with_letters_is_itself() {
    let program = |name: &str| line(1, None, Some(name), None, None);
    for version in ["19.0.0", "v2.1.19", "2.1", "0.9.4.1"] {
        assert!(is_version(version), "{version} is a version");
        assert_eq!(called(&program(version)), "Terminal", "{version} says nothing of what runs there");
    }
    for name in ["python3.12", "2to3", "node", "k9s", "7z", "1.0-beta", "19"] {
        assert!(!is_version(name), "{name} is a name");
        assert_eq!(called(&program(name)), name);
    }
    // The name a pane was given, or the agent that runs in it, comes before the program in front.
    assert_eq!(called(&line(1, Some("builder"), Some("19.0.0"), None, None)), "builder");
    assert_eq!(called(&line(1, None, Some("19.0.0"), Some(("Claude Code", Some(AgentState::Working))), None)), "Claude Code");
}

#[test]
fn an_agent_that_has_said_no_state_says_idle_in_its_row_as_the_list_does_and_a_program_has_no_word() {
    let lines = [
        line(1, Some("claude"), None, Some(("Claude Code", Some(AgentState::Working))), None),
        line(2, Some("builder"), None, Some(("Claude Code", None)), Some(1)),
        line(3, None, Some("sleep"), None, Some(1)),
    ];
    let rows = programs_at(&lines, None);
    assert_eq!(rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(), ["claude", "builder", "sleep"]);
    assert_eq!(rows[1].word.as_deref(), Some(crate::activity::state_word(None)), "the list calls an agent that has said nothing Idle");
    assert_eq!(rows[1].tone, Tone::Calm);
    assert_eq!(rows[2].word, None, "a program that is no agent has none: nobody has told what it is at");
}

#[test]
fn the_card_of_a_manager_leaves_out_the_row_that_its_head_is_and_puts_the_helpers_first() {
    let lines = [
        line(1, Some("claude"), None, Some(("Claude Code", Some(AgentState::Waiting))), None),
        line(2, None, Some("tool"), None, None),
        line(3, Some("builder"), None, Some(("Claude Code", None)), Some(1)),
        line(4, Some("reviewer"), None, Some(("Claude Code", Some(AgentState::Waiting))), Some(1)),
    ];
    let rows = pane_rows_at(&lines, &[1, 2], None);
    assert_eq!(rows.iter().map(|row| row.pane).collect::<Vec<_>>(), [1, 2, 3, 4], "the card of panes lists the tab's panes and then those they began");
    let below = under_head(rows.clone(), |row| row, 1);
    assert_eq!(below.iter().map(|row| row.pane).collect::<Vec<_>>(), [3, 4, 2], "the Manager's own row is the head; its helpers hang from the head, the tab's other pane follows");
    assert_eq!(below.iter().map(|row| row.kid).collect::<Vec<_>>(), [true, true, false]);
    // A head that names none of the rows leaves them as they are.
    assert_eq!(under_head(rows.clone(), |row| row, 99).iter().map(|row| row.pane).collect::<Vec<_>>(), [1, 2, 3, 4]);
}

#[test]
fn a_note_about_a_helper_is_told_by_the_helper_with_what_it_said_and_a_sentence_that_is_none_is_not() {
    let names = ["reviewer", "builder"];
    let said = |text: &str| helper_note(text, &names).map(|note| (note.who.to_string(), note.said.to_string()));
    assert_eq!(said("reviewer needs you: Run the tests before I merge?"), Some(("reviewer".into(), "Run the tests before I merge?".into())));
    assert_eq!(said("builder is done: \u{201c}Wrote the schema\u{201d}"), Some(("builder".into(), "Wrote the schema".into())));
    assert_eq!(said("builder failed: exit 1"), Some(("builder".into(), "exit 1".into())));
    assert_eq!(said("reviewer needs you"), Some(("reviewer".into(), String::new())));
    assert_eq!(said("reviewers need you: x"), None, "a name is a whole word");
    assert_eq!(said("reviewer asked about the needs you have"), None, "and the words that follow it are the note's");
    assert_eq!(said("Updated the docs"), None);
    assert!(helper_note("reviewer needs you: x", &[]).is_none(), "a tab with no helper has no note about one");
}

const FAMILY: [&str; 2] = ["reviewer", "builder"];

fn facts_with(last: Last, state: Option<(&str, Tone)>) -> Facts {
    Facts { last: Some(last), state: state.map(|(words, tone)| (words.to_string(), tone)), ..Facts::default() }
}

#[test]
fn a_last_row_that_the_head_says_already_is_left_out_and_one_about_a_helper_says_who_and_when() {
    let now = 10_000;
    let ask = Last { text: "reviewer needs you: Run the tests before I merge?".into(), who: String::new(), at: Some(now - 5) };
    let rows = card_with(&facts_with(ask, Some(("Needs you: Run the tests before I merge? \u{b7} reviewer", Tone::Waiting))), now, &FAMILY);
    assert!(rows.iter().all(|row| row.label != "Last"), "the head says the ask: {rows:?}");
    // News the head does not say stays, and says whose it is and when, before the words, where a clamp of the words cannot take them away.
    let done = Last { text: "builder is done: \u{201c}Wrote the schema\u{201d}".into(), who: String::new(), at: Some(now - 120) };
    let rows = card_with(&facts_with(done, Some(("Working", Tone::Calm))), now, &FAMILY);
    let last = rows.iter().find(|row| row.label == "Last").expect("what a helper said is news of the Manager");
    assert_eq!(last.value, "Wrote the schema", "the words as they were said: no quotes of ours go round them");
    assert_eq!(last.by, [String::from("builder"), crate::elapsed::ago(120)]);
    assert_eq!(last.label_line(), format!("Last \u{b7} builder \u{b7} {}", crate::elapsed::ago(120)));
    // What a note says with no words of its own (a helper that only stopped) is its row's word and not a Last row.
    let stopped = Last { text: "reviewer needs you".into(), who: String::new(), at: Some(now) };
    assert!(card_with(&facts_with(stopped, None), now, &FAMILY).iter().all(|row| row.label != "Last"));
    // The same sentence in a tab that has no helper of that name is the tab's own words.
    let own = Last { text: "reviewer needs you: x".into(), who: "claude".into(), at: None };
    let rows = card_with(&facts_with(own, None), now, &[]);
    assert_eq!(rows.iter().find(|row| row.label == "Last").map(Row::plain).as_deref(), Some("reviewer needs you: x (claude)"));
}

#[test]
fn the_old_line_of_a_script_is_the_same_facts_in_the_one_string_it_had() {
    let now = 10_000;
    let said = Last { text: "Updated the docs".into(), who: "claude".into(), at: Some(now - 60) };
    let rows = card(&Facts { last: Some(said), ..Facts::default() }, now);
    let last = rows.iter().find(|row| row.label == "Last").expect("a last row");
    assert_eq!(last.plain(), format!("Updated the docs (claude, {})", crate::elapsed::ago(60)));
    assert_eq!(last.label_line(), format!("Last \u{b7} claude \u{b7} {}", crate::elapsed::ago(60)));
    let nobody = Last { text: "Updated the docs".into(), who: String::new(), at: None };
    let rows = card(&Facts { last: Some(nobody), ..Facts::default() }, now);
    assert_eq!(rows.iter().find(|row| row.label == "Last").map(Row::plain).as_deref(), Some("Updated the docs"));
    assert_eq!(rows.iter().find(|row| row.label == "Last").map(Row::label_line).as_deref(), Some("Last"));
}

#[test]
fn the_line_a_pane_keeps_for_a_helpers_question_is_the_helpers_too() {
    let said = |text: &str| helper_note(text, &[]).map(|note| (note.who.to_string(), note.said.to_string()));
    assert_eq!(said("Subagent pane 1048577 (reviewer): Run the tests before I merge?"), Some(("reviewer".into(), "Run the tests before I merge?".into())));
    assert_eq!(said("Subagent pane 7 (builder) needs input"), Some(("builder".into(), "needs input".into())));
    assert_eq!(said("Subagent pane x (builder): hi"), None, "the number is a number");
    assert_eq!(said("Subagent pane 7 builder: hi"), None, "the name is in brackets");
}

#[test]
fn words_that_name_a_helper_are_about_it_unless_it_said_them_itself() {
    let names = ["Antigravity", "Claude-Code", "reviewer"];
    let about = |text: &str, by: &str| about_helper(text, by, &names);
    assert_eq!(about("Antigravity (agy, pane 1048577) waits for input", "omp"), Some("Antigravity"));
    assert_eq!(about("waiting on antigravity, then claude-code", "omp"), Some("Antigravity"), "in any case, and the one named first");
    assert_eq!(about("then claude-code, after antigravity", "omp"), Some("Claude-Code"));
    assert_eq!(about("Claude-Code finished", "omp"), Some("Claude-Code"), "a hyphen is in the name");
    assert_eq!(about("Antigravity is stuck", "Antigravity"), None, "a helper's own words are about itself");
    assert_eq!(about("the reviewers are slow", "omp"), None, "a name is a whole word");
    assert_eq!(about("a re-reviewer pass", "omp"), None, "and a hyphen goes on a word");
    assert_eq!(about("Updated the docs", "omp"), None);
    assert_eq!(about_helper("\u{43c}\u{443}\u{440} \u{437}\u{430}\u{43a}\u{43e}\u{43d}\u{447}\u{438}\u{43b}", "omp", &["\u{41c}\u{443}\u{440}"]), Some("\u{41c}\u{443}\u{440}"), "a name that is not Latin, in any case");
    assert_eq!(about_helper("anything", "omp", &["", "  "]), None, "a name with nothing in it is nobody");
}

#[test]
fn a_last_word_of_a_manager_that_names_a_helper_says_so_after_who_said_it() {
    let now = 10_000;
    let said = Last { text: "Antigravity (agy, pane 1048577) waits for input.".into(), who: "omp".into(), at: Some(now - 240) };
    let rows = card_with(&facts_with(said.clone(), Some(("Done", Tone::Calm))), now, &["Claude-Code", "Antigravity"]);
    let last = rows.iter().find(|row| row.label == "Last").expect("a last row");
    assert_eq!(last.by, [String::from("omp"), String::from("about Antigravity"), crate::elapsed::ago(240)]);
    assert_eq!(last.label_line(), format!("Last \u{b7} omp \u{b7} about Antigravity \u{b7} {}", crate::elapsed::ago(240)));
    assert_eq!(last.plain(), format!("Antigravity (agy, pane 1048577) waits for input. (omp, about Antigravity, {})", crate::elapsed::ago(240)));
    // A tab that has no helper of that name has only its own words, and a helper that says it of itself says nothing about another.
    let rows = card_with(&facts_with(said, Some(("Done", Tone::Calm))), now, &["Claude-Code"]);
    assert_eq!(rows.iter().find(|row| row.label == "Last").map(|row| row.by.len()), Some(2));
    let own = Last { text: "Antigravity waits".into(), who: "Antigravity".into(), at: None };
    let rows = card_with(&facts_with(own, None), now, &["Antigravity"]);
    assert_eq!(rows.iter().find(|row| row.label == "Last").map(|row| row.by.clone()), Some(vec![String::from("Antigravity")]));
}

#[test]
fn the_line_of_a_managers_row_for_a_helpers_question_is_found_without_knowing_the_helpers() {
    let ask = |text: &str| helper_ask(text).map(|note| (note.who.to_string(), note.said.to_string()));
    assert_eq!(ask("reviewer needs you: Run the tests?"), Some(("reviewer".into(), "Run the tests?".into())));
    assert_eq!(ask("Subagent pane 1048577 (reviewer): Run the tests?"), Some(("reviewer".into(), "Run the tests?".into())));
    assert_eq!(ask("Allow Bash(git push)?"), None, "a question of the Manager's own is its own");
    assert_eq!(ask("Allow this: needs you: x"), None, "a name has no colon in it");
    assert_eq!(ask("reviewer needs you:"), None, "and a note with no words has nothing to put before the name");
}
