//! Tests only: what `Bring in my agents` says before it writes and what it writes (`bring_in.rs`), for two agents in a home that is the test's own (`Places::under`). Nothing here reaches
//! beyond the test's folders, and none of it starts an agent.

use super::bring_in::{Missing, Part, What, gives_the_note, list, run};
use super::*;
use crate::settings_ui::leave::stand_in_tests::tree;
use crate::welcome::Agent;

fn home(name: &str) -> std::path::PathBuf {
    crate::testkit::scratch::fresh(&format!("bring-in-{name}"))
}

/// Claude Code, which has hooks and a folder of skills, and Gemini CLI, which has hooks and no folder of skills.
fn two() -> [Agent; 2] {
    [Agent::from(VendorId::Claude), Agent::from(VendorId::Gemini)]
}

fn read(path: &std::path::Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

fn json(text: &str) -> serde_json::Value {
    serde_json::from_str(text).expect("a file of JSON")
}

/// The settings of two people's agents as the person wrote them: their own theme in each, and a hook of their own in Claude Code's.
fn persons_own(home: &std::path::Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let claude = home.join(".claude").join("settings.json");
    let gemini = home.join(".gemini").join("settings.json");
    for file in [&claude, &gemini] {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    }
    std::fs::write(&claude, r#"{"theme":"dark","hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"echo mine"}]}]}}"#).unwrap();
    std::fs::write(&gemini, r#"{"theme":"Default"}"#).unwrap();
    (claude, gemini)
}

#[test]
fn the_list_says_what_each_agent_lacks_and_where_it_would_be_written_and_touches_no_file() {
    if !crate::testkit::links::allowed() {
        return;
    }
    let home = home("list");
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    persons_own(&home);
    let before = tree(&home);
    let [claude, gemini] = two();
    let found = list(&places, &[claude, gemini]);
    assert_eq!(found.iter().map(|one| one.agent).collect::<Vec<_>>(), [claude, gemini], "in the order that they were given");
    let kinds = |one: &Missing| one.parts.iter().map(|part| part.what).collect::<Vec<_>>();
    assert_eq!(kinds(&found[0]), [What::Status, What::Skill], "Claude Code lacks its hooks and its skill");
    assert_eq!(kinds(&found[1]), [What::Status], "Gemini CLI has no folder of skills, so it is offered no skill");
    let shown = |part: &Part| part.place.replace('\\', "/");
    assert!(shown(&found[0].parts[0]).ends_with(".claude/settings.json"), "the place of the hooks is the file that they are written in: {:?}", found[0].parts[0]);
    assert!(shown(&found[0].parts[1]).ends_with(".claude/skills/cursio"), "the place of the skill is its link: {:?}", found[0].parts[1]);
    assert!(shown(&found[1].parts[0]).contains(".gemini/"), "{:?}", found[1].parts[0]);
    assert!(found.iter().all(|one| one.writes() && !one.is_in() && one.left.is_none()), "{found:?}");
    assert_eq!(tree(&home), before, "a list reads, and writes nothing");
}

#[test]
fn bringing_two_agents_in_keeps_what_is_the_persons_and_a_second_press_changes_no_file() {
    if !crate::testkit::links::allowed() {
        return;
    }
    let home = home("run");
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    let (claude_file, gemini_file) = persons_own(&home);
    let before = list(&places, &two());
    assert!(before.iter().all(Missing::writes));

    for agent in two() {
        assert!(run(&places, agent, false).is_empty(), "{} is brought in", agent.title());
    }
    let after = list(&places, &two());
    assert!(after.iter().all(Missing::is_in), "everything that can be put into the two is in: {after:?}");
    let claude_now = read(&claude_file);
    assert!(claude_now.contains("cursio"), "Cursio's hooks are in Claude Code's settings: {claude_now}");
    assert_eq!(json(&claude_now)["theme"], "dark", "what is the person's stays");
    assert!(claude_now.contains("echo mine"), "and so does the hook of their own: {claude_now}");
    assert!(read(&gemini_file).contains("cursio"), "Cursio's hooks are in Gemini CLI's settings");
    assert_eq!(json(&read(&gemini_file))["theme"], "Default");

    // The second press: the list has nothing to write, and running the job again changes no file.
    let settled = tree(&home);
    assert!(list(&places, &two()).iter().all(|one| !one.writes()));
    for agent in two() {
        assert!(run(&places, agent, false).is_empty(), "{} is brought in again", agent.title());
    }
    assert_eq!(tree(&home), settled, "a second press changes no file");

    // Taking Cursio out takes out what Cursio put and nothing else, and the list is as it was before.
    for agent in two() {
        assert!(change(&places, agent, true).is_empty(), "Cursio is taken out of {}", agent.title());
    }
    let claude_out = read(&claude_file);
    assert!(!claude_out.contains("cursio"), "none of Cursio's is left in Claude Code's settings: {claude_out}");
    assert_eq!(json(&claude_out)["theme"], "dark");
    assert!(claude_out.contains("echo mine"), "the hook of their own is still there: {claude_out}");
    let gemini_out = read(&gemini_file);
    assert!(!gemini_out.contains("cursio") && json(&gemini_out)["theme"] == "Default", "{gemini_out}");
    assert_eq!(list(&places, &two()), before, "taking out undoes what bringing in did, as far as the list can tell");
}

#[test]
fn an_agent_that_has_it_all_is_listed_as_in_one_that_cannot_be_read_is_left_alone_and_one_with_nothing_to_give_is_not_listed() {
    if !crate::testkit::links::allowed() {
        return;
    }
    let home = home("states");
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    let (_, gemini_file) = persons_own(&home);
    let [claude, gemini] = two();
    assert!(run(&places, claude, false).is_empty());
    // A settings file that is not JSON is not written over: the agent is told as left alone, with the cause, and nothing is promised for it.
    std::fs::write(&gemini_file, "{ not json").unwrap();
    let before = tree(&home);
    let found = list(&places, &[claude, gemini]);
    assert!(found[0].is_in(), "Claude Code has it all: {:?}", found[0]);
    assert!(found[1].parts.is_empty() && found[1].left.as_deref().is_some_and(|why| !why.trim().is_empty()), "Gemini CLI is left alone with a cause: {:?}", found[1]);
    assert!(!found[1].writes() && !found[1].is_in());
    assert_eq!(tree(&home), before, "reading what cannot be read changes nothing");
    // An agent whose card has no hooks and no folder of skills has nothing to be brought: it is not in the list.
    for agent in Agent::all().iter().copied().filter(|agent| !can_of(*agent).hooks && !can_of(*agent).skill) {
        assert!(list(&places, &[agent]).is_empty(), "{} has nothing to give", agent.title());
    }
}

#[test]
fn an_agent_whose_skill_can_carry_the_start_note_is_the_one_that_turns_it_on() {
    // The same rule as the Set up of a row (`change_files`): a skill that cannot carry the note turns nothing on.
    for agent in Agent::all().iter().copied() {
        assert_eq!(gives_the_note(agent), skill_agent(agent).is_some_and(Who::can_take_hint), "{}", agent.title());
    }
    assert!(!gives_the_note(Agent::from(VendorId::Gemini)), "Gemini CLI has no folder of skills for the note to be carried in");
}
