//! Taking in what the agents have, from the Library page: a list to pick from, a pick that says what is linked where, and nothing written before Apply.

use super::*;
use crate::settings_ui::customize::Stand;
use crate::settings_ui::window_tests::{click, drawn, said, settings_window};
use gpui_kit::TestAppContext;

fn agent(word: &str) -> Who {
    Who::parse(word).expect("an agent of the library")
}

fn picks_of(rows: &[(&str, store::Kind, &str)], readers: &[(&str, bool)]) -> Picks {
    Picks {
        rows: rows.iter().map(|(who, kind, name)| PickRow { agent: agent(who), kind: *kind, name: name.to_string() }).collect(),
        ticked: BTreeSet::new(),
        give: BTreeSet::new(),
        readers: readers.iter().map(|(who, none)| (agent(who), *none)).collect(),
    }
}

#[test]
fn what_is_ticked_of_one_agent_is_the_command_that_takes_it_in_and_only_a_skill_is_linked_on() {
    let mut picks = picks_of(
        &[("claude", store::Kind::Skill, "pdf"), ("claude", store::Kind::Server, "docs"), ("codex", store::Kind::Skill, "tidy")],
        &[("claude", false), ("codex", false), ("cursor", true)],
    );
    assert_eq!(picks.take_args(agent("claude")), None, "nothing ticked, nothing to take in");
    picks.ticked.insert(1);
    picks.give.insert(agent("cursor"));
    assert_eq!(picks.take_args(agent("claude")).unwrap(), ["import", "--agent", "claude", "server", "docs"], "a server is not a link: no give goes with it");
    picks.ticked.insert(0);
    let both = ["import", "--agent", "claude", "skill", "pdf", "server", "docs", "--give", "cursor"];
    assert_eq!(picks.take_args(agent("claude")).unwrap(), both);
    picks.give.insert(agent("claude"));
    assert_eq!(picks.take_args(agent("claude")).unwrap(), both, "the agent that a skill is taken from is not given it back");
    assert_eq!(picks.take_args(agent("codex")), None, "what is ticked of one agent is not taken from another");
}

#[gpui_kit::test]
fn the_list_is_read_on_a_press_and_a_pick_is_looked_at_before_anything_is_written(cx: &mut TestAppContext) {
    let stand = Stand::new("library-pick");
    stand.skill(".claude", "pdf", "Fills in PDF forms");
    stand.skill(".claude", "review", "Reads a change");
    stand.file(".codex/config.toml", "model = \"x\"\n");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    let boxes = drawn(cx, handle);
    click(cx, handle, if boxes.has("customize-empty-door") { "customize-empty-door" } else { "customize-door" });
    drawn(cx, handle);
    assert!(!said(cx, &view).contains("library pick "), "nothing is listed before the press");
    click(cx, handle, "library-import");
    cx.background_executor.run_until_parked();
    let boxes = drawn(cx, handle);
    assert!(boxes.has("library-pick-claude-skill-pdf") && boxes.has("library-pick-claude-skill-review"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let seen = said(cx, &view);
    assert!(seen.contains("library pick claude skill pdf ticked=false\n") && seen.contains("library reader claude: none=false\n") && seen.contains("library reader codex: none=true\n"), "{seen}");
    assert!(!stand.home().join("library").exists(), "looking takes nothing in");

    // A pick of one skill, linked into Codex, which has none.
    click(cx, handle, "library-pick-claude-skill-pdf");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("library-pick-give-codex"), "the agents to link into are asked once a skill is ticked");
    click(cx, handle, "library-pick-give-codex");
    drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("library pick claude skill pdf ticked=true") && !seen.contains("skill review ticked=true") && seen.contains("library give: codex"), "{seen}");
    click(cx, handle, "library-pick-take-claude");
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("library preview: Take in from Claude Code (apply offered)"), "{seen}");
    assert!(seen.contains("would take skill pdf from Claude Code") && seen.contains("Codex: would link "), "what is copied and what is linked where, before it is done: {seen}");
    assert!(!stand.home().join("library").exists() && !stand.home().join(".codex/skills/pdf").exists(), "the look wrote nothing");

    // Apply takes in what was picked, links it, and leaves the agent's own folder as it was.
    click(cx, handle, "library-apply");
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("library said: adopted skill pdf from Claude Code") && !seen.contains("library pick "), "{seen}");
    assert!(stand.home().join("library/skills/pdf/SKILL.md").is_file() && !stand.home().join("library/skills/review").exists(), "only the pick is in the library");
    assert!(stand.home().join(".claude/skills/pdf/SKILL.md").is_file(), "the agent's own folder is as it was");
    #[cfg(unix)]
    assert!(store::Library::at(stand.home().join("library")).is_our_link(&stand.home().join(".codex/skills/pdf")), "Codex has a link to the library's copy");
}

#[gpui_kit::test]
fn closing_the_list_or_the_look_changes_nothing(cx: &mut TestAppContext) {
    let stand = Stand::new("library-pick-close");
    stand.skill(".claude", "pdf", "Fills in PDF forms");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    let boxes = drawn(cx, handle);
    click(cx, handle, if boxes.has("customize-empty-door") { "customize-empty-door" } else { "customize-door" });
    drawn(cx, handle);
    click(cx, handle, "library-import");
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    click(cx, handle, "library-pick-claude-skill-pdf");
    drawn(cx, handle);
    click(cx, handle, "library-pick-take-claude");
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    assert!(said(cx, &view).contains("library preview: "), "the look is shown");
    // Cancel of the look returns to the list with the tick still in it.
    click(cx, handle, "library-cancel");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("library-pick-claude-skill-pdf") && said(cx, &view).contains("library pick claude skill pdf ticked=true"), "{}", said(cx, &view));
    click(cx, handle, "library-pick-cancel");
    drawn(cx, handle);
    assert!(!said(cx, &view).contains("library pick "), "the list is closed");
    assert!(!stand.home().join("library").exists(), "nothing was taken in");
}
