//! The fold `Your projects` of the Projects page (a project's name and logo, `[projects."/folder"]` keys `name` and `logo`): it is the last part of the page, so that nothing above it moves; it is
//! shut while no project has been given words and open once one has; its form is about one of the projects the window lists; a choice of another project shows what that one was given;
//! `Use` (and Return in a field) picks what differs from what the project has, and `Use the folder's name` takes the keys out; a name that is too long is refused under the field
//! and nothing is picked; and a search finds the fold. Nothing here pins a size, a colour or a word.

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

/// The fold is opened by its line, as a person does.
pub(super) fn opened(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) {
    scrolled_press(cx, handle, view, "settings-advanced-your-projects");
}

#[gpui_kit::test]
fn the_fold_is_the_last_part_of_the_page_and_shut_while_no_project_was_given_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let (alpha, beta) = two();
    known(cx, handle, &view, &[alpha, beta]);
    let items = items_of(cx, handle, &view);
    let at = items.iter().position(|item| matches!(item, Item::Advanced(group) if group.id == "your-projects")).expect("the page has the fold");
    assert_eq!(at, items.len() - 1, "the last part of the page, and nothing above it moves");
    assert!(matches!(&items[at], Item::Advanced(group) if !group.open), "shut while nothing was given");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("settings-advanced-your-projects"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("your-project-use"), "the form is behind the line");
    opened(cx, handle, &view);
    let boxes = drawn(cx, handle);
    for name in ["select-your-project", "your-project-name", "your-project-logo", "your-project-use", "your-project-reset"] {
        assert!(boxes.has(name), "{name} is in the fold: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    assert!(said(cx, &view).contains("  your projects: 2 listed, 0 given words\n"), "{}", said(cx, &view));
    for typed in ["rename", "logo", "your projects"] {
        let found = super::agent_list::found(cx, handle, &view, typed);
        assert!(found.iter().any(|row| row.ends_with("/Your projects")), "{typed:?} finds the fold: {found:?}");
    }
}

#[gpui_kit::test]
fn the_fold_is_open_by_itself_once_a_project_was_given_a_name(cx: &mut TestAppContext) {
    let (alpha, beta) = two();
    let config = Config::parse(&format!("[projects.\"{}\"]\nname = \"Daily pages\"\n", crate::testkit::in_toml(&alpha))).unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &config);
    known(cx, handle, &view, &[alpha, beta]);
    let items = items_of(cx, handle, &view);
    assert!(items.iter().any(|item| matches!(item, Item::Advanced(group) if group.id == "your-projects" && group.open)), "open: something was given");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("your-project-use"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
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
fn a_choice_of_another_project_shows_what_that_one_was_given_and_return_in_a_field_does_what_use_does(cx: &mut TestAppContext) {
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
    scrolled_press(cx, handle, &view, "select-your-project");
    click(cx, handle, "your-project-second");
    assert_eq!(held(cx, &view), ("Second".to_string(), String::new()), "the project that was chosen, with what it was given");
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

#[test]
fn the_reference_names_the_fold_of_the_keys() {
    let reference = include_str!("../../../docs/REFERENCE.md");
    // The keys of a project's table are the row of that table among the tables of their own (the top table is for the keys of the top of the file).
    let row = reference.lines().find(|line| line.starts_with("| `[projects.\"/folder\"]` |")).expect("REFERENCE.md has a row for the table of a project");
    for key in ["`name`", "`logo`"] {
        assert!(row.contains(key), "the row of the table of a project does not name the key {key}: {row}");
    }
    assert!(row.contains("Your projects"), "the row of the table says where the keys are set in Settings: {row}");
}
