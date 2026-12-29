//! The list of projects at the head of the Projects page (a project's name and logo, `[projects."/folder"]` keys `name` and `logo`): a line for each project the window lists, shut until a press opens it; what
//! stands under an open line is about that project, and a press on another line shows what that one was given; `Use` (and Return in a field) picks what differs from what the project has, and
//! `Use the folder's name` takes the keys out; a name that is too long is refused under the field and nothing is picked; a line says the branch the folder has checked out and the agent a new Thread starts
//! with where one is named; and a search finds the list. Nothing here pins a size, a colour or a word.

use super::*;
use crate::testkit::atomic_file::kit;
use std::path::PathBuf;

fn items_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<Item> {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::Projects, window, cx))).expect("the window is open")
}

/// Two folders of the test's own, as the projects that the window lists.
fn two() -> (PathBuf, PathBuf) {
    (kit::folder("yours-alpha"), kit::folder("yours-beta"))
}

pub(super) fn known(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, roots: &[PathBuf]) {
    let roots = roots.to_vec();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.set_known_projects(roots, window, cx))).expect("the window is open");
}

fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str, logo: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_project_words(name, logo, window, cx))).expect("the window is open");
}

/// What the two fields hold.
fn held(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (String, String) {
    cx.update(|cx| {
        let fields = &view.read(cx).fields;
        (fields.project_name.read(cx).text().to_string(), fields.project_logo.read(cx).text().to_string())
    })
}

/// The window shows `config` (what it does when the file was written and read back).
pub(super) fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).expect("the window is open");
}

/// A press of the control `name`, the page taken down to it first as a script scrolls.
pub(super) fn scrolled_press(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    super::agent_list::scrolled_to(cx, handle, view, name);
    click(cx, handle, name);
}

/// The line of the project at `at` in the list is pressed, as a person opens it.
pub(super) fn line_pressed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, at: usize) {
    scrolled_press(cx, handle, view, &format!("project-line-{at}"));
}

/// The first project of the list is opened by its line.
pub(super) fn opened(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) {
    line_pressed(cx, handle, view, 0);
    drawn(cx, handle);
}

#[gpui_kit::test]
fn the_list_has_a_line_for_each_project_and_what_is_done_to_one_is_behind_its_line_until_a_press_opens_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let (alpha, beta) = two();
    known(cx, handle, &view, &[alpha, beta]);
    let items = items_of(cx, handle, &view);
    assert!(items.iter().any(|item| matches!(item, Item::Card { label, .. } if *label == "Your projects")), "the list is one card of the page");
    let boxes = drawn(cx, handle);
    for name in ["project-line-0", "project-line-1"] {
        assert!(boxes.has(name), "{name} is a line of the list: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    assert!(!boxes.has("your-project-use"), "what is done to a project is behind its line");
    assert!(said(cx, &view).contains("  your projects: 2 listed, 0 given words\n"), "{}", said(cx, &view));
    opened(cx, handle, &view);
    let boxes = drawn(cx, handle);
    for name in ["project-detail-0", "your-project-name", "your-project-logo", "your-project-use", "your-project-reset", "project-agent-row-0"] {
        assert!(boxes.has(name), "{name} is under the open line: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    assert!(!boxes.has("project-detail-1"), "one line is open at a time");
    // A second press on the open line shuts it.
    line_pressed(cx, handle, &view, 0);
    assert!(!drawn(cx, handle).has("your-project-use"), "the line shut");
    for typed in ["rename", "logo", "your projects"] {
        let found = super::agent_list::found(cx, handle, &view, typed);
        assert!(found.iter().any(|row| row.ends_with("/Your projects")), "{typed:?} finds the list: {found:?}");
    }
}

#[gpui_kit::test]
fn a_line_draws_where_its_project_is_under_its_name_so_that_two_projects_called_alike_can_be_told_apart(cx: &mut TestAppContext) {
    // A fault that was seen: two lines `cursio` and nothing to tell them by, the place being kept for a tip on the name.
    let (alpha, beta) = (kit::folder("alike-alpha").join("cursio"), kit::folder("alike-beta").join("cursio"));
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    known(cx, handle, &view, &[alpha, beta]);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("project-line-0") && boxes.has("project-line-1"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.has("project-place"), "the place of a project is drawn under its name: {:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_page_that_lists_no_project_says_so_in_one_line_and_has_no_form(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    known(cx, handle, &view, &[]);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("projects-none"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("project-line-0") && !boxes.has("your-project-use"), "no line and no form");
}

#[gpui_kit::test]
fn a_project_that_was_given_a_name_has_its_line_open_nowhere_but_its_fields_hold_the_words(cx: &mut TestAppContext) {
    let (alpha, beta) = two();
    let config = Config::parse(&format!("[projects.\"{}\"]\nname = \"Daily pages\"\n", crate::testkit::in_toml(&alpha))).unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &config);
    known(cx, handle, &view, &[alpha, beta]);
    assert!(!drawn(cx, handle).has("your-project-use"), "a name does not open the line");
    assert_eq!(held(cx, &view).0, "Daily pages");
    assert!(said(cx, &view).contains("  your projects: 2 listed, 1 given words\n"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn use_picks_the_name_and_the_logo_that_differ_and_the_window_draws_the_project_by_them_and_reset_takes_them_out(cx: &mut TestAppContext) {
    let (alpha, beta) = two();
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    known(cx, handle, &view, &[alpha.clone(), beta]);
    opened(cx, handle, &view);
    let key = alpha.display().to_string();
    assert_eq!(held(cx, &view), (String::new(), String::new()), "a project that was given nothing has nothing in the fields");
    // A press with nothing typed writes nothing: a key would say the folder's own name.
    scrolled_press(cx, handle, &view, "your-project-use");
    assert!(picked.borrow().is_empty(), "{:?}", picked.borrow());

    typed(cx, handle, &view, "  Daily pages ", "R");
    scrolled_press(cx, handle, &view, "your-project-use");
    assert_eq!(*picked.borrow(), [Pick::ProjectName(key.clone(), Some("Daily pages".to_string())), Pick::ProjectLogo(key.clone(), Some("R".to_string()))]);
    // The picks are written and read back, and the window draws the project by them.
    let mut written = String::new();
    for pick in picked.borrow().iter() {
        written = crate::config_edit::apply(&written, &pick.changes()).unwrap();
    }
    let config = Config::parse(&written).unwrap();
    show(cx, handle, &view, &config);
    assert!(said(cx, &view).contains("drawn as \"R Daily pages\"\n"), "{}", said(cx, &view));
    assert!(said(cx, &view).contains("  your projects: 2 listed, 1 given words\n"), "{}", said(cx, &view));
    // The same again picks nothing; only the logo changed picks the logo.
    scrolled_press(cx, handle, &view, "your-project-use");
    assert_eq!(picked.borrow().len(), 2, "what is typed is what the project has");
    typed(cx, handle, &view, "Daily pages", "S");
    scrolled_press(cx, handle, &view, "your-project-use");
    assert_eq!(picked.borrow().last(), Some(&Pick::ProjectLogo(key.clone(), Some("S".to_string()))));
    assert_eq!(picked.borrow().len(), 3);

    // The folder's name again: both keys that are set go, and the fields are empty.
    scrolled_press(cx, handle, &view, "your-project-reset");
    assert_eq!(held(cx, &view), (String::new(), String::new()));
    assert_eq!(picked.borrow()[3..], [Pick::ProjectName(key.clone(), None), Pick::ProjectLogo(key, None)]);
}

#[gpui_kit::test]
fn a_press_on_another_line_shows_what_that_project_was_given_and_return_in_a_field_does_what_use_does(cx: &mut TestAppContext) {
    let (alpha, beta) = two();
    let text = format!(
        "[projects.\"{}\"]\nname = \"First\"\nlogo = \"1\"\n\n[projects.\"{}\"]\nname = \"Second\"\n",
        crate::testkit::in_toml(&alpha),
        crate::testkit::in_toml(&beta)
    );
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::parse(&text).unwrap());
    let (picked, _listening) = listen(cx, &view);
    known(cx, handle, &view, &[alpha.clone(), beta.clone()]);
    assert_eq!(held(cx, &view), ("First".to_string(), "1".to_string()), "the first project listed is the one of the form");
    line_pressed(cx, handle, &view, 1);
    drawn(cx, handle);
    assert_eq!(held(cx, &view), ("Second".to_string(), String::new()), "the project that was pressed, with what it was given");
    assert!(drawn(cx, handle).has("project-detail-1"), "and its line is the open one");
    typed(cx, handle, &view, "Second one", "");
    super::keyboard_page::touch(cx, handle, &view, "your-project-name");
    cx.update_window(handle, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx)).expect("the window is open");
    drawn(cx, handle);
    assert_eq!(*picked.borrow(), [Pick::ProjectName(beta.display().to_string(), Some("Second one".to_string()))]);
}

#[gpui_kit::test]
fn a_name_that_is_too_long_is_refused_under_the_field_and_nothing_is_picked(cx: &mut TestAppContext) {
    let (alpha, beta) = two();
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    known(cx, handle, &view, &[alpha, beta]);
    opened(cx, handle, &view);
    typed(cx, handle, &view, &"n".repeat(crate::config::project::NAME_MOST + 1), "");
    scrolled_press(cx, handle, &view, "your-project-use");
    assert!(picked.borrow().is_empty(), "{:?}", picked.borrow());
    typed(cx, handle, &view, "Short", &"l".repeat(crate::config::project::LOGO_MOST + 1));
    scrolled_press(cx, handle, &view, "your-project-use");
    assert!(picked.borrow().is_empty(), "{:?}", picked.borrow());
    typed(cx, handle, &view, "Short", "S");
    scrolled_press(cx, handle, &view, "your-project-use");
    assert_eq!(picked.borrow().len(), 2, "what fits is picked");
}

#[gpui_kit::test]
fn a_line_says_the_branch_the_folder_has_checked_out_and_the_agent_a_new_thread_starts_with_where_one_is_named(cx: &mut TestAppContext) {
    // Folders of its own: the pair of `two` is made again by every test that asks for it, and a test that runs beside this one would take the `.git` out of it.
    let (alpha, beta) = (kit::folder("yours-branch-alpha"), kit::folder("yours-branch-beta"));
    std::fs::create_dir_all(alpha.join(".git")).unwrap();
    std::fs::write(alpha.join(".git").join("HEAD"), "ref: refs/heads/feature/lists\n").unwrap();
    let config = Config::parse(&format!("[projects.\"{}\"]\ndefault_chat_agent = \"Mine\"\n", crate::testkit::in_toml(&beta))).unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &config);
    known(cx, handle, &view, &[alpha, beta]);
    let said = said(cx, &view);
    assert!(said.contains("| branch feature/lists"), "{said}");
    assert!(said.contains("| agent Mine"), "{said}");
    assert!(drawn(cx, handle).has("project-agent-1"), "the agent is on the line of the project that names it");
}

#[test]
fn the_branch_is_read_from_the_head_of_the_folder_or_of_the_worktree_it_points_to_and_from_nothing_else() {
    let repo = kit::folder("branch-of-repo");
    assert_eq!(crate::settings_ui::your_projects::branch_of(&repo), None, "a folder that is no repository has none");
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    std::fs::write(repo.join(".git").join("HEAD"), "ref: refs/heads/main\n").unwrap();
    assert_eq!(crate::settings_ui::your_projects::branch_of(&repo).as_deref(), Some("main"));
    std::fs::write(repo.join(".git").join("HEAD"), "0123456789abcdef0123456789abcdef01234567\n").unwrap();
    assert_eq!(crate::settings_ui::your_projects::branch_of(&repo), None, "a detached head names no branch");
    // A Worktree has a `.git` file that says where its own head is kept.
    let tree = kit::folder("branch-of-tree");
    let home = repo.join(".git").join("worktrees").join("tree");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("HEAD"), "ref: refs/heads/task-one\n").unwrap();
    std::fs::write(tree.join(".git"), format!("gitdir: {}\n", home.display())).unwrap();
    assert_eq!(crate::settings_ui::your_projects::branch_of(&tree).as_deref(), Some("task-one"));
}

#[test]
fn the_reference_names_the_list_of_the_keys() {
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    // The keys of a project's table are the row of that table among the tables of their own (the top table is for the keys of the top of the file).
    let row = reference.lines().find(|line| line.starts_with("| `[projects.\"/folder\"]` |")).expect("REFERENCE.md has a row for the table of a project");
    for key in ["`name`", "`logo`"] {
        assert!(row.contains(key), "the row of the table of a project does not name the key {key}: {row}");
    }
    assert!(row.contains("Your projects"), "the row of the table says where the keys are set in Settings: {row}");
}
