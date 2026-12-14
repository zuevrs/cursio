//! Home and End on the list of the clean-up sheet go to its first and its last branch, and PageUp and PageDown a page and stop at the ends of it; the arrows come round at the ends as the
//! arrows of every list do (`controls::walk`), and stop there while the key is held.

use super::*;

/// A key that stays down: the sheet's own handler hears it as a repeat.
fn held_key(cx: &mut TestAppContext, scene: &Scene, name: &str) {
    let event = gpui_kit::KeyDownEvent { keystroke: crate::testkit::keys::parse(name).expect("a key"), is_held: true, prefer_character_input: false };
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.task_key(&event, window, cx))).expect("the window is open");
    frame(cx, scene);
}

/// The branches as the sheet lists them, each with whether it is ticked.
fn rows(shown: &str) -> Vec<(String, bool)> {
    shown
        .lines()
        .filter_map(|line| {
            let line = line.trim_start();
            let ticked = line.starts_with("[x] ");
            (ticked || line.starts_with("[ ] ")).then(|| (line[4..].to_string(), ticked))
        })
        .collect()
}

/// The place in the list of the row that the keys are on: Space ticks it, the one row whose tick changed is the place, and a second Space puts the tick back.
fn at(cx: &mut TestAppContext, scene: &Scene) -> usize {
    let before = rows(&report(cx, scene));
    key(cx, scene, "space");
    let after = rows(&report(cx, scene));
    key(cx, scene, "space");
    let changed: Vec<usize> = (0..before.len()).filter(|&place| before[place].1 != after[place].1).collect();
    assert_eq!(changed.len(), 1, "Space changed the tick of one row: {before:?} then {after:?}");
    changed[0]
}

#[gpui_kit::test]
fn home_and_end_go_to_the_first_and_the_last_branch_the_page_keys_a_page_and_stop_at_the_ends_and_the_arrows_come_round(cx: &mut TestAppContext) {
    let (base, project) = project("ends");
    for n in 0..14 {
        git(&project, &["branch", &format!("merged-{n:02}")]);
    }
    let scene = scene(cx, &project, (1000.0, 700.0));
    let shown = open(cx, &scene);
    let page = crate::controls::PAGE;
    let count = rows(&shown).len();
    let last = count - 1;
    assert!(count > page + 1 && count <= 2 * page, "a list that is longer than a page and shorter than two: {shown}");

    assert_eq!(at(cx, &scene), 0, "the keys begin on the first row");
    key(cx, &scene, "end");
    assert_eq!(at(cx, &scene), last, "End is the last branch");
    // The arrows of this list come round at its ends as those of every list do (`controls::walk`); they used to stop there.
    // A key that is held still stops.
    held_key(cx, &scene, "down");
    assert_eq!(at(cx, &scene), last, "a Down that is held stops at the end");
    key(cx, &scene, "down");
    assert_eq!(at(cx, &scene), 0, "a Down that is pressed comes round from the last branch to the first");
    key(cx, &scene, "up");
    assert_eq!(at(cx, &scene), last, "and an Up from the first comes round to the last");
    key(cx, &scene, "pagedown");
    assert_eq!(at(cx, &scene), last, "PageDown stops at the end: a page never comes round");
    key(cx, &scene, "home");
    assert_eq!(at(cx, &scene), 0, "Home is the first branch");
    key(cx, &scene, "pageup");
    assert_eq!(at(cx, &scene), 0, "PageUp stays at the first");
    key(cx, &scene, "pagedown");
    assert_eq!(at(cx, &scene), page, "PageDown is a page on");
    key(cx, &scene, "pagedown");
    assert_eq!(at(cx, &scene), last, "and stops at the last branch");
    key(cx, &scene, "pageup");
    assert_eq!(at(cx, &scene), last - page, "PageUp is a page back");
    assert_eq!(rows(&report(cx, &scene)), rows(&shown), "no key but Space changes a tick");
    drop(base);
}
