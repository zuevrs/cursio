//! The name and the logo of a project (`name` and `logo` of `[projects."folder"]`, what Settings, Projects writes): wherever the window draws a project it says what the person
//! gave it and not the name of its folder, and a project that was given nothing is its folder's name with no logo, as it was.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::palette::Choice;
use gpui_kit::TestAppContext;

/// A folder of its own in the temp folder with no git in it, called `Notes`.
fn a_folder(name: &str) -> PathBuf {
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let notes = base.join(format!("cursio-project-name-{}-{name}", std::process::id())).join("Notes");
    std::fs::create_dir_all(&notes).expect("a folder");
    notes
}

/// What a config that looks for repositories nowhere but beside `notes` (the scan of the window would otherwise read the folders of the Mac the test runs on) says of the project.
fn config_of(notes: &Path, about: &str) -> Config {
    let roots = notes.parent().expect("a parent").display().to_string();
    let text = if about.is_empty() { format!("project_roots = ['{roots}']\n") } else { format!("project_roots = ['{roots}']\n[projects.'{}']\n{about}", notes.display()) };
    Config::parse(&text).expect("a config")
}

/// What the window says of the project `notes` in the places that can be read without drawing: the list of the scope's menu, the palette's list of projects, and the chip of the strip.
fn said_of(workspace: &Entity<Workspace>, notes: &Path, cx: &mut TestAppContext) -> Vec<(&'static str, String)> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let listed = ws.scope_facts(cx).listed.into_iter().find(|listed| listed.root == notes).map(|listed| listed.name).unwrap_or_default();
        let palette = ws.project_entries(cx).into_iter().find(|(entry, _)| matches!(&entry.choice, Choice::Project(root) if root == notes)).map(|(entry, _)| entry.title).unwrap_or_default();
        vec![("the menu of the chip", listed), ("the palette's projects", palette), ("the chip", ws.scope_label())]
    })
}

#[gpui_kit::test]
fn a_project_is_drawn_by_the_name_and_the_logo_it_was_given_and_by_its_folder_when_it_was_given_none(cx: &mut TestAppContext) {
    let notes = a_folder("given");
    let roots = notes.clone();
    let (_guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config = config_of(&roots, "");
        // What the Mac the test runs on remembers of its own projects (`state.json`) is not what the test is about: nothing is yet.
        ws.projects.recents = projects::Recents::new(&[]);
        tab_of(&mut ws, &[40], "work", window, cx);
        ws.active = 0;
        ws
    });
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_folder_chosen(notes.clone(), window, cx))).expect("the window is open");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.strip_scope = Some(notes.clone())));

    // Nothing was given: the folder's name, and no logo.
    for (place, said) in said_of(&workspace, &notes, cx) {
        assert_eq!(said, "Notes", "{place}: a project that was given no name is its folder's name");
    }

    // A name and a logo were given: every place says both and none says the folder's name.
    let config = config_of(&notes, "name = \"Daily pages\"\nlogo = \"\u{1f680}\"\n");
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&config, cx)));
    for (place, said) in said_of(&workspace, &notes, cx) {
        assert!(said.contains("Daily pages") && said.contains('\u{1f680}'), "{place}: {said:?} has the name and the logo that were given");
        assert!(!said.contains("Notes"), "{place}: {said:?} still says the name of the folder");
    }

    // Given back, it is the folder's again.
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&config_of(&notes, ""), cx)));
    for (place, said) in said_of(&workspace, &notes, cx) {
        assert_eq!(said, "Notes", "{place}: the name is the folder's again once none is given");
    }
    let _ = std::fs::remove_dir_all(notes.parent().expect("a parent"));
}

#[gpui_kit::test]
fn two_rows_of_one_title_are_told_apart_by_the_name_and_the_logo_their_project_was_given_and_not_by_its_folder(cx: &mut TestAppContext) {
    let notes = a_folder("afters");
    let roots = notes.clone();
    let (_guard, _handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config = config_of(&roots, "name = \"Daily pages\"\nlogo = \"\u{1f680}\"\n");
        ws.projects.recents = projects::Recents::new(&[]);
        tab_of(&mut ws, &[41], "work", window, cx);
        tab_of(&mut ws, &[42], "work", window, cx);
        ws.active = 0;
        ws
    });
    let (twins, said) = cx.update(|cx| {
        let ws = workspace.read(cx);
        let mut rows = ws.sidebar_rows(cx);
        for row in &mut rows {
            row.folder = None;
            row.project = Some(notes.clone());
        }
        let twins: Vec<usize> = rows.iter().enumerate().filter(|(_, row)| row.title == "work").map(|(at, _)| at).collect();
        (twins, ws.sidebar_afters(&rows))
    });
    assert_eq!(twins.len(), 2, "the premise: two rows are called work");
    assert_eq!(said[twins[0]].as_deref(), Some("\u{1f680} Daily pages"), "the first of the two says its project as the window draws it, with the logo it was given");
    assert_eq!(said[twins[1]].as_deref(), Some("\u{1f680} Daily pages \u{b7} 2"), "and the second, which is in the same place, says which of them it is");
    let _ = std::fs::remove_dir_all(notes.parent().expect("a parent"));
}

#[gpui_kit::test]
fn two_projects_of_one_name_are_named_with_where_each_is_and_a_project_alone_by_its_name_is_named_as_it_was(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, move |window, cx| quiet_workspace(window, cx));
    let named: std::collections::HashMap<PathBuf, String> = cx.update(|cx| {
        let ws = workspace.read(cx);
        let roots = [Path::new("/w/a/api"), Path::new("/w/b/api"), Path::new("/w/web")];
        ws.names_told_apart(roots).into_iter().map(|(root, name)| (root.to_path_buf(), name)).collect()
    });
    assert_eq!(named[Path::new("/w/a/api")], projects::with_place("api", Some("a")));
    assert_eq!(named[Path::new("/w/b/api")], projects::with_place("api", Some("b")));
    assert_eq!(named[Path::new("/w/web")], "web");
}

/// Where a project is still named by its folder (`projects::name_of`) in the code of the program, and why: the file, how many times, and what the folder's name is for there. A place that
/// DRAWS a project says what the person gave it (`Config::project_label`, or `project_name` for the name alone), so a new line that names one by its folder is told here, and has to say
/// why the folder's name is the right word there before it is let in.
const KEPT: &[(&str, usize, &str)] = &[
    ("config/project.rs", 1, "what a project is called when it was given no name: the name of its folder is the default of `Config::project_name`"),
    ("manager_notes.rs", 2, "the file of a project's notes is named by its folder and a hash of its path, and the notes the agent reads say whose they are: the server writes them and has no window to ask a label of"),
    ("palette.rs", 1, "`Sources::project_name`: a project the window gave no label to (the one that was never named) is its folder's name"),
    ("sidebar.rs", 1, "`sections_in`: the list's model with no window round it names a group by its folder; the window asks `sections_named` with the labels"),
    ("spotlight.rs", 1, "`entries`: the second line of a result of the system's search is made on a timer from the agents' own records, with no window round it to ask a label of, and says the folder a Thread worked in as the Sessions' groups do"),
    ("project/notes.rs", 2, "`cursio project notes` is a command line: it says which project it read or added to by the name of its folder, as the other commands of `cursio project` do"),
    ("settings_ui.rs", 0, "none: the Settings pages say what a project is called with `Config::project_label`"),
    // Mended to the new fact, over the line: the lines that a script reads of the list of projects moved from `your_projects.rs` to `projects_list.rs` when the list was made calm, and there are two of them there:
    // the one open line, with the folder's name beside what the project is drawn as, and a line for each project that was given a branch or an agent, which says it by its folder's name as the others of `cursio project` do.
    ("settings_ui/projects_list.rs", 2, "`projects_list_describe` is for a script: it says a project by the name of its folder, beside what the open one is drawn as"),
    ("welcome/folders.rs", 1, "the page of the first start lists the folders that agents worked in before Cursio had any settings to give them a name"),
    ("workspace.rs", 0, "none: the title of the window says the label of the project"),
    ("workspace/card/session_groups.rs", 3, "the model of the groups of the Sessions has no window round it and names a folder and a project by their folders; `Workspace::earlier_layout` puts the label of the project over the name of a group of a project where the rows are made, and a group of a folder says the folder's own name"),
    ("workspace/page_pickers.rs", 1, "the list of folders of the chip of the start folder says folders, by their own names and where they are, not projects"),
    ("workspace/palette.rs", 3, "the search of the palette finds a tab, and each pane of a tab that has several, by the name of its project's folder as well as by the name that was given (the row says the label); and a project of another Computer is named by its folder, as the names that this Mac gave to its own folders are no names there"),
    ("workspace/project_follow.rs", 1, "the projects of a Computer are folders over there, which no table of this Mac names"),
    ("workspace/sidebar_computers.rs", 1, "the tabs of another Computer are listed by the folders of that Computer, which no table of this Mac names"),
    ("workspace/strip_scope.rs", 2, "a row of the menu of the scope that the facts do not list, and the search of the menu, which also finds a project by the name of its folder"),
];

/// The code of every file of the program that is not a test, with the number of lines that name a project by its folder: what stands after `#[cfg(test)]` and a module with a body is the tests'
/// (they say what the folder's name is), the words after `//` are said to the reader and not to the machine, and `projects.rs` is where the name of a folder is made.
fn uses_of_the_folders_name() -> Vec<(String, usize)> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, usize)>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        paths.sort();
        for path in paths {
            if path.is_dir() {
                walk(&path, base, out);
                continue;
            }
            let rel = path.strip_prefix(base).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            let is_test = rel.ends_with("_tests.rs") || rel.ends_with("/tests.rs") || rel.contains("/tests/") || rel.contains("/window_tests/");
            if !rel.ends_with(".rs") || is_test || rel == "projects.rs" {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let (mut count, mut tests_next) = (0, false);
            for line in text.lines() {
                let bare = line.trim_end();
                if tests_next && !bare.is_empty() {
                    tests_next = false;
                    // `mod tests {` or `pub(crate) mod tests {`: the tests that stand in the file, to its end. `mod tests;` is a file of its own, and is not read here.
                    let words: Vec<&str> = bare.split_whitespace().collect();
                    if words.iter().position(|word| *word == "mod").is_some_and(|at| at <= 1) && bare.ends_with('{') {
                        break;
                    }
                }
                if bare == "#[cfg(test)]" {
                    tests_next = true;
                    continue;
                }
                count += line.split("//").next().unwrap_or(line).matches("projects::name_of").count();
            }
            if count > 0 {
                out.push((rel, count));
            }
        }
    }
    let base = crate::testkit::tree::root().join("src");
    let mut out = Vec::new();
    walk(&base, &base, &mut out);
    out
}

#[test]
fn no_place_names_a_project_by_its_folder_unless_the_table_above_says_why() {
    let found = uses_of_the_folders_name();
    let mut wrong = Vec::new();
    for (file, count) in &found {
        match KEPT.iter().find(|(kept, _, _)| kept == file) {
            None => wrong.push(format!("src/{file}: {count} place(s) name a project by its folder; a place that draws a project says `Config::project_label`, and one that must not is put in KEPT with its reason")),
            Some((_, kept, _)) if kept != count => wrong.push(format!("src/{file}: KEPT says {kept} but there are {count}")),
            Some(_) => {}
        }
    }
    for (file, kept, reason) in KEPT {
        if *kept > 0 && !found.iter().any(|(name, _)| name == file) {
            wrong.push(format!("src/{file}: KEPT says {kept} but there is none any more"));
        }
        assert!(!reason.trim().is_empty(), "src/{file}: a place that names a project by its folder says why");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}