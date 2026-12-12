//! Which agents `Ask an agent to review…` lists: the ones the first screen counts as ready, the Thread's own last.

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

#[test]
fn each_agent_carries_the_line_that_holds_it_to_reading_and_one_with_no_way_is_a_row_that_cannot_be_chosen() {
    let entries = catalogue::builtin();
    // Mended to the new fact, over the line: pi has a way now (its card holds it by the tools its start is given), so the agent that has none is the first of the cards with a Thread entry that says it has no way.
    let (none, none_entry) = Agent::all()
        .iter()
        .filter(|agent| agent.spec().side.is_none())
        .find_map(|agent| entries.iter().find(|entry| entry.kind == EntryKind::Acp && crate::vendors::by_name(&entry.name) == Some(agent.id())).map(|entry| (*agent, entry)))
        .expect("an agent that has a Thread entry and no way that only reads");
    let list = choices_of(&entries, &[Agent::Claude, Agent::Codex, Agent::Pi, none], "Claude Code", &|_| true);
    let by = |id: &str| list.iter().find(|each| each.id == id).unwrap_or_else(|| panic!("{id} is a row: {list:?}")).clone();
    // The mode is the guard (Claude Code) and the refusal of every ask is the guard (Codex): both are started, each in its own card's way, and neither as a fork.
    let (claude, codex) = (by("claude-code"), by("codex"));
    assert!(claude.line.as_deref().is_some_and(|line| line.contains(" --side mode=plan -- ") && !line.contains("--fork")), "{claude:?}");
    assert!(codex.line.as_deref().is_some_and(|line| line.contains(" --side mode=read-only -- ") && !line.contains("--fork")), "{codex:?}");
    assert!(claude.refused.is_none() && codex.refused.is_none());
    // pi's way is the allowlist of tools that only read, put on its start: its row is chosen with a line that carries it, and no fork.
    let pi = by(&entries.iter().find(|entry| entry.name == "pi").expect("the catalogue has pi").id);
    assert!(pi.line.as_deref().is_some_and(|line| line.contains(" --side mode=plan -- ") && line.contains("--tools read,grep,find,ls") && !line.contains("--fork")), "{pi:?}");
    assert!(pi.refused.is_none(), "{pi:?}");
    // An agent whose card names no way that only reads: its row is there but cannot be chosen, the tip says why, and there is no line that could start it.
    let without = by(&none_entry.id);
    assert_eq!(without.line, None);
    assert_eq!(without.refused, Some(format!("{} has no read-only mode, so it is not asked to review", none_entry.name)));
}
