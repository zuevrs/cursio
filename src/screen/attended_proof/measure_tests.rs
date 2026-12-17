//! The first action is a look and the action, on a tree and no picture, on either build; what it costs in time is measured on a real window, not here.

use super::fixture::Build;
use super::measure::first_action;

#[test]
fn the_first_action_is_one_look_and_one_action_on_a_tree_and_no_picture_on_either_build() {
    let a = first_action(Build::A);
    let b = first_action(Build::B);
    for cost in [&a, &b] {
        assert_eq!(cost.requests, 2, "a look and the action: {cost:?}");
        assert_eq!(cost.frames, 1, "{cost:?}");
        assert_eq!(cost.pictures, 0, "the agent read a tree and was given no picture: {cost:?}");
        // The controller looks for the element before it does anything to it: the look, that look, the action.
        assert!(cost.backend_calls <= 3, "{cost:?}");
        assert!(cost.tree_bytes > 0 && cost.took.as_secs() < 5, "{cost:?}");
    }
    assert_eq!((a.requests, a.backend_calls, a.frames), (b.requests, b.backend_calls, b.frames), "a fresh build costs the same to begin on");
}
