//! The words of the tools that work in a pane's project (b855, C95). A model that read `git_status` ("What changed in the project") put a `path`
//! or a `cwd` of its own in the call, and a strict tool refused the call by that name: nothing in the tool's words said that it works in the
//! project of the pane the model runs in, and that another project is named with `project` (and another computer with `machine`). Every strict
//! tool that takes `project` now ends its words with the same sentence, and a tool that takes a `path` says that the path is inside the project and
//! not a place on the disk. One test walks every tool, so a tool that is added later without the sentence fails here by its name.

use super::*;

/// What every strict tool that takes `project` ends its words with.
const WORKS_HERE: &str = "It works in this pane's project; name another with project and machine.";
/// What a tool that takes a `path` says of it (the argument's own words say it too: `from_root!`).
const PATH_IS_INSIDE: &str = "`path` is a file or folder inside the project, not a place on the disk.";

#[test]
fn every_strict_tool_that_takes_a_project_ends_its_words_with_where_it_works_and_the_ones_with_a_path_say_it_is_inside_the_project() {
    let mut walked = Vec::new();
    for tool in all_tools(&Options::default()) {
        let takes = |name: &str| tool.args.iter().any(|arg| arg.name == name);
        if !(tool.strict && takes("project")) {
            continue;
        }
        walked.push(tool.name);
        assert!(tool.about.ends_with(WORKS_HERE), "{} takes `project` and its words do not end with: {WORKS_HERE}\nthey are: {}", tool.name, tool.about);
        assert_eq!(tool.about.matches(WORKS_HERE).count(), 1, "{} says it twice", tool.name);
        if takes("path") {
            assert!(tool.about.contains(PATH_IS_INSIDE), "{} takes a `path` and does not say: {PATH_IS_INSIDE}\nits words are: {}", tool.name, tool.about);
        }
        if takes("paths") {
            assert!(tool.about.contains("project's root"), "{} takes `paths` and does not say where they begin: {}", tool.name, tool.about);
        }
    }
    // The tools that look at, change and publish the project, as they were when this was written: a tool that is gone is a decision to read here.
    for name in [
        "worktree_list", "worktree_new", "worktree_archive", "git_status", "git_diff", "project_files", "project_read", "git_commit", "git_push", "pr_create",
        "checks",
    ] {
        assert!(walked.contains(&name), "{name} is not a strict tool that takes `project` any more: {walked:?}");
    }
}

#[test]
fn a_tool_that_takes_no_project_is_not_given_the_sentence_and_nothing_else_has_it() {
    for tool in all_tools(&Options::default()) {
        let takes_project = tool.args.iter().any(|arg| arg.name == "project");
        if !takes_project {
            assert!(!tool.about.contains("name another with project"), "{} takes no `project` and says it does", tool.name);
        }
    }
    // `thread_read` is strict and is the pane's own project only: the server puts the project in, so the tool has no `project` to name another with.
    let thread_read = all_tools(&Options::default()).into_iter().find(|tool| tool.name == "thread_read").expect("thread_read");
    assert!(thread_read.strict && !thread_read.args.iter().any(|arg| arg.name == "project"));
    assert!(thread_read.about.contains("Only a Thread of the project of the pane you run in is read"));
}
