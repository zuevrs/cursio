//! "For this project" on the pages of the settings (`project_scope.rs`, build59): the choice `All projects | This project: NAME` under the head of
//! a page that has a row a project may say for itself and under no other, the rows of `This project` (the project's values, the quiet dot and
//! `Reset to general` of what the project says, the dim of what it cannot say), and where a pick goes: into the project's table, or into the
//! general settings. Nothing is written: what a click chooses is heard from the window, as in the other tests of the settings.

use super::tools_calm::press_on;
use super::*;
use crate::config::project::Key;
use std::path::PathBuf;

// Mended to the new fact (design51, his A835): the head of a page has its lead and the choice of the project stands under it, so the first rows of a page of this choice
// stand lower and the bell's switch is under the fold of the first screen: the tests of a press on a row take the page down to it first (`press_on`, as a script would).

/// The project that the front tab is in: a folder that is no folder of this Mac, for a table speaks for it by its name alone. On Windows a folder is a whole path
/// with a drive (`config::project` looks for no table of one that has none), so the one of the test has `C:`, and `/` between its parts as the file may write it.
pub(super) const FOLDER: &str = if cfg!(windows) { "C:/projects/alpha" } else { "/projects/alpha" };

/// A folder above `FOLDER`, for the table that speaks for the project from above.
const ABOVE: &str = if cfg!(windows) { "C:/projects" } else { "/projects" };

/// What the window asked of the shell: a general setting, one of the project of `FOLDER` (or of the folder that the table is under), or the
/// way back of one.
#[derive(Debug, PartialEq)]
pub(super) enum Heard {
    General(Pick),
    Project(String, Pick),
    Reset(String, Key),
}

pub(super) fn hear(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Rc<RefCell<Vec<Heard>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::<Heard>::new()));
    let said = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| match event {
            SettingsEvent::Pick(pick) => said.borrow_mut().push(Heard::General(pick.clone())),
            SettingsEvent::PickForProject { folder, pick } => said.borrow_mut().push(Heard::Project(folder.clone(), pick.clone())),
            SettingsEvent::ResetForProject { folder, key } => said.borrow_mut().push(Heard::Reset(folder.clone(), *key)),
            _ => {}
        })
    });
    (heard, listening)
}

/// The front tab is in the project of `FOLDER`, or in none.
pub(super) fn front(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, project: bool) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| view.set_project(project.then(|| (PathBuf::from(FOLDER), "alpha".to_string())), cx))
    })
    .expect("the window is open");
}

pub(super) fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).expect("the window is open");
}

pub(super) fn go(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, page: Page) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(page, window, cx))).expect("the window is open");
}

/// The general settings `general` and the project of `FOLDER` that says `project` of the notifications.
fn notified(general: &str, project: &str) -> Config {
    Config::parse(&format!("{general}\n[projects.\"{FOLDER}\".notifications]\n{project}\n")).expect("a config")
}

/// The general settings `general` and the project of `FOLDER` that says `project` at the top of its table.
pub(super) fn project_says(general: &str, project: &str) -> Config {
    Config::parse(&format!("{general}\n[projects.\"{FOLDER}\"]\n{project}\n")).expect("a config")
}

/// The general settings that have the banners on, the bell on and the project of `FOLDER` that turns the bell off.
fn the_bell_is_off_here() -> Config {
    notified("[notifications]\nenabled = true\nbell = true\n", "bell = false\n")
}

#[gpui_kit::test]
fn the_choice_stands_under_the_head_of_each_page_that_has_a_row_a_project_may_say_and_of_no_other(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &Config::default());
    front(cx, handle, &view, true);
    for page in [Page::Appearance, Page::Notifications, Page::Shortcuts, Page::Dictation, Page::Terminal, Page::Agents, Page::Rail, Page::Tools] {
        go(cx, handle, &view, page);
        let boxes = drawn(cx, handle);
        let (all, this) = (boxes.has("settings-scope-all"), boxes.has("settings-scope-this"));
        assert_eq!((all, this), (page.has_project_rows(), page.has_project_rows()), "{page:?}: {:?}", boxes.0.keys().collect::<Vec<_>>());
        if page.has_project_rows() {
            // MENDED to the new fact (his A1148c): the head is read by its title, the window having no close sign (the sheet's) to stand for it.
            let (head, body, strip) = (boxes.at("settings-title"), boxes.at("settings-body"), boxes.at("settings-scope-all"));
            assert!(strip.y >= head.bottom() && strip.bottom() <= body.y, "the choice is between the head and the rows, and does not scroll: {head:?} {strip:?} {body:?}");
        }
    }
}

#[gpui_kit::test]
fn a_tab_in_no_project_has_no_choice_and_no_dimmed_row_and_no_dot(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &the_bell_is_off_here());
    front(cx, handle, &view, false);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("settings-row-banners"), "the page is drawn");
    let names: Vec<&String> = boxes.0.keys().filter(|name| name.starts_with("settings-scope") || name.starts_with("settings-same") || name.starts_with("settings-reset")).collect();
    assert!(names.is_empty(), "nothing of the choice where no project is: {names:?}");
    // The table that is in the file speaks for a folder that no tab is in: it changes nothing here.
    let (heard, _listening) = hear(cx, &view);
    press_on(cx, handle, &view, "told-bell");
    assert_eq!(*heard.borrow(), [Heard::General(Pick::NotifyBell(false))]);
}

#[gpui_kit::test]
fn this_project_shows_what_the_project_says_with_a_dot_and_a_way_back_and_all_projects_shows_the_general_rows(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &the_bell_is_off_here());
    front(cx, handle, &view, true);
    let (heard, _listening) = hear(cx, &view);
    // All projects is what the page always was: no dot, no way back, and the bell is on, so a press turns it off, for everyone.
    let boxes = drawn(cx, handle);
    assert!(boxes.has("settings-scope-all") && !boxes.has("settings-reset-notifications-bell"));
    press_on(cx, handle, &view, "told-bell");
    assert_eq!(*heard.borrow(), [Heard::General(Pick::NotifyBell(false))], "all projects: the general setting");
    // This project: the bell is the project's own, off, and so a press turns it on, for the project; the dot and the way back are there
    // for it and for no other row.
    click(cx, handle, "settings-scope-this");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("settings-reset-notifications-bell"), "the bell is the project's own: {:?}", boxes.0.keys().collect::<Vec<_>>());
    for other in ["programs", "finished-after", "agent-idle", "enabled"] {
        assert!(!boxes.has(&format!("settings-reset-notifications-{other}")), "{other} is the general one");
    }
    press_on(cx, handle, &view, "told-bell");
    assert_eq!(heard.borrow().last(), Some(&Heard::Project(FOLDER.to_string(), Pick::NotifyBell(true))), "this project: the project's table");
    // And back: the choice is a choice of what the page shows, and All projects shows the general rows again.
    click(cx, handle, "settings-scope-all");
    assert!(!drawn(cx, handle).has("settings-reset-notifications-bell"));
}

#[gpui_kit::test]
fn the_window_says_which_project_this_project_is_and_which_keys_its_table_says(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &the_bell_is_off_here());
    front(cx, handle, &view, true);
    let said = |cx: &mut TestAppContext| cx.update_window(handle, |_, _, cx| view.read(cx).describe(cx)).expect("the window is open");
    assert!(!said(cx).contains("scope:"), "all projects: nothing of a scope");
    click(cx, handle, "settings-scope-this");
    let now = said(cx);
    assert!(now.contains("  scope: this project alpha; the project says: notifications.bell\n"), "{now}");
    show(cx, handle, &view, &notified("[notifications]\nenabled = true\nbell = true\n", ""));
    assert!(said(cx).contains("the project says: nothing\n"), "{}", said(cx));
}

#[gpui_kit::test]
fn reset_to_general_asks_for_the_key_of_the_row_to_come_out_of_the_table_of_the_project(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &the_bell_is_off_here());
    front(cx, handle, &view, true);
    let (heard, _listening) = hear(cx, &view);
    click(cx, handle, "settings-scope-this");
    drawn(cx, handle);
    press_on(cx, handle, &view, "settings-reset-notifications-bell");
    assert_eq!(*heard.borrow(), [Heard::Reset(FOLDER.to_string(), Key::NotifyBell)], "the key is taken out, the switch is not flipped by the press on its row");
    // The file is read again without the key: the dot and the way back are gone and the bell is the general one.
    show(cx, handle, &view, &notified("[notifications]\nenabled = true\nbell = true\n", ""));
    assert!(!drawn(cx, handle).has("settings-reset-notifications-bell"));
}

#[gpui_kit::test]
fn a_row_that_cannot_differ_is_dimmed_and_says_so_in_this_project_and_is_as_it_was_in_all_projects(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &the_bell_is_off_here());
    front(cx, handle, &view, true);
    // Mended to the new fact (the Notifications page in the calm shape): the rows about programs and agents are behind two folds, which are opened first, and the rows are named by their new titles.
    open_more(cx, handle, &view, super::super::notifications_page::TERMINAL_ID);
    open_more(cx, handle, &view, super::super::notifications_page::AGENTS_ID);
    let said = ["settings-same-dock-badge", "settings-same-exit-code"];
    let boxes = drawn(cx, handle);
    for name in said {
        assert!(!boxes.has(name), "{name} is not there in all projects");
    }
    click(cx, handle, "settings-scope-this");
    let boxes = drawn(cx, handle);
    for name in said {
        assert!(boxes.has(name), "{name}: the setting is the same for every project: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    for name in ["settings-same-bell", "settings-same-banners", "settings-same-long-commands", "settings-same-agent-goes-quiet", "settings-same-messages-from-programs"] {
        assert!(!boxes.has(name), "{name}: a project may say this one");
    }
    // The note stands by the title, on the title's line, and the row is as tall as it was.
    let (note, title) = (boxes.at("settings-same-dock-badge"), boxes.at("settings-row-dock-badge"));
    assert!(note.x >= title.right() && (note.middle() - title.middle()).abs() <= 12.0, "{note:?} {title:?}");
}

#[gpui_kit::test]
fn the_table_that_speaks_for_the_project_is_the_one_that_is_written_whatever_folder_it_is_under(cx: &mut TestAppContext) {
    // A table of a folder above the project speaks for it (the nearest table does): a pick is written in that table, not in a second one.
    let above = Config::parse(&format!("[notifications]\nenabled = true\nbell = true\n[projects.\"{ABOVE}\".notifications]\nbell = false\n")).expect("a config");
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &above);
    front(cx, handle, &view, true);
    let (heard, _listening) = hear(cx, &view);
    click(cx, handle, "settings-scope-this");
    drawn(cx, handle);
    press_on(cx, handle, &view, "told-bell");
    assert_eq!(*heard.borrow(), [Heard::Project(ABOVE.to_string(), Pick::NotifyBell(true))]);
    // No table speaks for it: the pick is written under the project's own folder.
    show(cx, handle, &view, &Config::parse("[notifications]\nenabled = true\nbell = true\n").expect("a config"));
    drawn(cx, handle);
    press_on(cx, handle, &view, "told-bell");
    assert_eq!(heard.borrow().last(), Some(&Heard::Project(FOLDER.to_string(), Pick::NotifyBell(false))));
}

#[gpui_kit::test]
fn the_threads_switch_turns_tools_down_for_a_project_and_never_up_and_a_return_to_the_general_level_is_a_reset(cx: &mut TestAppContext) {
    let general = "chat_tools = \"panes\"\n";
    let (_guard, handle, view) = super::tools_calm::tools_window(cx, &Config::parse(general).expect("a config"));
    front(cx, handle, &view, true);
    let (heard, _listening) = hear(cx, &view);
    // All projects: the general setting, as ever.
    super::tools_calm::press_on(cx, handle, &view, "chat-tools");
    assert_eq!(*heard.borrow(), [Heard::General(Pick::ChatTools(config::ChatTools::None))]);
    // This project, which says nothing: a press turns the tools off for the project.
    click(cx, handle, "settings-scope-this");
    drawn(cx, handle);
    super::tools_calm::press_on(cx, handle, &view, "chat-tools");
    assert_eq!(heard.borrow().last(), Some(&Heard::Project(FOLDER.to_string(), Pick::ChatTools(config::ChatTools::None))));
    // The project has them off (and the dot and the way back stand by the switch): a press turns them on, and that is the general level,
    // which is the project saying nothing, so the key goes out of its table.
    show(cx, handle, &view, &project_says(general, "chat_tools = \"none\"\n"));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("settings-reset-chat-tools"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    super::tools_calm::press_on(cx, handle, &view, "chat-tools");
    assert_eq!(heard.borrow().last(), Some(&Heard::Reset(FOLDER.to_string(), Key::ChatTools)));
    // The way back is a press of its own too, and it is not a press on the switch.
    let before = heard.borrow().len();
    super::tools_calm::press_on(cx, handle, &view, "settings-reset-chat-tools");
    assert_eq!(heard.borrow().len(), before + 1, "one ask, not two: {:?}", heard.borrow());
    assert_eq!(heard.borrow().last(), Some(&Heard::Reset(FOLDER.to_string(), Key::ChatTools)));
}

#[gpui_kit::test]
fn a_pick_is_the_projects_only_where_a_project_may_say_it_and_this_project_is_chosen_on_a_page_that_has_the_choice(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    front(cx, handle, &view, true);
    let asked = |cx: &mut TestAppContext, pick: Pick| -> String {
        cx.update_window(handle, |_, _, cx| {
            view.update(cx, |view, _| match view.project_event(&pick) {
                None => "general".to_string(),
                Some(SettingsEvent::PickForProject { folder, pick }) => format!("project {folder} {pick:?}"),
                Some(SettingsEvent::ResetForProject { folder, key }) => format!("reset {folder} {key:?}"),
                Some(_) => "something else".to_string(),
            })
        })
        .expect("the window is open")
    };
    // All projects, the first thing a page says: everything is a general pick.
    assert_eq!(asked(cx, Pick::DefaultChatAgent("Plain".into())), "general");
    click(cx, handle, "settings-scope-this");
    drawn(cx, handle);
    assert_eq!(asked(cx, Pick::DefaultChatAgent("Plain".into())), format!("project {FOLDER} {:?}", Pick::DefaultChatAgent("Plain".into())));
    // `Not the default` is the project going back to the general agent: an empty name is none that a table holds.
    assert_eq!(asked(cx, Pick::DefaultChatAgent(String::new())), format!("reset {FOLDER} {:?}", Key::DefaultChatAgent));
    assert_eq!(asked(cx, Pick::Checkpoints(false)), format!("project {FOLDER} {:?}", Pick::Checkpoints(false)));
    // What no project may say stays the general one, in both: a list's button, a look, a switch of the Terminal.
    for pick in [Pick::Theme(ThemeChoice::Dark), Pick::DockBadge(false), Pick::NotifyCommands(true)] {
        assert_eq!(asked(cx, pick.clone()), "general", "{pick:?}");
    }
    // A page that has no choice has no project either, whatever was chosen on the one before.
    go(cx, handle, &view, Page::Appearance);
    assert_eq!(asked(cx, Pick::Checkpoints(false)), "general");
}

#[gpui_kit::test]
fn the_default_agent_of_a_project_is_said_at_the_top_of_the_agents_page_with_a_way_back(cx: &mut TestAppContext) {
    let general = "default_chat_agent = \"Plain\"\n";
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::parse(general).expect("a config"));
    front(cx, handle, &view, true);
    let boxes = drawn(cx, handle);
    // Mended to the new fact: the agent a new Thread starts with is one choice in the card of the page for every agent, in both scopes (the line that only said it for a project, and the button of an
    // agent's row that chose it, are gone), so that `This project` shows the project's agent in the same choice and the way back beside it.
    assert!(boxes.has("select-agents-default") && !boxes.has("settings-reset-default-chat-agent"), "all projects: the choice, and no way back to anything");
    click(cx, handle, "settings-scope-this");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("select-agents-default") && !boxes.has("settings-reset-default-chat-agent"), "the general agent, no way back");
    // The pin of 160 points under the top of the body is DELETED, a pin of look (rule 8): the head of the page for every agent is over the card now. DELETED (a pin of look): that the choice stood over the
    // note at the start of a session, in the card of the page: the note is a row of the tab Workers & access, and the choice is the first row of the tab Connections.
    assert!(!boxes.has("tell-agents"), "the note is not on the tab with the choice");
    let (heard, _listening) = hear(cx, &view);
    show(cx, handle, &view, &project_says(general, "default_chat_agent = \"Other\"\n"));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("settings-reset-default-chat-agent"), "the project's own: {:?}", boxes.0.keys().collect::<Vec<_>>());
    click(cx, handle, "settings-reset-default-chat-agent");
    assert_eq!(*heard.borrow(), [Heard::Reset(FOLDER.to_string(), Key::DefaultChatAgent)]);
}

#[gpui_kit::test]
fn the_search_finds_the_same_rows_in_both_scopes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &the_bell_is_off_here());
    front(cx, handle, &view, true);
    let read = |cx: &mut TestAppContext| -> (Vec<String>, Vec<String>) {
        cx.update_window(handle, |_, _, cx| {
            view.update(cx, |view, _| {
                let entries: Vec<String> = [Page::Notifications, Page::Agents, Page::Tools]
                    .into_iter()
                    .flat_map(|page| view.searchable_of(page))
                    .map(|(title, detail, words, group)| format!("{title}|{detail}|{words}|{group:?}"))
                    .collect();
                let found: Vec<String> = ["bell", "banner", "checkpoint", "default agent", "tools", "quiet"]
                    .into_iter()
                    .flat_map(|query| view.found_rows(query).into_iter().map(move |hit| format!("{query}: {:?} {}", hit.page, hit.title)))
                    .collect();
                (entries, found)
            })
        })
        .expect("the window is open")
    };
    let (entries_all, found_all) = read(cx);
    click(cx, handle, "settings-scope-this");
    let (entries_this, found_this) = read(cx);
    assert_eq!(entries_all, entries_this, "the words that find a row are the row's, whichever scope the page is in");
    assert_eq!(found_all, found_this);
    assert!(found_this.iter().any(|hit| hit.contains("Bell")), "the bell row is found by its word: {found_this:?}");
    assert!(found_this.iter().any(|hit| hit.starts_with("checkpoint:")), "{found_this:?}");
}
