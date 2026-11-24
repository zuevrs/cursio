//! The two tools of a pane's head that are off until a person turns them on (`pane-rename`, `pane-reset`): what the head counts of room for them. Which words of the file turn them on is tested
//! beside the list (`chrome_buttons_tools_tests.rs`); that a head draws them, and that each acts on its own pane, is in `pane_names_tests.rs` and `pane_reset_window_tests.rs`.

use super::pane_view::{Buttons, HeaderChips, PaneHide, header_fit_with};

/// The least width at which the head still has all its buttons.
fn least_for_all_buttons(chips: HeaderChips) -> f32 {
    (0..3000).map(|width| width as f32).find(|width| header_fit_with(*width, chips, 0).buttons == Buttons::Full).expect("a wide enough head has them all")
}

fn base() -> HeaderChips {
    HeaderChips { heading_chars: 8, folder_chars: 12, zoomable: true, ..Default::default() }
}

#[test]
fn a_tool_that_is_on_takes_room_in_the_head_and_one_that_is_off_or_has_no_pane_to_act_on_takes_none() {
    let plain = least_for_all_buttons(base());
    let tools = |can_rename: bool, can_reset: bool, rename_on: bool, reset_on: bool| HeaderChips {
        rename: can_rename,
        reset: can_reset,
        hidden: PaneHide { rename_tool: rename_on, reset_tool: reset_on, ..Default::default() },
        ..base()
    };
    assert_eq!(least_for_all_buttons(tools(true, true, false, false)), plain, "off: no room is kept for it");
    assert_eq!(least_for_all_buttons(tools(false, false, true, true)), plain, "a pane with nothing to rename or reset has no tool");
    let one = least_for_all_buttons(tools(true, false, true, false));
    let both = least_for_all_buttons(tools(true, true, true, true));
    assert!(one > plain && both > one, "each tool that is on takes room: {plain} < {one} < {both}");
    assert_eq!(least_for_all_buttons(tools(true, true, true, false)), one, "a tool that is on but cannot be used takes none");
}
