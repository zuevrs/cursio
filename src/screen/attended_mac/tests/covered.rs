//! A press that is refused because the element is covered, or off the screen, says in the trace what stands at each place that a person would look at to see it: the window itself, a window of
//! Cursio's own, another window of the same app, a window of another app, no window or no screen. It names nothing of anyone's, and changes nothing of what is refused or pressed. Every
//! window, element and app in these tests is made up.

use super::*;

/// A window that the test puts in front of the others, of the process and the app that it names, on the layer that it names.
fn cover(rig: &mut Rig, id: u32, of: (i32, &str), layer: i32, at: (f64, f64, f64, f64)) {
    let (pid, app) = of;
    let (x, y, width, height) = at;
    rig.fixture.windows.insert(0, Window { id, pid, app: app.into(), title: String::new(), layer, alpha: 1.0, x, y, width, height });
}

/// What the trace said of the cover, or nothing.
fn told(rig: &Rig) -> String {
    rig.fixture.log.iter().find(|line| line.starts_with("attended: covered")).cloned().unwrap_or_default()
}

#[test]
fn a_window_of_cursio_over_part_of_an_element_is_told_apart_from_the_window_itself() {
    let mut rig = Rig::armed(true);
    let own = rig.fixture.own_pid;
    // A pill of the host, in front of the right of the button and not of its left.
    cover(&mut rig, 95, (own, "Cursio"), 25, (150.0, 240.0, 220.0, 44.0));
    let reply = rig.act(json!({ "ref": 5 }));
    assert_eq!(code(&reply), "occluded", "{reply}");
    assert!(rig.fixture.pressed.is_empty(), "nothing is pressed under it");
    let said = told(&rig);
    let pill = "own(25,220x44@150,240)";
    assert!(said.contains(&format!("middle={pill} top_left=target top_right={pill} bottom_left=target bottom_right={pill}")), "{said}");
}

#[test]
fn another_apps_window_over_the_element_is_told_by_its_layer_and_never_by_a_name() {
    let mut rig = Rig::armed(true);
    cover(&mut rig, 90, (8090, "Cover App"), 3, (100.0, 200.0, 300.0, 100.0));
    let reply = rig.act(json!({ "ref": 5 }));
    assert_eq!(code(&reply), "occluded", "{reply}");
    let said = told(&rig);
    assert!(said.contains("middle=foreign(3) top_left=foreign(3) top_right=foreign(3) bottom_left=foreign(3) bottom_right=foreign(3)"), "{said}");
    for private in ["Cover", "Fixture", "Save"] {
        assert!(!said.contains(private), "the trace names nothing of anyone's: {said}");
    }
}

#[test]
fn another_window_of_the_same_app_over_the_element_is_told_as_a_sibling() {
    let mut rig = Rig::armed(true);
    // A sheet or a panel that the app opened, over the window that is lent.
    cover(&mut rig, 96, (FIXTURE_PID, "Fixture App"), 0, (100.0, 200.0, 300.0, 100.0));
    let reply = rig.act(json!({ "ref": 5 }));
    assert_eq!(code(&reply), "occluded", "{reply}");
    assert!(told(&rig).contains("middle=sibling(0) top_left=sibling(0)"), "{}", told(&rig));
}

#[test]
fn no_window_no_screen_and_no_place_are_told_as_they_are() {
    let none = "middle=none top_left=none top_right=none bottom_left=none bottom_right=none";
    let off = "middle=off top_left=off top_right=off bottom_left=off bottom_right=off";
    let cases = [
        // On the screen, but not in the window: what is there is not this window, and no window is there.
        (Some((900.0, 600.0, 80.0, 28.0)), "occluded", none),
        (Some((3000.0, 3000.0, 80.0, 28.0)), "off_screen", off),
        (None, "occluded", "has no place"),
        (Some((120.0, 240.0, 0.0, 0.0)), "occluded", "smaller than a point"),
    ];
    for (frame, refused, said) in cases {
        let mut rig = Rig::armed(true);
        save_of(&mut rig.fixture).frame = frame;
        let reply = rig.act(json!({ "ref": 5 }));
        assert_eq!(code(&reply), refused, "{frame:?}: {reply}");
        assert!(told(&rig).contains(said), "{frame:?}: {}", told(&rig));
        assert!(rig.fixture.pressed.is_empty(), "{frame:?}");
    }
}

#[test]
fn a_press_that_is_seen_leaves_no_word_of_cover() {
    let mut rig = Rig::armed(true);
    assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
    assert_eq!(told(&rig), "");
}

#[test]
fn the_places_of_an_element_are_its_middle_and_four_points_near_its_corners() {
    assert_eq!(places((120.0, 240.0, 80.0, 28.0)), Some([(160.0, 254.0), (140.0, 247.0), (180.0, 247.0), (140.0, 261.0), (180.0, 261.0)]));
    assert_eq!(places((10.0, 10.0, 0.9, 20.0)), None, "less than a point across has none");
    assert_eq!(places((10.0, 10.0, 20.0, 0.0)), None, "less than a point high has none");
    assert!(places((10.0, 10.0, 1.0, 1.0)).is_some());
}

#[test]
fn a_cover_that_ends_where_a_place_begins_has_not_covered_it() {
    let mut rig = Rig::armed(true);
    // It stops at the point 140, which is the first place of the button on its left: its edge belongs to what is behind it.
    cover(&mut rig, 90, (8090, "Cover App"), 0, (100.0, 200.0, 40.0, 100.0));
    assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
    assert_eq!(told(&rig), "");
    // One point wider, it has covered the two places on the left, and no more.
    let mut rig = Rig::armed(true);
    cover(&mut rig, 90, (8090, "Cover App"), 0, (100.0, 200.0, 41.0, 100.0));
    let reply = rig.act(json!({ "ref": 5 }));
    assert_eq!(code(&reply), "occluded", "{reply}");
    assert!(
        told(&rig).contains("middle=target top_left=foreign(0) top_right=target bottom_left=foreign(0) bottom_right=target"),
        "{}",
        told(&rig)
    );
}
