use super::*;

fn window(id: u32) -> Window {
    Window { id, pid: 12, app: "Notes".into(), title: "Plan".into(), layer: 0, alpha: 1.,
        x: 10., y: 20., width: 400., height: 300. }
}

#[test]
fn a_stamp_expires_on_coverage_move_resize_space_or_process_replacement() {
    let w = window(1);
    let observe = |rows: &[Window], start, space| scene::Scene::clear(rows, 1, start, space);
    let rows = std::slice::from_ref(&w);
    let entry = Entry { snapshot: build_outline(&w, &[], 1).1, scene: observe(rows, 5, 6), saved: 100, high: 0 };
    assert!(entry.fresh(observe(rows, 5, 6).as_ref(), 219));
    assert!(!entry.fresh(entry.scene.as_ref(), 220));
    assert!(!entry.fresh(entry.scene.as_ref(), 99));
    for changed in [observe(&[], 5, 6), observe(rows, 7, 6), observe(rows, 5, 8),
        observe(&[window(2), w.clone()], 5, 6), observe(&[Window { x: 11., ..w.clone() }], 5, 6),
        observe(&[Window { height: 301., ..w.clone() }], 5, 6)] {
        assert!(!entry.fresh(changed.as_ref(), 101));
    }
}

#[test]
fn a_new_sibling_does_not_inherit_the_removed_controls_number() {
    let w = window(1);
    let button = |name: &str| AxNode { role: "AXButton".into(), title: name.into(), can_press: true, ..Default::default() };
    let old = build_outline(&w, &[button("A"), button("B"), button("C")], 1).1;
    let roots = [button("C"), button("D"), button("B")];
    let (mut text, mut next) = build_outline(&w, &roots, 1);
    let mut high = 3;
    renumber(&old.refs, &mut high, &mut next.refs, &mut text);
    assert_eq!(next.refs.iter().map(|r| r.index).collect::<Vec<_>>(), [3, 4, 2]);
    assert!(resolve_ref(&next, &w, &roots, 1).is_err());
    assert_eq!(resolve_ref(&next, &w, &roots, 4).unwrap().1.label(), "D");
    assert_eq!(text.lines().map(|line| line.split_once(']').unwrap().0).collect::<Vec<_>>(), ["[3", "[4", "[2"]);
}
