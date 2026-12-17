//! The order a person puts the accounts of an agent in: an account taken by hand on the Agents card of Settings and let go on another, or moved up and down with the keys.
//!
//! The rotation takes the accounts one after another from the one in use (`tried`), and the order it takes them in was always the order of their names. A person who moves an account changes
//! that: the whole list of the agent's accounts is written in the order it stands in (`ProductStore::order`). An account IS its name here: its folder is called so, and the store, the account
//! in use and the projects that work on one know it by that name, so a rename keeps the place of an account and a removal leaves it. Until someone moves one, nothing is written and every
//! account stands where its name puts it. A name that the list does not have (an account made afterwards, a folder found on disk) stands after those it has, in the order of the names, and a name
//! in it that is no account is passed over, as `machine_order` reads its key.

use super::*;

/// The most names an order keeps: far more accounts than anyone has, and a bound for a file that is not a person's (`machine_order` bounds its key the same way).
const MOST: usize = 256;

/// `names`, which are in the order of the names, arranged by `order`: those it names first, as it names them, and the others after them in the order they had.
pub(super) fn arranged(mut names: Vec<String>, order: &[String]) -> Vec<String> {
    if !order.is_empty() {
        // The sort is stable, so the names that the order does not have keep the order they had among themselves.
        names.sort_by_cached_key(|name| order.iter().position(|named| named == name).unwrap_or(usize::MAX));
    }
    names
}

/// What a stored order may hold: names that are names of accounts as they are written, each once, and no more than `MOST`.
pub(super) fn tidy(order: &mut Vec<String>) {
    let mut seen = BTreeSet::new();
    order.retain(|name| valid_profile_name(name).is_ok_and(|written| written == name.as_str()) && seen.insert(name.clone()));
    order.truncate(MOST);
}

/// The account `from` was given the name `to`: it keeps its place, and a name that `to` had in the order, which an account that is no more had, is let go of.
pub(super) fn renamed(ps: &mut ProductStore, from: &str, to: &str) {
    ps.order.retain(|named| named != to);
    if let Some(slot) = ps.order.iter_mut().find(|named| named.as_str() == from) {
        *slot = to.to_string();
    }
}

/// The account `name` was taken away: it is no more in the order, so that an account made later with the same name does not come back to the place the old one had.
pub(super) fn removed(ps: &mut ProductStore, name: &str) {
    ps.order.retain(|named| named != name);
}

/// Whether the person has put the accounts of `product` in an order of their own.
pub fn is_ordered_in(base: &Path, product: Product) -> bool {
    load_store(base).products.get(product_slug(product)).is_some_and(|ps| !ps.order.is_empty())
}

/// The account `taken` of `product` was let go on the account `onto`: it takes that place (from above it goes under the account, from below it goes over it, `machine_order::moved`). Both are
/// found by name in the order the store has now, so a list that was moved from another window, or an account that was renamed, added or taken away meanwhile, never moves the wrong one: a
/// name that is no account any more is no move. `shown` is the list as the person saw it; it is what the move is made on only where nobody has put the accounts in an order yet (they stood
/// as the page grouped them, and what is moved is a line of that). Written as a click is (`save_store_in_a_click`). The names in the order they stand in now, or None where nothing moved.
pub fn moved_in_a_click(base: &Path, product: Product, taken: &str, onto: &str, shown: &[String]) -> Result<Option<Vec<String>>, String> {
    change(base, product, shown, |names| crate::machine_order::moved(names, taken, onto))
}

/// The account `name` of `product` moved one place, up or down: what the keys do, and the same order a drop on its neighbour makes (`machine_order::stepped`). None at the end it is at already, and
/// for a name that is no account. `shown` and what is written are as in `moved_in_a_click`.
pub fn stepped_in_a_click(base: &Path, product: Product, name: &str, up: bool, shown: &[String]) -> Result<Option<Vec<String>>, String> {
    change(base, product, shown, |names| crate::machine_order::stepped(names, name, up))
}

/// The accounts of `product` go back to the order of their names, which is where they stood until one was moved. False where they stood so already.
pub fn reset_in_a_click(base: &Path, product: Product) -> Result<bool, String> {
    let _ = env_var(product).ok_or_else(|| format!("{} does not support account profiles", product.name()))?;
    let _lock = lock_store(base)?;
    let mut store = load_store(base);
    let Some(ps) = store.products.get_mut(product_slug(product)).filter(|ps| !ps.order.is_empty()) else {
        return Ok(false);
    };
    ps.order.clear();
    save_store_in_a_click(base, &store)?;
    Ok(true)
}

/// The accounts as they stand (the order that is put, or the one of the names), moved by `by`, and what comes of it written as the order.
fn change(base: &Path, product: Product, shown: &[String], by: impl FnOnce(&[String]) -> Option<Vec<String>>) -> Result<Option<Vec<String>>, String> {
    let _ = env_var(product).ok_or_else(|| format!("{} does not support account profiles", product.name()))?;
    let _lock = lock_store(base)?;
    let mut store = load_store(base);
    let slug = product_slug(product);
    let there = profile_names_in(base, &store, product);
    let put = store.products.get(slug).is_some_and(|ps| !ps.order.is_empty());
    let standing = if put { there } else { as_shown(shown, there) };
    let Some(order) = by(&standing) else {
        return Ok(None);
    };
    store.products.entry(slug.to_string()).or_default().order = order.clone();
    save_store_in_a_click(base, &store)?;
    Ok(Some(order))
}

/// `shown`, as far as its accounts are there, and the accounts that it does not name after them in the order they have.
fn as_shown(shown: &[String], there: Vec<String>) -> Vec<String> {
    let mut names: Vec<String> = Vec::with_capacity(there.len());
    for name in shown {
        if there.contains(name) && !names.contains(name) {
            names.push(name.clone());
        }
    }
    let rest: Vec<String> = there.into_iter().filter(|name| !names.contains(name)).collect();
    names.extend(rest);
    names
}
