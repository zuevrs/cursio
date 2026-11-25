//! Which lines of a manager's feed a live child row already says. The tests that pinned how the lines of the feed stood in the Sessions panel (the pitch of the list, the
//! height of a manager's block, what gives way when a line has too little room) are gone with the panel (his A1089a, rule 8: they pinned the look of rows that are not drawn).

use super::*;

#[test]
fn feed_lines_already_said_by_an_unfolded_live_child_row_are_left_out_while_ended_folded_and_repeated_runs_stay() {
    use crate::wire::FeedKind;
    let feed_line = |kind: FeedKind, times: usize, there: bool| crate::manager::Line {
        n: 1,
        pane: 2,
        name: "reviewer".into(),
        kind,
        words: "Needs you".into(),
        ago: "just now".into(),
        times,
        said: None,
        there,
    };

    // Unfolded live child row below with the same state or `Started`: omitted (`said_by_live_row == true`).
    assert!(said_by_live_row(&feed_line(FeedKind::Waiting, 1, true), Some(rail::Look::Waiting)));
    assert!(said_by_live_row(&feed_line(FeedKind::Failed, 1, true), Some(rail::Look::Error)));
    assert!(said_by_live_row(&feed_line(FeedKind::Finished, 1, true), Some(rail::Look::Done)));
    assert!(said_by_live_row(&feed_line(FeedKind::Started, 1, true), Some(rail::Look::Working)));
    assert!(said_by_live_row(&feed_line(FeedKind::Started, 1, true), Some(rail::Look::Waiting)));

    // Folded family (`live_look == None`): kept (`said_by_live_row == false`).
    assert!(!said_by_live_row(&feed_line(FeedKind::Finished, 1, true), None));
    assert!(!said_by_live_row(&feed_line(FeedKind::Started, 1, true), None));

    // Gone child (`!there`): kept even if a look were passed.
    assert!(!said_by_live_row(&feed_line(FeedKind::Ended, 1, false), None));
    assert!(!said_by_live_row(&feed_line(FeedKind::Waiting, 1, false), None));

    // Folded run (`times > 1`, e.g. `×30`): kept because the live row does not say the run count.
    assert!(!said_by_live_row(&feed_line(FeedKind::Waiting, 30, true), Some(rail::Look::Waiting)));
    assert!(!said_by_live_row(&feed_line(FeedKind::Finished, 30, true), Some(rail::Look::Waiting)));

    // Earlier event whose look differs from the child's current live row look (e.g. `Finished` while child is now `Working`): kept.
    assert!(!said_by_live_row(&feed_line(FeedKind::Finished, 1, true), Some(rail::Look::Working)));
}

