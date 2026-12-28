//! Exercise the adapter's actual traversal and scene guards without a desktop.
use super::{confirmation, stable};
use super::super::{AxNode, Display, Look, Refusal, Scene, TreeRef, TreeSnapshot, Window, review, seeable, target};

fn screens() -> Vec<Display> {
    vec![
        Display { id: 1, x: 0., y: 0., width: 900., height: 700., scale: 2. },
        Display { id: 2, x: -800., y: -100., width: 800., height: 800., scale: 1.25 },
    ]
}

fn sample(role: &str, x: Option<f64>) -> Look {
    let frame = x.map(|x| (x, 30., 80., 32.));
    let can_press = role == "AXMenuItem";
    let mut roots = vec![];
    let mut refs = vec![];
    if !role.is_empty() {
        roots.push(AxNode { role: role.into(), frame, can_press, enabled: Some(true), ..AxNode::default() });
        refs.push(TreeRef { index: 1, path: vec![0], role: role.into(), label: String::new(), frame, can_press });
    }
    let snapshot = TreeSnapshot { window_id: 7, pid: 3, app: String::new(), title: String::new(), depth: 1, refs };
    Look { roots, snapshot, displays: screens(), frame: role.into(), outline: role.into() }
}

#[test]
fn the_first_menu_frame_waits_for_exact_layout_and_stops_on_churn() {
    let first = sample("AXMenu", None);
    assert_eq!(confirmation(None, 1, &first.roots), Some(true));
    let mut steps = [None, Some(-200.), Some(-200.)].into_iter();
    let seen = stable(first, || Ok(sample("AXMenuItem", steps.next().unwrap())), "stale").unwrap();
    assert_eq!(steps.len(), 0);
    assert!(review::guidance(&seen).is_none());
    let mut reads = 0;
    let changed = stable(sample("AXMenuItem", Some(5.)), || {
        reads += 1;
        Ok(sample("AXMenuItem", Some(5. + f64::from(reads) / 10.)))
    }, "stale");
    assert!(matches!(changed, Err("stale")));
    assert_eq!(reads, 3);
    let stopped = stable(sample("AXSheet", None), || Err("interrupted"), "stale");
    assert!(matches!(stopped, Err("interrupted")));
}

#[test]
fn a_canvas_or_empty_window_returns_manual_guidance_without_a_synthetic_action() {
    for role in ["", "AXGroup", "AXImage", "AXStaticText"] {
        let first = sample(role, Some(40.));
        assert_eq!(confirmation(Some(2), 2, &first.roots), Some(false));
        let refs = first.snapshot.refs.clone();
        let mut reads = 0;
        let seen = stable(first, || {
            reads += 1;
            Ok(sample(role, Some(40.)))
        }, "stale").unwrap();
        assert_eq!(reads, 1);
        assert_eq!(seen.snapshot.refs, refs);
        let state: serde_json::Value = serde_json::from_str(seen.outline.lines().next().unwrap()).unwrap();
        assert_eq!(state["mode"], "observation_only");
        assert_eq!(state["next"], "manual");
        assert_eq!(state["code"], if role.is_empty() { "empty_ax_tree" } else { "no_ax_controls" });
    }
    let mut secret = sample("AXMenuItem", Some(40.));
    secret.roots[0].subrole = Some("AXSecureTextField".into());
    assert!(review::guidance(&secret).is_some());
}

#[test]
fn a_missing_space_thumbnail_cover_or_scale_change_stops_the_same_target() {
    let window = Window { id: 7, pid: 3, app: "Fixture".into(), title: String::new(), layer: 0, alpha: 1.,
        x: -300., y: 0., width: 250., height: 400. };
    let seen = sample("AXMenuItem", Some(-200.));
    let mut scene = Scene { windows: vec![], displays: screens(), front: None, watching: true };
    let check = |now: &Scene| seeable(&window, &seen, &seen.snapshot.refs[0], now);
    assert!(matches!(check(&scene), Err(Refusal::NoWindow)));
    scene.windows.push(Window { width: 60., height: 90., ..window.clone() });
    assert!(matches!(check(&scene), Err(Refusal::Stale)));
    scene.windows[0] = window.clone();
    scene.windows.insert(0, Window { id: 8, x: -170., y: 40., width: 5., height: 6., ..window.clone() });
    assert!(matches!(check(&scene), Err(Refusal::Occluded)));
    scene.windows.remove(0);
    scene.displays[1].scale = 2.;
    assert!(matches!(check(&scene), Err(Refusal::DisplayChanged)));
    scene.displays = screens();
    assert!(check(&scene).is_ok());
    scene.displays.reverse();
    assert_eq!(target::layout(scene.displays.clone()), Some(screens()));
    scene.displays[0].x += 1.;
    assert!(target::layout(scene.displays).is_none());
}
