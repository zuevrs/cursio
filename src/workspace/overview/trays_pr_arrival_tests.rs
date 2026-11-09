//! A card that moves because of its pull request (`build144_board_follows_pr`, t4): the trays are told which lane each card is in and nothing of
//! why, so a card that goes to another lane because its pull request failed, passed or was merged comes in with the one fade of `ARRIVE` that a
//! card makes when its agent ends, no other motion is drawn for it, and where motion is not wanted it is whole from the first frame. The lanes
//! are the ones that `lay_out` and `lanes_of` give, as `render_inbox` hands them to `Inbox::arrive`.

use super::super::board::PrView;
use super::super::placing::place;
use super::motion::ARRIVE;
use super::*;
use crate::gitops::{Check, CheckState, Checks, Mergeable, Pr, PrState};
use crate::rail::Look;

fn pull_request(state: PrState, checks: &[(&str, CheckState)]) -> PrView {
    let items = checks.iter().map(|(name, state)| Check { name: name.to_string(), state: *state, workflow: None, url: None }).collect();
    PrView::of(&Pr {
        number: 12,
        state,
        url: "https://github.com/o/r/pull/12".to_string(),
        title: "Fix the parser".to_string(),
        draft: false,
        mergeable: Mergeable::Yes,
        review: None,
        head: "feature".to_string(),
        base: "main".to_string(),
        checks: Checks::of(items),
        head_sha: String::new(),
    })
}

fn at(start: Instant, millis: u64) -> Instant {
    start + Duration::from_millis(millis)
}

/// A tab as `board_layout` hands it to `lay_out`: where its agents and its pull request put it.
fn tab(looks: &[Look], pr: Option<&PrView>) -> Placed {
    let column = place(looks, false, 0, pr);
    Placed { column, plain: column, stand: stand_of(looks, false), head: None, shell: false }
}

/// The lane of each card of `laid`, as `render_inbox` gives them to `Inbox::arrive`: the card of tab N is called N + 1.
fn places_of(laid: &Laid) -> Vec<(u64, usize)> {
    let mut places = Vec::new();
    for (slot, members) in lanes_of(&laid.by_col).iter().enumerate() {
        for &ix in members {
            places.push((ix as u64 + 1, slot));
        }
    }
    places
}

/// Three tabs: a finished agent whose pull request is `pr`, an agent at work, and a finished agent that has no pull request.
fn three(pr: Option<&PrView>) -> Laid {
    let (done, working) = ([Look::Done], [Look::Working]);
    lay_out(&[tab(&done, pr), tab(&working, None), tab(&done, None)])
}

#[test]
fn a_card_that_its_pull_request_sends_to_another_lane_fades_in_there_as_every_card_that_changes_its_lane_does() {
    let start = Instant::now();
    let red = pull_request(PrState::Open, &[("ci / clippy", CheckState::Failed)]);
    let green = pull_request(PrState::Open, &[("ci / clippy", CheckState::Passed)]);
    let merged = pull_request(PrState::Merged, &[]);
    let (failing, passing, over) = (places_of(&three(Some(&red))), places_of(&three(Some(&green))), places_of(&three(Some(&merged))));
    // The red card is in Needs you, the one at work in Working, the one with nothing to say in Done; green, the first goes to the last lane,
    // where the cards to review stand before the rest, and merged it is Done: the same lane, in the same place.
    assert_eq!(failing.iter().map(|place| place.1).collect::<Vec<_>>(), [0, 1, 2]);
    assert_eq!(passing, [(2, 1), (1, 2), (3, 2)]);

    let inbox = Inbox::default();
    inbox.arrive(&failing, true, start);
    assert!((1..=3).all(|id| inbox.way(id, start) == 1.0), "the first frame has nowhere to come from");
    assert!(!inbox.moving(start), "and asks for no frame");
    // The pull request passes: the card of the first tab goes from Needs you to Review, in the last lane, and comes in there.
    inbox.arrive(&passing, true, at(start, 1000));
    assert_eq!(inbox.way(1, at(start, 1000)), 0.0, "it begins clear");
    assert_eq!(inbox.way(2, at(start, 1000)), 1.0, "the card at work does not change");
    // The card that had the top of the last lane is pushed down by the one that joined it, as it is by a card that joined it for another
    // reason, and nothing is drawn for that: it is in the lane it was in.
    assert_eq!(inbox.way(3, at(start, 1000)), 1.0);
    let mid = inbox.way(1, at(start, 1110));
    assert!(mid > 0.5 && mid < 1.0, "it settles: more than half done at half the time, was {mid}");
    assert!(inbox.moving(at(start, 1110)));
    // It is over after the one time that every card takes, and nothing else keeps the Board asking for a frame.
    assert_eq!(inbox.way(1, at(start, 1000) + ARRIVE), 1.0);
    assert!(!inbox.moving(at(start, 1000) + ARRIVE));
    inbox.arrive(&passing, true, at(start, 2000));
    // Merged: Done is the lane that Review is in on the Board (the cards to review stand first), so the card does not change lane at all.
    inbox.arrive(&over, true, at(start, 3000));
    assert!((1..=3).all(|id| inbox.way(id, at(start, 3000)) == 1.0), "a merge that leaves the card in its lane draws nothing");
    assert!(!inbox.moving(at(start, 3000)));
}

#[test]
fn a_move_that_a_pull_request_causes_is_the_same_fade_as_one_that_an_agent_causes() {
    let start = Instant::now();
    // The card of the first tab goes from the first lane to the last because its pull request passes...
    let red = pull_request(PrState::Open, &[("ci / clippy", CheckState::Failed)]);
    let green = pull_request(PrState::Open, &[("ci / clippy", CheckState::Passed)]);
    let by_pull_request = Inbox::default();
    by_pull_request.arrive(&places_of(&three(Some(&red))), true, start);
    by_pull_request.arrive(&places_of(&three(Some(&green))), true, at(start, 1000));
    // ...and because its agent, which asked, finished: the same lanes.
    let (asking, done) = ([Look::Waiting], [Look::Done]);
    let working = [Look::Working];
    let before = lay_out(&[tab(&asking, None), tab(&working, None), tab(&done, None)]);
    let after = lay_out(&[tab(&done, None), tab(&working, None), tab(&done, None)]);
    let by_agent = Inbox::default();
    by_agent.arrive(&places_of(&before), true, start);
    by_agent.arrive(&places_of(&after), true, at(start, 1000));
    for now in [at(start, 1000), at(start, 1110), at(start, 1149), at(start, 1000) + ARRIVE] {
        assert_eq!(by_pull_request.way(1, now), by_agent.way(1, now), "they are as whole as each other");
        assert_eq!(by_pull_request.moving(now), by_agent.moving(now), "they ask for frames for as long as each other");
    }
}

#[test]
fn where_motion_is_not_wanted_a_card_that_its_pull_request_moves_is_whole_from_the_first_frame() {
    let start = Instant::now();
    let red = pull_request(PrState::Open, &[("ci / clippy", CheckState::Failed)]);
    let green = pull_request(PrState::Open, &[("ci / clippy", CheckState::Passed)]);
    let inbox = Inbox::default();
    inbox.arrive(&places_of(&three(Some(&red))), false, start);
    inbox.arrive(&places_of(&three(Some(&green))), false, at(start, 10));
    assert!((1..=3).all(|id| inbox.way(id, at(start, 10)) == 1.0), "nothing is on its way");
    assert!(!inbox.moving(at(start, 10)), "and nothing asks for a frame for it");
    // The same Board with motion wanted does fade it: the lanes are what differ, not what the pull request is.
    let fading = Inbox::default();
    fading.arrive(&places_of(&three(Some(&red))), true, start);
    fading.arrive(&places_of(&three(Some(&green))), true, at(start, 10));
    assert!(fading.moving(at(start, 10)));
}
