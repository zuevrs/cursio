//! The two switches of the pull request that looks after itself, in the Branch view: what they say, the room they take, and that nothing of
//! them is there where the plan has no pull request to look after.

use super::*;
use crate::gitops::{Check, CheckState, Checks, Mergeable};
use crate::workspace::pr_loop::{Reason, Switches};

fn open_pull_request() -> Result<Option<Pr>, gitops::Error> {
    Ok(Some(Pr {
        number: 7,
        state: PrState::Open,
        url: "https://github.com/o/r/pull/7".to_string(),
        title: "Mend it".to_string(),
        draft: false,
        mergeable: Mergeable::Yes,
        review: None,
        head: "feature".to_string(),
        base: "main".to_string(),
        checks: Checks::of(vec![Check { name: "build".to_string(), state: CheckState::Passed, workflow: None, url: None }]),
        head_sha: String::new(),
    }))
}

fn untouched() -> LoopView {
    LoopView { switches: Switches::default(), line: None }
}

fn plan_with(looking: Option<LoopSection>) -> Plan {
    let pr = open_pull_request();
    let mut plan = plan(&Facts { pr: Some(&pr), graph: None, probe: None, merge_door: false, now: 0 }, None).unwrap();
    plan.looking = looking;
    plan
}

#[test]
fn both_switches_are_off_in_a_view_that_nobody_touched_and_each_says_what_it_does() {
    let section = loop_section(&untouched(), true);
    assert!(!section.fix.on && !section.merge.on);
    assert_eq!(section.fix.which, Which::Fix);
    assert_eq!(section.merge.which, Which::Merge);
    assert_eq!(section.fix.label, "Fix failing checks and comments");
    assert_eq!(section.merge.label, "Merge when green");
    assert_eq!(section.fix.hint, "Asks the agent to fix red checks and new comments, 3 tries at most");
    assert_eq!(section.merge.hint, "Squash-merges once every check has passed and nothing is open");
    assert_eq!(section.line, None, "and there is nothing to say yet");
}

#[test]
fn the_switches_show_what_the_person_left_and_the_line_is_the_loops() {
    let line = pr_loop::line(&pr_loop::Step::Stop(Reason::Merged), &pr_loop::Tries::default()).unwrap();
    let section = loop_section(&LoopView { switches: Switches { fix: true, merge: false }, line: Some(line.clone()) }, true);
    assert!(section.fix.on && !section.merge.on);
    assert_eq!(section.line, Some(line));
    let section = loop_section(&LoopView { switches: Switches { fix: false, merge: true }, line: None }, true);
    assert!(!section.fix.on && section.merge.on);
}

#[test]
fn the_section_takes_two_rows_and_a_line_where_there_is_one_and_the_card_is_as_tall_as_the_plan_says() {
    let bare = plan_with(None);
    let quiet = plan_with(Some(loop_section(&untouched(), true)));
    assert_eq!(height(&quiet) - height(&bare), 2.0 * LOOP_ROW, "two rows, and no line under them");
    assert_eq!(card_height(&quiet) - card_height(&bare), 2.0 * LOOP_ROW);
    let short = pr_loop::line(&pr_loop::Step::Stop(Reason::Merged), &pr_loop::Tries::default());
    let saying = plan_with(Some(loop_section(&LoopView { switches: Switches { fix: true, merge: true }, line: short }, true)));
    assert_eq!(height(&saying) - height(&quiet), 22.0, "the one line is 22 points");
    assert_eq!(card_height(&saying) - card_height(&quiet), 22.0);
    assert_eq!(LOOP_ROW, 1.0 + 20.0 + 2.0 + 2.0 * 14.0 + 1.0, "a line of the name and the switch, and two of the words under them");
}

#[test]
fn words_that_do_not_fit_one_row_are_given_more_up_to_three_and_the_panel_and_the_card_each_count_their_own() {
    let said = pr_loop::line(&pr_loop::Step::Wait(pr_loop::Waiting::Checks), &pr_loop::Tries::default()).unwrap();
    assert_eq!(said.words.chars().count(), 40, "the words of the usual line");
    assert_eq!(loop_line_height(&said.words, false), 36.0, "40 characters are more than the panel's 244 points hold in a row");
    assert_eq!(loop_line_height(&said.words, true), 22.0, "and fewer than the card's 360");
    let at = |count: usize, in_card: bool| loop_line_height(&"x".repeat(count), in_card);
    assert_eq!((at(LOOP_LINE_PANEL, false), at(LOOP_LINE_PANEL + 1, false)), (22.0, 36.0));
    assert_eq!((at(LOOP_LINE_CARD, true), at(LOOP_LINE_CARD + 1, true)), (22.0, 36.0));
    let refusal = "Stopped: GitHub did not merge it (Pull request is not mergeable)";
    assert_eq!(refusal.chars().count(), 64);
    assert_eq!((loop_line_height(refusal, false), loop_line_height(refusal, true)), (36.0, 36.0), "a refusal is two rows where it stands");
    let long = "Stopped: GitHub did not merge it (Pull request is not mergeable: the base policy blocks it)";
    assert_eq!(long.chars().count(), 91);
    assert_eq!((loop_line_height(long, false), loop_line_height(long, true)), (50.0, 36.0), "a long one is three rows in the panel and two in the card");
    let longer = "Stopped: GitHub did not merge it (Pull request is not mergeable: the base branch policy prohibits the merge)";
    assert_eq!((loop_line_height(longer, false), loop_line_height(longer, true)), (50.0, 50.0), "the longest the line has is three rows in both");
    assert_eq!(loop_line_height(&"x".repeat(500), false), 50.0, "and no line is more than three rows: an ellipsis ends the rest");
    assert_eq!(loop_line_height(&"x".repeat(500), true), 50.0);
    assert_eq!(loop_line_height("", false), 22.0, "none is still one row");
    let long = plan_with(Some(loop_section(&LoopView { switches: Switches { fix: false, merge: true }, line: Some(said) }, true)));
    let quiet = plan_with(Some(loop_section(&untouched(), true)));
    assert_eq!(height(&long) - height(&quiet), 36.0, "the panel adds the two rows");
    assert_eq!(card_height(&long) - card_height(&quiet), 22.0, "the card has room for the one");
}

#[test]
fn a_plan_made_from_what_github_said_has_no_section_until_the_window_puts_it_in() {
    assert_eq!(plan_with(None).looking, None);
    let pr = open_pull_request();
    let made = plan(&Facts { pr: Some(&pr), graph: None, probe: None, merge_door: true, now: 0 }, None).unwrap();
    assert_eq!(made.looking, None, "the plan asks nothing and knows no window: the loop is the window's");
}

#[test]
fn the_words_of_the_section_are_the_windows() {
    let section = loop_section(&untouched(), true);
    for text in [section.fix.label.to_string(), section.fix.hint, section.merge.label.to_string(), section.merge.hint] {
        for banned in ["workspace", "chat", "conversation", "schedule", "repository", "machine", "Please", "Click to", "Successfully", "ACP", "hook"] {
            assert!(!text.to_lowercase().contains(&banned.to_lowercase()), "{banned} in {text:?}");
        }
        assert!(!text.ends_with('.'), "{text:?}: a line of the view has no full stop");
        assert!(text.chars().next().is_some_and(char::is_uppercase), "{text:?}: sentence case");
    }
}

#[test]
fn a_pull_request_that_is_no_longer_open_keeps_its_switches_as_they_were_and_they_cannot_be_pressed() {
    let line = pr_loop::line(&pr_loop::Step::Stop(Reason::Merged), &pr_loop::Tries::default());
    let section = loop_section(&LoopView { switches: Switches { fix: false, merge: true }, line }, false);
    assert!(!section.fix.on && section.merge.on, "they stay as the person left them");
    assert!(!section.fix.enabled && !section.merge.enabled, "and nobody can turn one on for a pull request that is over");
    let open = loop_section(&untouched(), true);
    assert!(open.fix.enabled && open.merge.enabled);
}
