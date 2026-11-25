//! The funnel of the Sessions: what its menu holds is tested with its pure part (`funnel_lines`) and again here through the real input path. The head of the panel at the left, two rows with
//! the project and the cross that puts the panel away over ONE field with the funnel at its end, and the test that read its boxes at every width, are gone with the panel (his A1089a, rule 8:
//! they pinned the size and the place of that head, which is no head of anything now).

use super::session_archive_tests::{panel, past, settle};
use super::*;
use crate::workspace::popover_kit::{click, drawn};
use gpui_kit::{AnyWindowHandle, TestAppContext};

// ---- the funnel's menu ----------------------------------------------------------------------------------------------------

/// A session of an agent that is not Claude Code, so that a list has a second agent to choose from.
fn past_of(product: sessions::Product, id: &str, title: &str, minutes: u64) -> sessions::Past {
    sessions::Past { product, ..past(id, title, minutes) }
}

#[test]
fn the_funnel_holds_the_two_places_and_only_where_there_is_a_choice_of_agent_the_small_word_and_the_agents() {
    let items = |agents: &[&str]| -> Vec<Item> {
        agents.iter().map(|agent| Item { key: format!("{agent}-1"), agent: agent.to_string(), title: "A title".into(), cwd: "/p".into(), at: None, untitled: false, pr: None }).collect()
    };
    let none = BTreeSet::new();
    let place = |every, word, on| Funnel::Place { every, word, on };
    let lines_of = |items: &[Item], place: Option<(&'static str, bool)>, on: &BTreeSet<String>| funnel_lines(place, shown_chips(items, on), filter_visible(items, on));

    // One agent and one project: the two places and nothing else, the project ticked.
    let one = items(&["Claude Code"]);
    assert_eq!(lines_of(&one, Some(("This project", false)), &none), [place(false, "This project", true), place(true, "All folders", false)]);
    // The word of a place that is not a project is "folder", and all folders ticks the other line.
    assert_eq!(lines_of(&one, Some(("This folder", true)), &none), [place(false, "This folder", false), place(true, "All folders", true)]);

    // Two agents: the places, the small word (the rule is drawn over it), then All and the agents that have a session.
    let two = items(&["Claude Code", "Codex"]);
    let lines = lines_of(&two, Some(("This project", false)), &none);
    assert_eq!(lines[..3], [place(false, "This project", true), place(true, "All folders", false), Funnel::Agents]);
    let words: Vec<&str> = lines[3..].iter().map(|line| if let Funnel::Agent(chip) = line { chip.word.as_str() } else { "?" }).collect();
    assert_eq!(words, ["All", "Claude", "Codex"], "the agents' lines are the old chips");

    // An agent that is chosen is a choice to be let go of, also when the list has one agent.
    let chosen: BTreeSet<String> = ["claude".to_string()].into();
    let lines = lines_of(&one, Some(("This project", false)), &chosen);
    assert!(lines.contains(&Funnel::Agents) && lines.len() > 3, "a chosen agent can be let go of from the funnel: {lines:?}");
}

#[test]
fn on_another_computer_the_funnel_has_no_places_and_is_empty_with_one_agent() {
    let none = BTreeSet::new();
    let one = vec![Item { key: "claude-1".into(), agent: "Claude Code".into(), title: "A title".into(), cwd: "/p".into(), at: None, untitled: false, pr: None }];
    // Its list is of its project: no question of other folders, and with nothing else to choose there is no funnel to draw.
    assert!(funnel_lines(None, shown_chips(&one, &none), filter_visible(&one, &none)).is_empty());
    // With a choice of agent, the agents' lines alone: no rule, no small word over a list that has nothing over it.
    let two = vec![one[0].clone(), Item { key: "codex-1".into(), agent: "Codex".into(), ..one[0].clone() }];
    let lines = funnel_lines(None, shown_chips(&two, &none), filter_visible(&two, &none));
    assert!(!lines.is_empty() && lines.iter().all(|line| matches!(line, Funnel::Agent(_))), "{lines:?}");
}

/// The names that the open funnel drew: the lines of the places and of the agents, and the small word.
fn funnel_names(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    drawn(cx, handle, "session")
        .into_iter()
        .filter(|name| name.starts_with("session-scope-") || name.starts_with("sessions-filter-") || name == "sessions-funnel-agents")
        .collect()
}

#[gpui_kit::test]
fn the_funnel_opens_the_two_places_and_with_two_agents_the_small_word_and_their_lines(cx: &mut TestAppContext) {
    // One agent: the two places alone.
    let (_guard, handle, _view) = panel(cx, 244.0, vec![past("fun-a", "Only Claude", 5)]);
    settle(cx, handle);
    assert!(funnel_names(cx, handle).is_empty(), "a shut funnel has drawn no line: {:?}", funnel_names(cx, handle));
    click(cx, handle, "session", "sessions-filter");
    assert_eq!(funnel_names(cx, handle), ["session-scope-all", "session-scope-project"]);
    drop(_guard);

    // Two agents: the places, the small word and the agents' lines.
    let (_guard, handle, view) = panel(cx, 244.0, vec![past("fun-b", "From Claude", 5), past_of(sessions::Product::Codex, "fun-c", "From Codex", 9)]);
    settle(cx, handle);
    click(cx, handle, "session", "sessions-filter");
    assert_eq!(
        funnel_names(cx, handle),
        ["session-scope-all", "session-scope-project", "sessions-filter-all", "sessions-filter-claude", "sessions-filter-codex", "sessions-funnel-agents"]
    );
    // A line of a place chooses it: the list is of all folders after it.
    assert!(!cx.update(|cx| view.read(cx).files.card.all_folders));
    click(cx, handle, "session", "session-scope-all");
    assert!(cx.update(|cx| view.read(cx).files.card.all_folders), "the line of all folders chose all folders");
    assert!(funnel_names(cx, handle).is_empty(), "a line closes the menu: {:?}", funnel_names(cx, handle));
}
