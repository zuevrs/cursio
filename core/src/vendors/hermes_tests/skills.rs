//! What the Customize view reads of the skills of Hermes Agent: its page keeps each skill one level below a CATEGORY folder (`~/.hermes/skills/mlops/axolotl/SKILL.md`), so the card's cell reads each of its places
//! and the folders in it (`Shape::SkillCategories`). Stand-in homes and projects, nothing of the real home, no real agent.

use super::hermes;
use crate::customize::{Customize, MOST_PER_AGENT, World, read};
use crate::vendors::VendorId;
use crate::vendors::customize::{Base, Cell, Kind, Shape};
use std::path::{Path, PathBuf};

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A skill with no name in its head, so that the name it is listed by is its folder's.
const PLAIN: &str = "Train it.";

/// A stand-in home where Hermes Agent has been (its folder is there) and an empty project: the folder to remove at the end, the home, the project.
fn stand(label: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = crate::vendors::customize_tests::stand_in(&format!("hermes-skills-{label}"));
    let (home, project) = (dir.join("home"), dir.join("project"));
    std::fs::create_dir_all(hermes().default_home_in(&home)).unwrap();
    std::fs::create_dir_all(&project).unwrap();
    (dir, home, project)
}

fn listed(home: &Path, project: &Path) -> Customize {
    let list = read(&World::under(home, Some(project)));
    assert!(list.here.contains(&VendorId::Hermes), "Hermes Agent has been here: {:?}", list.here);
    list
}

/// The names of the skills that Hermes Agent reads, sorted.
fn names_read(list: &Customize) -> Vec<String> {
    let mut names: Vec<String> =
        list.entries[Kind::Skills.index()].iter().filter(|entry| entry.readers.contains(&VendorId::Hermes)).map(|entry| entry.name.clone()).collect();
    names.sort();
    names
}

#[test]
fn its_skills_are_read_from_the_three_folders_its_page_names_below_a_category_and_the_card_gives_no_skill() {
    let card = hermes();
    let place = card.customize.skills.place().expect("its skills are read");
    let spots: Vec<(Base, &str)> = place.spots.iter().map(|spot| (spot.base, spot.path)).collect();
    assert_eq!(
        spots,
        [(Base::Agent, "skills"), (Base::Project, ".hermes/skills"), (Base::Project, ".agents/skills")],
        "its own folder, and the two that its page names for a project: `.agents/skills` of the home is not named"
    );
    assert!(place.spots.iter().all(|spot| spot.shape == Shape::SkillCategories), "the level of categories is read in all three");
    // Mended to the NEW fact (its skills in the `/` menu of its Thread): the agent's own folder is offered to the `/` menu as well, since Hermes advertises no skill and runs a typed `/NAME`; the two folders of a project
    // are only listed, for its page says that a project's skills load where the person has trusted the project. The pin said that the `/` menu was offered none of it.
    assert_eq!(place.spots.iter().map(|spot| spot.slash).collect::<Vec<_>>(), [true, false, false]);
    assert!(!place.shared, "its own spots, and not the whole set that several agents share (`.agent/skills` is not named)");
    assert_eq!(card.customize.unread_reason(Kind::Skills), None, "a kind that is read has no reason to give");
    // The cell reads and the card gives none: the page does not say whether a link that leaves `skills/` is followed, so no skill of Cursio's is put there, and no reason is said that it has no folder.
    assert!(card.skills_subdir.is_none() && card.no_skills_reason.is_none());
}

#[test]
fn skills_one_level_below_a_category_are_listed_by_the_name_of_their_own_folder_and_never_the_categorys() {
    let (dir, home, project) = stand("categories");
    let own = hermes().default_home_in(&home);
    put(&own.join("skills/mlops/axolotl/SKILL.md"), PLAIN);
    put(&own.join("skills/mlops/vllm/SKILL.md"), PLAIN);
    // The same name below two categories is two skills, for each category is entered.
    put(&own.join("skills/devops/deploy/SKILL.md"), PLAIN);
    put(&own.join("skills/web/deploy/SKILL.md"), PLAIN);

    let list = listed(&home, &project);
    assert_eq!(names_read(&list), ["axolotl", "deploy", "deploy", "vllm"], "the skills, and neither `mlops`, `devops` nor `web`");
    let axolotl = list.entries[Kind::Skills.index()].iter().find(|entry| entry.name == "axolotl").expect("axolotl");
    let file = axolotl.file.as_ref().expect("a skill is a file");
    assert!(file.ends_with(Path::new("skills").join("mlops").join("axolotl").join("SKILL.md")), "{file:?}");
    assert_eq!(axolotl.agent, Some(VendorId::Hermes), "found in the folder of Hermes Agent");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_skill_that_lies_in_the_folder_itself_is_listed_too_for_hermes_loads_one_that_is_not_in_a_category() {
    let (dir, home, project) = stand("flat");
    let own = hermes().default_home_in(&home);
    put(&own.join("skills/mine/SKILL.md"), PLAIN);
    put(&own.join("skills/mlops/axolotl/SKILL.md"), PLAIN);
    assert_eq!(names_read(&listed(&home, &project)), ["axolotl", "mine"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_category_that_holds_no_skill_lists_none_and_nothing_deeper_than_a_category_is_read() {
    let (dir, home, project) = stand("empty");
    let own = hermes().default_home_in(&home);
    // An empty category, a category that holds only notes, a folder in a category that has no `SKILL.md` (a backup of one), a loose file, a skill one level too deep, and a hidden category (where the hub keeps
    // what it has installed).
    std::fs::create_dir_all(own.join("skills/empty")).unwrap();
    put(&own.join("skills/notes/readme.md"), "Not a skill.");
    put(&own.join("skills/notes/more/SKILL.md.bak"), "Not a skill either.");
    put(&own.join("skills/loose.md"), "Not a folder.");
    put(&own.join("skills/mlops/deep/er/SKILL.md"), PLAIN);
    put(&own.join("skills/.hub/hidden/SKILL.md"), PLAIN);

    let list = listed(&home, &project);
    assert!(names_read(&list).is_empty(), "none: {:?}", names_read(&list));
    assert!(matches!(hermes().customize.skills, Cell::Has(_)), "a count of none is true of a kind that is read");
    assert!(list.entries[Kind::Skills.index()].iter().all(|entry| !entry.readers.contains(&VendorId::Hermes)), "no entry that Hermes Agent reads");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_projects_folders_are_read_the_same_way_and_the_homes_agents_folder_and_a_projects_agent_folder_are_not() {
    let (dir, home, project) = stand("project");
    put(&project.join(".hermes/skills/devops/deploy/SKILL.md"), PLAIN);
    put(&project.join(".agents/skills/web/browse/SKILL.md"), PLAIN);
    put(&project.join(".agents/skills/flat/SKILL.md"), PLAIN);
    // What its page does not name: the home's `.agents/skills` (flat or below a category) and `.agent/skills` of a project (no `s`).
    put(&home.join(".agents/skills/h/SKILL.md"), PLAIN);
    put(&home.join(".agents/skills/cat/h2/SKILL.md"), PLAIN);
    put(&project.join(".agent/skills/no-s/SKILL.md"), PLAIN);

    assert_eq!(names_read(&listed(&home, &project)), ["browse", "deploy", "flat"], "the project's two folders, each with its categories");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_of_more_categories_than_the_cap_is_cut_with_a_note_and_a_skill_below_the_cut_is_not_listed() {
    let (dir, home, project) = stand("cap");
    let own = hermes().default_home_in(&home);
    // Empty categories enough to pass the cap, then the last one by name holds a skill: the walk stopped before it.
    for n in 0..MOST_PER_AGENT + 5 {
        std::fs::create_dir_all(own.join(format!("skills/c{n:04}"))).unwrap();
    }
    put(&own.join(format!("skills/c{:04}/last/SKILL.md", MOST_PER_AGENT + 4)), PLAIN);
    put(&own.join("skills/c0000/first/SKILL.md"), PLAIN);

    let list = listed(&home, &project);
    assert_eq!(names_read(&list), ["first"], "the first categories, by name");
    let cuts: Vec<_> = list.notes.iter().filter(|note| note.agent == Some(VendorId::Hermes) && note.kind == Kind::Skills).collect();
    assert_eq!(cuts.len(), 1, "one note that the list is cut: {:?}", list.notes);
    let _ = std::fs::remove_dir_all(&dir);
}
