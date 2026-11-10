//! Which agents `Review with…` lists (item 1 of `build235_review_with_another_agent`): the ones the first screen counts as ready, the Thread's own last.

use super::*;

fn ids(list: &[Candidate]) -> Vec<&str> {
    list.iter().map(|each| each.id.as_str()).collect()
}

#[test]
fn the_list_is_the_ready_agents_in_the_first_screens_order_with_the_threads_own_last_and_marked() {
    let entries = catalogue::builtin();
    let list = choices_of(&entries, &[Agent::Claude, Agent::Codex, Agent::Cursor], "Claude Code", &|_| true);
    assert_eq!(list.len(), 3, "each ready agent is a row: {list:?}");
    assert!(list[2].same && list[2].name == "Claude Code", "the Thread's own agent is the last row and says so: {list:?}");
    assert!(!list[0].same && !list[1].same);
    assert_eq!(ids(&list[..2]), ["codex", entries.iter().find(|entry| crate::vendors::by_name(&entry.name) == Some(Agent::Cursor.id())).unwrap().id.as_str()]);
    assert!(list.iter().all(|each| each.refused.is_none()), "nothing is refused by the list: {list:?}");
}

#[test]
fn an_agent_that_is_not_ready_or_cannot_start_is_no_row_and_a_thread_with_an_agent_not_ready_marks_none() {
    let entries = catalogue::builtin();
    // Only Codex is ready: Claude Code (the Thread's own) is not, so no row is the same agent.
    let list = choices_of(&entries, &[Agent::Codex], "Claude Code", &|_| true);
    assert_eq!(ids(&list), ["codex"]);
    assert!(!list[0].same);
    // Ready on the first screen but its program cannot be started as a Thread's: it is left out.
    let list = choices_of(&entries, &[Agent::Claude, Agent::Codex], "Claude Code", &|entry| entry.id != "codex");
    assert_eq!(ids(&list), ["claude-code"]);
    // Nobody is ready: an empty list, which the menu says in a line.
    assert!(choices_of(&entries, &[], "Codex", &|_| true).is_empty());
}

#[test]
fn the_agent_that_the_thread_names_in_other_words_is_still_the_same_agent() {
    let entries = catalogue::builtin();
    // The agent says `Claude` where the catalogue says `Claude Code`.
    let list = choices_of(&entries, &[Agent::Claude, Agent::Codex], "Claude", &|_| true);
    assert_eq!(list.iter().filter(|each| each.same).count(), 1);
    assert!(list.last().is_some_and(|last| last.same && last.id == "claude-code"), "{list:?}");
}
