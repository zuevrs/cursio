//! The grid of the Notifications page through the real input path (`build106`, t1): sixteen cells, four rows (Working, Needs you, Error, Done)
//! by four columns (Mark, Banner, Badge, Sound), each a switch of its own named `notify-grid-STATE-WAY`. The cells are where the rows and the
//! columns say, inside the card down to the narrowest window; a press on one picks ITS key the other way from what it shows and no other; the
//! two old switches above the grid (Banners and Dock badge) leave the cells of their column pressable when they are off; and what the page
//! says of itself (`describe`) follows the file the moment it is read again. The table of what every cell is and does is in
//! `config/grid_tests.rs`, and the paths that read it are in `shell/grid_paths_tests.rs`.

use super::agent_list::scrolled_to;
use super::welcome_settings::narrow;
use super::*;
use crate::config::grid::{STATES, State, WAYS, Way};

/// The name that a script clicks for the cell of a state and a way.
fn cell_name(state: State, way: Way) -> String {
    format!("notify-grid-{}-{}", state.word(), way.word())
}

/// A press on a control that is named by something that is not a `'static` word.
fn press_cell(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
    press(cx, handle, x, y);
}

#[gpui_kit::test]
fn the_grid_is_four_rows_of_four_cells_in_the_order_of_the_states_and_the_ways_inside_the_card_at_every_width(cx: &mut TestAppContext) {
    // The settings stand over the window with 10 points on each side: 680 is a window of 700 points, 390 one of 410, and 330 the narrowest, of 350
    // (what is narrower is not promised: the faults of 200 to 400 points are left alone).
    for width in [680.0, 390.0, 330.0] {
        let (_guard, handle, _view) = settings_window(cx, Page::Notifications, &Config::default());
        let boxes = narrow(cx, handle, width, 1400.0);
        let body = boxes.at("settings-body");
        for (row, state) in STATES.into_iter().enumerate() {
            for (column, way) in WAYS.into_iter().enumerate() {
                let cell = boxes.at(&cell_name(state, way));
                let here = format!("{} at {width}: {cell:?} in {body:?}", cell_name(state, way));
                assert!(cell.x >= body.x - 0.5 && cell.right() <= body.right() + 0.5, "a cell is inside the card: {here}");
                // A narrow window has the row of pages wrapped over the page, and the page goes down: how far is the body's own, and the cells stand
                // in the page whether the body shows them or not, so only the way across is held to the card.
                assert!(cell.y >= body.y - 0.5, "and not above the page's window: {here}");
                let head_of_row = boxes.at(&cell_name(state, WAYS[0]));
                let head_of_column = boxes.at(&cell_name(STATES[0], way));
                assert!(same(cell.y, head_of_row.y), "the cells of a row stand level: {here}");
                assert!(same(cell.x, head_of_column.x), "the cells of a column stand under one another: {here}");
                if column > 0 {
                    let before = boxes.at(&cell_name(state, WAYS[column - 1]));
                    assert!(before.right() <= cell.x + 2.0, "the ways go from the left to the right, and none lies over another: {here} after {before:?}");
                }
                if row > 0 {
                    let above = boxes.at(&cell_name(STATES[row - 1], way));
                    assert!(above.bottom() <= cell.y + 2.0, "the states go from the top to the bottom, and none lies over another: {here} under {above:?}");
                }
            }
        }
    }
}

#[gpui_kit::test]
fn a_press_on_a_cell_picks_its_key_the_other_way_round_from_what_it_shows_and_no_other_cell(cx: &mut TestAppContext) {
    let come = Config::default();
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &come);
    narrow(cx, handle, 640.0, 1400.0);
    let (picked, _listening) = listen(cx, &view);
    for state in STATES {
        for way in WAYS {
            // Mended to the NEW fact (fix163, t2): a cell is asked with the choice of `dock_badge_counts`, which is what two of them are unsaid.
            let shown = come.notifications.cell(state, way, come.dock_badge_counts());
            // Mended to the NEW fact (build242, item 3): General is a fourteenth chip in the row of the pages, which takes THREE lines at 640 where it took two, so the body
            // is 28 points lower than it was and the foot of the page no longer shows the Done row at its middle: the page is taken down to the cell first, as a hand
            // or a script's `ctlinto` does, and the cell still writes its own key.
            scrolled_to(cx, handle, &view, &cell_name(state, way));
            press_cell(cx, handle, &cell_name(state, way));
            assert_eq!(picked.borrow().last(), Some(&Pick::NotifyCell(state, way, !shown)), "{state:?} {way:?} is {shown}: a press turns it the other way");
        }
    }
    assert_eq!(picked.borrow().len(), 16, "one pick for each press, and no press picked two");
    // A cell that the file says is the other way: a press goes the way back.
    let said = Config::parse("[notifications]\ndone_sound = true\nneeds_banner = false\n").unwrap();
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&said, ThemeChoice::Auto, cx))).unwrap();
    narrow(cx, handle, 640.0, 1400.0);
    press_cell(cx, handle, &cell_name(State::Done, Way::Sound));
    assert_eq!(picked.borrow().last(), Some(&Pick::NotifyCell(State::Done, Way::Sound, false)));
    press_cell(cx, handle, &cell_name(State::Needs, Way::Banner));
    assert_eq!(picked.borrow().last(), Some(&Pick::NotifyCell(State::Needs, Way::Banner, true)));
}

#[gpui_kit::test]
fn the_cells_of_a_column_whose_master_is_off_are_still_drawn_and_still_press(cx: &mut TestAppContext) {
    // Banners off and the Dock badge off: the two columns are faded, and nothing in them is taken away (what is turned there is kept for when
    // the master comes back).
    let off = Config::parse("dock_badge = false\n[notifications]\nenabled = false\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &off);
    let boxes = narrow(cx, handle, 640.0, 1400.0);
    for state in STATES {
        assert!(boxes.has(&cell_name(state, Way::Banner)) && boxes.has(&cell_name(state, Way::Badge)), "{state:?} keeps its cells in the two columns");
    }
    let (picked, _listening) = listen(cx, &view);
    // Mended to the NEW fact (r182, build134 t2): while a column is faded the page says which switch brings it back in one more line over the
    // grid, so the Done row, which the page's window showed to its last point, is now under its foot (a window made taller does not help: the
    // card is 680 points at the most, `card_shape`), and a press at its middle landed on nothing. The page is taken down to a cell before it
    // is pressed, as a hand or a script's `ctlinto` does; the cell is still drawn, still named and still writes its key.
    scrolled_to(cx, handle, &view, &cell_name(State::Done, Way::Banner));
    press_cell(cx, handle, &cell_name(State::Done, Way::Banner));
    scrolled_to(cx, handle, &view, &cell_name(State::Working, Way::Badge));
    press_cell(cx, handle, &cell_name(State::Working, Way::Badge));
    assert_eq!(
        *picked.borrow(),
        [Pick::NotifyCell(State::Done, Way::Banner, false), Pick::NotifyCell(State::Working, Way::Badge, true)],
        "a cell of a faded column still writes its key"
    );
}

#[gpui_kit::test]
fn what_the_page_says_of_the_grid_is_what_the_file_says_and_follows_it_when_it_is_read_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &Config::default());
    assert!(
        said(cx, &view).contains("  notify grid: working [mark] | needs [mark banner badge] | error [mark banner] | done [mark banner]\n"),
        "the grid as it comes is what Cursio did before it: {}",
        said(cx, &view)
    );
    let changed = Config::parse("[notifications]\ndone_sound = true\nworking_banner = true\nneeds_banner = false\nerror_badge = true\n").unwrap();
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&changed, ThemeChoice::Auto, cx))).unwrap();
    assert!(
        said(cx, &view).contains("  notify grid: working [mark banner] | needs [mark badge] | error [mark banner badge] | done [mark banner sound]\n"),
        "{}",
        said(cx, &view)
    );
}
