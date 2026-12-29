use super::*;

fn target() -> Scene {
    Scene { id: 8, pid: 3, started: 100, space: 1, bounds: [0., 0., 500., 600.] }
}

#[test]
fn the_whole_interval_and_the_final_delivery_must_be_quiet() {
    let scene = target();
    for kind in 0..10 {
        let mut gate = Calm::new(scene.clone(), [0; 10]);
        assert_eq!(gate.sample(SETTLE - Duration::from_millis(1), Some(&scene), [0; 10], true), Ok(false));
        assert_eq!(gate.sample(SETTLE, Some(&scene), [0; 10], true), Ok(true));
        let mut input = [0; 10];
        input[kind] = 1;
        assert_eq!(gate.sample(SETTLE, Some(&scene), input, true), Err(Break::Hands));
        assert_eq!(gate.sample(SETTLE * 2, Some(&scene), [0; 10], true), Err(Break::Hands));
    }
}

#[test]
fn an_intervening_hold_or_visibility_change_discards_the_step() {
    for changed in [None, Some(Scene { space: 2, ..target() }), Some(Scene { started: 101, ..target() })] {
        let mut gate = Calm::new(target(), [0; 10]);
        assert_eq!(gate.sample(Duration::ZERO, changed.as_ref(), [0; 10], true), Err(Break::Changed));
        assert!(gate.sample(SETTLE, Some(&target()), [0; 10], true).is_err());
    }
    let mut gate = Calm::new(target(), [0; 10]);
    assert_eq!(gate.sample(SETTLE, Some(&target()), [1; 10], false), Err(Break::Held));
}
