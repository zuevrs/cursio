//! Which project `This project` is (`project_scope.rs`): the strip at the top of a page with a row that a project may say names `All projects` and the project that is chosen,
//! and, where the window knows more than one, lists them to choose by. What is read and written is the table of THE PROJECT THAT IS CHOSEN, whichever tab is in front; the
//! choice is a path, so two folders called alike are two projects; it stays through a search and a change of page; a project that is taken out of the list, or is gone from where
//! it was, leaves it at `All projects` and no other project is put in its place; and a row that a project says with the general value is the project's own all the same. Nothing is
//! written: what a click chooses is heard from the window, as in the other tests of the settings, and nothing here pins a size, a colour or a word.

use super::project_choice::{FOLDER, Heard, front, go, hear, show};
use super::tools_calm::press_on;
use super::your_projects::known;
use super::*;
use crate::config::project::Key;
use crate::settings_ui::SettingsMemory;
use project_scope::Scope;
use std::path::PathBuf;

const BETA: &str = if cfg!(windows) { "C:/projects/beta" } else { "/projects/beta" };
const GAMMA: &str = if cfg!(windows) { "C:/projects/gamma" } else { "/projects/gamma" };
/// Two folders called `app`, in two places.
const APP_A: &str = if cfg!(windows) { "C:/one/app" } else { "/one/app" };
const APP_B: &str = if cfg!(windows) { "C:/two/app" } else { "/two/app" };

fn roots() -> Vec<PathBuf> {
    [FOLDER, BETA, GAMMA].iter().map(PathBuf::from).collect()
}

/// The general settings have the bell on; alpha turns it off, beta says it on (what the general settings say) and gamma says nothing.
fn says() -> Config {
    config_of(&format!("[projects.\"{FOLDER}\".notifications]\nbell = false\n[projects.\"{BETA}\".notifications]\nbell = true\n"))
}

/// The general settings that have the bell on, and these tables of projects.
fn config_of(projects: &str) -> Config {
    Config::parse(&format!("[notifications]\nenabled = true\nbell = true\n{projects}")).expect("a config")
}

/// The Notifications page, the front tab in alpha, the three projects listed and the fold that has the bell open.
fn window(cx: &mut TestAppContext, config: &Config) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let (guard, handle, view) = settings_window(cx, Page::Notifications, config);
    front(cx, handle, &view, true);
    known(cx, handle, &view, &roots());
    open_more(cx, handle, &view, super::super::notifications_page::TERMINAL_ID);
    (guard, handle, view)
}

/// What `This project` is on: the choice, and the folder of the project it means.
fn scoped(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Scope, Option<PathBuf>) {
    cx.update(|cx| (view.read(cx).scope, view.read(cx).scoped().map(|one| one.root.clone())))
}

fn pick(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, root: &str) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.pick_scope_project(PathBuf::from(root), cx))).expect("the window is open");
}

fn said(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> String {
    cx.update_window(handle, |_, _, cx| view.read(cx).describe(cx)).expect("the window is open")
}

/// What is typed in the search field of the settings.
fn search(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.search.update(cx, |field, cx| field.preset(text, window, cx)))).expect("the window is open");
}

/// Whether the row of the bell has the way back of a project that says it, and whether that way back says that the value is the general one.
fn bell_marks(boxes: &Drawn) -> (bool, bool) {
    (boxes.has("settings-reset-notifications-bell"), boxes.has("settings-same-as-general-notifications-bell"))
}

#[gpui_kit::test]
fn the_front_project_is_the_one_until_another_is_chosen_and_the_list_names_every_project_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, &says());
    assert_eq!(scoped(cx, &view), (Scope::All, Some(PathBuf::from(FOLDER))), "the project of the front tab is the one `This project` means");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("settings-scope-all") && boxes.has("settings-scope-this"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.has("select-settings-scope-project"), "three projects are known: the list of them is there");
    let choices = cx.update(|cx| view.read(cx).scope_choices().iter().map(|one| one.root.clone()).collect::<Vec<_>>());
    assert_eq!(choices, roots(), "the front project first and each project once, though the window lists it as well");
}

#[gpui_kit::test]
fn one_project_has_no_list_and_none_has_no_choice_and_a_listed_project_is_enough_to_choose_by(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &says());
    front(cx, handle, &view, true);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("settings-scope-all") && !boxes.has("select-settings-scope-project"), "one project: the strip as it always was");
    front(cx, handle, &view, false);
    assert!(!drawn(cx, handle).has("settings-scope-all"), "no project: no choice");
    known(cx, handle, &view, &[PathBuf::from(BETA)]);
    assert!(drawn(cx, handle).has("settings-scope-all"), "a listed project can be chosen though no tab is in one");
    assert_eq!(scoped(cx, &view), (Scope::All, Some(PathBuf::from(BETA))));
}

#[gpui_kit::test]
fn the_list_of_projects_is_pressed_open_and_a_project_in_it_is_the_choice(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, &says());
    click(cx, handle, "select-settings-scope-project");
    let open = drawn(cx, handle);
    for word in ["alpha", "beta", "gamma"] {
        assert!(open.has(&format!("settings-scope-project-{word}")), "{word} is one of the three; what is: {:?}", open.0.keys().filter(|name| name.contains("scope")).collect::<Vec<_>>());
    }
    click(cx, handle, "settings-scope-project-gamma");
    assert_eq!(scoped(cx, &view), (Scope::This, Some(PathBuf::from(GAMMA))), "a press on a project of the list is `This project`, for that one");
    assert!(drawn(cx, handle).has("settings-scope-this"));
}

#[gpui_kit::test]
fn a_project_that_is_not_in_front_is_what_the_page_reads_and_writes_once_it_is_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, &says());
    let (heard, _listening) = hear(cx, &view);
    pick(cx, handle, &view, GAMMA);
    assert_eq!(scoped(cx, &view), (Scope::This, Some(PathBuf::from(GAMMA))), "a pick of a project makes the choice `This project`");
    assert_eq!(bell_marks(&drawn(cx, handle)), (false, false), "gamma says nothing of the bell: the general one is shown, with no way back");
    press_on(cx, handle, &view, "told-bell");
    assert_eq!(heard.borrow().last(), Some(&Heard::Project(GAMMA.to_string(), Pick::NotifyBell(false))), "gamma's table, and not the front project's");
    pick(cx, handle, &view, FOLDER);
    assert_eq!(bell_marks(&drawn(cx, handle)), (true, false), "alpha says the bell off, which is not what the general settings say: its dot and way back");
    press_on(cx, handle, &view, "told-bell");
    assert_eq!(heard.borrow().last(), Some(&Heard::Project(FOLDER.to_string(), Pick::NotifyBell(true))));
}

#[gpui_kit::test]
fn a_project_that_says_what_the_general_settings_say_is_still_the_projects_own_and_its_way_back_takes_out_that_key_only(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, &says());
    let (heard, _listening) = hear(cx, &view);
    pick(cx, handle, &view, BETA);
    assert_eq!(bell_marks(&drawn(cx, handle)), (true, true), "beta says the bell on, as the general settings do: it is beta's all the same, and the row says so");
    assert!(said(cx, handle, &view).contains("the project says: notifications.bell (same as general)\n"), "{}", said(cx, handle, &view));
    press_on(cx, handle, &view, "settings-reset-notifications-bell");
    assert_eq!(*heard.borrow(), [Heard::Reset(BETA.to_string(), Key::NotifyBell)], "the key of the row, and no other: nothing of another project, nothing else of this one");
    // What the file says when it was written without that key: beta says nothing, alpha still says what it said.
    show(cx, handle, &view, &config_of(&format!("[projects.\"{FOLDER}\".notifications]\nbell = false\n")));
    assert_eq!(bell_marks(&drawn(cx, handle)), (false, false), "beta is the general one again");
    pick(cx, handle, &view, FOLDER);
    assert_eq!(bell_marks(&drawn(cx, handle)), (true, false), "alpha's own is where it was");
}

#[test]
fn the_way_back_of_a_project_leaves_its_name_and_its_other_keys_in_the_file() {
    let text = format!("[projects.\"{BETA}\"]\nname = \"Beta\"\ncheckpoints = false\n[projects.\"{BETA}\".notifications]\nbell = true\nenabled = false\n");
    let back = crate::config_edit::apply(&text, &[crate::config_edit::Change::ResetForProject { folder: BETA.to_string(), table: "notifications", key: "bell" }]).expect("the file is changed");
    assert!(back.contains("name = \"Beta\"") && back.contains("checkpoints = false") && back.contains("enabled = false"), "{back}");
    assert!(!back.contains("bell"), "{back}");
    let config = Config::parse(&back).expect("a config");
    assert_eq!(config.project_name(std::path::Path::new(BETA)), "Beta");
    let (view, general) = (config.for_folder(std::path::Path::new(BETA)), config.general_view());
    assert!(!view.is_set(Key::NotifyBell) && view.is_set(Key::NotifyEnabled) && view.is_set(Key::Checkpoints), "only the bell is the general one again");
    assert!(view.same_as(&general, Key::NotifyBell) && !view.same_as(&general, Key::Checkpoints));
}

#[gpui_kit::test]
fn the_choice_is_a_path_so_two_projects_called_alike_are_two(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &Config::default());
    known(cx, handle, &view, &[PathBuf::from(APP_A), PathBuf::from(APP_B)]);
    open_more(cx, handle, &view, super::super::notifications_page::TERMINAL_ID);
    let (heard, _listening) = hear(cx, &view);
    let words = cx.update(|cx| {
        let view = view.read(cx);
        view.scope_choices().iter().map(|one| view.choice_words(one)).collect::<Vec<_>>()
    });
    assert_eq!(words.len(), 2);
    assert_ne!(words[0], words[1], "two projects that are called `app` are told apart in the list: {words:?}");
    assert!(words[0].contains("one") && words[1].contains("two"), "by the folder they are in: {words:?}");
    assert_eq!(scoped(cx, &view), (Scope::All, Some(PathBuf::from(APP_A))), "no tab is in a project: the first that the window lists");
    for (root, other) in [(APP_B, APP_A), (APP_A, APP_B)] {
        pick(cx, handle, &view, root);
        assert_eq!(scoped(cx, &view), (Scope::This, Some(PathBuf::from(root))));
        drawn(cx, handle);
        press_on(cx, handle, &view, "told-bell");
        assert_eq!(heard.borrow().last(), Some(&Heard::Project(root.to_string(), Pick::NotifyBell(false))), "{root}, and not {other}");
    }
}

#[gpui_kit::test]
fn the_choice_stays_through_a_search_and_a_change_of_page_and_comes_back_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, &says());
    pick(cx, handle, &view, BETA);
    drawn(cx, handle);
    search(cx, handle, &view, "bell");
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("settings-scope-all"), "the results are rows to go to: the strip is not drawn over them");
    assert_eq!(scoped(cx, &view), (Scope::This, Some(PathBuf::from(BETA))), "what is searched for changes nothing of the choice");
    search(cx, handle, &view, "");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("settings-scope-all") && bell_marks(&boxes) == (true, true), "the strip is back with the project that it had");
    // A page that has no row of a project: the choice is not on it and the page is the general one; the choice is there when the page is.
    go(cx, handle, &view, Page::Terminal);
    assert!(!cx.update(|cx| view.read(cx).in_project()));
    go(cx, handle, &view, Page::Notifications);
    assert!(cx.update(|cx| view.read(cx).in_project()));
    assert_eq!(scoped(cx, &view), (Scope::This, Some(PathBuf::from(BETA))));
}

#[gpui_kit::test]
fn an_edit_in_one_project_is_not_seen_in_another_and_each_shows_what_it_says_when_the_choice_comes_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, &says());
    let (heard, _listening) = hear(cx, &view);
    pick(cx, handle, &view, FOLDER);
    press_on(cx, handle, &view, "told-bell");
    assert_eq!(heard.borrow().last(), Some(&Heard::Project(FOLDER.to_string(), Pick::NotifyBell(true))));
    // The file is read again with that change in it: alpha says what the general settings say, as beta does, and gamma has still said nothing.
    show(cx, handle, &view, &config_of(&format!("[projects.\"{FOLDER}\".notifications]\nbell = true\n[projects.\"{BETA}\".notifications]\nbell = true\n")));
    let marks: Vec<(&str, (bool, bool))> = [FOLDER, GAMMA, BETA, FOLDER]
        .into_iter()
        .map(|root| {
            pick(cx, handle, &view, root);
            (root, bell_marks(&drawn(cx, handle)))
        })
        .collect();
    assert_eq!(marks, [(FOLDER, (true, true)), (GAMMA, (false, false)), (BETA, (true, true)), (FOLDER, (true, true))]);
    // A way back is the key of the project that is chosen: alpha's, and then no other's.
    press_on(cx, handle, &view, "settings-reset-notifications-bell");
    assert_eq!(heard.borrow().last(), Some(&Heard::Reset(FOLDER.to_string(), Key::NotifyBell)));
    show(cx, handle, &view, &config_of(&format!("[projects.\"{BETA}\".notifications]\nbell = true\n")));
    assert_eq!(bell_marks(&drawn(cx, handle)), (false, false), "alpha has gone back to the general one");
    pick(cx, handle, &view, BETA);
    assert_eq!(bell_marks(&drawn(cx, handle)), (true, true), "and beta has kept its own");
}

#[gpui_kit::test]
fn a_project_that_is_taken_out_leaves_the_choice_at_all_projects_and_is_not_replaced_by_another(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, &says());
    let (heard, _listening) = hear(cx, &view);
    pick(cx, handle, &view, BETA);
    assert_eq!(scoped(cx, &view).0, Scope::This);
    // The file takes beta out of the list: the window says its list again with beta not in it.
    let out = format!("[projects.\"{FOLDER}\".notifications]\nbell = false\n[projects.\"{BETA}\"]\nremoved = true\n[projects.\"{BETA}\".notifications]\nbell = true\n");
    show(cx, handle, &view, &config_of(&out));
    known(cx, handle, &view, &[PathBuf::from(FOLDER), PathBuf::from(GAMMA)]);
    assert_eq!(scoped(cx, &view), (Scope::All, Some(PathBuf::from(FOLDER))), "back at all projects, the front project the one that `This project` would be");
    drawn(cx, handle);
    press_on(cx, handle, &view, "told-bell");
    assert_eq!(*heard.borrow(), [Heard::General(Pick::NotifyBell(false))], "nothing is written into the table of the project that went, nor into another's");
    // Put back: it can be chosen again, and it is not chosen by itself.
    show(cx, handle, &view, &says());
    known(cx, handle, &view, &roots());
    assert_eq!(scoped(cx, &view).0, Scope::All);
    pick(cx, handle, &view, BETA);
    assert_eq!(bell_marks(&drawn(cx, handle)), (true, true), "its table was kept in the file while it was out");
}

#[gpui_kit::test]
fn a_folder_that_moved_is_not_the_project_that_was_chosen_and_its_table_is_left_alone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, &says());
    let (heard, _listening) = hear(cx, &view);
    pick(cx, handle, &view, BETA);
    let moved = if cfg!(windows) { "C:/projects/beta-moved" } else { "/projects/beta-moved" };
    known(cx, handle, &view, &[PathBuf::from(FOLDER), PathBuf::from(moved), PathBuf::from(GAMMA)]);
    assert_eq!(scoped(cx, &view), (Scope::All, Some(PathBuf::from(FOLDER))), "the folder that was chosen is not in the list: the choice is not given to the one that moved");
    assert_eq!(cx.update(|cx| view.read(cx).scope_choices().len()), 3);
    assert_eq!(bell_marks(&drawn(cx, handle)), (false, false), "the page is the general one");
    pick(cx, handle, &view, moved);
    assert_eq!(bell_marks(&drawn(cx, handle)), (false, false), "the table is of the old folder: the new one says nothing until it is given words of its own");
    assert!(heard.borrow().is_empty(), "no table is written, moved or taken out, by a change of the list: {:?}", heard.borrow());
    assert!(cx.update(|cx| view.read(cx).config.for_folder(std::path::Path::new(BETA)).is_set(Key::NotifyBell)), "the table of the old folder is in the file still");
}

#[gpui_kit::test]
fn the_window_that_is_opened_again_gets_back_the_project_that_was_picked_and_none_that_is_not_known(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, &says());
    pick(cx, handle, &view, GAMMA);
    let kept = cx.update(|cx| SettingsMemory::of(view.read(cx), cx)).expect("the settings keep what was chosen");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.choose_scope(Scope::All, cx);
            view.restore(&kept, window, cx);
        })
    })
    .expect("the window is open");
    assert_eq!(scoped(cx, &view), (Scope::This, Some(PathBuf::from(GAMMA))), "gamma was chosen, though the front tab is in alpha");
    // The project that was chosen is not one of this window's: nothing is chosen for another.
    known(cx, handle, &view, &[PathBuf::from(FOLDER), PathBuf::from(BETA)]);
    assert_eq!(scoped(cx, &view).0, Scope::All);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.restore(&kept, window, cx))).expect("the window is open");
    assert_eq!(scoped(cx, &view), (Scope::All, Some(PathBuf::from(FOLDER))), "gamma is not known now: it is not chosen");
}

#[gpui_kit::test]
fn on_the_projects_page_the_project_that_this_project_names_is_the_one_whose_line_is_open(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &says());
    front(cx, handle, &view, true);
    known(cx, handle, &view, &roots());
    let line = |cx: &mut TestAppContext| cx.update(|cx| (view.read(cx).yours.open, view.read(cx).yours_chosen()));
    drawn(cx, handle);
    assert!(!line(cx).0, "every line is shut until a press or a choice opens one");
    // `This project` is chosen: it is the front project, and the page shows what that project says of itself.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.choose_scope(Scope::This, cx))).expect("the window is open");
    drawn(cx, handle);
    assert_eq!(line(cx), (true, Some(PathBuf::from(FOLDER))), "the project of the strip has its line open");
    // Another is picked in the strip: its line is the open one, and the first is shut with it.
    pick(cx, handle, &view, BETA);
    drawn(cx, handle);
    assert_eq!(line(cx), (true, Some(PathBuf::from(BETA))), "another project is picked");
    // A pick that is made on another page opens its line when the Projects page is entered, and not before.
    go(cx, handle, &view, Page::Notifications);
    pick(cx, handle, &view, GAMMA);
    drawn(cx, handle);
    assert_eq!(line(cx).1, Some(PathBuf::from(BETA)), "no other page opens a line of the Projects page");
    go(cx, handle, &view, Page::Projects);
    drawn(cx, handle);
    assert_eq!(line(cx), (true, Some(PathBuf::from(GAMMA))), "the page is entered with the project that is named");
    // `All projects` names none: the line that is open stays as it is, and a hand that shuts it keeps it shut.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.choose_scope(Scope::All, cx))).expect("the window is open");
    drawn(cx, handle);
    assert_eq!(line(cx), (true, Some(PathBuf::from(GAMMA))));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.toggle_project(PathBuf::from(GAMMA), window, cx))).expect("the window is open");
    drawn(cx, handle);
    assert!(!line(cx).0, "a line that is pressed shut is shut");
}

#[test]
fn projects_called_alike_are_told_apart_by_the_nearest_folder_that_differs() {
    let others = |paths: &[&str]| paths.iter().map(|path| path.to_string()).collect::<Vec<_>>();
    assert_eq!(project_scope::told_apart("~/projects/alpha", &others(&["~/work/alpha"])), "projects");
    assert_eq!(project_scope::told_apart("~/work/alpha", &others(&["~/projects/alpha"])), "work");
    assert_eq!(project_scope::told_apart("~/alpha", &others(&["~/work/alpha"])), "~", "a folder in the home folder is said by the home folder");
    assert_eq!(project_scope::told_apart("~/clients/acme/app", &others(&["~/clients/zeta/app", "~/work/app"])), "acme");
    assert_eq!(project_scope::told_apart("~/a/work/app", &others(&["~/b/work/app"])), "a/work", "one more folder while the nearest is the same");
    assert_eq!(project_scope::told_apart("~/a/work/app", &others(&["~/b/work/app", "~/a/play/app"])), "a/work");
    assert_eq!(project_scope::told_apart("C:\\one\\app", &others(&["C:\\two\\app"])), "one", "a path of Windows is cut at its own separator");
    assert_eq!(project_scope::told_apart("/app", &others(&["~/app"])), "/app", "a folder with nothing above it is said whole");
}
