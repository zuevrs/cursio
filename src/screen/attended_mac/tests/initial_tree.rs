use super::*;

fn cold() -> Rig {
    let mut rig = Rig::armed(true);
    let form = rig.fixture.trees.get_mut(&FIXTURE_WINDOW).unwrap();
    let mut zoom = button("", (101.0, 101.0, 18.0, 18.0));
    zoom.subrole = Some("AXZoomButton".into());
    zoom.enabled = Some(false);
    zoom.children.push(AxNode { role: "AXGroup".into(), ..AxNode::default() });
    form.push(zoom);
    rig
}

#[test]
fn the_first_tree_includes_delayed_window_controls_but_a_later_change_still_stops_the_press() {
    let mut rig = cold();
    rig.fixture.during_first_look = Some(Box::new(|mac| {
        let group = &mut mac.trees.get_mut(&FIXTURE_WINDOW).unwrap().last_mut().unwrap().children[0];
        group.children.push(AxNode { role: "AXGroup".into(), ..AxNode::default() });
    }));
    let frame = rig.frame();
    assert_eq!(rig.fixture.trees_read.get(), 2);
    assert_eq!(rig.frame(), frame);
    assert_eq!(rig.fixture.trees_read.get(), 3);
    rig.fixture.trees.get_mut(&FIXTURE_WINDOW).unwrap()[0].children[3].title = "Replace".into();
    let request = rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
    assert_eq!(code(&rig.ask(request)), "stale_frame");
    assert!(rig.fixture.pressed.is_empty());
}

#[test]
fn an_ordinary_tree_is_read_once_and_a_permanently_empty_group_is_bounded() {
    let mut ordinary = Rig::armed(true);
    ordinary.frame();
    assert_eq!(ordinary.fixture.trees_read.get(), 1);
    let mut rig = cold();
    let first = rig.frame();
    assert_eq!(rig.frame(), first);
    assert_eq!(rig.fixture.trees_read.get(), 3);
    assert!(rig.fixture.pressed.is_empty());
}
