//! What stands outside the scroller of a page stands in the column of the rows. A window wider than the column leaves room at both sides of it (`calm::side_room`): the body of the page, the head,
//! the choice of project under the head and the foot of the form of an Automation all take it, so that none of them is left at the edge of the window while the rows stand in the middle. The
//! pins are of how far a part stands from what it belongs to, at a width where the column fills the page and at one that is wider than it, which must be the same.

use super::agent_list::back_to_the_list;
use super::agent_page::the_page;
use super::project_choice::front;
use super::welcome_settings::narrow;
use super::*;

/// A page that fills its column, and one that is far wider than it.
const WIDTHS: [f32; 2] = [900.0, 1400.0];

#[gpui_kit::test]
fn the_choice_of_project_stands_where_the_rows_stand_in_a_window_wider_than_the_column(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &Config::default());
    front(cx, handle, &view, true);
    // How far the first stop of the choice is from the left edge of the card of rows.
    let gaps: Vec<f32> = WIDTHS
        .iter()
        .map(|width| {
            let boxes = narrow(cx, handle, *width, 1000.0);
            boxes.at("settings-scope-all").x - boxes.at("settings-card-0").x
        })
        .collect();
    assert!(same(gaps[0], gaps[1]), "the choice keeps its place under the card of rows whatever the width: {gaps:?} at {WIDTHS:?}");
}

#[gpui_kit::test]
fn the_foot_of_the_form_of_an_automation_stands_under_the_boxes_it_saves_in_a_window_wider_than_the_column(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Schedules, &a_schedule());
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    // How far Save is from the left edge of the form.
    let gaps: Vec<f32> = WIDTHS
        .iter()
        .map(|width| {
            let boxes = narrow(cx, handle, *width, 1000.0);
            boxes.at("schedule-form-save").x - boxes.at("schedule-form").x
        })
        .collect();
    assert!(same(gaps[0], gaps[1]), "Save keeps its place under the form whatever the width: {gaps:?} at {WIDTHS:?}");
}

#[gpui_kit::test]
fn the_agents_page_stands_in_the_column_of_its_title_in_a_window_wider_than_the_column(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _home) = the_page(cx, "strips-in-the-column", &[]);
    // The page of an agent (its head and its frame of Cursio's own part, and the row of tabs over them) and then the list of the agents: how far each stands from the left edge of the page's title.
    let ones: Vec<[f32; 3]> = WIDTHS
        .iter()
        .map(|width| {
            let boxes = narrow(cx, handle, *width, 1000.0);
            let title = boxes.at("settings-title").x;
            [boxes.at("agent-page-head").x - title, boxes.at("agent-page-frame-cursio").x - title, boxes.at("agents-tab-bar").x - title]
        })
        .collect();
    assert!(
        (0..3).all(|at| same(ones[0][at], ones[1][at])),
        "the row of tabs, the head and the frames of an agent keep their place under the title whatever the width: {ones:?} at {WIDTHS:?}"
    );
    back_to_the_list(cx, handle);
    let lists: Vec<f32> = WIDTHS
        .iter()
        .map(|width| {
            let boxes = narrow(cx, handle, *width, 1000.0);
            boxes.at("agent-page-list").x - boxes.at("settings-title").x
        })
        .collect();
    assert!(same(lists[0], lists[1]), "the list of the agents keeps its place under the title whatever the width: {lists:?} at {WIDTHS:?}");
}
