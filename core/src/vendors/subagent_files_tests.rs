//! The subagent files of Claude Code that `@agent-NAME` names (`library::discover_agents`, which reads `customize::subagent_places`): the project's `.claude/agents` first, then the person's
//! own `agents` folder; a file's own `name:`, else its stem; what is no markdown or is hidden is no agent; and a place that the card does not name is not read.

use super::VendorId;
use crate::library::{NativeSource, discover_agents};
use crate::testkit::scratch::fresh;
use std::path::Path;

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn scratch_places() -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = fresh("agent-files");
    let (project, home) = (dir.join("project"), dir.join("home"));
    put(&project.join(".claude/agents/reviewer.md"), "---\nname: reviewer\ndescription: Reads a change for faults\ntools: Read\n---\nYou review.\n");
    put(&project.join(".claude/agents/Code_Fixer.md"), "---\ndescription: Mends what the review found\n---\nYou mend.\n");
    put(&project.join(".claude/agents/writer.md"), "You write the docs.\n\nMore.\n");
    put(&project.join(".claude/agents/notes.txt"), "not an agent");
    put(&project.join(".claude/agents/.hidden.md"), "---\nname: hidden\n---\nNo.\n");
    put(&home.join(".claude/agents/planner.md"), "---\nname: planner\ndescription: Plans the work\n---\nYou plan.\n");
    (project, home)
}

#[test]
fn the_agent_files_of_the_project_and_then_of_the_home_are_read_by_their_names_and_what_they_say_of_themselves() {
    let (project, home) = scratch_places();
    let found = discover_agents(VendorId::Claude, Some(&project), &home);
    let seen: Vec<(&str, &str, bool)> = found.iter().map(|item| (item.name.as_str(), item.description.as_str(), item.project_scoped)).collect();
    assert_eq!(
        seen,
        [
            ("code-fixer", "Mends what the review found", true),
            ("reviewer", "Reads a change for faults", true),
            ("writer", "You write the docs.", true),
            ("planner", "Plans the work", false),
        ],
        "a name is the file's own or its stem, in the letters that `@agent-NAME` takes; the one with no description says its first line; a text file and a hidden one are not agents"
    );
    assert!(found.iter().all(|item| item.source == NativeSource::Claude), "they are Claude's, whichever folder they were in");
}

#[test]
fn a_thread_with_no_folder_reads_the_home_alone_and_a_folder_with_none_of_them_has_none() {
    let (project, home) = scratch_places();
    let names = |found: Vec<crate::library::NativeItem>| found.into_iter().map(|item| item.name).collect::<Vec<_>>();
    assert_eq!(names(discover_agents(VendorId::Claude, None, &home)), ["planner"]);
    assert_eq!(names(discover_agents(VendorId::Claude, Some(&project), &fresh("agent-files-home-none"))), ["code-fixer", "reviewer", "writer"], "a home with no folder of agents adds none");
    assert!(discover_agents(VendorId::Claude, Some(&fresh("agent-files-none")), &fresh("agent-files-none-home")).is_empty());
}
