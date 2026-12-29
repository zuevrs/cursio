//! What the Customize view reads of Codex's custom agents: TOML files, one agent each, in `agents` of its folder and in `.codex/agents` of a project (the page of its subagents). The agent
//! is called by the `name` in its file, which that page names the source of truth, and the view says its `description`; the instructions in the file are never read out, and a file that is not
//! valid TOML is listed by its file name with nothing said of it. Stand-in homes, nothing of the real home, no real agent.

use super::VendorId;
use super::customize::{Base, Kind, Standing};
use crate::customize::{Customize, Entry, Scope, World, read};
use std::fs;
use std::path::{Path, PathBuf};

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cursio-customize-codex-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn agents(list: &Customize) -> Vec<&Entry> {
    let mut found: Vec<&Entry> = list.entries[Kind::Subagents.index()].iter().filter(|entry| entry.agent == Some(VendorId::Codex)).collect();
    found.sort_by(|a, b| (a.scope, &a.name).cmp(&(b.scope, &b.name)));
    found
}

fn named<'a>(list: &'a Customize, name: &str) -> &'a Entry {
    agents(list).into_iter().find(|entry| entry.name == name).unwrap_or_else(|| panic!("no {name} among {:?}", agents(list).iter().map(|entry| &entry.name).collect::<Vec<_>>()))
}

const INSTRUCTIONS: &str = "Review like an owner and never print this line.";

fn good(name: &str, description: &str) -> String {
    format!("name = \"{name}\"\ndescription = \"{description}\"\nmodel = \"gpt-5.4\"\ndeveloper_instructions = \"\"\"\n{INSTRUCTIONS}\n\"\"\"\n")
}

#[test]
fn the_card_reads_the_two_folders_of_custom_agents_and_offers_nothing_from_them_to_the_menu() {
    let card = VendorId::Codex.spec();
    assert_eq!(card.customize.cell(Kind::Subagents).standing(), Standing::Reads);
    let place = card.customize.cell(Kind::Subagents).place().expect("read");
    assert_eq!(place.spots.iter().map(|spot| (spot.base, spot.path)).collect::<Vec<_>>(), [(Base::Agent, "agents"), (Base::Project, ".codex/agents")]);
    assert!(place.spots.iter().all(|spot| !spot.slash), "an agent is not typed as a command in a Thread");
    assert_eq!(card.customize.unread_reason(Kind::Subagents), None, "a kind that is read has no reason for not being read");
    // Its plugins are still not read: no folder of them was read from its documents.
    assert_eq!(card.customize.cell(Kind::Plugins).standing(), Standing::DoesNotRead);
}

#[test]
fn two_good_files_and_one_broken_are_listed_in_the_persons_place_and_in_the_projects() {
    let dir = folder("agents");
    let (home, project) = (dir.join("home"), dir.join("project"));
    let codex = VendorId::Codex.spec().default_home_in(&home);
    // The page's own habit: the file is named with dashes and the agent with an underscore, and the `name` is the one that counts.
    put(&codex.join("agents/pr-explorer.toml"), &good("pr_explorer", "Read-only explorer for gathering evidence before changes are proposed."));
    put(&codex.join("agents/reviewer.toml"), &good("reviewer", "PR reviewer focused on correctness, security, and missing tests."));
    put(&codex.join("agents/broken.toml"), "name = \"broken\ndescription = not a string at all\n[[[\n");
    put(&project.join(".codex/agents/tester.toml"), &good("tester", "Runs the tests of the project."));
    put(&project.join(".codex/agents/half.toml"), "this is not toml = = =\n");
    // What it does not read from those folders: a file that is not TOML, and a folder inside them.
    put(&codex.join("agents/notes.md"), "Not an agent.\n");
    put(&codex.join("agents/nested/deep.toml"), &good("deep", "Not read."));

    let list = read(&World::under(&home, Some(&project)));
    assert!(list.here.contains(&VendorId::Codex), "{:?}", list.here);
    let found = agents(&list);
    assert_eq!(found.iter().map(|entry| (entry.scope, entry.name.as_str())).collect::<Vec<_>>(), [
        (Scope::User, "broken"),
        (Scope::User, "pr_explorer"),
        (Scope::User, "reviewer"),
        (Scope::Project, "half"),
        (Scope::Project, "tester"),
    ]);
    assert_eq!(named(&list, "pr_explorer").about, "Read-only explorer for gathering evidence before changes are proposed.");
    assert_eq!(named(&list, "reviewer").about, "PR reviewer focused on correctness, security, and missing tests.");
    assert_eq!(named(&list, "tester").about, "Runs the tests of the project.");
    // A file that does not parse is listed by its file name and says nothing: no description is guessed from lines that may be part of a broken value.
    for broken in ["broken", "half"] {
        assert_eq!(named(&list, broken).about, "", "{broken}");
    }
    // Nothing of the instructions is kept anywhere in what the view is given.
    for entry in &found {
        assert!(!entry.name.contains(INSTRUCTIONS) && !entry.about.contains(INSTRUCTIONS) && !entry.note.contains(INSTRUCTIONS), "{}", entry.name);
    }
    // The agent's own folder is read for subagents only: a kind that Cursio still does not read draws nothing for Codex.
    assert!(list.entries[Kind::Plugins.index()].iter().all(|entry| entry.agent != Some(VendorId::Codex)));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_file_whose_name_is_no_string_or_is_missing_is_listed_by_its_file_name_with_its_description() {
    let dir = folder("names");
    let (home, project) = (dir.join("home"), dir.join("project"));
    let codex = VendorId::Codex.spec().default_home_in(&home);
    put(&codex.join("agents/numbered.toml"), "name = 3\ndescription = \"Has a number for a name.\"\ndeveloper_instructions = \"x\"\n");
    put(&codex.join("agents/unnamed.toml"), "description = \"Has no name at all.\"\ndeveloper_instructions = \"x\"\n");
    // The long file whose instructions come first and run past the head that other files are read by: its name and description are still its own.
    let long = format!("developer_instructions = \"\"\"\n{}\n\"\"\"\nname = \"long_one\"\ndescription = \"Instructions first.\"\n", "a line of the instructions\n".repeat(400));
    assert!(long.len() > crate::customize::MOST_HEAD, "the file is longer than a head");
    put(&codex.join("agents/long.toml"), &long);
    fs::create_dir_all(&project).unwrap();

    let list = read(&World::under(&home, Some(&project)));
    assert_eq!(named(&list, "numbered").about, "Has a number for a name.");
    assert_eq!(named(&list, "unnamed").about, "Has no name at all.");
    assert_eq!(named(&list, "long_one").about, "Instructions first.");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_home_with_no_agents_folder_and_a_project_with_none_say_nothing_of_it() {
    let dir = folder("none");
    let (home, project) = (dir.join("home"), dir.join("project"));
    fs::create_dir_all(VendorId::Codex.spec().default_home_in(&home)).unwrap();
    fs::create_dir_all(&project).unwrap();
    let list = read(&World::under(&home, Some(&project)));
    assert!(agents(&list).is_empty());
    let _ = fs::remove_dir_all(&dir);
}
