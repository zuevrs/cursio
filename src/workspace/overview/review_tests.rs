//! What puts a tab in the Review tray, and so into the number on the Board's button in the bar: an agent that finished while its folder
//! has changes, and not a shell that stands in such a folder (the person's own work is not for review, and a shell tab was counted
//! once for every shell of the folder).

use super::*;
use rail::Look;

/// The tray of a tab whose panes look like `looks`, in a folder with `dirty` changed files, when no pane has rung.
fn tray(looks: &[Look], dirty: usize) -> Column {
    classify_tab(looks, false, dirty)
}

/// The tab that the window lays for panes that look like `looks` in a folder with `dirty` changed files: an agent is in it.
fn placed(looks: &[Look], dirty: usize) -> Placed {
    let column = classify_tab(looks, false, dirty);
    Placed { column, plain: column, stand: stand_of(looks, false), head: None, shell: false }
}

/// The tab that the window lays for plain shells in a folder with `dirty` changed files: no agent is in it, so it has no card (S3-12).
fn shell_tab(dirty: usize) -> Placed {
    Placed { shell: true, ..placed(&[Look::Idle], dirty) }
}

#[test]
fn a_shell_tab_never_counts_as_to_review() {
    // A shell says nothing of how it stands, so it looks idle: in a folder with changes or in a clean one, alone in its tab or with
    // a second shell beside it.
    for dirty in [0, 1, 40] {
        assert_eq!(tray(&[Look::Idle], dirty), Column::IdleDone, "one shell, {dirty} changed files");
        assert_eq!(tray(&[Look::Idle, Look::Idle], dirty), Column::IdleDone, "two shells in a tab, {dirty} changed files");
        assert_eq!(tray(&[], dirty), Column::IdleDone, "a tab of no pane that says how it stands, {dirty} changed files");
    }
}

#[test]
fn the_tray_of_a_tab_by_what_its_agent_did_and_whether_its_folder_has_changes() {
    // (the panes, the changed files, the tray)
    let table: [(&[Look], usize, Column); 11] = [
        // An agent that finished is for review while the folder has changes, and done when it has none.
        (&[Look::Done], 3, Column::ReviewReady),
        (&[Look::Done], 0, Column::IdleDone),
        // One that is at work is at work, changes or none; one that asks or failed wants the person first.
        (&[Look::Working], 3, Column::Working),
        (&[Look::Working, Look::Done], 3, Column::Working),
        (&[Look::Waiting], 3, Column::NeedsInput),
        (&[Look::Error], 3, Column::NeedsInput),
        // An agent that finished beside a shell is still for review: the shell does not take that from it.
        (&[Look::Idle, Look::Done], 3, Column::ReviewReady),
        (&[Look::Done, Look::Idle], 3, Column::ReviewReady),
        // An agent that has done no turn yet has nothing to look over, whatever the folder holds.
        (&[Look::Idle], 3, Column::IdleDone),
        (&[Look::Idle, Look::Working], 3, Column::Working),
        (&[Look::Idle, Look::Waiting], 3, Column::NeedsInput),
    ];
    for (looks, dirty, tray_of_it) in table {
        assert_eq!(tray(looks, dirty), tray_of_it, "{looks:?} with {dirty} changed files");
    }
    // A pane that rang while nobody looked wants the person, shell or agent, and that is not the tray of review.
    assert_eq!(classify_tab(&[Look::Idle], true, 3), Column::NeedsInput);
    assert_eq!(classify_tab(&[Look::Done], true, 3), Column::NeedsInput);
}

#[test]
fn two_shells_in_one_folder_with_changes_add_nothing_to_the_number_on_the_board_button() {
    // The folder has three changed files, and four tabs stand in it: two shells, an agent that finished and an agent at work. The shells
    // are on no tray now (S3-12), which is why they add nothing; they added nothing before either, being never for review.
    let tabs = [shell_tab(3), shell_tab(3), placed(&[Look::Done], 3), placed(&[Look::Working], 3)];
    let alerts = Alerts::of(&lay_out(&tabs));
    assert_eq!(alerts, Alerts { asking: 0, review: 1 }, "only the agent that finished is for review");
    assert_eq!(alerts.badge().as_deref(), Some("1"));
    assert_eq!(alerts.words(), "1 to review");

    // Shells alone, in a folder with changes: nothing waits, the button has no number.
    let shells = [shell_tab(3), shell_tab(3)];
    let alerts = Alerts::of(&lay_out(&shells));
    assert_eq!(alerts, Alerts { asking: 0, review: 0 });
    assert_eq!(alerts.badge(), None);
    assert_eq!(alerts.words(), "Nothing waits for you");
}

#[test]
fn the_shells_of_a_folder_with_changes_lie_on_no_tray_and_an_agent_that_said_nothing_in_done_and_not_in_review() {
    // Tabs 0 and 2 are plain shells (they lay in the Done tray before S3-12 and now have no card), 1 is an agent that finished, 3 one
    // that has said nothing: it has nothing to look over, whatever the folder holds.
    let tabs = [shell_tab(5), placed(&[Look::Done], 5), shell_tab(5), placed(&[Look::Idle], 5)];
    let laid = lay_out(&tabs);
    assert_eq!(laid.by_col[Column::ReviewReady as usize], vec![1], "Review holds the agent that finished");
    assert_eq!(laid.by_col[Column::IdleDone as usize], vec![3], "Done holds the agent that said nothing, and not the two shells");
    assert!(laid.by_col[Column::NeedsInput as usize].is_empty() && laid.by_col[Column::Working as usize].is_empty());
    assert_eq!((0..4).map(|ix| laid.shows(ix)).collect::<Vec<_>>(), [false, true, false, true], "the shells have no card");
}
