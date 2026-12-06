//! What the Customize view reads of the subagents of Gemini CLI and of Antigravity: the `.md` files that lie directly in a folder that each one's guide names (the study of the agents' folders, 2026-12-05). Gemini CLI's
//! are in `agents/` of its own folder and in `.gemini/agents` of a project; Antigravity's are in `.agents/agents` of a project and nowhere else. Both cells were `Unknown`. Stand-in homes and projects, nothing of the real home,
//! no real agent.

use super::VendorId;
use super::customize::{Base, Cell, Kind, MD, Shape};
use crate::customize::{World, read};
use std::path::Path;

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn agent(about: &str) -> String {
    format!("---\ndescription: {about}\n---\nYou are careful.")
}

/// A stand-in home where the agent has been, and an empty project: the folder to remove at the end, the home and the project. Gemini CLI's folder counts as its own where a file of its own is in it (`home_marks`),
/// and Antigravity's is `~/.gemini/antigravity-cli`.
fn stand(id: VendorId, label: &str) -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
    let dir = super::customize_tests::stand_in(&format!("{}-{label}", id.spec().key));
    let (home, project) = (dir.join("home"), dir.join("project"));
    let own = id.spec().default_home_in(&home);
    std::fs::create_dir_all(&own).unwrap();
    if id == VendorId::Gemini {
        put(&own.join("settings.json"), "{}");
    }
    std::fs::create_dir_all(&project).unwrap();
    (dir, home, project)
}

/// The names of the subagents that `id` reads, sorted.
fn subagents_read_by(id: VendorId, home: &Path, project: &Path) -> Vec<String> {
    let list = read(&World::under(home, Some(project)));
    assert!(list.here.contains(&id), "{id:?} has been here: {:?}", list.here);
    let mut names: Vec<String> = list.entries[Kind::Subagents.index()].iter().filter(|entry| entry.readers.contains(&id)).map(|entry| entry.name.clone()).collect();
    names.sort();
    names
}

#[test]
fn the_two_cards_read_the_folders_of_the_study_as_markdown_files_and_the_card_of_antigravity_names_no_folder_of_a_person() {
    let spots = |id: VendorId| -> Vec<(Base, &'static str, Shape, bool)> {
        let place = id.spec().customize.subagents.place().unwrap_or_else(|| panic!("{}: its subagents are read", id.spec().key));
        assert!(!place.shared && place.also_reads.is_empty(), "{}: its own spots", id.spec().key);
        place.spots.iter().map(|spot| (spot.base, spot.path, spot.shape, spot.slash)).collect()
    };
    assert_eq!(spots(VendorId::Gemini), [(Base::Agent, "agents", MD, false), (Base::Project, ".gemini/agents", MD, false)], "its own folder's `agents/` and a project's `.gemini/agents`");
    assert_eq!(spots(VendorId::Antigravity), [(Base::Project, ".agents/agents", MD, false)], "a project's `.agents/agents` only");
    for id in [VendorId::Gemini, VendorId::Antigravity] {
        assert_eq!(id.spec().customize.unread_reason(Kind::Subagents), None, "{}: a kind that is read has no reason to give", id.spec().key);
        assert!(matches!(id.spec().customize.plugins, Cell::Unknown), "{}: its plugins stay as they were", id.spec().key);
    }
}

#[test]
fn a_file_in_agents_of_a_project_is_listed_for_antigravity_and_one_in_dot_gemini_agents_for_gemini() {
    let (dir, home, project) = stand(VendorId::Antigravity, "project");
    put(&project.join(".agents/agents/a.md"), &agent("Does a"));
    assert_eq!(subagents_read_by(VendorId::Antigravity, &home, &project), ["a"]);
    let _ = std::fs::remove_dir_all(&dir);

    let (dir, home, project) = stand(VendorId::Gemini, "project");
    put(&project.join(".gemini/agents/b.md"), &agent("Does b"));
    assert_eq!(subagents_read_by(VendorId::Gemini, &home, &project), ["b"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn gemini_reads_the_agents_of_its_own_folder_too_and_names_each_by_its_file_with_the_scope_it_was_found_in() {
    let (dir, home, project) = stand(VendorId::Gemini, "both");
    let own = VendorId::Gemini.spec().default_home_in(&home);
    put(&own.join("agents/mine.md"), &agent("A person's own"));
    put(&project.join(".gemini/agents/ours.md"), &agent("The project's"));
    let list = read(&World::under(&home, Some(&project)));
    let found = |name: &str| list.entries[Kind::Subagents.index()].iter().find(|entry| entry.name == name).unwrap_or_else(|| panic!("no {name}"));
    assert_eq!(found("mine").scope, crate::customize::Scope::User);
    assert_eq!(found("ours").scope, crate::customize::Scope::Project);
    assert_eq!(found("ours").about, "The project's");
    assert_eq!(subagents_read_by(VendorId::Gemini, &home, &project), ["mine", "ours"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn each_reads_only_its_own_folders_and_nothing_that_is_not_a_markdown_file_that_lies_in_them() {
    let (dir, home, project) = stand(VendorId::Antigravity, "not-read");
    // Antigravity does not read: another spelling of the project's folder, the folders of Gemini CLI (its own folder sits inside Gemini CLI's, and the two share nothing here), a folder of a person's own, a file that is
    // not markdown, a folder that holds an agent, and a file a level down.
    put(&project.join(".agent/agents/old.md"), &agent("Old spelling"));
    put(&project.join("_agents/agents/under.md"), &agent("Underscore"));
    put(&project.join(".gemini/agents/theirs.md"), &agent("Gemini's"));
    put(&home.join(".gemini/agents/theirs-too.md"), &agent("Gemini's, a person's"));
    put(&home.join(".gemini/config/agents/mine.md"), &agent("A person's own"));
    put(&home.join(".agents/agents/home.md"), &agent("Of the home"));
    put(&project.join(".agents/agents/notes.txt"), "Not markdown.");
    put(&project.join(".agents/agents/folder/AGENT.md"), &agent("In a folder"));
    put(&project.join(".agents/agents/deep/er.md"), &agent("Deeper"));
    put(&project.join(".agents/agents/yes.md"), &agent("The one"));
    assert_eq!(subagents_read_by(VendorId::Antigravity, &home, &project), ["yes"]);
    let _ = std::fs::remove_dir_all(&dir);

    let (dir, home, project) = stand(VendorId::Gemini, "not-read");
    put(&project.join(".agents/agents/theirs.md"), &agent("Antigravity's"));
    put(&home.join(".agents/agents/theirs-too.md"), &agent("Of the home"));
    put(&project.join("agents/plain.md"), &agent("No `.gemini`"));
    put(&project.join(".gemini/agents/notes.txt"), "Not markdown.");
    put(&project.join(".gemini/agents/folder/AGENT.md"), &agent("In a folder"));
    put(&project.join(".gemini/agents/yes.md"), &agent("The one"));
    assert_eq!(subagents_read_by(VendorId::Gemini, &home, &project), ["yes"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_project_with_no_subagent_says_none_for_both_and_never_that_the_kind_is_not_read() {
    for id in [VendorId::Gemini, VendorId::Antigravity] {
        let (dir, home, project) = stand(id, "none");
        assert!(subagents_read_by(id, &home, &project).is_empty(), "{}: none", id.spec().key);
        assert!(matches!(id.spec().customize.subagents, Cell::Has(_)), "{}: a count of none is true of a kind that is read", id.spec().key);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
