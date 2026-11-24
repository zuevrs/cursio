//! A `ui_scale` that the file has and that is not a step of the scale is moved to the nearest step (`UiScale::snapped`), and the log says so, as it does for the other numbers that are put
//! right when a file is read (b4018): the number that the file has and the one that is used. A number that is a step is not said.

use super::*;

#[test]
fn a_ui_scale_that_snaps_to_a_step_is_said_in_the_log_and_one_that_is_a_step_is_not() {
    for asked in [112_u32, 113, 10, 900] {
        let used = UiScale::snapped(i64::from(asked));
        assert_ne!(used.0, asked, "the premise: {asked} is not a step");
        let said = ui_scale_said(asked, used).unwrap_or_else(|| panic!("ui_scale {asked} is moved to {} and nothing says so", used.0));
        assert!(said.contains(&asked.to_string()) && said.contains(&used.0.to_string()), "the line has the number of the file and the one that is used: {said}");
    }
    for step in (UiScale::LEAST..=UiScale::MOST).step_by(UiScale::STEP as usize) {
        assert_eq!(ui_scale_said(step, UiScale::snapped(i64::from(step))), None, "{step} is a step of the scale: nothing is moved");
    }
}
