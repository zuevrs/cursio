//! What Customize calls a conflict, and what it does not: a name that is kept in several places is one thing and nothing is wrong with it; what is wrong is what the library's own check found at an
//! agent's (`Has::Different`), and the list says it the same whether it is narrowed to that agent or not, puts it first, and says what the library found under the agent's line.
//! The home that the view looks at is a folder that the test made (`tests::Stand`).

use super::facts::{self, Fault, Line};
use super::tests::{the_sheet, Stand};
use super::*;
use crate::customize::Entry;
use crate::settings_ui::window_tests::{click, drawn, said};
use gpui_kit::TestAppContext;

fn entry(name: &str, agent: Option<VendorId>, readers: &[VendorId], scope: Scope, source: Source) -> Entry {
    Entry {
        kind: Sort::Skills,
        name: name.to_string(),
        about: String::new(),
        scope,
        source,
        agent,
        readers: readers.to_vec(),
        file: None,
        stamp: (0, 0),
        reading: Reading::Read,
        note: String::new(),
        switch: ServerSwitch::None,
    }
}

fn list_of(entries: Vec<Entry>) -> Customize {
    let mut list = Customize { here: vec![VendorId::Claude, VendorId::Codex], ..Customize::default() };
    list.entries[Sort::Skills.index()] = entries;
    list
}

fn whole() -> Look {
    Look { ticks: Ticks::FIRST, only: None, query: String::new() }
}

/// What a person's own folder looks like to the library when it holds a thing of the library's name: the library's words, which a line of the agent says under it.
fn found() -> Has {
    Has::Different("~/.claude/skills/review is a folder of its own, not a link to the library".to_string())
}

#[test]
fn a_name_that_is_kept_in_several_places_is_one_thing_and_nothing_is_wrong_with_it() {
    let list = list_of(vec![
        entry("review", Some(VendorId::Claude), &[VendorId::Claude], Scope::User, Source::Own),
        entry("review", Some(VendorId::Claude), &[VendorId::Claude], Scope::Project, Source::Own),
        entry("review", Some(VendorId::Codex), &[VendorId::Codex], Scope::User, Source::Own),
    ]);
    let rows = whole().rows(&list, Sort::Skills);
    assert_eq!(rows.len(), 1, "one name in a folder of the person's, one of the project's and another agent's folder is one thing");
    let row = &rows[0];
    assert_eq!(row.scopes, vec![Scope::User, Scope::Project], "and says where it is kept, each place once");
    assert_eq!(row.agents, vec![VendorId::Claude, VendorId::Codex]);
    let lines: Vec<_> = [VendorId::Claude, VendorId::Codex].into_iter().map(|agent| (agent, facts::line_of(row, agent, None))).collect();
    assert!(lines.iter().all(|(_, line)| *line == Line::Own), "each agent has its own: {lines:?}");
    assert_eq!(facts::fault_of(&lines, row), None, "a name that is kept twice is no fault");
    // The library having nothing of that name, or not having given it, is not a fault either.
    assert_eq!(facts::line_of(row, VendorId::Claude, Some(&Has::Not)), Line::Own);
}

#[test]
fn a_fault_that_is_in_several_agents_is_told_as_the_first_and_how_many_more() {
    use super::rows::fault_who;
    assert_eq!(fault_who(&[]), None, "no agent has it: nothing is said of one");
    assert_eq!(fault_who(&[VendorId::Claude]).as_deref(), Some("Claude"));
    assert_eq!(fault_who(&[VendorId::Claude, VendorId::Codex, VendorId::Omp]).as_deref(), Some("Claude +2"), "two more agents have it as well");
}

#[test]
fn what_the_library_found_is_one_conflict_whether_the_list_is_narrowed_to_the_agent_or_not() {
    let list = list_of(vec![
        entry("review", Some(VendorId::Claude), &[VendorId::Claude], Scope::User, Source::Own),
        entry("review", None, &[], Scope::Library, Source::Library),
    ]);
    let wide = whole().rows(&list, Sort::Skills);
    let narrow = Look { only: Some(VendorId::Claude), ..whole() }.rows(&list, Sort::Skills);
    assert_eq!((wide[0].source, narrow[0].source), (Source::Library, Source::Own), "the library's copy is read by no agent, so a list narrowed to one leaves it out");
    let verdict = found();
    assert_eq!(facts::line_of(&wide[0], VendorId::Claude, Some(&verdict)), Line::Conflict);
    assert_eq!(facts::line_of(&narrow[0], VendorId::Claude, Some(&verdict)), Line::Conflict, "the same fact in the narrowed list");
    // Without that finding the agent's own thing is its own, and Cursio makes none up from the name.
    assert_eq!(facts::line_of(&narrow[0], VendorId::Claude, None), Line::Own);
    assert_eq!(facts::line_of(&narrow[0], VendorId::Claude, Some(&Has::Not)), Line::Own);
    let lines = [(VendorId::Claude, facts::line_of(&narrow[0], VendorId::Claude, Some(&verdict)))];
    assert_eq!(facts::fault_of(&lines, &narrow[0]), Some(Fault::Conflict));
}

#[test]
fn an_agent_that_only_reads_the_thing_or_has_no_such_kind_is_never_in_conflict() {
    let list = list_of(vec![entry("review", Some(VendorId::Claude), &[VendorId::Claude, VendorId::Omp], Scope::User, Source::Own)]);
    let rows = whole().rows(&list, Sort::Skills);
    let verdict = found();
    for agent in VendorId::ALL {
        let line = facts::line_of(&rows[0], agent, Some(&verdict));
        match agent.spec().customize.cell(Sort::Skills) {
            Cell::Not(_) => assert_eq!(line, Line::HasNoKind, "{}", agent.spec().key),
            Cell::Unknown => assert_eq!(line, Line::NotRead, "{}", agent.spec().key),
            Cell::Has(_) => assert_eq!(line == Line::Conflict, agent == VendorId::Claude, "only the agent that has its own thing is in conflict, not one that reads its folder: {} is {line:?}", agent.spec().key),
        }
    }
}

#[test]
fn a_thing_of_a_plugin_or_of_cursio_is_not_an_agents_own_thing_to_conflict_with() {
    let list = list_of(vec![entry("review", Some(VendorId::Claude), &[VendorId::Claude], Scope::User, Source::Plugin)]);
    let rows = whole().rows(&list, Sort::Skills);
    assert_eq!(facts::line_of(&rows[0], VendorId::Claude, Some(&found())), Line::Own);
}

/// The names of what a kind lists, in the order the readout has them (`customize skills: 3 (a [..] | b [..] | c [..])`).
fn names_of(seen: &str, kind: &str) -> Vec<String> {
    let prefix = format!("customize {kind}: ");
    let line = seen.lines().map(str::trim_start).find(|line| line.starts_with(&prefix)).unwrap_or_default();
    let list = line.split_once(" (").map(|(_, rest)| rest.trim_end_matches(')')).unwrap_or_default();
    list.split(" | ").filter(|part| !part.is_empty()).map(|part| part.split(" [").next().unwrap_or_default().to_string()).collect()
}

/// A home where Claude has a thing of its own with the name of one of the library's, and some of its own that the library has none of.
fn a_home_with_a_conflict(name: &str) -> Stand {
    let stand = Stand::new(name);
    stand.skill(".claude", "alpha", "Claude's own");
    stand.skill(".claude", "review", "Claude's own review");
    stand.skill(".claude", "zeta", "Claude's own");
    stand.skill(".codex", "other", "Codex's own");
    stand.file("library/skills/review/SKILL.md", "---\nname: review\ndescription: The library's review\n---\nThe library's body.\n");
    stand
}

#[gpui_kit::test]
fn what_the_library_found_to_be_in_conflict_is_the_first_row_and_is_in_the_guide(cx: &mut TestAppContext) {
    let _stand = a_home_with_a_conflict("conflict-first");
    let (_guard, handle, view) = the_sheet(cx);
    let seen = said(cx, &view);
    assert_eq!(names_of(&seen, "skills"), ["review", "alpha", "other", "zeta"], "the conflict is first and the rest keep their order: {seen}");
    assert!(seen.contains("review [User+Library; claude] !conflict"), "the row says what is wrong with it: {seen}");
    assert!(!seen.contains("alpha [User; claude] !") && !seen.contains("zeta [User; claude] !"), "a thing with nothing wrong says nothing: {seen}");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-fault-skills-review") && !boxes.has("customize-fault-skills-alpha"), "the guide beside the list says it before anything is pressed: {:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_list_narrowed_to_the_agent_says_the_same_of_the_conflict_and_another_agents_list_says_none(cx: &mut TestAppContext) {
    let _stand = a_home_with_a_conflict("conflict-narrow");
    let (_guard, handle, view) = the_sheet(cx);
    click(cx, handle, "customize-agent-claude");
    let seen = said(cx, &view);
    assert!(seen.contains("customize agent: claude"), "{seen}");
    assert_eq!(names_of(&seen, "skills"), ["review", "alpha", "zeta"], "{seen}");
    assert!(seen.contains("review [User; claude] !conflict"), "a list narrowed to the agent has the same fact: {seen}");
    assert!(drawn(cx, handle).has("customize-fault-skills-review"));
    click(cx, handle, "customize-agent-codex");
    let seen = said(cx, &view);
    assert_eq!(names_of(&seen, "skills"), ["other"], "{seen}");
    assert!(!seen.contains("!conflict"), "Codex has nothing of the library's name: {seen}");
}

#[gpui_kit::test]
fn the_open_thing_says_what_the_library_found_under_the_line_of_the_agent_that_has_its_own(cx: &mut TestAppContext) {
    let _stand = a_home_with_a_conflict("conflict-found");
    let (_guard, handle, view) = the_sheet(cx);
    click(cx, handle, "customize-row-skills-review");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-line-skills-review-claude-found"), "Claude's line says what was found: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("customize-line-skills-review-codex-found"), "Codex has none of its own: its line says nothing under it");
    assert!(boxes.has("customize-line-skills-review-claude-open"), "and the way to the file that stands in the place stays");
    let seen = said(cx, &view);
    assert!(seen.contains("customize found: claude ") && seen.contains("is a folder of its own, not a link to the library"), "the library's own words: {seen}");
    assert!(!seen.contains("customize found: codex"), "{seen}");
}

#[gpui_kit::test]
fn a_name_that_two_agents_keep_in_their_own_folders_is_one_thing_with_nothing_wrong(cx: &mut TestAppContext) {
    let stand = Stand::new("conflict-none");
    stand.skill(".claude", "pdf", "Fills in PDF forms");
    stand.skill(".codex", "pdf", "Fills in PDF forms");
    let (_guard, handle, view) = the_sheet(cx);
    let seen = said(cx, &view);
    assert_eq!(names_of(&seen, "skills"), ["pdf"], "{seen}");
    assert!(seen.contains("pdf [User; claude,codex]") && !seen.contains(" !conflict") && !seen.contains(" !broken"), "no fault is said of a name that is kept twice: {seen}");
    assert!(!drawn(cx, handle).has("customize-fault-skills-pdf"));
}
