use super::*;

#[test]
fn a_covered_control_is_reported_only_to_its_owner_until_recovery() {
    let mut told = Told::going(THREAD);
    let refused = |thread: &str, code| attended::Event::Refused {
        thread: thread.into(), op: attended::Op::Act, code, reason: String::new(), frame: None,
    };
    let covered = |scene: &Told| scene.strip.live().is_some_and(|live| live.covered);
    told.hear(&refused(THREAD, Code::Occluded));
    assert!(!covered(&told));
    told.strip.apply(ui::Event::Reach(ui::Reach::Work));
    told.hear(&refused(OTHER, Code::Occluded));
    told.hear(&refused(THREAD, Code::Failed));
    assert!(!covered(&told));
    let before = told.strip.live().unwrap().reach;
    for _ in 0..2 {
        told.hear(&refused(THREAD, Code::Occluded));
        assert!(covered(&told));
        assert_eq!(told.strip.live().unwrap().reach, before);
        told.hear(&worked(OTHER, &button("Print", None)));
        assert!(covered(&told));
        told.hear(&worked(THREAD, &button("Print", None)));
        assert!(!covered(&told));
    }
    told.hear(&held(THREAD, attended::Pause::Person));
    told.hear(&refused(THREAD, Code::Occluded));
    assert!(!covered(&told));
    assert!(told.paused().is_some());
    assert!(told.strip.intend(ui::Intent::Resume).is_some());
    told.hear(&resumed(THREAD));
    told.hear(&refused(THREAD, Code::Occluded));
    assert!(covered(&told));
    told.hear(&ended(THREAD, attended::Ended::Stopped));
    assert!(!covered(&told));
}
