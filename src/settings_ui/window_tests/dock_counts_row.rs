//! The row `Dock badge counts` and the grid under it through the real input path (`fix163`, t3): the row is lit by the choice of
//! `dock_badge_counts` while the Error and the Done Badge cells of the grid are what that choice makes them, and while they are not it lights no
//! segment and says where the rest is set; a press on a segment picks the choice, a press on a cell picks its key, and the page follows the
//! file the moment it is read again. The number itself and the rules of the choice are in `config/dock_number_tests.rs`; the cells are in
//! `notify_grid.rs` (the window tests of the grid).

#[cfg(unix)]
use super::welcome_settings::narrow;
use super::*;
#[cfg(unix)]
use crate::config::DockCounts;
#[cfg(unix)]
use crate::config::grid::{State, Way};

/// The line that `describe` has for the row: which segment is lit, or that none is and where the rest is told.
fn row_says(said: &str) -> String {
    said.lines().find_map(|line| line.strip_prefix("  dock badge counts: ")).unwrap_or_else(|| panic!("no line for the row in {said}")).to_string()
}

/// A press on a control by its name, in the middle of the box it was last drawn in, after the page was taken down to it as a script's `ctlinto` does.
/// MENDED to the new fact (`build280_subscriptions_place`): the strip of the pages over a narrow window has one chip more (`Subscriptions`) and wraps
/// into a line more, so the page under it is that much lower and the Done Badge cell of the grid stood under the fold of the card, where a press at the
/// middle of its box lands on nothing. The test is of what a press picks, not of where the fold falls.
#[cfg(unix)]
fn press_named(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    super::agent_list::scrolled_to(cx, handle, view, name);
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
    press(cx, handle, x, y);
}

/// What the page says of the row after it has been given `config` to show.
fn after_showing(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config) -> String {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).unwrap();
    row_says(&said(cx, view))
}

const SET_IN_THE_GRID: &str = "none lit [Set in How each state is told]";

/// The window writes what a press picks and reads the file back: here the file is the text that the picks make, and the page is shown what it says.
#[cfg(unix)]
fn follow(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, pick: Pick, file: &mut String) -> String {
    *file = crate::config_edit::apply(file, &pick.changes()).expect("it is written");
    after_showing(cx, handle, view, &Config::parse(file).expect("it is read"))
}

#[gpui_kit::test]
fn the_row_is_lit_by_the_choice_while_the_cells_agree_and_lights_none_while_they_do_not(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &Config::default());
    let shown = |text: &str| Config::parse(text).expect("a config");
    // As it comes, and as the choice says it.
    assert_eq!(row_says(&said(cx, &view)), "Waiting");
    assert_eq!(after_showing(cx, handle, &view, &shown("dock_badge_counts = \"waiting_and_done\"\n")), "Waiting and done");
    assert_eq!(after_showing(cx, handle, &view, &shown("dock_badge_counts = \"waiting\"\n")), "Waiting");
    // A cell that the file says against the choice, in either direction, or two that differ: no segment.
    assert_eq!(after_showing(cx, handle, &view, &shown("dock_badge_counts = \"waiting_and_done\"\n[notifications]\ndone_badge = false\n")), SET_IN_THE_GRID);
    assert_eq!(after_showing(cx, handle, &view, &shown("[notifications]\nerror_badge = true\n")), SET_IN_THE_GRID);
    assert_eq!(after_showing(cx, handle, &view, &shown("[notifications]\nerror_badge = true\ndone_badge = true\n")), SET_IN_THE_GRID, "both on against the choice that is not said");
    assert_eq!(after_showing(cx, handle, &view, &shown("dock_badge_counts = \"waiting_and_done\"\n[notifications]\nerror_badge = false\ndone_badge = false\n")), SET_IN_THE_GRID, "both off against the choice");
    // A cell that the file says and that agrees is the choice's own word again.
    assert_eq!(after_showing(cx, handle, &view, &shown("dock_badge_counts = \"waiting\"\n[notifications]\ndone_badge = false\n")), "Waiting");
    assert_eq!(after_showing(cx, handle, &view, &shown("dock_badge_counts = \"waiting_and_done\"\n[notifications]\ndone_badge = true\nerror_badge = true\n")), "Waiting and done");
    // The other two Badge cells and the master have no say in what the row shows.
    assert_eq!(after_showing(cx, handle, &view, &shown("dock_badge = false\n[notifications]\nworking_badge = true\nneeds_badge = false\n")), "Waiting");
    // And the grid below says what the cells are, with the choice as their default.
    assert_eq!(after_showing(cx, handle, &view, &shown("dock_badge_counts = \"waiting_and_done\"\n")), "Waiting and done");
    assert!(said(cx, &view).contains("error [mark banner badge] | done [mark banner badge]\n"), "{}", said(cx, &view));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_press_on_a_segment_picks_the_choice_and_a_press_on_a_cell_picks_its_key_and_the_page_follows_the_file(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &Config::default());
    narrow(cx, handle, 700.0, 1400.0);
    let (picked, _listening) = listen(cx, &view);
    press_named(cx, handle, &view, "dock-badge-counts-waiting-and-done");
    assert_eq!(picked.borrow().last(), Some(&Pick::DockBadgeCounts(DockCounts::WaitingAndDone)));
    let mut file = String::new();
    assert_eq!(follow(cx, handle, &view, Pick::DockBadgeCounts(DockCounts::WaitingAndDone), &mut file), "Waiting and done");
    narrow(cx, handle, 700.0, 1400.0);
    // The Done Badge cell is on (the choice makes it so), so a press turns it off.
    press_named(cx, handle, &view, "notify-grid-done-badge");
    assert_eq!(picked.borrow().last(), Some(&Pick::NotifyCell(State::Done, Way::Badge, false)));
    assert_eq!(follow(cx, handle, &view, Pick::NotifyCell(State::Done, Way::Badge, false), &mut file), SET_IN_THE_GRID);
    narrow(cx, handle, 700.0, 1400.0);
    // The segment that is not lit by anything is pressed again: it picks its choice, and the page lights it.
    press_named(cx, handle, &view, "dock-badge-counts-waiting-and-done");
    assert_eq!(picked.borrow().last(), Some(&Pick::DockBadgeCounts(DockCounts::WaitingAndDone)));
    assert_eq!(follow(cx, handle, &view, Pick::DockBadgeCounts(DockCounts::WaitingAndDone), &mut file), "Waiting and done");
    assert_eq!(file.matches("done_badge").count(), 1, "the cell that the file says was moved where it stood: {file}");
    narrow(cx, handle, 700.0, 1400.0);
    press_named(cx, handle, &view, "dock-badge-counts-waiting");
    assert_eq!(picked.borrow().last(), Some(&Pick::DockBadgeCounts(DockCounts::Waiting)));
    assert_eq!(follow(cx, handle, &view, Pick::DockBadgeCounts(DockCounts::Waiting), &mut file), "Waiting");
    assert!(file.contains("dock_badge_counts = \"waiting\"") && file.contains("done_badge = false") && !file.contains("error_badge"), "{file}");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_row_stands_between_the_master_and_the_grid_and_inside_the_card_at_every_width(cx: &mut TestAppContext) {
    // The settings stand over the window with 10 points on each side: 880 is a window of 900 points, 680 one of 700, 390 one of 410, 330 one of 350.
    for width in [880.0, 680.0, 390.0, 330.0] {
        let (_guard, handle, _view) = settings_window(cx, Page::Notifications, &Config::default());
        let boxes = narrow(cx, handle, width, 1400.0);
        let body = boxes.at("settings-body");
        let (waiting, both) = (boxes.at("dock-badge-counts-waiting"), boxes.at("dock-badge-counts-waiting-and-done"));
        for (name, spot) in [("dock-badge-counts-waiting", waiting), ("dock-badge-counts-waiting-and-done", both)] {
            let here = format!("{name} at {width}: {spot:?} in {body:?}");
            assert!(spot.x >= body.x - 0.5 && spot.right() <= body.right() + 0.5, "a segment is inside the card: {here}");
        }
        assert!(waiting.right() <= both.x + 2.0, "Waiting stands before Waiting and done and none lies over the other: {waiting:?} {both:?} at {width}");
        assert!(same(waiting.y, both.y), "the two segments stand level: {waiting:?} {both:?} at {width}");
        let master = boxes.at("dock-badge");
        let first_row = boxes.at("notify-grid-row-working");
        assert!(master.y < waiting.y && waiting.bottom() <= first_row.y + 2.0, "the row stands under the Dock badge switch and over the grid at {width}: {master:?} {waiting:?} {first_row:?}");
    }
}
