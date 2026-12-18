//! The vertical list with the helpers of a Manager nested under its row (`design38_helpers_fold`, the study's Form B): the model, with no window in it.
//!
//! A helper that a Manager started has a tab of its own (`[orchestration] helpers_open`, `tab` unless the file says `beside`), and its row stands right under the
//! Manager's one step in, so the Manager's window keeps all of its room and the list says whose helper each is. The Manager's row folds them: folded, it says how
//! many there are and how many ask, and what needs a look stays listed under it (`waits`, as a folded project leaves it) unless the person folded it themselves: that puts away every helper but the
//! one in front, whatever the others do after, and the row keeps saying how many ask. ONE level: a helper of a helper stands
//! under the Manager at the head of the line and says by whom it was started in its tooltip, as the rows of the Sessions panel do (`family::groups` has that rule and
//! `family::folded` the fold's default, and they are the very ones that panel reads, so the two places agree on what is folded).
//!
//! The window tells this only what each row is: which pane began its pane (`Row.parent`) and what the person chose for the fold of a line of helpers. The sections
//! it is given are the list as it is drawn (`sidebar::sections`, `by_need`, `folded`, `put_away`); what it hands back is the same rows, each family brought together,
//! and a `Nest` for each row that says how to draw it.

use crate::family;
use crate::rail::Look;
use crate::sidebar::{Group, Row, Section, waits};
use std::collections::{HashMap, HashSet};

/// What a fold of helpers is remembered by: the computer and the pane that began the first of them. It is the key that the Sessions panel keeps its fold of the same
/// helpers by (`Card.family_open`), so a press in one place is seen in the other.
pub type Key = (Option<String>, u32);

/// How a row stands in a family of rows (`Group.nest`, one for each of the group's rows).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Nest {
    /// In no family, or in one whose other rows are not in its group (another project, another computer, put away by a fold): drawn as it always was, with the
    /// branch of the pane that started it when one did.
    Alone,
    /// A Manager's row, with helpers under it.
    Head(Family),
    /// A helper, listed under its Manager's row. `last` is the last one listed there: the line that joins them ends at it.
    Kid { last: bool },
}

/// What the row of a Manager says of the helpers whose tabs stand under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Family {
    /// How many helpers of it have a tab in this group, drawn or not: the number on the row.
    pub kids: usize,
    /// How many of them ask the person something.
    pub asking: usize,
    /// The helpers are folded: only the ones that need a look stand under the row, or, where the person folded them, only the one in front.
    pub folded: bool,
    /// How many of them the list does not draw now (folded away, or put away by a fold of the project or of the computer).
    pub hidden: usize,
    /// How many of the helpers that stand in this list a press on the chevron puts away: every one but the one in front, which stays where the person is. Where it is none, a press can only bring
    /// back what is put away (`hidden`), and where that is none too the row has no chevron.
    pub foldable: usize,
    /// What the fold is remembered by.
    pub key: Key,
}

/// The nest of the row at `place` in the group's list: `Alone` for a group that has no family and for a place past its rows.
pub fn nest_of(group: &Group, place: usize) -> &Nest {
    static ALONE: Nest = Nest::Alone;
    group.nest.get(place).unwrap_or(&ALONE)
}

/// What the group of rows is, as the rows of its families see it: which computer, whether it is the pinned one, and which project, or which section of the person's own (the tabs of one
/// section are one group, of whatever projects; a tab in a section and one that is not are two).
fn same_group(a: &Row, b: &Row) -> bool {
    a.machine == b.machine
        && a.pinned == b.pinned
        && (a.pinned
            || match (&a.kept.section, &b.kept.section) {
                (None, None) => a.project == b.project,
                (Some(a), Some(b)) => a == b,
                _ => false,
            })
}

/// The sections with each Manager's helpers brought under its row. `opened` is what the person chose for the fold of a line of helpers (open: true, folded: false;
/// none when they have not): with nothing chosen the helpers are folded once every one of them is at rest and are in sight while one works, asks or failed
/// (`family::folded`).
///
/// A helper stands under its Manager only where both are in one group: a helper in another project, on another computer, or whose Manager a fold put away, stays
/// where it was, loose, with the branch that says who started it. The counts on a Manager's row are of the helpers that are in its group, drawn or not, so a fold
/// of the project does not make a Manager forget how many it has. A family stands where its first listed row stood, the Manager first and its helpers in the order
/// the list had them (so that what asks stays first where the list is by need).
pub fn nested(rows: &[Row], mut sections: Vec<Section>, opened: impl Fn(&Key) -> Option<bool>) -> Vec<Section> {
    // The families of every row the window knows, by where each row's parent tab is (the same computer's: a tab's number is its window's).
    let place: HashMap<(&Option<String>, u64), usize> = rows.iter().enumerate().map(|(at, row)| ((&row.machine, row.tab), at)).collect();
    let parents: Vec<Option<usize>> = rows
        .iter()
        .enumerate()
        .map(|(at, row)| row.parent.and_then(|parent| place.get(&(&row.machine, parent.tab)).copied()).filter(|above| *above != at))
        .collect();
    let mut kids_of: HashMap<usize, Vec<family::Kid>> = HashMap::new();
    for family in family::groups(&parents) {
        if !family.kids.is_empty() {
            kids_of.insert(family.head, family.kids);
        }
    }
    if kids_of.is_empty() {
        return sections;
    }
    let head_of: HashMap<usize, usize> = kids_of.iter().flat_map(|(head, kids)| kids.iter().map(|kid| (kid.at, *head))).collect();
    for group in sections.iter_mut().flat_map(|section| &mut section.groups) {
        nest_group(group, rows, &kids_of, &head_of, &opened);
    }
    sections
}

fn nest_group(group: &mut Group, rows: &[Row], kids_of: &HashMap<usize, Vec<family::Kid>>, head_of: &HashMap<usize, usize>, opened: &impl Fn(&Key) -> Option<bool>) {
    let Some(&first) = group.rows.first() else { return };
    let listed = group.rows.clone();
    let is_listed: HashSet<usize> = listed.iter().copied().collect();
    let in_group = |at: usize| same_group(&rows[at], &rows[first]);
    // The head of a row that stands under one: the Manager is listed here too, and so is the row.
    let under = |at: usize| head_of.get(&at).copied().filter(|head| is_listed.contains(head) && in_group(*head) && in_group(at));
    let (mut order, mut nest) = (Vec::with_capacity(listed.len()), Vec::with_capacity(listed.len()));
    let mut done: HashSet<usize> = HashSet::new();
    for &at in &listed {
        if done.contains(&at) {
            continue;
        }
        // A helper that only finished does not take its Manager, which is at work, out of the Manager's place: the family stands where the Manager stands, and the helper is
        // brought under it when its turn comes (`family::pulls_family`). One that asks or failed stands first, and the family with it.
        if under(at).is_some_and(|head| !family::pulls_family(rows[at].look, rows[head].look)) {
            continue;
        }
        let head = under(at).unwrap_or(at);
        let kids: Vec<family::Kid> = kids_of.get(&head).map(|kids| kids.iter().filter(|kid| in_group(kid.at)).copied().collect()).unwrap_or_default();
        if kids.is_empty() || !is_listed.contains(&head) {
            order.push(at);
            nest.push(Nest::Alone);
            done.insert(at);
            continue;
        }
        let looks: Vec<Look> = kids.iter().map(|kid| rows[kid.at].look).collect();
        // What the fold is remembered by: the pane that began the first helper that its Manager began itself.
        let began = kids.iter().find(|kid| kid.via.is_none()).and_then(|kid| rows[kid.at].parent).map(|parent| parent.pane);
        let Some(began) = began else {
            order.push(at);
            nest.push(Nest::Alone);
            done.insert(at);
            continue;
        };
        let key: Key = (rows[head].machine.clone(), began);
        let chosen = opened(&key);
        let folded = family::folded(&looks, chosen);
        // The helpers that are listed, in the order the list had them: a folded family keeps the ones that need a look.
        let kid_ats: HashSet<usize> = kids.iter().map(|kid| kid.at).collect();
        let mut under_it: Vec<usize> = listed.iter().copied().filter(|row| kid_ats.contains(row)).collect();
        done.extend(under_it.iter().copied());
        done.insert(head);
        if folded {
            // A fold that nobody pressed puts away what is quiet and keeps what waits for a look. One that the person pressed puts away the whole line but the tab in front: news is no reason to
            // list a helper again (the row says how many ask), so the line does not open by itself.
            let pressed = chosen == Some(false);
            under_it.retain(|row| if pressed { rows[*row].front } else { waits(&rows[*row]) });
        }
        let foldable = under_it.iter().filter(|row| !rows[**row].front).count();
        let asking = looks.iter().filter(|look| **look == Look::Waiting).count();
        order.push(head);
        nest.push(Nest::Head(Family { kids: kids.len(), asking, folded, hidden: kids.len() - under_it.len(), foldable, key }));
        let last = under_it.len().saturating_sub(1);
        for (place, row) in under_it.into_iter().enumerate() {
            order.push(row);
            nest.push(Nest::Kid { last: place == last });
        }
    }
    group.rows = order;
    group.nest = if nest.iter().all(|nest| *nest == Nest::Alone) { Vec::new() } else { nest };
}
