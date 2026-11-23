//! Where each account of an agent stands, in the order the rotation tries them (b2756, F19: the Accounts page).
//!
//! The rotation is already there and is not touched: from the account in use onward, in the order of the names and wrapping round, the first that is ready (`Ok`), and failing that the first that is close to its
//! limit (`Warning`); one that is out is passed by until its window resets (`next_available_for_profiles`, `rotate_on_limit_with_error_in`, `another_ready_profile_in`). This only SAYS that order, so that a page can
//! list the accounts of an agent as the rotation would try them, each with the windows it was told. It moves no request, picks nothing and changes which account is in use no more than the list of `cursio account` does.
//!
//! What an account was told of its windows is what `build_profile` reads: the windows the agent wrote in the account's own folder, or what a limit error stored. Codex writes them in its sessions there. Claude Code's
//! are kept there by the engine of a Thread that runs on the account (`acp::engine::session::learn_allowance`). An agent that tells no windows has none to say, and its accounts are listed with their status alone.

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
    /// The windows that were told and have not reset, as the plan's card says them (`limits::said`); none where nothing is known or every window is over.
    pub said: Option<limits::Said>,
}

/// The order in which the page lists the accounts, each with its place: the one in use first, then the ready ones in the order the rotation tries them, then those close to their limit, then
/// those that are out (their windows reset in time, and then they are ready again: `QuotaStatus::effective`). `profiles` are in the order of the names, as `list_in` gives them. Each answer is an index
/// into `profiles`.
pub(crate) fn listed(profiles: &[ProfileInfo], now: i64) -> Vec<(usize, Place)> {
    let len = profiles.len();
    if len == 0 {
        return Vec::new();
    }
    let in_use = profiles.iter().position(|profile| profile.active);
    // The order of the rotation: after the account in use, wrapping round, and that account itself is not one of those it moves to.
    let start = in_use.map_or(0, |at| (at + 1) % len);
    let tried: Vec<usize> = (0..len).map(|step| (start + step) % len).filter(|at| Some(*at) != in_use).collect();
    let by = |wanted: fn(QuotaStatus) -> bool| -> Vec<usize> { tried.iter().copied().filter(|at| wanted(profiles[*at].status.effective(now))).collect() };
    let ready = by(|status| status == QuotaStatus::Ok);
    let close = by(|status| status == QuotaStatus::Warning);
    let out = by(|status| matches!(status, QuotaStatus::Exhausted { .. }));
    // The one the rotation moves to: the first that is ready, or failing that the first that is close to its limit; never one that is out.
    let next = ready.first().or_else(|| close.first()).copied();
    in_use
        .into_iter()
        .chain(ready)
        .chain(close)
        .chain(out)
        .map(|at| (at, if Some(at) == in_use { Place::InUse } else if Some(at) == next { Place::Next } else { Place::Later }))
        .collect()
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
    listed(&infos, now)
        .into_iter()
        .map(|(at, place)| {
            let (info, told) = &built[at];
            Standing { info: info.clone(), place, said: told.as_ref().and_then(|told| limits::said(told, now, offset)) }
        })
        .collect()
}
