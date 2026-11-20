//! `cursio whoami` for a config that lets the helpers of a Manager go as deep as a number can say: the depth that is left is told for the largest number as it is
//! for any other. `max_depth + 1` of the largest number was a stop in a program that checks its sums and a 0 (no depth left) in one that does not.

use super::*;

#[test]
fn the_depth_that_is_left_is_told_for_a_limit_that_is_the_largest_number() {
    let orchestration = crate::config::OrchestrationConfig { enabled: true, max_depth: u32::MAX, max_children: 4, max_tab_panes: 8, ..Default::default() };
    let config = Config { orchestration, ..Config::default() };
    let outside = whoami_value(&[], None, &config);
    assert_eq!(outside["caps"]["remaining_depth"], u64::from(u32::MAX), "{outside}");
    assert_eq!(outside["caps"]["can_spawn"], true, "{outside}");
    let panes = [crate::wire::pane_info_for_test(1)];
    let inside = whoami_value(&panes, Some(1), &config);
    let left = inside["caps"]["remaining_depth"].as_u64().unwrap_or(0);
    assert!(left >= u64::from(u32::MAX) - 1, "a pane under no limit has almost all of it left: {inside}");
}
