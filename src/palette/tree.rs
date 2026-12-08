//! The tree that a page of the one search lists: the projects of the window, the tabs in each, and the panes of a tab that has several. It is the one list for the keyboard: typing narrows it, the
//! arrows move over it, Left and Right fold and unfold, and a tree only groups what the words found, and never hides a match.
//!
//! Nothing here draws or knows a window. A page hands over its things in the order it lists them, each with the one it hangs from (`forest` puts them in the order of a tree), says which of them the
//! words found, and `plan` says which rows the list has, how far in each stands and where the lines of the tree run. With nothing typed, a folded thing keeps its children out of the list. With words
//! typed, every thing that was found is there whatever is folded, and what it hangs from is there with it, as a quiet row that only says where it is (Rex Beta's palette plans its trees the same way:
//! the ancestors of a match are shown for the sake of the match). The planner's rows carry what the lines of a row need: for each level above the row whether the line of that level goes on
//! through it, and whether a later row hangs from the same parent, which is what turns its elbow into a branch.

use std::collections::HashSet;

/// One thing of the tree as the planner is given it, in the order of the tree: a thing comes after the one it hangs from, and its things come before the next one of its level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Node {
    /// What names it: folds are kept by it, so that they stand when the rows are made again.
    pub key: String,
    /// The place among the nodes of the one it hangs from; none for what stands at the top.
    pub parent: Option<usize>,
    /// The words that were typed found it. With nothing typed it is not asked.
    pub found: bool,
}

/// What a folded thing does for its row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fold {
    /// Nothing hangs from it that the list has.
    Leaf,
    /// Its things are listed under it.
    Open,
    /// It has things and they are not listed: Right lists them.
    Folded,
}

/// Where a row stands in the tree, and what its lines are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Place {
    /// How many levels in: a project is 0, a tab of it 1, a pane of the tab 2.
    pub depth: usize,
    /// For each level above the row's own but the top one, whether the line of that level goes on through this row: it does while the one that hangs from that level, and holds this row, has a
    /// later sibling. A row at depth 0 or 1 has none; the line of the row's own level is its elbow (`has_next`).
    pub continuing: Vec<bool>,
    /// A later row hangs from the same parent: the line of the row's level goes on past it, which makes the elbow a branch.
    pub has_next: bool,
    pub fold: Fold,
    /// It is listed only because a row under it was found: the words did not find it themselves.
    pub context: bool,
    /// The folds count: nothing is typed. With words typed the list is what they found and what it hangs from, folded or not, and a fold sign turns nothing.
    pub live: bool,
}

/// The row of a node that the list has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Planned {
    /// Its place among the nodes handed to `plan`.
    pub node: usize,
    pub place: Place,
}

/// A row of the list with what the tree says of it: what the palette keeps for the rows of a page that is a tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Treed {
    pub key: String,
    pub place: Place,
}

impl Treed {
    /// A row pinned under the tree: at the top level, with nothing under it, and no fold to turn.
    pub fn pinned() -> Treed {
        Treed { key: "pinned".to_string(), place: Place { depth: 0, continuing: Vec::new(), has_next: false, fold: Fold::Leaf, context: false, live: false } }
    }
}

/// Which things are folded. A thing at `open_to` levels in or deeper begins folded, one above it begins open, and what a person folds or unfolds is kept by the key of the thing: so a page
/// that opens on the projects and the tabs and one that opens on the projects only differ in one number.
#[derive(Clone, Debug, Default)]
pub(super) struct Folds {
    open_to: usize,
    turned: HashSet<String>,
}

impl Folds {
    pub(super) fn new(open_to: usize) -> Folds {
        Folds { open_to, turned: HashSet::new() }
    }

    /// Whether the children of the thing `key`, which stands `depth` levels in, are kept out of the list.
    pub(super) fn is_folded(&self, key: &str, depth: usize) -> bool {
        (depth >= self.open_to) != self.turned.contains(key)
    }

    /// The thing is folded, or not, from now on.
    pub(super) fn set(&mut self, key: &str, depth: usize, folded: bool) {
        if self.is_folded(key, depth) == folded {
            return;
        }
        if !self.turned.remove(key) {
            self.turned.insert(key.to_string());
        }
    }
}

/// Puts what a page lists in the order of a tree. `items` are the page's things in the order it lists them, each with the key of the one it hangs from, when it hangs from one that is among them (what
/// hangs from nothing the page has stands at the top, as a loose tab does). The things at the top stand in the order of the first of their things in `items`, and each one's things in the order they were
/// listed in, so that the tabs of a project are together where its first tab was. The answer is the places of `items` in the order of the tree, and for each the place of its parent in that answer.
pub(super) fn forest(items: &[(String, Option<String>)]) -> Vec<(usize, Option<usize>)> {
    let place_of = |key: &str| items.iter().position(|(own, _)| own == key);
    // Who hangs from whom, by place; a thing that would hang from itself, or from what hangs from it, stands at the top.
    let mut up: Vec<Option<usize>> = items.iter().map(|(_, parent)| parent.as_deref().and_then(place_of)).collect();
    for start in 0..items.len() {
        let (mut at, mut steps) = (start, 0);
        while let Some(next) = up[at] {
            steps += 1;
            if next == start || steps > items.len() {
                up[start] = None;
                break;
            }
            at = next;
        }
    }
    let top_of = |mut at: usize| {
        while let Some(next) = up[at] {
            at = next;
        }
        at
    };
    let mut tops: Vec<usize> = Vec::new();
    let mut under: Vec<Vec<usize>> = vec![Vec::new(); items.len()];
    for (at, parent) in up.iter().enumerate() {
        let top = top_of(at);
        if !tops.contains(&top) {
            tops.push(top);
        }
        if let Some(parent) = *parent {
            under[parent].push(at);
        }
    }
    let mut order: Vec<(usize, Option<usize>)> = Vec::with_capacity(items.len());
    // The depth-first walk keeps its own stack: a deep chain of tabs is no reason for the window's stack to grow.
    let mut stack: Vec<(usize, Option<usize>)> = tops.into_iter().rev().map(|top| (top, None)).collect();
    while let Some((at, parent)) = stack.pop() {
        let here = order.len();
        order.push((at, parent));
        stack.extend(under[at].iter().rev().map(|child| (*child, Some(here))));
    }
    order
}

/// The rows of the tree. With nothing typed (`typing` false) every node is there but those under a folded one; with words typed (`typing`), the nodes that were found and the ones they hang from,
/// whatever is folded. A row says how it stands (`Place`).
pub(super) fn plan(nodes: &[Node], typing: bool, folds: &Folds) -> Vec<Planned> {
    let count = nodes.len();
    let mut depth = vec![0usize; count];
    let mut has_kids = vec![false; count];
    for (at, node) in nodes.iter().enumerate() {
        if let Some(parent) = node.parent.filter(|parent| *parent < at) {
            depth[at] = depth[parent] + 1;
            has_kids[parent] = true;
        }
    }
    let parent_of = |at: usize| nodes[at].parent.filter(|parent| *parent < at);
    // Which nodes are listed, and which of those only for what hangs under them.
    let mut listed = vec![true; count];
    let mut context = vec![false; count];
    if typing {
        let mut under_found = vec![false; count];
        for at in (0..count).rev() {
            listed[at] = nodes[at].found || under_found[at];
            context[at] = listed[at] && !nodes[at].found;
            if let Some(parent) = parent_of(at).filter(|_| listed[at]) {
                under_found[parent] = true;
            }
        }
    } else {
        for at in 0..count {
            listed[at] = parent_of(at).is_none_or(|parent| listed[parent] && !folds.is_folded(&nodes[parent].key, depth[parent]));
        }
    }
    // A node has a later sibling when a node that is listed after it hangs from the same parent (or, at the top, when one is listed after it that hangs from nothing).
    let mut has_next = vec![false; count];
    let mut later_under = vec![false; count];
    let mut later_at_top = false;
    for at in (0..count).rev().filter(|at| listed[*at]) {
        match parent_of(at) {
            Some(parent) => {
                has_next[at] = later_under[parent];
                later_under[parent] = true;
            }
            None => {
                has_next[at] = later_at_top;
                later_at_top = true;
            }
        }
    }
    let mut rows = Vec::new();
    for at in (0..count).filter(|at| listed[*at]) {
        // The line of each level above this row's own, from the top: it goes on through the row while the node that holds the row at the level below has a later sibling.
        let mut line = Vec::new();
        let mut holder = at;
        while let Some(parent) = parent_of(holder) {
            if parent_of(parent).is_some() {
                line.push(has_next[parent]);
            }
            holder = parent;
        }
        line.reverse();
        let listed_kids = (0..count).any(|kid| listed[kid] && parent_of(kid) == Some(at));
        let fold = match (has_kids[at], listed_kids) {
            (false, _) => Fold::Leaf,
            (true, true) => Fold::Open,
            (true, false) if typing => Fold::Leaf,
            (true, false) => Fold::Folded,
        };
        rows.push(Planned { node: at, place: Place { depth: depth[at], continuing: line, has_next: has_next[at], fold, context: context[at], live: !typing } });
    }
    rows
}

/// What Left or Right does to the tree where a row is lit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// The thing of this key is folded.
    Fold(String),
    /// The thing of this key is unfolded.
    Unfold(String),
    /// The light goes to this row.
    Light(usize),
}

/// Left: an open thing folds; anything else goes to the row it hangs from. A thing at the top that is not open has nowhere to go.
pub(super) fn left(rows: &[Treed], at: usize) -> Option<Step> {
    let row = rows.get(at)?;
    if row.place.fold == Fold::Open {
        return Some(Step::Fold(row.key.clone()));
    }
    let depth = row.place.depth.checked_sub(1)?;
    (0..at).rev().find(|before| rows[*before].place.depth == depth).map(Step::Light)
}

/// Right: a folded thing unfolds; an open one goes to its first row under it. A thing with nothing under it has nowhere to go.
pub(super) fn right(rows: &[Treed], at: usize) -> Option<Step> {
    let row = rows.get(at)?;
    match row.place.fold {
        Fold::Folded => Some(Step::Unfold(row.key.clone())),
        Fold::Open => rows.get(at + 1).filter(|next| next.place.depth == row.place.depth + 1).map(|_| Step::Light(at + 1)),
        Fold::Leaf => None,
    }
}
