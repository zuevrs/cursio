//! The one row of General that opens the first steps again (it stands in `More`: the page holds the seven rows of the calm shape before a fold), and the line beside it about what comes back
//! when Cursio opens: the row asks the window for the card and changes no setting, and the line has a way to the switch that decides whether agents start again in their sessions
//! (`Resume agents`, on the Agents page), which is found where it is and not made twice.

use super::cursor_rows::into_view;
use super::*;
use crate::settings_ui::general_page::MORE_ID;

/// What the window was asked for: how many times for the first steps.
fn count_setup_asked(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Rc<RefCell<usize>>, gpui_kit::Subscription) {
    let asked = Rc::new(RefCell::new(0));
    let counted = asked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::OpenSetup) {
                *counted.borrow_mut() += 1;
            }
        })
    });
    (asked, listening)
}

#[gpui_kit::test]
fn the_row_that_opens_the_first_steps_again_asks_the_window_for_the_card_once_and_changes_no_setting(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let (asked, _listening) = count_setup_asked(cx, &view);
    let before = cx.update(|cx| view.read(cx).config.clone());
    assert!(!drawn(cx, handle).has("general-open-setup"), "the row stands behind `More` until the fold is opened");
    open_more(cx, handle, &view, MORE_ID);
    let boxes = into_view(cx, handle, &view, "general-open-setup");
    assert!(boxes.has("general-open-setup") && boxes.has("general-open-resume"), "the row and the way to the switch are drawn on General: {:?}", boxes.0.keys().collect::<Vec<_>>());
    click(cx, handle, "general-open-setup");
    assert_eq!(*asked.borrow(), 1, "one press asks once");
    assert_eq!(cx.update(|cx| view.read(cx).config.clone()), before, "opening the steps changes no setting");
    assert!(said(cx, &view).contains("page: general\n"), "and the page stays where it is: {}", said(cx, &view));
}

#[gpui_kit::test]
fn the_line_about_what_comes_back_points_to_resume_agents_where_it_is_and_adds_no_switch_of_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let (asked, _listening) = count_setup_asked(cx, &view);
    let before = cx.update(|cx| view.read(cx).config.clone());
    open_more(cx, handle, &view, MORE_ID);
    into_view(cx, handle, &view, "general-open-resume");
    click(cx, handle, "general-open-resume");
    assert!(said(cx, &view).contains("page: agents\n"), "the way goes to the page of the agents: {}", said(cx, &view));
    assert_eq!(*asked.borrow(), 0, "and does not open the steps");
    assert_eq!(cx.update(|cx| view.read(cx).config.clone()), before, "it only shows where the switch is: it sets nothing");
    // The switch is the one that was there, found in its row, and General has no second one.
    let boxes = drawn(cx, handle);
    assert!(boxes.0.keys().any(|name| name.contains("resume-agents")), "the switch of Agents is drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_search_for_the_first_steps_finds_the_row_behind_more_and_its_line_is_the_one_the_page_draws(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    drawn(cx, handle);
    for typed in ["first steps", "setup", "another agent", "reopen"] {
        let found = cx.update(|cx| view.read(cx).found_rows(typed));
        let hit = found.iter().find(|hit| hit.page == Page::General && hit.title == "Add another agent");
        let hit = hit.unwrap_or_else(|| panic!("{typed:?} finds the row on General; what it finds: {:?}", found.iter().map(|hit| format!("{}/{}", hit.page.name(), hit.title)).collect::<Vec<_>>()));
        assert_eq!(hit.group, Some(MORE_ID), "{typed:?}: the row is behind `More`, so the search opens the fold for it");
        assert_eq!(&*hit.detail, tr!(crate::settings_ui::general_page::SETUP_ABOUT), "{typed:?}: the search says the line that the page says");
    }
}
