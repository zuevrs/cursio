//! The two capsules of the bar's right side (b3302), in a window of GPUI's test platform: each group stands in a capsule that holds all its buttons, the two do not meet, and a group with none of
//! its buttons drawn has no capsule.

use super::popover_kit::spots;
use super::strip_mark_tests::open;
use gpui_kit::TestAppContext;

const WIDTHS: [f32; 3] = [700.0, 1100.0, 1600.0];

/// Whether `inner` (x, y, width, height) lies inside `outer`, to the half point that the layout rounds to.
fn inside(inner: [f32; 4], outer: [f32; 4]) -> bool {
    inner[0] >= outer[0] - 0.5 && inner[1] >= outer[1] - 0.5 && inner[0] + inner[2] <= outer[0] + outer[2] + 0.5 && inner[1] + inner[3] <= outer[1] + outer[3] + 0.5
}

#[gpui_kit::test]
fn each_group_of_the_right_side_stands_in_a_capsule_that_holds_its_buttons_and_the_two_do_not_meet(cx: &mut TestAppContext) {
    for width in WIDTHS {
        let scene = open(cx, width, false);
        let all = spots(cx, scene.handle, "");
        let have = |name: &str| *all.get(name).unwrap_or_else(|| panic!("at {width} {name} is not drawn: {:?}", all.keys().collect::<Vec<_>>()));
        let (actions, window) = (have("bar-capsule-actions"), have("bar-capsule-window"));
        for name in ["palette", "bar-board"] {
            assert!(inside(have(name), actions), "at {width} {name} {:?} is not inside the capsule of the actions {actions:?}", have(name));
            assert!(!inside(have(name), window), "at {width} {name} is in the other capsule");
        }
        for name in ["files", "bar-more"] {
            assert!(inside(have(name), window), "at {width} {name} {:?} is not inside the capsule of the window {window:?}", have(name));
            assert!(!inside(have(name), actions), "at {width} {name} is in the other capsule");
        }
        assert!(actions[0] + actions[2] <= window[0] + 0.5, "at {width} the capsules meet: {actions:?} {window:?}");
    }
}

#[gpui_kit::test]
fn a_group_with_none_of_its_buttons_drawn_has_no_capsule_and_the_other_group_keeps_its_own(cx: &mut TestAppContext) {
    let scene = open(cx, 1100.0, false);
    scene.view.update(cx, |ws, cx| {
        // The eye of the tabs along the top (b3344) is a button of this group too, the first in it: it is hidden with the search and the Board, or the group has a button left.
        // MENDED to the new fact (b3931, his A1099c, rule 8): the strip's plus is a button of this group too, the last in it, and it is hidden with the rest, or the group has a button left.
        ws.config.bar_buttons_hidden = Some(vec!["palette".to_string(), "bar-activity".to_string(), "bar-board".to_string(), "new-tab".to_string()]);
        cx.notify();
    });
    spots(cx, scene.handle, "");
    let all = spots(cx, scene.handle, "");
    assert!(
        !all.contains_key("palette") && !all.contains_key("bar-activity") && !all.contains_key("bar-board"),
        "the buttons of the first group are hidden: {:?}",
        all.keys().collect::<Vec<_>>()
    );
    assert!(!all.contains_key("bar-capsule-actions"), "a capsule round nothing is not drawn: {:?}", all.keys().collect::<Vec<_>>());
    assert!(all.contains_key("bar-capsule-window") && all.contains_key("files") && all.contains_key("bar-more"), "the other group stands in its own: {:?}", all.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_eye_that_is_all_a_group_has_left_keeps_the_capsule_of_that_group(cx: &mut TestAppContext) {
    let scene = open(cx, 1100.0, false);
    scene.view.update(cx, |ws, cx| {
        ws.config.bar_buttons_hidden = Some(vec!["palette".to_string(), "bar-board".to_string()]);
        cx.notify();
    });
    spots(cx, scene.handle, "");
    let all = spots(cx, scene.handle, "");
    assert!(!all.contains_key("palette") && !all.contains_key("bar-board"), "the search and the Board are hidden: {:?}", all.keys().collect::<Vec<_>>());
    let have = |name: &str| *all.get(name).unwrap_or_else(|| panic!("{name} is not drawn: {:?}", all.keys().collect::<Vec<_>>()));
    let (eye, capsule) = (have("bar-activity"), have("bar-capsule-actions"));
    assert!(inside(eye, capsule), "the eye {eye:?} stands in the capsule {capsule:?} that is left of its group");
}

#[gpui_kit::test]
fn a_capsule_holds_what_is_left_of_a_group_when_one_of_its_buttons_is_hidden(cx: &mut TestAppContext) {
    let scene = open(cx, 1100.0, false);
    scene.view.update(cx, |ws, cx| {
        ws.config.bar_buttons_hidden = Some(vec!["files".to_string()]);
        cx.notify();
    });
    spots(cx, scene.handle, "");
    let all = spots(cx, scene.handle, "");
    assert!(!all.contains_key("files"), "the panel's button is hidden");
    let (more, window) = (all["bar-more"], all["bar-capsule-window"]);
    assert!(inside(more, window), "the menu's button {more:?} stands in the capsule {window:?} that is left of its group");
}
