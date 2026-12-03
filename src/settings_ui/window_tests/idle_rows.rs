//! The switch and the number of the clean-up of a Task that nobody has used (b1554), after the rows of the clean-up of merged Tasks: off until the file says a number, a press picks a
//! week or Off, the number steps through the plain numbers and is there only while the switch is on, a search finds the rows, and where `This project` is chosen the four rows of the
//! clean-up show the project's own days, say `Reset to general` where the project says its own, and a press is written into the project's table. What the rule does is in
//! `worktree/idle_tests.rs` and `workspace/auto_idle_tests.rs`. Nothing here pins a size, a colour or a word.

use super::notify_buttons::reach;
use super::project_choice::{FOLDER, Heard, front, hear, project_says};
use super::*;
use crate::config::project::Key;
use crate::config::CLEAN_DAYS_ON;
use crate::settings_ui::clean_rows::{IDLE_DAYS_TITLE, IDLE_TITLE};

fn titles_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<&'static str> {
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::Projects, window, cx))).expect("the window is open");
    items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect()
}

#[gpui_kit::test]
fn the_switch_follows_the_merged_rows_and_the_agent_line_and_its_number_is_there_only_while_it_is_on(cx: &mut TestAppContext) {
    for days in [0, 30] {
        let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config { worktree_idle_days: days, ..Config::default() });
        let titles = titles_of(cx, handle, &view);
        let at = |title: &str| titles.iter().position(|have| *have == title).unwrap_or_else(|| panic!("{title} is a row of the page ({days} days): {titles:?}"));
        assert!(at(IDLE_TITLE) > at("Clean up merged Tasks"), "after the clean-up of what was merged ({days} days): {titles:?}");
        // MENDED to the new fact (b4532, rule 8): the line that a merge leaves stands with the clean-up of what was merged, under `After a merge`, and the idle rule begins the card `Clean up` after them.
        assert!(at("Remove agent Co-Authored-By line") < at(IDLE_TITLE), "the line that a merge leaves is before the rule of what nobody used ({days} days): {titles:?}");
        assert_eq!(titles.contains(&IDLE_DAYS_TITLE), days > 0, "the number is a row while the switch is on and none while it is off: {titles:?}");
        if days > 0 {
            assert_eq!(at(IDLE_DAYS_TITLE), at(IDLE_TITLE) + 1, "the number is the row under its switch: {titles:?}");
        }
        let boxes = drawn(cx, handle);
        assert!(boxes.has("clean-idle") && boxes.has("settings-row-clean-up-idle-tasks"), "named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn a_press_picks_a_week_or_off_and_the_number_steps_through_the_plain_numbers_and_says_only_its_own_key(cx: &mut TestAppContext) {
    {
        let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
        let (picked, _listening) = listen(cx, &view);
        assert!(!said(cx, &view).contains("clean idle Tasks"), "{}", said(cx, &view));
        reach(cx, handle, &view, "clean-idle");
        click(cx, handle, "clean-idle");
        assert_eq!(*picked.borrow(), [Pick::CleanIdleAfter(CLEAN_DAYS_ON)], "off: a press asks for a week");
    }
    let config = Config { worktree_idle_days: 30, worktree_clean_days: 7, ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &config);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("  worktrees: clean idle Tasks after 30 days\n"), "{}", said(cx, &view));
    reach(cx, handle, &view, "idle-days-up");
    click(cx, handle, "idle-days-down");
    click(cx, handle, "idle-days-up");
    reach(cx, handle, &view, "clean-idle");
    click(cx, handle, "clean-idle");
    assert_eq!(*picked.borrow(), [Pick::CleanIdleAfter(21), Pick::CleanIdleAfter(60), Pick::CleanIdleAfter(0)], "a step down, a step up and the switch turned off: each says its own key");
}

#[gpui_kit::test]
fn a_search_finds_the_rows_by_the_words_a_person_looks_for_them_by(cx: &mut TestAppContext) {
    for typed in ["idle", "unused tasks", "stale worktrees", "forgotten"] {
        // (One window at a time: the guard of this one is let go before the next is opened.)
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
        let found = super::agent_list::found(cx, handle, &view, typed);
        assert!(found.iter().any(|row| row.ends_with(&format!("/{IDLE_TITLE}"))), "{typed:?} finds the row: {found:?}");
    }
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config { worktree_idle_days: 14, ..Config::default() });
    let found = super::agent_list::found(cx, handle, &view, "days without use");
    assert!(found.iter().any(|row| row.ends_with(&format!("/{IDLE_DAYS_TITLE}"))), "the number is found while the switch is on: {found:?}");
}

#[gpui_kit::test]
fn this_project_shows_the_projects_own_days_with_the_dot_and_the_way_back_and_a_press_goes_to_its_table(cx: &mut TestAppContext) {
    // The project says its own idle days (14); the merged days are the general ones (7), and so are the days of every other project (30).
    let config = project_says("worktree_clean_days = 7\nworktree_idle_days = 30\n", "worktree_idle_days = 14\n");
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &config);
    front(cx, handle, &view, true);
    let (heard, _listening) = hear(cx, &view);
    // All projects is the page as it was: the general days (30 steps up to 60), no dot and no way back.
    let boxes = reach(cx, handle, &view, "idle-days-up");
    assert!(boxes.has("settings-scope-all") && boxes.has("settings-scope-this"), "the page has the choice now: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("settings-reset-worktree-idle-days") && !boxes.has("settings-reset-worktree-clean-days"));
    click(cx, handle, "idle-days-up");
    assert_eq!(*heard.borrow(), [Heard::General(Pick::CleanIdleAfter(60))], "all projects: the general setting");
    // This project: the project's own 14 days steps up to 21, and into the table of the project; the dot and the way back are the idle days' alone.
    click(cx, handle, "settings-scope-this");
    let boxes = reach(cx, handle, &view, "idle-days-up");
    assert!(boxes.has("settings-reset-worktree-idle-days"), "the idle days are the project's own: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("settings-reset-worktree-clean-days"), "the days after a merge are the general ones");
    click(cx, handle, "idle-days-up");
    click(cx, handle, "idle-days-down");
    reach(cx, handle, &view, "clean-idle");
    click(cx, handle, "clean-idle");
    reach(cx, handle, &view, "clean-merged");
    click(cx, handle, "clean-merged");
    assert_eq!(
        heard.borrow()[1..],
        [
            Heard::Project(FOLDER.to_string(), Pick::CleanIdleAfter(21)),
            Heard::Project(FOLDER.to_string(), Pick::CleanIdleAfter(10)),
            Heard::Project(FOLDER.to_string(), Pick::CleanIdleAfter(0)),
            Heard::Project(FOLDER.to_string(), Pick::CleanMergedAfter(0)),
        ],
        "this project: the project's table, and the days it shows are its own (14 steps to 21 and 10; 7 is on, so a press turns it off)"
    );
    // The four rows are what the project may say, so none of them is dimmed as the same for every project; a row of the page that is the same for every project is.
    let boxes = drawn(cx, handle);
    for name in ["settings-same-clean-up-merged-tasks", "settings-same-days-after-the-merge", "settings-same-clean-up-idle-tasks", "settings-same-days-without-use"] {
        assert!(!boxes.has(name), "{name}: a row that the project may say is not dimmed: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    assert!(boxes.0.keys().any(|name| name.starts_with("settings-same-")), "the rest of the page is dimmed where it is the same for every project: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // And the way back is the key of the table that is taken out.
    click(cx, handle, "settings-reset-worktree-idle-days");
    assert_eq!(heard.borrow().last(), Some(&Heard::Reset(FOLDER.to_string(), Key::WorktreeIdleDays)));
    // Back at All projects the page shows the general days again, and no dot.
    click(cx, handle, "settings-scope-all");
    assert!(!drawn(cx, handle).has("settings-reset-worktree-idle-days"));
}

#[gpui_kit::test]
fn a_tab_in_no_project_has_no_choice_on_the_page_and_the_rows_are_the_general_ones(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &project_says("worktree_idle_days = 30\n", "worktree_idle_days = 14\n"));
    front(cx, handle, &view, false);
    let (picked, _listening) = listen(cx, &view);
    let boxes = reach(cx, handle, &view, "idle-days-up");
    let names: Vec<&String> = boxes.0.keys().filter(|name| name.starts_with("settings-scope") || name.starts_with("settings-same") || name.starts_with("settings-reset")).collect();
    assert!(names.is_empty(), "nothing of the choice where no project is: {names:?}");
    click(cx, handle, "idle-days-up");
    assert_eq!(*picked.borrow(), [Pick::CleanIdleAfter(60)], "the general days: the table that is in the file speaks for a folder that no tab is in");
}
