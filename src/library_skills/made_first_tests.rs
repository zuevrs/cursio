//! The plan of an agent whose folder is not there yet (`skills_plan_made`) is the plan that is made once the folder is: the first run makes the folder and plans after it, and a dry run
//! of that cannot see a folder that it is about to make. Every folder here is the test's own.

use super::*;
use crate::testkit::scratch::Scratch;

/// A library with the skill `pdf` and a home in which no agent has a folder yet.
fn world(name: &str) -> (Scratch, Folders, Library) {
    let root = Scratch::new(name);
    root.create();
    let folders = Folders::under(&root.join("home"));
    let library = Library::at(root.join("lib"));
    library.add_skill("pdf", "Make a PDF", "Step one", false).unwrap();
    (root, folders, library)
}

fn names() -> Vec<String> {
    vec!["pdf".to_string()]
}

#[test]
fn the_plan_before_the_folder_is_made_is_the_plan_after_it_is() {
    let (_root, folders, library) = world("made-first");
    // The plan of a folder that is not there says that the agent is not: the reason for asking as of an agent that has made it.
    let not_here = skills_plan(&library, Agent::Claude, &folders, &names(), false);
    assert!(not_here.note.is_some() && not_here.steps.is_empty(), "{:?}", not_here.note);
    // The agents that read skills and are not asked for a file of their own in their folder to be here: the first run's own plan is theirs.
    let agents: Vec<Agent> = Agent::all().iter().copied().filter(|agent| folders.skills_dir(*agent).is_some() && agent.spec().folder_is_its_own(folders.folder(*agent))).collect();
    assert!(agents.len() >= 5, "the agents that read skills are the ones this test is about: {agents:?}");
    for agent in agents {
        let before = skills_plan_made(&library, agent, &folders, &names());
        assert!(matches!(before.steps.as_slice(), [Step::Link { .. }]), "{agent:?}: {:?}", before.steps);
        std::fs::create_dir_all(folders.folder(agent)).unwrap();
        let after = skills_plan(&library, agent, &folders, &names(), false);
        assert_eq!(before.steps, after.steps, "{agent:?}");
        assert_eq!(before.dir, after.dir, "{agent:?}");
        assert_eq!(before.note, after.note, "{agent:?}");
    }
}

#[test]
fn claude_code_with_no_folder_yet_still_takes_opencodes_own_link_away() {
    let (_root, folders, library) = world("made-first-give-way");
    // OpenCode was set up alone, and has a link of its own.
    std::fs::create_dir_all(folders.folder(Agent::OpenCode)).unwrap();
    let alone = skills_plan(&library, Agent::OpenCode, &folders, &names(), false);
    let lines = apply(&alone);
    assert!(lines.iter().all(|line| !line.bad), "{:?}: {lines:?}", alone.steps);

    let before = skills_plan_made(&library, Agent::Claude, &folders, &names());
    assert!(matches!(before.steps.as_slice(), [Step::Link { .. }, Step::GiveWay { .. }]), "{:?}", before.steps);
    std::fs::create_dir_all(folders.folder(Agent::Claude)).unwrap();
    let after = skills_plan(&library, Agent::Claude, &folders, &names(), false);
    assert_eq!(before.steps, after.steps, "the other agent's link goes in the plan that is made before the folder is, as it does in the one made after");
}
