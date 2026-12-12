//! Taking a thing out of the library: what `remove --dry-run` says first (every path, and nothing is written), what the removal takes back from the agents (only what
//! Cursio gave them), and that a second removal finds nothing and touches nothing. Each test has a home of its own, with a folder for three agents in it.

use super::*;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> (PathBuf, Folders, Library) {
    let home = std::env::temp_dir().join(format!("cursio-library-remove-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    for folder in [".claude", ".codex", ".cursor"] {
        std::fs::create_dir_all(home.join(folder)).unwrap();
    }
    let home = crate::os_fs::canonical(&home).unwrap();
    (home.clone(), Folders::under(&home), Library::at(home.join("lib")))
}

fn run(library: &Library, folders: &Folders, line: &str) -> (i32, String, String) {
    let mut said = Said::default();
    let code = run_with(library, folders, &crate::library::split_words(line).unwrap(), &mut said);
    (code, said.out, said.err)
}

/// Every file and link under `root`: where it is, and what is in it or where it leads. What a look must leave as it found it.
fn snapshot(root: &Path) -> BTreeMap<PathBuf, String> {
    fn walk(folder: &Path, out: &mut BTreeMap<PathBuf, String>) {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let kind = std::fs::symlink_metadata(&path).unwrap().file_type();
            if kind.is_symlink() {
                out.insert(path.clone(), format!("a link to {}", std::fs::read_link(&path).unwrap().display()));
            } else if kind.is_dir() {
                out.insert(path.clone(), "a folder".to_string());
                walk(&path, out);
            } else {
                out.insert(path.clone(), String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, &mut out);
    out
}

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// What the person has made in the agents' folders before Cursio gave them anything: a skill of Claude Code's, and Cursor's list of servers with one in it.
const MINE_SKILL: &str = "---\nname: mine\ndescription: my own\n---\nMy own steps\n";
const MINE_SERVERS: &str = "{\"mcpServers\":{\"mine\":{\"command\":\"mine\"}},\n \"theme\" :   \"dark\"}";

fn given(name: &str) -> (PathBuf, Folders, Library) {
    let (home, folders, library) = fixture(name);
    put(&folders.claude.join("skills").join("mine").join("SKILL.md"), MINE_SKILL);
    put(&folders.cursor.join("mcp.json"), MINE_SERVERS);
    for line in [
        "add skill pdf --text Steps --description 'Make a PDF'",
        "add prompt review --text 'Review the diff'",
        "add server docs --env TOKEN=abc -- npx -y docs",
        "install skill pdf",
        "install server docs",
    ] {
        let (code, out, err) = run(&library, &folders, line);
        assert_eq!((code, err.as_str()), (0, ""), "{line}: {out}");
    }
    (home, folders, library)
}

#[cfg_attr(windows, ignore = "a symbolic link needs an administrator or Developer Mode on Windows, so the link the test makes is not made")]
#[test]
fn a_removal_that_is_only_looked_at_says_every_path_and_changes_nothing() {
    let (home, folders, library) = given("look");
    let before = snapshot(&home);
    let shown = |path: &Path| crate::install::shown(path);

    let (code, out, err) = run(&library, &folders, "remove skill pdf --dry-run");
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("dry run") && out.contains("would take the skill pdf away from the library"), "{out}");
    for path in [folders.claude.join("skills").join("pdf"), folders.codex.join("skills").join("pdf"), library.skill_dir("pdf")] {
        assert!(out.contains(&format!("  {}", shown(&path))), "{path:?} is not listed: {out}");
    }
    assert!(!out.contains("skills/mine"), "a skill that is the person's own is not Cursio's to take back: {out}");

    let (code, out, err) = run(&library, &folders, "remove server docs --dry-run");
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("would take \"docs\" out of") && out.contains("would take the server docs away from the library"), "{out}");
    for path in [folders.cursor.join("mcp.json"), library.servers_file()] {
        assert!(out.contains(&format!("  {}", shown(&path))), "{path:?} is not listed: {out}");
    }
    assert!(!out.contains("abc"), "a secret is never said: {out}");

    let (code, out, err) = run(&library, &folders, "remove prompt review --dry-run");
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("would take the prompt review away from the library") && out.contains(&shown(&library.prompt_file("review"))), "{out}");

    // Something that is not in the library is said, and is no change either.
    let (code, _, err) = run(&library, &folders, "remove skill nope --dry-run");
    assert_eq!(code, 1, "{err}");
    assert_eq!(snapshot(&home), before, "a look changed something");
    let _ = std::fs::remove_dir_all(&home);
}

#[cfg_attr(windows, ignore = "a symbolic link needs an administrator or Developer Mode on Windows, so the link the test makes is not made")]
#[test]
fn a_removal_takes_back_only_what_was_given_and_a_second_one_finds_nothing_to_touch() {
    let (home, folders, library) = given("only-given");
    assert!(std::fs::read_to_string(folders.cursor.join("mcp.json")).unwrap().contains("docs"), "the server was given");
    for line in ["remove skill pdf", "remove server docs", "remove prompt review"] {
        let (code, out, err) = run(&library, &folders, line);
        assert_eq!((code, err.as_str()), (0, ""), "{line}: {out}");
        assert!(out.contains("removed the "), "{out}");
    }
    for agent in [&folders.claude, &folders.codex, &folders.cursor] {
        assert!(!agent.join("skills").join("pdf").exists(), "{agent:?} still has the skill");
    }
    // What the person made is where it was, byte for byte.
    assert_eq!(std::fs::read_to_string(folders.claude.join("skills").join("mine").join("SKILL.md")).unwrap(), MINE_SKILL);
    assert_eq!(std::fs::read_to_string(folders.cursor.join("mcp.json")).unwrap(), MINE_SERVERS);
    assert!(library.skills().items.is_empty() && library.prompts().items.is_empty() && library.servers().unwrap().is_empty());
    // The second removal has nothing to take, and nothing changes.
    let after = snapshot(&home);
    for line in ["remove skill pdf", "remove server docs", "remove prompt review", "remove skill pdf --dry-run"] {
        let (code, _, err) = run(&library, &folders, line);
        assert_eq!(code, 1, "{line}: {err}");
    }
    assert_eq!(snapshot(&home), after, "a second removal changed something");
    let _ = std::fs::remove_dir_all(&home);
}

#[cfg_attr(windows, ignore = "a symbolic link needs an administrator or Developer Mode on Windows, so the link the test makes is not made")]
#[test]
fn a_skill_folder_and_a_prompt_that_cannot_be_read_are_still_the_librarys_to_look_at_and_to_take_away() {
    let (home, folders, library) = given("unreadable");
    // A folder with no SKILL.md, and a prompt that is called another thing inside than its file is outside.
    put(&library.skill_dir("hollow").join("notes.txt"), "kept in the library by hand\n");
    put(&library.prompt_file("outer"), &std::fs::read_to_string(library.prompt_file("review")).unwrap());
    assert_eq!((library.skills().problems.len(), library.prompts().problems.len()), (1, 1), "both are things that cannot be read");
    let before = snapshot(&home);
    let (code, out, err) = run(&library, &folders, "remove skill hollow --dry-run");
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("dry run") && out.contains(&crate::install::shown(&library.skill_dir("hollow"))), "{out}");
    let (code, out, err) = run(&library, &folders, "remove prompt outer --dry-run");
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains(&crate::install::shown(&library.prompt_file("outer"))), "{out}");
    assert_eq!(snapshot(&home), before, "a look changed something");

    for line in ["remove skill hollow", "remove prompt outer"] {
        let (code, out, err) = run(&library, &folders, line);
        assert_eq!((code, err.as_str()), (0, ""), "{line}: {out}");
        assert!(out.contains("removed the "), "{out}");
    }
    assert!(!library.skill_dir("hollow").exists() && !library.prompt_file("outer").exists());
    // What else is in the library, and what the person made, is as it was.
    assert!(library.skill("pdf").is_ok() && library.prompt("review").is_ok());
    assert_eq!(std::fs::read_to_string(folders.claude.join("skills").join("mine").join("SKILL.md")).unwrap(), MINE_SKILL);
    // A name that the library cannot hold is no thing of it to take away, whatever is at the place.
    let (code, _, err) = run(&library, &folders, "remove skill ../hollow --dry-run");
    assert_eq!(code, 1, "{err}");
    let _ = std::fs::remove_dir_all(&home);
}
