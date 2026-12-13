//! What the `/` menu of a Hermes Agent Thread offers of its skills: they lie one level below a category folder of its own folder, it advertises none (`available_commands_update` has the same 14 commands with
//! a skill in the home and without), and a skill typed as `/NAME` is run by its adapter. Stand-in homes and projects, nothing of the real home, no real agent.

use super::hermes;
use crate::chat_offer::{own_source, skills};
use crate::library::{NativeKind, NativeSource, discover_native};
use std::path::{Path, PathBuf};

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A skill file whose head names it and says what it is for.
fn skill(name: &str, about: &str) -> String {
    format!("---\nname: {name}\ndescription: {about}\n---\nDo it.")
}

/// A stand-in home where Hermes Agent has been and an empty project: the folder to remove at the end, the home, the project.
fn stand(label: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = crate::vendors::customize_tests::stand_in(&format!("hermes-slash-{label}"));
    let (home, project) = (dir.join("home"), dir.join("project"));
    std::fs::create_dir_all(hermes().default_home_in(&home)).unwrap();
    std::fs::create_dir_all(&project).unwrap();
    (dir, home, project)
}

/// The names of the rows that the `/` menu of a Thread of the agent called `who` offers, sorted, with whether each goes along as a file. The plugins that the process's own Library has enabled are not the stand-in's.
fn offered(home: &Path, project: &Path, who: &str) -> Vec<(String, bool)> {
    let mut rows: Vec<(String, bool)> =
        skills(&discover_native(Some(project), home), who).into_iter().filter(|row| row.badge != "Plugin").map(|row| (row.name, row.foreign)).collect();
    rows.sort();
    rows
}

#[test]
fn the_skills_of_its_folder_are_in_its_slash_menu_by_their_own_names_and_typed_as_they_are() {
    let (dir, home, project) = stand("own");
    let own = hermes().default_home_in(&home);
    put(&own.join("skills/mlops/axolotl/SKILL.md"), &skill("axolotl", "Fine-tune a model with Axolotl"));
    put(&own.join("skills/web/browse/SKILL.md"), "Opens a page.");
    put(&own.join("skills/mine/SKILL.md"), &skill("mine", "A skill that lies in the folder itself"));

    let found = discover_native(Some(&project), &home);
    let mine: Vec<_> = found.iter().filter(|item| item.source == NativeSource::Hermes).collect();
    assert_eq!(mine.len(), 3, "{found:?}");
    assert!(mine.iter().all(|item| item.kind == NativeKind::Skill && !item.project_scoped), "{mine:?}");
    assert_eq!(mine[0].source.tag(), "[Hermes]");

    let menu = offered(&home, &project, hermes().display_name);
    assert_eq!(
        menu,
        [("axolotl".to_string(), false), ("browse".to_string(), false), ("mine".to_string(), false)],
        "the names of the skills and never of their categories, each typed as it is (none of them goes along as a file)"
    );
    assert_eq!(own_source(hermes().display_name), Some(NativeSource::Hermes));
    let axolotl = skills(&found, hermes().display_name).into_iter().find(|row| row.name == "axolotl").expect("axolotl");
    assert_eq!((axolotl.about.as_str(), axolotl.badge.as_str()), ("Fine-tune a model with Axolotl", "Hermes"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn nothing_deeper_than_a_category_and_no_hidden_folder_is_offered() {
    let (dir, home, project) = stand("deep");
    let own = hermes().default_home_in(&home);
    put(&own.join("skills/mlops/deep/er/SKILL.md"), "Too deep.");
    put(&own.join("skills/.hub/hidden/SKILL.md"), "Hidden.");
    put(&own.join("skills/notes/readme.md"), "Not a skill.");
    std::fs::create_dir_all(own.join("skills/empty")).unwrap();
    put(&own.join("skills/mlops/axolotl/SKILL.md"), "Trains.");

    assert_eq!(offered(&home, &project, hermes().display_name), [("axolotl".to_string(), false)]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_folders_of_a_project_are_not_offered_where_the_agent_loads_them_only_for_a_project_that_was_trusted() {
    let (dir, home, project) = stand("project");
    put(&project.join(".hermes/skills/devops/deploy/SKILL.md"), "Deploys.");
    put(&hermes().default_home_in(&home).join("skills/mlops/axolotl/SKILL.md"), "Trains.");
    // The shared folder of a project is every agent's, and goes along as a file for an agent that does not know it as its own (`[Project]`).
    put(&project.join(".agents/skills/shared/SKILL.md"), "Shared.");

    assert_eq!(
        offered(&home, &project, hermes().display_name),
        [("axolotl".to_string(), false), ("shared".to_string(), false)],
        "its own folder and the shared one of the project, and not the project's `.hermes/skills`"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn another_agents_thread_does_not_list_them_though_a_hermes_thread_lists_the_skills_of_the_others() {
    let (dir, home, project) = stand("others");
    put(&hermes().default_home_in(&home).join("skills/mlops/axolotl/SKILL.md"), "Trains.");
    put(&home.join(".claude/skills/ship/SKILL.md"), &skill("ship", "Ship a change"));

    assert_eq!(offered(&home, &project, "Claude Code"), [("ship".to_string(), false)], "a Claude Thread has its own and none of the hundred that Hermes Agent seeds");
    assert_eq!(
        offered(&home, &project, hermes().display_name),
        [("axolotl".to_string(), false), ("ship".to_string(), true)],
        "a Hermes Thread has its own as typed, and a skill of another agent goes along as its file"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_of_more_categories_than_the_cap_enters_the_first_and_stops() {
    let (dir, home, project) = stand("cap");
    let own = hermes().default_home_in(&home);
    for n in 0..520 {
        std::fs::create_dir_all(own.join(format!("skills/c{n:04}"))).unwrap();
    }
    put(&own.join("skills/c0000/first/SKILL.md"), "First.");
    put(&own.join("skills/c0519/last/SKILL.md"), "Last.");

    assert_eq!(offered(&home, &project, hermes().display_name), [("first".to_string(), false)], "the categories after the 500th are not entered");
    let _ = std::fs::remove_dir_all(&dir);
}
