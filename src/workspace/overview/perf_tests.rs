use super::*;

#[test]
fn the_overview_does_not_tick_when_nothing_changed() {
    let table = [
        (ViewMode::Board, false, false),
        (ViewMode::Board, true, false),
        (ViewMode::List, false, false),
        (ViewMode::List, true, false),
        (ViewMode::Timeline, false, false),
        (ViewMode::Timeline, true, false),
        (ViewMode::Grid, false, false),
        (ViewMode::Grid, true, true),
    ];
    for (mode, any_visible_changed, expected) in table {
        assert_eq!(
            overview_ticks(mode, any_visible_changed),
            expected,
            "{mode:?} with any_visible_changed={any_visible_changed}"
        );
    }
}
