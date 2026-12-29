//! What the Customize view reads of the skills of Gemini CLI and of Grok Build: the folders that each skill is a folder in, with a `SKILL.md` (the study of the agents' skill folders, 2026-12-05). Both cells were
//! `Unknown` until then: a cell that reads a skills folder was taken for the card's `skills_subdir`, which makes the Library link a skill of Cursio's into it, and no page says whether either agent follows a link
//! out of `skills/`. So the cells READ and the cards give none (`customize_tests.rs` names them). Stand-in homes and projects, nothing of the real home, no real agent.

use super::VendorId;
use super::customize::{Base, Cell, Kind, Shape};
use crate::customize::{World, read};
use std::path::Path;

/// The two cards, with the folder that each keeps skills in inside a project.
const BOTH: [(VendorId, &str); 2] = [(VendorId::Gemini, ".gemini/skills"), (VendorId::Grok, ".grok/skills")];

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn skill(name: &str) -> String {
    format!("---\nname: {name}\ndescription: Does {name}\n---\nBe careful.")
}

/// The agent has been here: its folder is there, and holds a file of its own where its card names some (Gemini CLI's folder also holds Antigravity's: `home_marks`).
fn been_here(id: VendorId, folder: &Path) {
    std::fs::create_dir_all(folder).unwrap();
    if id == VendorId::Gemini {
        put(&folder.join("settings.json"), "{}");
    }
}

/// The names of the skills that the agent reads, in the folders of a stand-in home and project.
fn skills_read_by(id: VendorId, home: &Path, project: &Path) -> Vec<String> {
    let list = read(&World::under(home, Some(project)));
    assert!(list.here.contains(&id), "{id:?} has been here: {:?}", list.here);
    let mut names: Vec<String> = list.entries[Kind::Skills.index()].iter().filter(|entry| entry.readers.contains(&id)).map(|entry| entry.name.clone()).collect();
    names.sort();
    names
}

#[test]
fn both_cards_read_the_folders_of_the_study_with_their_own_spots_and_give_no_skill() {
    for (id, in_project) in BOTH {
        let card = id.spec();
        let place = card.customize.skills.place().unwrap_or_else(|| panic!("{}: its skills are read", card.key));
        let spots: Vec<(Base, &str)> = place.spots.iter().map(|spot| (spot.base, spot.path)).collect();
        assert_eq!(
            spots,
            [(Base::Agent, "skills"), (Base::Project, in_project), (Base::Home, ".agents/skills"), (Base::Project, ".agents/skills")],
            "{}: the folder of its own, the project's, and `.agents/skills` of the home and of a project, and no other",
            card.key
        );
        assert!(place.spots.iter().all(|spot| spot.shape == Shape::SkillDirs && !spot.slash), "{}: folders of skills, and the `/` menu is offered none of them", card.key);
        assert!(!place.shared, "{}: its own spots, and not the whole set that several agents share (`.agent/skills` is not named)", card.key);
        assert_eq!(card.customize.unread_reason(Kind::Skills), None, "{}: a kind that is read has no reason to give", card.key);
        // The cell reads and the card gives none: no `skills_subdir`, so the Library and the first screen put no skill of Cursio's there, and the reason that it says it gives none stays.
        assert!(card.skills_subdir.is_none() && card.no_skills_reason.is_some(), "{}", card.key);
        assert!(crate::library::Agent::try_from(id).is_ok(), "{}: an agent of the Library for its servers", card.key);
    }
}

#[test]
fn a_skill_in_each_of_the_four_folders_is_listed_for_the_agent_that_reads_it_and_for_no_other_of_the_two() {
    for (id, in_project) in BOTH {
        let card = id.spec();
        let dir = super::customize_tests::stand_in(&format!("{}-skills", card.key));
        let (home, project) = (dir.join("home"), dir.join("project"));
        let own = card.default_home_in(&home);
        been_here(id, &own);
        put(&own.join("skills/x/SKILL.md"), &skill("x"));
        put(&project.join(in_project).join("p/SKILL.md"), &skill("p"));
        put(&home.join(".agents/skills/h/SKILL.md"), &skill("h"));
        put(&project.join(".agents/skills/a/SKILL.md"), &skill("a"));
        // What it does not read: `.agent/skills` (no `s`), the folder of the other of the two, a folder with no `SKILL.md`, and a file that lies loose in a skills folder.
        let other = BOTH.iter().find(|(other, _)| *other != id).unwrap();
        put(&home.join(".agent/skills/no-s/SKILL.md"), &skill("no-s"));
        put(&project.join(other.1).join("theirs/SKILL.md"), &skill("theirs"));
        put(&own.join("skills/empty/notes.md"), "No skill here.");
        put(&own.join("skills/loose.md"), "Not a folder.");

        assert_eq!(skills_read_by(id, &home, &project), ["a", "h", "p", "x"], "{}: one skill of each of its four folders", card.key);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_home_with_no_skill_says_none_for_both_and_never_that_the_kind_is_not_read() {
    for (id, _) in BOTH {
        let card = id.spec();
        let dir = super::customize_tests::stand_in(&format!("{}-no-skill", card.key));
        let (home, project) = (dir.join("home"), dir.join("project"));
        been_here(id, &card.default_home_in(&home));
        std::fs::create_dir_all(&project).unwrap();
        assert!(skills_read_by(id, &home, &project).is_empty(), "{}: none", card.key);
        assert!(matches!(card.customize.skills, Cell::Has(_)), "{}: a count of none is true of a kind that is read", card.key);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
