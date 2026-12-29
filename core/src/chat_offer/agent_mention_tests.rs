//! `@agent-NAME` in a Thread of Claude Code (`AGENT_HINT`, `Offer::Agent`): the person's subagents, which Claude Code keeps as files, are a way of an `@` where there are some, the word
//! that lists them alone, and a row that puts exactly `@agent-NAME ` in the field and nothing else with it. What the model does with the mention is the model's: a real run of the typed
//! form showed it start the named helper with its own tool, and the window promises no more than the words.

use super::*;

fn agent(name: &str, about: &str, badge: &str) -> Skill {
    Skill { name: name.into(), about: about.into(), badge: badge.into(), path: PathBuf::new(), foreign: false }
}

fn two() -> Vec<Skill> {
    vec![agent("reviewer", "Reads a change for faults", "Claude"), agent("tester", "Writes the missing tests", "Claude")]
}

fn titles(rows: &[Offer]) -> Vec<String> {
    rows.iter().map(Offer::title).collect()
}

#[test]
fn the_word_that_lists_the_subagents_gives_a_row_for_each_and_a_chosen_row_is_only_the_words_of_the_mention() {
    let agents = two();
    let sources = Sources { agents: &agents, ..Sources::default() };
    let rows = mentions(&sources, "agent-", 8);
    assert_eq!(titles(&rows), ["@agent-reviewer", "@agent-tester"]);
    assert_eq!(rows.iter().map(Offer::text).collect::<Vec<_>>(), ["@agent-reviewer ", "@agent-tester "], "what goes into the field: the words, a space after them, and nothing besides");
    assert_eq!((rows[0].note(), rows[0].badge()), ("Reads a change for faults".to_string(), Some("Claude")));
    assert!(rows.iter().all(|row| row.origin(false).is_none() && row.section().is_none()), "no head, no tip of the `/` menu's: it is a row of the `@` list");
    // What is typed after the word narrows them: the names that begin with it first, then those that have it inside, in any case.
    assert_eq!(titles(&mentions(&sources, "agent-te", 8)), ["@agent-tester"]);
    assert_eq!(titles(&mentions(&sources, "AGENT-view", 8)), ["@agent-reviewer"]);
    let inside = vec![agent("atester", "", "Claude"), agent("tester", "", "Claude")];
    assert_eq!(titles(&mentions(&Sources { agents: &inside, ..Sources::default() }, "agent-te", 8)), ["@agent-tester", "@agent-atester"], "the name that begins with the words stands before the one that has them inside");
    assert!(mentions(&sources, "agent-zzz", 8).is_empty());
    assert_eq!(mentions(&sources, "agent-", 1).len(), 1, "the list is as long as the menu has room for");
}

#[test]
fn the_way_to_name_a_subagent_is_among_the_ways_of_an_at_only_where_there_are_subagents() {
    let agents = two();
    let with = Sources { agents: &agents, ..Sources::default() };
    let rows = mentions(&with, "", 8);
    assert!(rows.contains(&Offer::Hint(AGENT_HINT)), "{:?}", titles(&rows));
    assert_eq!(Offer::Hint(AGENT_HINT).text(), "@agent-", "the word waits for its end: no space after it");
    assert!(mentions(&with, "ag", 8).contains(&Offer::Hint(AGENT_HINT)));
    assert!(!mentions(&with, "fo", 8).contains(&Offer::Hint(AGENT_HINT)));
    // None of them: no way is offered, and `@agent-` is the beginning of a file's name like any other.
    let none = Sources { files: &["agent-notes.md".to_string()], ..Sources::default() };
    assert!(!mentions(&none, "", 8).contains(&Offer::Hint(AGENT_HINT)));
    assert_eq!(mentions(&none, "agent-", 8), [Offer::File("agent-notes.md".into())]);
}

#[test]
fn a_subagent_that_is_in_the_project_and_in_the_home_is_one_row_and_the_projects_is_the_one_kept() {
    let agents = vec![agent("reviewer", "Of this project", "Claude"), agent("planner", "Plans", "Claude"), agent("reviewer", "Of the person", "Claude")];
    let sources = Sources { agents: &agents, ..Sources::default() };
    let rows = mentions(&sources, "agent-", 8);
    assert_eq!(titles(&rows), ["@agent-reviewer", "@agent-planner"]);
    assert_eq!(rows[0].note(), "Of this project");
}
