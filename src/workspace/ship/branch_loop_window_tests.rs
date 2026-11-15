//! The two switches of the pull request that looks after itself, drawn in the Branch view and pressed as the mouse does (`build46_pr_loop`),
//! in windows of GPUI's test platform. What the loop DOES with them is in `pr_loop/run_window_tests.rs`; what is pinned here is what a person
//! meets: both switches are there and OFF in the panel and in the popover, each in a box of 24 points at the least, a press turns one for
//! this pull request (a second press turns it off, and with both off the line under them is gone), the block is as tall as the plan says with
//! the section in it, and a pull request that is over has no switch to press (unless the loop has a word for how it ended, and then the
//! switches stand as they were left and answer nothing).
//!
//! Every test has the stand-in `gh` of this folder in place, and it says the same of the pull request as the test told the window: the panel
//! asks GitHub again when it opens, and the loop reads the pull request's reviewers when a switch is on. What is read is never the real `gh`.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::workspace::card::branch_view;
#[cfg(unix)]
use crate::workspace::card::branch_view::LOOP_ROW;
#[cfg(unix)]
use crate::workspace::pr_loop::Switches;

/// A pull request number of this test's own: what the loop keeps is in a folder that every test of the process shares, by the address of the
/// pull request, so that no two tests meet in one entry.
#[cfg(unix)]
fn number(test: u64) -> u64 {
    9_200_000 + (u64::from(std::process::id()) % 10_000) * 10 + test
}

/// What the stand-in says to every look at the pull request of this test: every check passed, in the state `state` (`OPEN`, `MERGED`).
#[cfg(unix)]
fn says(gh: &StandIn, test: u64, state: &str) {
    gh.view(&view_of(number(test), "feature", "MERGEABLE", &passed()).replace("\"state\":\"OPEN\"", &format!("\"state\":\"{state}\"")));
}

/// What `describe` says of the loops of the window: a line for each folder whose pull request was looked at.
#[cfg(unix)]
fn loop_lines(cx: &mut TestAppContext, scene: &Scene) -> String {
    let mut said = String::new();
    cx.update(|cx| scene.workspace.read(cx).loop_describe(&mut said));
    said
}

/// The switches of the loop of the Thread's folder, as the person left them.
#[cfg(unix)]
fn switches_of(cx: &mut TestAppContext, scene: &Scene) -> Switches {
    let root = folder_of(cx, scene);
    cx.update(|cx| scene.workspace.read(cx).loop_view_of(&root)).expect("the folder has a loop").switches
}

/// The plan of the Branch view of the Thread's folder.
#[cfg(unix)]
fn plan_of(cx: &mut TestAppContext, scene: &Scene) -> branch_view::Plan {
    let root = folder_of(cx, scene);
    cx.update(|cx| scene.workspace.read(cx).branch_plan_of(&root, cx)).expect("a plan")
}

/// A window of `window` points with the Branch view open (in the panel where it has room, else as the popover) for the pull request of this
/// test, in the state the stand-in says, and the boxes that are drawn under `branch-`.
#[cfg(unix)]
fn open_view(cx: &mut TestAppContext, window: (f32, f32), repo: &Path, test: u64, state: PrState) -> (Scene, BTreeMap<String, [f32; 4]>) {
    let scene = scene(cx, window, repo, &[PANE], false);
    until(cx, &scene, "the folder of the Thread was never found", |ws| ws.branch_folder_of(PANE).is_some());
    let mut told = pr(number(test), "feature", green());
    told.state = state;
    tell(cx, &scene, Some(told), graph("feature"), Some(Probe::Clean { base: "main".into() }));
    frame(cx, &scene);
    press_chip(cx, &scene);
    show(cx, &scene, "branch-", "branch-view");
    // The panel asks GitHub again when it opens, and the stand-in answers between frames: what is read is what is drawn after them.
    for _ in 0..3 {
        frame(cx, &scene);
    }
    let names = spots(cx, scene.handle, "branch-");
    (scene, names)
}

#[cfg(unix)]
#[gpui_kit::test]
fn both_switches_are_off_in_the_panel_under_the_checks_and_a_press_turns_one_on_and_a_second_press_turns_it_off(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("loop-panel"), project("loop-panel", false));
    says(&gh, 1, "OPEN");
    let (scene, names) = open_view(cx, (1280.0, 800.0), &repo, 1, PrState::Open);
    assert!(!cx.update(|cx| scene.workspace.read(cx).files.card.ship.popover.is_some()), "this is the panel");
    let plan = plan_of(cx, &scene);
    assert!(plan.looking.is_some(), "an open pull request has the section: {:?}", plan.checks);
    let told = branch_view::height(&plan);
    assert!((names["branch-view"][3] - told).abs() < 1.0, "the panel's block is {told} points tall with the section in it: {:?}", names["branch-view"]);

    // Both are drawn, one over the other, inside a block of two rows and no line, each found in 24 points at the least.
    let (block, fix, merge) = (names["branch-loop"], names["branch-loop-fix"], names["branch-loop-merge"]);
    assert!(!names.contains_key("branch-loop-line"), "nothing to say before a switch is turned on: {:?}", names.keys().collect::<Vec<_>>());
    assert!((block[3] - 2.0 * LOOP_ROW).abs() < 0.6, "two rows of {LOOP_ROW} and no line: {block:?}");
    for (name, at) in [("branch-loop-fix", fix), ("branch-loop-merge", merge)] {
        assert!(at[2] >= 24.0 && at[3] >= 24.0, "{name} is found in 24 points at the least: {at:?}");
        assert!(at[0] >= block[0] && at[0] + at[2] <= block[0] + block[2] + 0.6, "{name} is inside the block: {at:?} in {block:?}");
    }
    let middle = |at: [f32; 4]| at[1] + at[3] / 2.0;
    assert!(middle(fix) > block[1] && middle(fix) < block[1] + LOOP_ROW, "the first is in the first row: {fix:?} in {block:?}");
    assert!(middle(merge) > block[1] + LOOP_ROW && middle(merge) < block[1] + 2.0 * LOOP_ROW, "the second in the second: {merge:?} in {block:?}");
    assert!((fix[0] - merge[0]).abs() < 0.6, "one over the other: {fix:?} {merge:?}");
    assert_eq!(switches_of(cx, &scene), Switches::default(), "both off");

    // A press on the first turns the fixing on for this pull request, and the merging stays off.
    press(cx, &scene, "branch-loop-fix");
    assert_eq!(switches_of(cx, &scene), Switches { fix: true, merge: false });
    frame(cx, &scene);
    let on = loop_lines(cx, &scene);
    assert!(on.contains(": fix on, merge off, ") && !on.contains("no line"), "the loop has something to say once it is on: {on}");
    let names = show(cx, &scene, "branch-", "branch-loop-line");
    // The line is drawn as tall as the plan says for its words (the usual one is 40 characters: two rows by the plan's count, `LOOP_LINE_PANEL`), and
    // the block is as tall as the plan says with it.
    let plan = plan_of(cx, &scene);
    let words = plan.looking.as_ref().and_then(|section| section.line.as_ref()).map(|line| line.words.clone()).expect("the plan has the line");
    assert_eq!(names["branch-loop-line"][3], branch_view::loop_line_height(&words, false), "{words:?}: {:?}", names["branch-loop-line"]);
    assert!((names["branch-view"][3] - branch_view::height(&plan)).abs() < 1.0, "the block with its line: {:?} against {}", names["branch-view"], branch_view::height(&plan));

    // A second press turns it off: the switches are as they were, and with both off there is no line under them.
    press(cx, &scene, "branch-loop-fix");
    assert_eq!(switches_of(cx, &scene), Switches::default());
    frame(cx, &scene);
    let off = loop_lines(cx, &scene);
    assert!(off.contains(": fix off, merge off, no line"), "{off}");
    assert!(!spots(cx, scene.handle, "branch-").contains_key("branch-loop-line"), "no line under two switches that are off");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_popover_has_the_same_two_switches_in_its_card_which_is_as_tall_as_the_plan_says_and_a_press_does_not_shut_it(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("loop-popover"), project("loop-popover", false));
    says(&gh, 2, "OPEN");
    let (scene, _) = open_view(cx, (460.0, 700.0), &repo, 2, PrState::Open);
    show(cx, &scene, "branch-", "branch-view");
    let names = show(cx, &scene, "branch-", "branch-card");
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.ship.popover.is_some()), "this is the popover");
    let plan = plan_of(cx, &scene);
    assert!(plan.looking.is_some(), "an open pull request has the section");

    // The card holds both, and is as tall as the parts of the plan and the room round them, the section included.
    let (card, fix, merge) = (names["branch-card"], names["branch-loop-fix"], names["branch-loop-merge"]);
    let told = branch_view::card_height(&plan);
    assert!((card[3] - told).abs() < 1.0, "the card is as tall as the plan says ({told}): {card:?}");
    for (name, at) in [("branch-loop-fix", fix), ("branch-loop-merge", merge)] {
        assert!(at[2] >= 24.0 && at[3] >= 24.0, "{name} is found in 24 points at the least: {at:?}");
        assert!(at[0] >= card[0] && at[0] + at[2] <= card[0] + card[2] && at[1] >= card[1] && at[1] + at[3] <= card[1] + card[3], "{name} is in the card: {at:?} in {card:?}");
    }

    // A press on a switch turns it and the popover stays: it is the person's, and it shuts when they press somewhere else.
    press(cx, &scene, "branch-loop-merge");
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.ship.popover.is_some()), "the popover is still open");
    assert_eq!(switches_of(cx, &scene), Switches { fix: false, merge: true });

    // With the line under the switches the card is as tall as the plan says, which counts the card's own width for the words (the usual
    // line of 40 characters is one row of 360 points).
    frame(cx, &scene);
    let names = show(cx, &scene, "branch-", "branch-loop-line");
    let plan = plan_of(cx, &scene);
    let words = plan.looking.as_ref().and_then(|section| section.line.as_ref()).map(|line| line.words.clone()).expect("the plan has the line");
    assert_eq!(names["branch-loop-line"][3], branch_view::loop_line_height(&words, true), "{words:?}: {:?}", names["branch-loop-line"]);
    let told = branch_view::card_height(&plan);
    assert!((names["branch-card"][3] - told).abs() < 1.0, "the card with its line is {told} points tall: {:?}", names["branch-card"]);
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_pull_request_that_is_over_has_no_switches_and_one_that_the_loop_ended_keeps_them_as_they_were_left_and_they_answer_nothing(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("loop-over"), project("loop-over", false));
    says(&gh, 3, "OPEN");
    let (scene, names) = open_view(cx, (1280.0, 800.0), &repo, 3, PrState::Open);
    assert!(names.contains_key("branch-loop-merge"), "open: the switches are there: {:?}", names.keys().collect::<Vec<_>>());
    press(cx, &scene, "branch-loop-merge");
    assert_eq!(switches_of(cx, &scene), Switches { fix: false, merge: true });

    // GitHub now says it is merged (by hand or by the loop): the loop's word for it is `Merged`, and the switches stay where they were.
    says(&gh, 3, "MERGED");
    let root = folder_of(cx, &scene);
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, cx| {
            let folder = ws.files.card.ship.folders.get_mut(&root).expect("the folder");
            let merged = folder.pr.as_ref().and_then(|told| told.as_ref().ok()).and_then(|told| told.clone()).map(|mut told| {
                told.state = PrState::Merged;
                told
            });
            folder.pr = Some(Ok(merged));
            ws.loop_look(&root, cx);
            cx.notify();
        })
    });
    let names = show(cx, &scene, "branch-", "branch-loop-line");
    assert!(names.contains_key("branch-loop-fix") && names.contains_key("branch-loop-merge"), "the section stays while it has a word: {:?}", names.keys().collect::<Vec<_>>());
    let ended = loop_lines(cx, &scene);
    assert!(ended.contains(": fix off, merge on, Merged"), "{ended}");
    press(cx, &scene, "branch-loop-merge");
    press(cx, &scene, "branch-loop-fix");
    assert_eq!(switches_of(cx, &scene), Switches { fix: false, merge: true }, "a pull request that is over answers no press");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_pull_request_that_was_merged_before_any_switch_was_turned_has_no_section_at_all(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("loop-merged"), project("loop-merged", false));
    says(&gh, 4, "MERGED");
    let (scene, names) = open_view(cx, (1280.0, 800.0), &repo, 4, PrState::Merged);
    let chip = chip_of(cx, &scene, PANE).expect("a merged pull request still has its chip");
    assert!(chip.words.starts_with('#'), "the window knows the pull request: {chip:?}");
    assert!(!names.keys().any(|name| name.starts_with("branch-loop")), "nothing of the loop where it never was on: {:?}", names.keys().collect::<Vec<_>>());
    assert!(plan_of(cx, &scene).looking.is_none());
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_loop_asks_the_panels_own_poll_to_look_again_for_it_is_the_panel_that_asks_for_the_folder_it_shows(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("loop-nudge"), project("loop-nudge", false));
    says(&gh, 6, "OPEN");
    let (scene, _) = open_view(cx, (1280.0, 800.0), &repo, 6, PrState::Open);
    let root = folder_of(cx, &scene);
    assert!(cx.update(|cx| scene.workspace.read(cx).branch_covered(&root)), "the panel shows this folder, so it is the panel that asks for it");

    // The panel last asked a minute ago and found nothing running: by its own rule its next look is a minute away.
    let minute_ago = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(60)).expect("the machine has been up for a minute");
    let told = pr(number(6), "feature", green());
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, _| {
            let prs = &mut ws.files.card.ship.prs;
            prs.reading = None;
            prs.watcher.give_up();
            prs.watcher.record(minute_ago, &Ok(Some(told)));
        })
    });
    let wait = cx.update(|cx| scene.workspace.read(cx).files.card.ship.prs.watcher.next_in(std::time::Instant::now())).expect("the window is shown");
    assert!(wait > std::time::Duration::from_secs(30), "the quiet look is still far off: {wait:?}");
    assert!(!cx.update(|cx| scene.workspace.read(cx).files.card.ship.prs.reading.is_some()), "nothing is being asked");

    // The loop wants the pull request looked at again: the panel's poll asks at once (more than 15 seconds have passed).
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.loop_nudge(&root, cx)));
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.ship.prs.reading.is_some()), "a look at GitHub is out now, not in a minute");
    let _ = fs::remove_dir_all(&repo);
}

/// Where the keyboard is: the name of the stop of the Tab key that has it (none for the Thread's field), and whether anything has it at all.
#[cfg(unix)]
fn keyboard_of(cx: &mut TestAppContext, scene: &Scene) -> (Option<String>, bool) {
    cx.update_window(scene.handle, |_, window, cx| (crate::controls::stop_here(window), window.focused(cx).is_some())).expect("the window is open")
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_press_on_a_switch_does_not_move_the_keyboard_from_the_thread_for_the_switch_would_hold_it_and_lose_it_when_a_merge_makes_it_inert(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("loop-keys"), project("loop-keys", false));
    says(&gh, 7, "OPEN");
    let (scene, _) = open_view(cx, (1280.0, 800.0), &repo, 7, PrState::Open);
    // The keyboard is with the Thread, as it is for a person who has been typing in it.
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    frame(cx, &scene);
    let before = keyboard_of(cx, &scene);
    assert!(before.1 && before.0.as_deref() != Some("changes-list"), "the Thread has the keyboard: {before:?}");

    // The Switch of the library is a stop of its own and takes the keyboard when it is pressed (it stands in the list of the Changes card,
    // so that was the answer of `stop_here`). A merge that the loop makes draws the switches inert, and a keyboard that stood on one is then
    // nowhere: no key of the window (a new tab, the palette) answers until the pointer has pressed in a pane (found by the first run of
    // `pr_loop_gui.sh`). So a press leaves the keyboard where it was.
    for name in ["branch-loop-fix", "branch-loop-merge"] {
        press(cx, &scene, name);
        frame(cx, &scene);
        assert_eq!(keyboard_of(cx, &scene), before, "a press on {name} does not move the keyboard");
    }
    let _ = fs::remove_dir_all(&repo);
}

