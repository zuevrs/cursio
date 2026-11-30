//! A skill that an agent already has where Cursio's `cursio` skill would go (a link to another folder, a folder or a file of its own) is left as it is, and that is no failure of
//! the first screen: the agent is set up as far as it can be, nothing is red and the first Continue goes on. A skills folder that cannot be written is still a failure, with its
//! line. Settings, Agents says what was left alone, in the row of the agent (`agents_page::setup_of`).

// Every test of this file makes a link, which needs a Unix, so the imports are a Unix's too: Windows would count them unused.
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::library::Agent as Who;
#[cfg(unix)]
use crate::vendors::VendorId;

/// The folder where an agent reads skills, in the test's own home: none for an agent that has no such folder.
#[cfg(unix)]
fn skills_of(places: &Places, agent: Agent) -> Option<PathBuf> {
    let who = Who::try_from(VendorId::from(agent)).ok().filter(|who| who.has_skills())?;
    places.folders.skills_dir(who)
}

/// What a person's own first screen met: every agent that reads skills has `skills/cursio` already, as a link to a folder that is not the library's.
#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_whose_cursio_skill_is_a_link_elsewhere_is_set_up_all_the_same_and_the_first_continue_goes_on(cx: &mut TestAppContext) {
    let (home, places) = home_of("left-alone-links");
    let other = home.join("somebody-elses/cursio");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("SKILL.md"), "not Cursio's").unwrap();
    let mut with_skills = Vec::new();
    for &agent in Agent::all() {
        folder_of(&home, agent);
        if let Some(skills) = skills_of(&places, agent) {
            std::fs::create_dir_all(&skills).unwrap();
            std::os::unix::fs::symlink(&other, skills.join("cursio")).unwrap();
            with_skills.push(agent);
        }
    }
    assert!(with_skills.len() >= 5, "the agents that read skills are the ones this test is about: {with_skills:?}");
    let rows: Vec<Row> = Agent::all().iter().copied().map(ready).collect();
    let asked = plan::plan(&rows, true).agents();
    let (_guard, handle, view) = welcome_window(cx, rows, Some(places.clone()), WIDE);
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    // The first Continue is the last: the card goes, and it says that the agents were set up, with no agent that could not be.
    let heard = std::mem::take(&mut *heard.borrow_mut());
    let [Heard::Continued { told: Some(told), note: true }] = &heard[..] else { panic!("one Continue closes the welcome: {heard:?}") };
    assert!(told.starts_with("Cursio is set up for ") && !told.contains("could not"), "{told}");
    let (failed, done) = cx.update(|cx| (view.read(cx).failed.clone(), view.read(cx).done.clone()));
    assert!(failed.is_empty(), "nothing failed: {failed:?}");
    assert_eq!(done, asked, "every agent the plan gives something is set up");
    let said = describe(cx, &view);
    assert!(!said.contains("  failed: ") && !said.contains("could not be set up"), "{said}");
    // What was the agent's own is as it was, and what leads there still does.
    for agent in with_skills {
        let link = skills_of(&places, agent).unwrap().join("cursio");
        assert_eq!(std::fs::read_link(&link).unwrap(), other, "{agent:?}: the link is left as it is");
    }
    assert_eq!(std::fs::read_to_string(other.join("SKILL.md")).unwrap(), "not Cursio's");
    // The agent is still watched: what Cursio writes for it apart from the skill is written.
    let claude = std::fs::read_to_string(home.join(".claude/settings.json")).unwrap();
    assert!(claude.contains("SessionStart"), "Claude Code is told when a session starts: {claude}");
    finish(&home);
}

/// A folder or a file of the agent's own where the link would go is left in the same way.
#[cfg(unix)]
#[gpui_kit::test]
fn a_folder_or_a_file_of_the_agents_own_in_the_place_of_the_skill_is_left_as_it_is_and_is_no_failure_either(cx: &mut TestAppContext) {
    let (home, places) = home_of("left-alone-own");
    let claude = skills_of(&places, Agent::Claude).unwrap();
    let codex = skills_of(&places, Agent::Codex).unwrap();
    folder_of(&home, Agent::Claude);
    folder_of(&home, Agent::Codex);
    std::fs::create_dir_all(claude.join("cursio")).unwrap();
    std::fs::write(claude.join("cursio/SKILL.md"), "mine").unwrap();
    std::fs::create_dir_all(&codex).unwrap();
    std::fs::write(codex.join("cursio"), "a file of mine").unwrap();
    let rows = vec![ready(Agent::Claude), ready(Agent::Codex)];
    let (_guard, handle, view) = welcome_window(cx, rows, Some(places), WIDE);
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    assert!(matches!(heard.borrow()[..], [Heard::Continued { .. }]), "one Continue closes the welcome: {:?}", heard.borrow());
    assert!(cx.update(|cx| view.read(cx).failed.is_empty()));
    assert_eq!(std::fs::read_to_string(claude.join("cursio/SKILL.md")).unwrap(), "mine");
    assert_eq!(std::fs::read_to_string(codex.join("cursio")).unwrap(), "a file of mine");
    finish(&home);
}

/// What does stay a failure: a skills folder that the person's account cannot write into. The line says which agent and why, as it did before.
#[cfg(unix)]
#[gpui_kit::test]
fn a_skills_folder_that_cannot_be_written_still_fails_that_agent_with_its_line(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    let (home, places) = home_of("left-alone-unwritable");
    let skills = skills_of(&places, Agent::Claude).unwrap();
    folder_of(&home, Agent::Claude);
    folder_of(&home, Agent::Codex);
    std::fs::create_dir_all(&skills).unwrap();
    std::fs::set_permissions(&skills, std::fs::Permissions::from_mode(0o555)).unwrap();
    // A user that may write anywhere (a build that runs as root) cannot be refused by a mode: the test is for the others.
    if std::fs::write(skills.join("probe"), "x").is_ok() {
        finish(&home);
        return;
    }
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places), WIDE);
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    assert!(heard.borrow().is_empty(), "the welcome stays on a failure that is a failure: {:?}", heard.borrow());
    let said = describe(cx, &view);
    assert!(said.contains("  Claude Code: could not be set up\n") && said.contains("  Codex: ready\n"), "{said}");
    // The line under the marks says who is ready: it names Codex and not the agent that has a red line under it.
    assert!(said.contains("  line: Codex is ready\n"), "{said}");
    assert!(!said.contains("Claude Code is ready") && !said.contains("Claude Code and Codex are ready"), "no `ready` over a red line: {said}");
    let why = said.lines().find(|line| line.starts_with("  failed: ")).unwrap_or_else(|| panic!("{said}"));
    assert!(why.starts_with("  failed: Claude Code could not be set up: ") && why.contains("denied") && why.ends_with('.'), "{why}");
    finish(&home);
}

/// What earlier Cursio windows left. Claude Code's skill is a link into the library of a window that was thrown away; Codex's leads to another Cursio's copy that is still there; Cursor
/// Agent's is a link of the person's own into their dotfiles. The first is made again to this window's library without a question, the other two stay as they are, and none of the three
/// is red.
#[cfg(unix)]
#[gpui_kit::test]
fn links_of_earlier_windows_are_made_again_when_their_library_is_gone_and_stay_when_it_is_there_or_is_not_a_library(cx: &mut TestAppContext) {
    let (home, places) = home_of("left-alone-earlier");
    let gone = home.join("cursio-trial-window/home/library/skills/cursio");
    let there = home.join("other-cursio/library/skills/cursio");
    std::fs::create_dir_all(&there).unwrap();
    std::fs::write(there.join("SKILL.md"), "another Cursio's").unwrap();
    let own = home.join("dotfiles/cursio-skill");
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join("SKILL.md"), "mine").unwrap();
    let agents = [(Agent::Claude, &gone), (Agent::Codex, &there), (Agent::Cursor, &own)];
    for (agent, target) in agents {
        folder_of(&home, agent);
        let skills = skills_of(&places, agent).unwrap();
        std::fs::create_dir_all(&skills).unwrap();
        std::os::unix::fs::symlink(target, skills.join("cursio")).unwrap();
    }
    let rows: Vec<Row> = agents.iter().map(|(agent, _)| ready(*agent)).collect();
    let (_guard, handle, view) = welcome_window(cx, rows, Some(places.clone()), WIDE);
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    let heard = std::mem::take(&mut *heard.borrow_mut());
    assert!(matches!(&heard[..], [Heard::Continued { .. }]), "one Continue closes the welcome: {heard:?}");
    assert!(cx.update(|cx| view.read(cx).failed.is_empty()), "nothing is red");
    let link_of = |agent| skills_of(&places, agent).unwrap().join("cursio");
    assert_eq!(std::fs::read_link(link_of(Agent::Claude)).unwrap(), places.library.skill_dir("cursio"), "the link to a gone library leads to this one now");
    assert!(link_of(Agent::Claude).join("SKILL.md").is_file(), "and the agent reads the skill through it");
    assert_eq!(std::fs::read_link(link_of(Agent::Codex)).unwrap(), there, "another Cursio's copy is left alone");
    assert_eq!(std::fs::read_to_string(there.join("SKILL.md")).unwrap(), "another Cursio's");
    assert_eq!(std::fs::read_link(link_of(Agent::Cursor)).unwrap(), own, "so is a link of the person's own");
    assert_eq!(std::fs::read_to_string(own.join("SKILL.md")).unwrap(), "mine");
    finish(&home);
}
