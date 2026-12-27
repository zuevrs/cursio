//! Where each account of an agent stands, in the order the rotation tries them (b2756, F19: the Accounts page).
//!
//! The rotation is already there and is not touched: from the account in use onward, in the order the person put the accounts in (`order`; the order of the names where nobody did) and wrapping round, the
//! first that is ready (`Ok`), and failing that the first that is close to its limit (`Warning`); one that is out is passed by until its window resets (`tried::Tried`, which the rotation, `Switch account` and
//! this page all ask). This only SAYS that order, so that a page can list the accounts of an agent as the rotation would try them, each with the windows it was told and, for one the rotation passes by,
//! why. It moves no request, picks nothing and changes which account is in use no more than the list of `cursio account` does.
//!
//! What an account was told of its windows is what `build_profile` reads: the windows the agent wrote in the account's own folder, or what a limit error stored. Codex writes them in its sessions there. Claude Code's
//! are kept there by the engine of a Thread that runs on the account (`acp::engine::session::learn_allowance`). An agent that tells no windows has none to say, and its accounts are listed with their status alone.

use super::tried::{Skip, Tried};
use super::*;

/// What an account is in the order of the rotation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The one the agent runs on now.
    InUse,
    /// The one that the rotation moves to at the next limit: the first of the others that is ready, or failing that the first that is close to its limit.
    Next,
    /// Any other one: tried after those before it.
    Later,
}

/// One account of an agent and where it stands.
#[derive(Clone, Debug, PartialEq)]
pub struct Standing {
    pub info: ProfileInfo,
    pub place: Place,
    /// Why the rotation passes the account by, where it does: it is out, or close to its limit while another account is ready (`Tried::skip_of`). None for the one in use, the one that is next and one that is only later.
    pub skip: Option<Skip>,
    /// The windows that were told and have not reset, as the plan's card says them (`limits::said`); none where nothing is known or every window is over.
    pub said: Option<limits::Said>,
    /// The second at which the first of those windows resets, where one is still running: from then its bar is gone, and an account that the window had put close to its limit is ready again, so that the
    /// account that is next in line may be another. None where `said` is none.
    pub resets_at: Option<i64>,
}

/// Every account of `profiles` with its place and, where the rotation passes it by, why, in the order the page lists them. `profiles` are in the order of the names or of the person's order, as `list_in`
/// gives them, and each answer is an index into them. Where the person has put the accounts in an order (`put`) the page lists them as they put them, each with its place; where nobody has, it groups them:
/// the one in use first, then the ready ones in the order the rotation tries them, then those close to their limit, then those that are out (their windows reset in time, and then they are ready again:
/// `QuotaStatus::effective`).
pub(crate) fn placed(profiles: &[ProfileInfo], now: i64, put: bool) -> Vec<(usize, Place, Option<Skip>)> {
    place_with(profiles, now, put, Tried::next)
}

pub(crate) fn placed_in(base: &Path, product: Product, profiles: &[ProfileInfo], now: i64, put: bool) -> Vec<(usize, Place, Option<Skip>)> {
    place_with(profiles, now, put, |tried| tried.available(base, product, profiles))
}

fn place_with(profiles: &[ProfileInfo], now: i64, put: bool, choose: impl FnOnce(&Tried) -> Option<usize>) -> Vec<(usize, Place, Option<Skip>)> {
    let in_use = profiles.iter().position(|profile| profile.active);
    let tried = Tried::after(profiles, in_use, now);
    let next = choose(&tried);
    let order: Vec<usize> = if put {
        (0..profiles.len()).collect()
    } else {
        in_use.into_iter().chain(tried.ready.iter().copied()).chain(tried.close.iter().copied()).chain(tried.out.iter().copied()).collect()
    };
    order
        .into_iter()
        .map(|at| {
            let place = if Some(at) == in_use { Place::InUse } else if Some(at) == next { Place::Next } else { Place::Later };
            let skip = if place == Place::Next { None } else { tried.skip_of(at, profiles, now) };
            (at, place, skip)
        })
        .collect()
}

/// `placed` for accounts that nobody put in an order: the grouped list, each answer an index and its place.
#[cfg(test)]
pub(crate) fn listed(profiles: &[ProfileInfo], now: i64) -> Vec<(usize, Place)> {
    placed(profiles, now, false).into_iter().map(|(at, place, _)| (at, place)).collect()
}

/// The accounts of `product` under `base` in the order the page lists them, with the windows each was told, on a clock that is `offset` seconds ahead of UTC. None for an agent that has no accounts.
pub fn standings_in(base: &Path, product: Product, now: i64, offset: i64) -> Vec<Standing> {
    if env_var(product).is_none() {
        return Vec::new();
    }
    let store = load_store(base);
    let built: Vec<(ProfileInfo, Option<Limits>)> =
        profile_names_in(base, &store, product).iter().map(|name| build_profile(base, &store, product, name, now)).collect();
    let infos: Vec<ProfileInfo> = built.iter().map(|(info, _)| info.clone()).collect();
    let put = store.products.get(product_slug(product)).is_some_and(|ps| !ps.order.is_empty());
    placed_in(base, product, &infos, now, put)
        .into_iter()
        .map(|(at, place, skip)| {
            let (info, told) = &built[at];
            Standing {
                info: info.clone(),
                place,
                skip,
                said: told.as_ref().and_then(|told| limits::said(told, now, offset)),
                resets_at: told.as_ref().and_then(|told| next_reset(told, now)),
            }
        })
        .collect()
}

/// The second at which the first window of `told` that has not reset at `now` resets (a window is over at the second it resets, as `Limits::live` has it). None where none is running.
fn next_reset(told: &Limits, now: i64) -> Option<i64> {
    [told.five_hour, told.week, told.month].into_iter().flatten().map(|window| window.resets_at).filter(|at| *at > now).min()
}

/// How many seconds until the first of the accounts that the rotation passes by for being out is back, where its limit said when (`Skip::Out`): the moment the account that is next in line can
/// change with nobody touching anything. None where no account is out for a time that is still to come.
pub fn soonest_return(rows: &[Standing], now: i64) -> Option<i64> {
    rows.iter().filter_map(|row| match row.skip { Some(Skip::Out { reset_at: Some(at) }) if at > now => Some(at - now), _ => None }).min()
}

/// How many seconds until the first moment that what the rows say is another with nobody touching anything: an account that the rotation passes by for being out is back (`soonest_return`), or a window that an
/// account was told resets (`Standing::resets_at`), which takes its bar away and, for an account that it had put close to its limit, makes it ready again. The page is read again at that second, so that the account
/// it says is next is the one that `Switch account` and the rotation take. None where nothing is to change.
pub fn soonest_change(rows: &[Standing], now: i64) -> Option<i64> {
    let window = rows.iter().filter_map(|row| row.resets_at).filter(|at| *at > now).map(|at| at - now).min();
    soonest_return(rows, now).into_iter().chain(window).min()
}
