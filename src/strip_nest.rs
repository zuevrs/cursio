//! The strip of tabs with a Manager's helpers behind one chip (`design38_helpers_fold`, plan T3): the model, with no window in it.
//!
//! The strip cannot nest: a tab is a chip in a row and has nothing under it, as a row of the vertical list has (`sidebar_nest`). So the tabs of the helpers that a Manager started
//! that are quiet stand behind ONE chip after the Manager's own tab, which says how many helpers there are and how many ask and opens a list of them, and what needs a look
//! stays in the strip as a tab of its own. A line of helpers is folded unless the person opened it (`family_open`, the Sessions panel's own memory, so a press in one place is seen in
//! all of them): the list opens a line by itself while a helper works or asks, the strip does not (`strip_folds`), because there every helper that stands is one more peer of its Manager.
//! A folded line keeps in the strip the tab in front and every tab that wants a look (`activity::Stand::wants_a_look`: it asks, failed, or ended while the person was away), which
//! `tabs::with_helper_chips` then stands in one group with the Manager's tab and the chip. ONE level: a helper of a helper stands behind the chip of the Manager at the head of the
//! line, as `family::groups` says.
//!
//! The window tells this only what each tab is: which tab, and which pane of it, began a pane of this one (`Tab.parent`), how it looks, and whether it is pinned (a pinned tab stands in
//! the row of its own, so it nests nothing and nothing nests under it). What comes back is one `Nest` for each tab that has helpers, in the order of the strip.

use crate::activity::Stand;
use crate::family;
use crate::rail::Look;
use crate::sidebar_nest::Key;
use std::collections::HashMap;

/// What the model is told of a tab of the strip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    /// The tab's number: what a tab is known by while others come and go.
    pub id: u64,
    /// The tab that holds the pane that began a pane of this one, and that pane: where this tab's row would nest. None for a tab nobody in this window began.
    pub parent: Option<(u64, u32)>,
    /// How the pane of the tab that most wants a look looks.
    pub look: Look,
    /// The tab stands in the row of the pinned ones.
    pub pinned: bool,
}

/// One Manager's tab and the tabs of the helpers it began.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nest {
    /// The Manager's tab.
    pub head: u64,
    /// Every helper's tab, in the strip's order: the number on the chip and the lines of its list.
    pub kids: Vec<u64>,
    /// The helpers that stand behind the chip and are no tab of the strip now: none while the line of helpers is open.
    pub away: Vec<u64>,
    /// How many helpers ask the person something.
    pub asking: usize,
    /// How many helpers are at work: the chip says it with the loader when none asks, so that a folded line is not a line that tells nothing about them. (A helper that failed or ended
    /// while the person was away stays in the strip as a tab and says it there.)
    pub working: usize,
    /// The line of helpers is folded.
    pub folded: bool,
    /// What the fold is remembered by (the same key as the vertical list's, `sidebar_nest::Key`).
    pub key: Key,
}

/// Whether a folded line leaves this tab in the strip: it is in front, or it wants a look.
fn waits(tab: &Tab, front: u64) -> bool {
    tab.id == front || Stand::of(tab.look.state(), tab.look == Look::Done).wants_a_look()
}

/// Whether the strip folds a line of helpers. The vertical list opens a line by itself while one helper works, asks or failed (`family::folded`), because a row there costs a line and
/// nothing else; a tab in the strip is one more peer of its Manager, so one helper that asks used to bring all five out as tabs (his A1146c: «по уродски»). The strip therefore folds a
/// line unless the person opened it: what asks or is in front still stands in the strip (`waits`), and the chip says how many helpers there are and how many ask.
fn strip_folds(opened: Option<bool>) -> bool {
    opened != Some(true)
}

/// The nests of a strip. `machine` is the computer the window shows (the key's first part), `tabs` the tabs in the order of the strip, `front` the number of the tab in front, and
/// `opened` what the person chose for the fold of a line of helpers (open: true, folded: false; none when they have not).
pub fn nests(machine: &Option<String>, tabs: &[Tab], front: u64, opened: impl Fn(&Key) -> Option<bool>) -> Vec<Nest> {
    let place: HashMap<u64, usize> = tabs.iter().enumerate().map(|(at, tab)| (tab.id, at)).collect();
    let parents: Vec<Option<usize>> = tabs
        .iter()
        .enumerate()
        .map(|(at, tab)| {
            if tab.pinned {
                return None;
            }
            tab.parent.and_then(|(parent, _)| place.get(&parent).copied()).filter(|above| *above != at && !tabs[*above].pinned)
        })
        .collect();
    family::groups(&parents)
        .into_iter()
        .filter(|group| !group.kids.is_empty())
        .filter_map(|group| {
            // What the fold is remembered by: the pane that began the first helper that its Manager began itself, as the list says it.
            let began = group.kids.iter().find(|kid| kid.via.is_none()).and_then(|kid| tabs[kid.at].parent).map(|(_, pane)| pane)?;
            let key: Key = (machine.clone(), began);
            let looks: Vec<Look> = group.kids.iter().map(|kid| tabs[kid.at].look).collect();
            let folded = strip_folds(opened(&key));
            let kids: Vec<u64> = group.kids.iter().map(|kid| tabs[kid.at].id).collect();
            let away = if folded { group.kids.iter().filter(|kid| !waits(&tabs[kid.at], front)).map(|kid| tabs[kid.at].id).collect() } else { Vec::new() };
            let count = |wanted: Look| looks.iter().filter(|look| **look == wanted).count();
            Some(Nest { head: tabs[group.head].id, kids, away, asking: count(Look::Waiting), working: count(Look::Working), folded, key })
        })
        .collect()
}

#[cfg(test)]
mod tests;
