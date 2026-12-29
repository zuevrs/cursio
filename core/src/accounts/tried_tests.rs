//! Which account the rotation moves to and which it passes by, and why (`tried`): one answer that the page (`standing`), `Switch account` (`another_ready_profile_in`) and the rotation at a limit
//! (`rotate_on_limit_in`) all take. What pins it is that they never differ, in every state that three accounts can be in, in every order they can be put in and with each of them in use, and that the
//! reason the page gives for an account it passes by is the state the decision saw. Every file is in a folder of the test's own.

use super::order_tests::put;
use super::standing::{Place, standings_in};
use super::standing_tests::{account, three};
use super::tried::{Skip, Tried};
use super::*;
use crate::atomic_file::kit;

const NOW: i64 = 1_800_000_000;

fn out_for(secs: i64) -> QuotaStatus {
    QuotaStatus::Exhausted { reset_at: Some(NOW + secs) }
}

/// The three accounts of `three` in every order a person can put them in.
const ORDERS: [[&str; 3]; 6] = [["a", "b", "c"], ["a", "c", "b"], ["b", "a", "c"], ["b", "c", "a"], ["c", "a", "b"], ["c", "b", "a"]];

fn row(name: &str, place: Place, skip: Option<Skip>) -> (String, Place, Option<Skip>) {
    (name.to_string(), place, skip)
}

#[test]
fn the_others_are_sorted_into_ready_close_and_out_as_the_rotation_walks_round_from_the_one_in_use() {
    let profiles = [
        account("a", false, QuotaStatus::Ok),
        account("b", true, QuotaStatus::Ok),
        account("c", false, out_for(100)),
        account("d", false, QuotaStatus::Ok),
        account("e", false, QuotaStatus::Warning),
    ];
    let tried = Tried::after(&profiles, Some(1), NOW);
    assert_eq!((tried.ready.as_slice(), tried.close.as_slice(), tried.out.as_slice()), (&[3, 0][..], &[4][..], &[2][..]));
    assert_eq!(tried.next(), Some(3));
    let from_nowhere = Tried::after(&profiles, None, NOW);
    assert_eq!((from_nowhere.ready, from_nowhere.close, from_nowhere.out), (vec![0, 1, 3], vec![4], vec![2]), "with none in use the walk begins at the first");
    assert_eq!(Tried::after(&[], None, NOW), Tried::default());
    let only = [account("only", true, QuotaStatus::Ok)];
    assert_eq!(Tried::after(&only, Some(0), NOW).next(), None, "the account in use is never the one to move to");
}

#[test]
fn an_account_passed_by_is_told_as_out_with_the_time_it_is_back_or_as_close_while_another_is_ready_and_no_other_is_told_at_all() {
    let profiles = [
        account("a", true, QuotaStatus::Ok),
        account("b", false, out_for(100)),
        account("c", false, QuotaStatus::Exhausted { reset_at: None }),
        account("d", false, QuotaStatus::Warning),
        account("e", false, QuotaStatus::Ok),
    ];
    let tried = Tried::after(&profiles, Some(0), NOW);
    let why = |at: usize| tried.skip_of(at, &profiles, NOW);
    assert_eq!(why(0), None, "the one in use is not passed by");
    assert_eq!(why(1), Some(Skip::Out { reset_at: Some(NOW + 100) }));
    assert_eq!(why(2), Some(Skip::Out { reset_at: None }), "a limit that did not say when it ends is told as that, and not guessed at");
    assert_eq!(why(3), Some(Skip::Close), "`e` is ready, and is taken first");
    assert_eq!(why(4), None, "the one that is next is not passed by");
    // Where none is ready the first that is close is the one to move to, and the second is only later.
    let close = [account("a", true, QuotaStatus::Ok), account("b", false, QuotaStatus::Warning), account("c", false, QuotaStatus::Warning)];
    let tried = Tried::after(&close, Some(0), NOW);
    assert_eq!((tried.next(), tried.skip_of(1, &close, NOW), tried.skip_of(2, &close, NOW)), (Some(1), None, None));
}

#[test]
fn an_account_is_out_until_the_second_its_window_resets_and_ready_from_then_on() {
    let profiles = [account("a", true, QuotaStatus::Ok), account("b", false, out_for(60))];
    let tried = |now: i64| Tried::after(&profiles, Some(0), now);
    assert_eq!(tried(NOW + 59).next(), None);
    assert_eq!(tried(NOW + 59).skip_of(1, &profiles, NOW + 59), Some(Skip::Out { reset_at: Some(NOW + 60) }));
    assert_eq!(tried(NOW + 60).next(), Some(1), "a page read a minute ago and a decision made now are read by the clock of each");
    assert_eq!(tried(NOW + 60).skip_of(1, &profiles, NOW + 60), None);
}

#[test]
fn the_page_tells_why_each_account_that_is_not_next_is_passed_by_and_lists_them_as_the_person_put_them() {
    let base = kit::folder("tried-page");
    // `a` is out, `b` is in use and ready, `c` is close to its limit.
    three(&base, Some(1), [2, 0, 1]);
    let said = |base: &Path| -> Vec<(String, Place, Option<Skip>)> {
        standings_in(base, Product::Claude, NOW, 0).into_iter().map(|standing| (standing.info.profile, standing.place, standing.skip)).collect()
    };
    let out = Some(Skip::Out { reset_at: Some(NOW + 1_000) });
    assert_eq!(said(&base), [row("b", Place::InUse, None), row("c", Place::Next, None), row("a", Place::Later, out)]);
    put(&base, &["a", "b", "c"]);
    assert_eq!(said(&base), [row("a", Place::Later, out), row("b", Place::InUse, None), row("c", Place::Next, None)], "the same places and reasons, in the person's order");
    put(&base, &["c", "a", "b"]);
    assert_eq!(said(&base), [row("c", Place::Next, None), row("a", Place::Later, out), row("b", Place::InUse, None)]);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_page_the_switch_account_offer_and_the_other_way_of_asking_agree_in_every_state_and_every_order() {
    let mut cases = 0;
    for active in [None, Some(0), Some(1), Some(2)] {
        for code in 0..27u8 {
            let states = [code % 3, code / 3 % 3, code / 9];
            let base = kit::folder("tried-agree");
            three(&base, active, states);
            for order in ORDERS {
                put(&base, &order);
                let rows = standings_in(&base, Product::Claude, NOW, 0);
                let at = format!("in use {active:?}, states {states:?}, order {order:?}");
                assert_eq!(rows.iter().map(|row| row.info.profile.as_str()).collect::<Vec<_>>(), order, "the page lists them as put: {at}");
                let next = rows.iter().find(|row| row.place == Place::Next).map(|row| row.info.profile.clone());
                let offered = another_ready_profile_in(&base, Product::Claude, NOW).filter(|profile| !profile.active).map(|profile| profile.profile);
                assert_eq!(next, offered, "{at}");
                // The only other way of asking (the chip, the CLI) counts the account in use too, last: the same answer where another account is ready, and that account where none is.
                let listed = list_in(&base, Some(Product::Claude), NOW);
                let in_use = listed.iter().find(|profile| profile.active);
                let asked = next_available_profile_in(&base, Product::Claude, NOW);
                let in_use_ready = in_use.filter(|profile| profile.status.effective(NOW) == QuotaStatus::Ok).map(|profile| profile.profile.clone());
                let in_use_close = in_use.filter(|profile| profile.status.effective(NOW) == QuotaStatus::Warning).map(|profile| profile.profile.clone());
                let ready_next = rows.iter().find(|row| row.place == Place::Next && row.info.status.effective(NOW) == QuotaStatus::Ok).map(|row| row.info.profile.clone());
                let close_next = rows.iter().find(|row| row.place == Place::Next).map(|row| row.info.profile.clone());
                assert_eq!(asked, ready_next.or(in_use_ready).or(close_next).or(in_use_close), "{at}");
                // Each account that is told as passed by is out, or close while another is ready: never the one that is next.
                for row in &rows {
                    match row.skip {
                        Some(Skip::Out { .. }) => assert!(row.info.status.effective(NOW).is_exhausted(NOW), "{at}: {}", row.info.profile),
                        Some(Skip::Close) => assert!(rows.iter().any(|other| !other.info.active && other.info.status.effective(NOW) == QuotaStatus::Ok), "{at}"),
                        None => {}
                    }
                    assert!(row.skip.is_none() || row.place == Place::Later, "{at}: only a later account is passed by");
                }
                cases += 1;
            }
            let _ = std::fs::remove_dir_all(&base);
        }
    }
    assert_eq!(cases, 648);
}

#[test]
fn the_rotation_at_a_limit_moves_to_the_account_the_page_called_next_in_every_state_and_in_two_orders() {
    let mut cases = 0;
    for active in 0..3 {
        for code in 0..27u8 {
            let states = [code % 3, code / 3 % 3, code / 9];
            for order in [["a", "b", "c"], ["c", "b", "a"]] {
                let base = kit::folder("tried-rotation");
                three(&base, Some(active), states);
                put(&base, &order);
                let rows = standings_in(&base, Product::Claude, NOW, 0);
                let next = rows.iter().find(|row| row.place == Place::Next).map(|row| row.info.profile.clone());
                let in_use = ["a", "b", "c"][active];
                let moved = rotate_on_limit_in(&base, Product::Claude, in_use, NOW).unwrap().map(|profile| profile.profile);
                assert_eq!(moved, next, "in use {in_use}, states {states:?}, order {order:?}");
                if let Some(moved) = moved {
                    let now_in_use = active_profile_in(&base, Product::Claude, NOW).map(|profile| profile.profile);
                    assert_eq!(now_in_use, Some(moved), "the account that was moved to is the one in use");
                }
                let _ = std::fs::remove_dir_all(&base);
                cases += 1;
            }
        }
    }
    assert_eq!(cases, 162);
}
