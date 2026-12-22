//! What stands under the result of a helper when the allowances are changed from outside this window: another window, or the command line, puts the assistant away or brings it back, and nothing is pressed
//! here (`workspace/delegate/evidence.rs`, `delegate_follow_people`). The file of the assistants is written by the test as another window writes it, and frames are drawn as they are while a person looks at
//! the window. A real git repository in a folder of the test's own is read; the helper is a stand-in that writes down what it was asked, so that no agent is started, no check is run and nothing is sent
//! anywhere.

use super::*;

/// A second has gone by since the window last looked at the file of the assistants, and a frame draws the list of the assistants: the list is asked here as the sidebar asks it (so that this does not depend on
/// whether this window's list is on the screen), which finds the file written, and the frames that come after it are drawn.
fn noticed(cx: &mut TestAppContext, world: &World) {
    with(cx, world.handle, &world.ws, |ws, _, cx| {
        ws.assistants.a_second_passes();
        let lines = ws.assistant_lines(cx);
        let _ = ws.assistant_strip(&lines, cx);
    });
    for _ in 0..6 {
        settle(cx, world.handle);
    }
}

#[gpui_kit::test]
fn an_assistant_that_another_window_puts_away_has_the_line_under_its_result_held_back_with_no_press_here_and_brought_back_it_is_looked_at_anew(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("evidence-other-window");
    let (world, file) = lab(cx, "evidence-other-window");
    if repo(&world).is_none() {
        return println!("SKIPPED: git is not here");
    }
    let op = begin_edit(cx, &world, "Fix the parser");
    let tree = tree_of(&world, &op);
    change_line(&tree, "src/lib.rs", 9, "changed");
    deliver(cx, &world, Some(&file), &op, "Fix the parser", "report-a", "One file changed.");
    let drawn = told_of(cx, &world, CHILD).expect("a line");
    assert_eq!(paths_of(&drawn), ["src/lib.rs"], "the file that the task changed is told");

    // Another window puts Mira away: it writes the file of the assistants, and nothing of this window is asked or pressed. Until a frame finds the file written the line is what it was, which is all that this
    // window can know (a press would be refused, but nothing presses).
    let (mira, seen) = mira_now(&world);
    let before = world.stores.people.stamp();
    world.stores.people.archive(&mira, seen).expect("Mira is put away by another window");
    if world.stores.people.stamp() == before {
        return println!("SKIPPED: this disk does not tell a file that was written from the one before it");
    }
    assert_eq!(paths_of(&told_of(cx, &world, CHILD).expect("a line")), ["src/lib.rs"], "before a frame asks the file, the line is as it was");

    // A frame finds the file written, and the line follows after it: the files and the checks go, and it says that it is held back.
    noticed(cx, &world);
    let away = told_of(cx, &world, CHILD).expect("the line stands, and says that it is held back");
    assert!(matches!(away.result.summary.standing, Standing::Unavailable { why: Why::Revoked { .. } }), "{:?}", away.result.summary.standing);
    assert_eq!(away.result.summary.gaps, [Gap::Withheld]);
    assert!(paths_of(&away).is_empty() && away.result.details.checks.rows.is_empty(), "no file and no check of the task is told while the assistant may not be used for it");
    assert_eq!(away.said, drawn.said, "it is the line under the same row");

    // While it is away the file is changed again, and another window brings it back. Nothing that stood under the result before is given back from memory: the line is looked at anew when a frame finds the
    // file written, and what the first look kept of the result is still there to tell that it moved.
    change_line(&tree, "src/lib.rs", 9, "changed again, and longer");
    let (mira, revision) = mira_now(&world);
    let before = world.stores.people.stamp();
    world.stores.people.restore(&mira, revision, None).expect("Mira is brought back by another window");
    if world.stores.people.stamp() == before {
        return println!("SKIPPED: this disk does not tell a file that was written from the one before it");
    }
    assert_eq!(told_of(cx, &world, CHILD).expect("a line").result.summary.gaps, [Gap::Withheld], "before a frame asks the file, nothing of what stood before is given back");
    noticed(cx, &world);
    let back = told_of(cx, &world, CHILD).expect("a line");
    assert_eq!(paths_of(&back), ["src/lib.rs"], "the file of the task is told again");
    assert!(matches!(back.result.summary.standing, Standing::Stale { .. }), "{:?}", back.result.summary.standing);
}
