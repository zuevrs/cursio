//! The order of the Accounts page (b2756): the account in use first, the one the rotation moves to next, then the others as the rotation would try them, those close to a limit after the ready ones and
//! those that are out last. The order is only SAID, so what pins it is that the account marked `Next` is the very one the rotation gives back (`another_ready_profile_in`), in every state that three
//! accounts can be in. Every file is in a folder of the test's own.

use super::standing::{Place, listed, standings_in};
use super::*;
use crate::atomic_file::kit;

const NOW: i64 = 1_800_000_000;

/// An account as `list_in` gives it, with the status it has at `NOW`.
pub(super) fn account(name: &str, active: bool, status: QuotaStatus) -> ProfileInfo {
    ProfileInfo {
        product: "claude".to_string(),
        agent: "Claude Code".to_string(),
        profile: name.to_string(),
        active,
        dir: PathBuf::from("/accounts/claude").join(name),
        env_var: "CLAUDE_CONFIG_DIR".to_string(),
        status,
        five_hour_pct: None,
        seven_day_pct: None,
        exhausted_at: None,
    }
}

/// The names in the order the page lists them, each with its place.
fn order(profiles: &[ProfileInfo]) -> Vec<(&str, Place)> {
    listed(profiles, NOW).into_iter().map(|(at, place)| (profiles[at].profile.as_str(), place)).collect()
}

fn out_for(secs: i64) -> QuotaStatus {
    QuotaStatus::Exhausted { reset_at: Some(NOW + secs) }
}

#[test]
fn the_account_in_use_comes_first_then_the_others_in_the_order_the_rotation_tries_them_and_the_first_of_those_is_next() {
    let profiles = [account("a", false, QuotaStatus::Ok), account("b", true, QuotaStatus::Ok), account("c", false, QuotaStatus::Ok), account("d", false, QuotaStatus::Ok)];
    // After `b`, wrapping round: `c`, `d`, `a`.
    assert_eq!(order(&profiles), [("b", Place::InUse), ("c", Place::Next), ("d", Place::Later), ("a", Place::Later)]);
}

#[test]
fn those_close_to_a_limit_come_after_the_ready_ones_and_those_that_are_out_come_last() {
    let profiles = [
        account("a", false, QuotaStatus::Warning),
        account("b", true, QuotaStatus::Ok),
        account("c", false, out_for(100)),
        account("d", false, QuotaStatus::Ok),
        account("e", false, QuotaStatus::Exhausted { reset_at: None }),
    ];
    // The rotation after `b` goes `c`, `d`, `e`, `a`: `d` is the one that is ready, `a` the one that is close, and `c` and `e` are out, each in its place.
    assert_eq!(order(&profiles), [("b", Place::InUse), ("d", Place::Next), ("a", Place::Later), ("c", Place::Later), ("e", Place::Later)]);
}

#[test]
fn where_no_other_account_is_ready_the_first_that_is_close_to_its_limit_is_next_and_where_none_is_nothing_is() {
    let profiles = [account("a", true, QuotaStatus::Ok), account("b", false, out_for(100)), account("c", false, QuotaStatus::Warning)];
    assert_eq!(order(&profiles), [("a", Place::InUse), ("c", Place::Next), ("b", Place::Later)]);
    let all_out = [account("a", true, QuotaStatus::Ok), account("b", false, out_for(100))];
    assert_eq!(order(&all_out), [("a", Place::InUse), ("b", Place::Later)], "an account that is out is never the one the rotation moves to");
    assert_eq!(order(&[account("only", true, QuotaStatus::Ok)]), [("only", Place::InUse)]);
}

#[test]
fn an_account_that_is_out_comes_back_among_the_ready_ones_once_its_time_has_passed() {
    let profiles = [account("a", true, QuotaStatus::Ok), account("b", false, QuotaStatus::Exhausted { reset_at: Some(NOW - 1) }), account("c", false, QuotaStatus::Ok)];
    assert_eq!(order(&profiles), [("a", Place::InUse), ("b", Place::Next), ("c", Place::Later)], "the window reset a second ago: `b` is ready, and the first after `a`");
}

#[test]
fn with_none_in_use_the_rotation_begins_at_the_first_name_and_the_account_in_use_may_itself_be_out() {
    let none = [account("a", false, QuotaStatus::Ok), account("b", false, QuotaStatus::Ok)];
    assert_eq!(order(&none), [("a", Place::Next), ("b", Place::Later)]);
    let spent = [account("a", true, out_for(100)), account("b", false, QuotaStatus::Ok)];
    assert_eq!(order(&spent), [("a", Place::InUse), ("b", Place::Next)], "the one in use stays first however it stands: the page says so and the rotation moves off it");
    assert!(listed(&[], NOW).is_empty(), "no accounts, no list");
}

/// Sets the store of `product` under `base` to three accounts `a`, `b` and `c` in the given states, with `active` in use (none where it is `None`).
pub(super) fn three(base: &Path, active: Option<usize>, states: [u8; 3]) {
    let names = ["a", "b", "c"];
    for name in names {
        add_in_a_click(base, Product::Claude, name, NOW).unwrap();
    }
    if let Some(at) = active {
        use_profile_in(base, Product::Claude, names[at], NOW).unwrap();
    }
    for (name, state) in names.into_iter().zip(states) {
        let status = match state {
            0 => QuotaStatus::Ok,
            1 => QuotaStatus::Warning,
            _ => QuotaStatus::Exhausted { reset_at: Some(NOW + 1_000) },
        };
        if status != QuotaStatus::Ok {
            set_status_in(base, Product::Claude, name, status, NOW).unwrap();
        }
    }
}

#[test]
fn the_account_marked_next_is_the_one_the_rotation_gives_back_in_every_state_that_three_accounts_can_be_in() {
    let mut cases = 0;
    for active in [None, Some(0), Some(1), Some(2)] {
        for code in 0..27u8 {
            let states = [code % 3, code / 3 % 3, code / 9];
            let base = kit::folder("standing-next");
            three(&base, active, states);
            let rows = standings_in(&base, Product::Claude, NOW, 0);
            let next = rows.iter().find(|row| row.place == Place::Next).map(|row| row.info.profile.clone());
            // The rotation may give back the account in use itself (when it is the only one left that is not out); the page marks only a ONE TO MOVE TO.
            let rotation = another_ready_profile_in(&base, Product::Claude, NOW).filter(|profile| !profile.active).map(|profile| profile.profile);
            assert_eq!(next, rotation, "in use {active:?}, states {states:?}: {:?}", rows.iter().map(|row| (&row.info.profile, row.place)).collect::<Vec<_>>());
            assert_eq!(rows.iter().filter(|row| row.place == Place::InUse).count(), usize::from(active.is_some()), "in use {active:?}");
            assert_eq!(rows.len(), 3, "every account is listed, once");
            let _ = std::fs::remove_dir_all(&base);
            cases += 1;
        }
    }
    assert_eq!(cases, 108);
}

#[test]
fn an_account_is_said_with_the_windows_that_its_own_folder_holds_each_in_the_place_that_it_was_told_in() {
    use crate::limits::{Limits, Window};
    let base = kit::folder("standing-windows");
    let work = add_in_a_click(&base, Product::Claude, "work", NOW).unwrap();
    let team = add_in_a_click(&base, Product::Claude, "team", NOW).unwrap();
    add_in_a_click(&base, Product::Claude, "idle", NOW).unwrap();
    let told = |five: f32, long: f32, resets: i64| Limits {
        pools: Vec::new(),
        five_hour: Some(Window { used: five, resets_at: NOW + 3_600 }),
        week: Some(Window { used: long, resets_at: NOW + resets }),
        month: None,
        seen_at: NOW - 30,
        plan: None,
    };
    // What the engine of a Thread that runs on the account keeps in its folder, and a week that resets far off (a clock that was put back moves the reset of any window further from it).
    limits::save_claude(&work.dir, &told(42.0, 20.0, 3 * 86_400), NOW).unwrap();
    limits::save_claude(&team.dir, &told(7.0, 60.0, 20 * 86_400), NOW).unwrap();
    let rows = standings_in(&base, Product::Claude, NOW, 0);
    let by_name = |name: &str| rows.iter().find(|row| row.info.profile == name).unwrap_or_else(|| panic!("{name} is listed"));
    let said = by_name("work").said.as_ref().expect("what its folder holds is said");
    assert_eq!((said.five.as_ref().map(|part| part.percent), said.week.as_ref().map(|part| part.percent), said.month.is_none()), (Some(42), Some(20), true));
    let said = by_name("team").said.as_ref().expect("said");
    // Mended to the new fact: this said that a week of Claude Code that resets further off than a week reaches is the month's. The file names the week, and the ring of the Thread keeps it as the
    // week whatever its reset says, so the page does too; the month is a window that Codex names a month (`bars_and_ring_tests`), and a window that the store kept names none and goes by its reset.
    assert_eq!((said.month.is_none(), said.week.as_ref().map(|part| part.percent)), (true, Some(60)), "the week that Claude Code told is the week, however far off its reset is");
    assert!(by_name("idle").said.is_none(), "an account that was told nothing says nothing, and has no bars");
    assert_eq!(by_name("idle").info.status, QuotaStatus::Ok);
    // A window that has reset is not what the account has used any more.
    let later = standings_in(&base, Product::Claude, NOW + 10 * 86_400, 0);
    assert!(later.iter().find(|row| row.info.profile == "work").unwrap().said.is_none(), "every window of `work` is over ten days on");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn an_agent_that_has_no_accounts_or_no_variable_has_nothing_listed() {
    let base = kit::folder("standing-none");
    assert!(standings_in(&base, Product::Claude, NOW, 0).is_empty());
    assert!(standings_in(&base, Product::Droid, NOW, 0).is_empty(), "an agent that has no variable for its folder has no accounts");
    let _ = std::fs::remove_dir_all(&base);
}
