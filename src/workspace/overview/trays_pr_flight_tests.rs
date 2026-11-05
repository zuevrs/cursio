//! A card that moves because of its pull request (`build144_board_follows_pr`, t4): the trays are told where each card lies and nothing of why, so a
//! card that goes to another lane because its pull request failed, passed or was merged makes the one flight of `FLY` that a card makes when its
//! agent ends, no other motion is drawn for it, and where motion is not wanted it stands at its place from the first frame. The places are the ones
//! that `lay_out` and `lanes_of` give, as `render_inbox` hands them to `Inbox::settle`.

use super::super::board::PrView;
use super::super::placing::place;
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

/// Where the Board lays the cards of `laid`, as `render_inbox` gives them to `Inbox::settle`: the lane of each card and its corner in it, the
/// cards of a lane one under the other. The card of tab N is called N + 1.
fn spots_of(laid: &Laid) -> Vec<(u64, usize, f32, f32)> {
    let mut spots = Vec::new();
    for (slot, members) in lanes_of(&laid.by_col).iter().enumerate() {
        for (row, &ix) in members.iter().enumerate() {
            spots.push((ix as u64 + 1, slot, 20.0 + 300.0 * slot as f32, 40.0 + 120.0 * row as f32));
        }
    }
    spots
}

/// Three tabs: a finished agent whose pull request is `pr`, an agent at work, and a finished agent that has no pull request.
fn three(pr: Option<&PrView>) -> Laid {
    let (done, working) = ([Look::Done], [Look::Working]);
    lay_out(&[tab(&done, pr), tab(&working, None), tab(&done, None)])
}

#[test]
fn a_card_that_its_pull_request_sends_to_another_lane_flies_the_flight_of_every_card_that_changes_its_lane() {
    let start = Instant::now();
    let red = pull_request(PrState::Open, &[("ci / clippy", CheckState::Failed)]);
    let green = pull_request(PrState::Open, &[("ci / clippy", CheckState::Passed)]);
    let merged = pull_request(PrState::Merged, &[]);
    let (failing, passing, over) = (spots_of(&three(Some(&red))), spots_of(&three(Some(&green))), spots_of(&three(Some(&merged))));
    // The red card is in Needs you, the one at work in Running, the one with nothing to say in Done; green, the first goes to the last lane,
    // where the cards to review stand before the rest, and merged it is Done: the same lane, in the same place.
    assert_eq!(failing.iter().map(|spot| spot.1).collect::<Vec<_>>(), [0, 1, 2]);
    assert_eq!(passing.iter().map(|spot| (spot.0, spot.1)).collect::<Vec<_>>(), [(2, 1), (1, 2), (3, 2)]);

    let inbox = Inbox::default();
    inbox.settle(&failing, true, start);
    assert!((1..=3).all(|id| inbox.flight(id, start) == (0.0, 0.0)), "the first frame has nowhere to come from");
    // The pull request passes: the card of the first tab goes from Needs you to Review, in the last lane, and flies from where it was.
    inbox.settle(&passing, true, at(start, 1000));
    let (dx, dy) = inbox.flight(1, at(start, 1000));
    assert_eq!((dx, dy), (-600.0, 0.0), "it starts where it was: two lanes to the left, at the same height");
    assert_eq!(inbox.flight(2, at(start, 1000)), (0.0, 0.0), "the card at work does not move");
    // The card that had the top of the last lane is pushed down by the one that joined it, as it is by a card that joined it for another reason.
    assert_eq!(inbox.flight(3, at(start, 1000)), (0.0, -120.0));
    let (mx, _) = inbox.flight(1, at(start, 1110));
    assert!(mx < 0.0 && mx > -300.0, "ease-out: more than half done at half the time, was {mx}");
    assert!(inbox.moving(at(start, 1110)));
    // It is over after the one time that every flight takes, and nothing else keeps the Board asking for a frame.
    assert_eq!(inbox.flight(1, at(start, 1000) + FLY), (0.0, 0.0));
    assert!(!inbox.moving(at(start, 1000) + FLY));
    inbox.settle(&passing, true, at(start, 2000));
    // Merged: Done is the lane that Review is in on the Board (the cards to review stand first), so the card does not move at all.
    inbox.settle(&over, true, at(start, 3000));
    assert!((1..=3).all(|id| inbox.flight(id, at(start, 3000)) == (0.0, 0.0)), "a merge that leaves the card in its lane moves nothing");
    assert!(!inbox.moving(at(start, 3000)));
}

#[test]
fn a_move_that_a_pull_request_causes_is_the_same_flight_as_one_that_an_agent_causes() {
    let start = Instant::now();
    // The card of the first tab goes from the first lane to the last because its pull request passes...
    let red = pull_request(PrState::Open, &[("ci / clippy", CheckState::Failed)]);
    let green = pull_request(PrState::Open, &[("ci / clippy", CheckState::Passed)]);
    let by_pull_request = Inbox::default();
    by_pull_request.settle(&spots_of(&three(Some(&red))), true, start);
    by_pull_request.settle(&spots_of(&three(Some(&green))), true, at(start, 1000));
    // ...and because its agent, which asked, finished: the same lanes and the same places.
    let (asking, done) = ([Look::Waiting], [Look::Done]);
    let working = [Look::Working];
    let before = lay_out(&[tab(&asking, None), tab(&working, None), tab(&done, None)]);
    let after = lay_out(&[tab(&done, None), tab(&working, None), tab(&done, None)]);
    let by_agent = Inbox::default();
    by_agent.settle(&spots_of(&before), true, start);
    by_agent.settle(&spots_of(&after), true, at(start, 1000));
    // A finished agent with nothing to review is in Done, behind a card that is for review: the lanes are the same, the row is the first or not.
    let (first, second) = (by_pull_request.flight(1, at(start, 1000)), by_agent.flight(1, at(start, 1000)));
    assert_eq!(first.0, second.0, "the way across is the same: two lanes");
    for now in [at(start, 1000), at(start, 1110), at(start, 1219), at(start, 1000) + FLY] {
        assert_eq!(by_pull_request.moving(now), by_agent.moving(now), "they ask for frames for as long as each other");
    }
}

#[test]
fn where_motion_is_not_wanted_a_card_that_its_pull_request_moves_stands_at_its_place_from_the_first_frame() {
    let start = Instant::now();
    let red = pull_request(PrState::Open, &[("ci / clippy", CheckState::Failed)]);
    let green = pull_request(PrState::Open, &[("ci / clippy", CheckState::Passed)]);
    let inbox = Inbox::default();
    inbox.settle(&spots_of(&three(Some(&red))), false, start);
    inbox.settle(&spots_of(&three(Some(&green))), false, at(start, 10));
    assert!((1..=3).all(|id| inbox.flight(id, at(start, 10)) == (0.0, 0.0)), "nothing is on its way");
    assert!(!inbox.moving(at(start, 10)), "and nothing asks for a frame for it");
    // The same Board with motion wanted does fly it: the lanes are the ones that differ, not what the pull request is.
    let flying = Inbox::default();
    flying.settle(&spots_of(&three(Some(&red))), true, start);
    flying.settle(&spots_of(&three(Some(&green))), true, at(start, 10));
    assert!(flying.moving(at(start, 10)));
}
