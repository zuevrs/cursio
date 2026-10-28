//! The row that a search goes to is in sight when the page has come to rest (fix118 s1): not only the head of the group that holds it. A group of
//! rows is one child of the page's scroller, so the page used to go to the head of `More` on the Agents page, which is longer than the window, and
//! left `Show thinking` under the fold with its light on it (`thought_switch_gui.sh` failed six checks on the r117 binary).

use super::*;
use std::time::Duration;

/// The hit `wanted` (`page/title`) of what `typed` finds, pressed: the page is drawn (it is taken to the row in the first two frames), the arrival of
/// the card is let end, and it is drawn once more, as a script that waits would see it.
pub(super) fn gone_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, typed: &str, wanted: &str) -> Drawn {
    let rows = super::agent_list::found(cx, handle, view, typed);
    let at = rows.iter().position(|row| row == wanted).unwrap_or_else(|| panic!("{typed:?} finds {wanted}: {rows:?}"));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
    drawn(cx, handle);
    crate::widgets::advance_clock(Duration::from_millis(500));
    drawn(cx, handle)
}

/// Whether `inner` is inside `outer`, to the half point that the layout rounds to.
pub(super) fn inside(inner: Spot, outer: Spot) -> bool {
    inner.y >= outer.y - 0.5 && inner.bottom() <= outer.bottom() + 0.5 && inner.x >= outer.x - 0.5 && inner.right() <= outer.right() + 0.5
}

#[gpui_kit::test]
fn a_search_for_show_thinking_brings_its_row_into_the_pages_window_at_900_by_700(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    super::welcome_settings::narrow(cx, handle, 900.0, 700.0);
    let boxes = gone_to(cx, handle, &view, "show thinking", "agents/Show thinking");
    let (body, title, switch) = (boxes.at("settings-body"), boxes.at("settings-row-show-thinking"), boxes.at("settings-show-thoughts"));
    assert!(said(cx, &view).contains("page: agents\n") && said(cx, &view).contains("  advanced open: agents\n"), "{}", said(cx, &view));
    assert!(inside(title, body), "the row's title is inside the page's window: {title:?} in {body:?}");
    assert!(inside(switch, body), "so is its switch, which a person presses: {switch:?} in {body:?}");
    // The light is on the row and not on the head of the group: a box that holds the title and the switch and is no taller than a row with
    // its words under the title.
    let lit = boxes.at("settings-lit");
    assert!(inside(title, lit) && inside(switch, lit), "the light is on the row: {lit:?} over {title:?} and {switch:?}");
    assert!(lit.h < 80.0, "and not on the group, which is longer than the window: {lit:?}");
    assert!(inside(lit, body), "the light is whole: {lit:?} in {body:?}");
    assert!(lit.y - body.y >= 20.0 && lit.y - body.y <= 28.0, "a little under the top of the window, as the page puts a row it goes to: {lit:?} {body:?}");
}

#[gpui_kit::test]
fn the_same_search_in_a_narrow_window_brings_the_row_into_sight_too(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    super::welcome_settings::narrow(cx, handle, 520.0, 560.0);
    let boxes = gone_to(cx, handle, &view, "show thinking", "agents/Show thinking");
    let (body, title, switch) = (boxes.at("settings-body"), boxes.at("settings-row-show-thinking"), boxes.at("settings-show-thoughts"));
    assert!(inside(title, body) && inside(switch, body), "the row is inside the page's window: {title:?} {switch:?} in {body:?}");
    assert!(boxes.has("settings-lit"), "the row is lit: {:?}", boxes.0.keys().collect::<Vec<_>>());
}

/// What the fault was, kept as a test so that the two above are known to be able to fail: where the page goes to the head of the group alone
/// (`lit_row::old_way`), the row of `Show thinking` is under the fold at 900 by 700, in the group `More` that is longer than the window. When
/// `More` is ever short enough to fit, this row is no proof any more and another long group's row takes its place.
#[gpui_kit::test]
fn where_the_page_goes_to_the_head_of_the_group_alone_the_row_is_under_the_fold(cx: &mut TestAppContext) {
    let _old = crate::settings_ui::lit_row::old_way();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    super::welcome_settings::narrow(cx, handle, 900.0, 700.0);
    let boxes = gone_to(cx, handle, &view, "show thinking", "agents/Show thinking");
    let (body, switch, lit) = (boxes.at("settings-body"), boxes.at("settings-show-thoughts"), boxes.at("settings-lit"));
    assert!(!inside(switch, body), "the switch is not in the page's window: {switch:?} in {body:?}");
    assert!(lit.y >= body.bottom(), "the light is under the fold: {lit:?} {body:?}");
    assert!(lit.h < 80.0, "it is the row's: {lit:?}");
}
