//! Two panes from different tabs shown side by side in a tab of their own for a while, and the way back. The panes are the same panes (the program in each runs on, the draft in each
//! stays, each is on the screen once and no session is made twice); only the arrangement of the tabs changes, as it does when a pane is moved to another tab. What is kept of each place
//! the panes came from lets the end of the comparison put them back: the tab and its shape, its place in the row, where the pane stood beside its neighbour, and who had the keyboard.
//! What a person did meanwhile is never undone: a pane that was closed or moved elsewhere is not brought back, a tab that was moved in the row stays where it was put, and what was
//! changed in a tab that a pane left is kept when the pane returns to it.
//!
//! Pure arithmetic over the same arrangements as `layout`, so it is tested without a window. The window's side (the command, the page that picks the second tab, what the tab menu and the
//! close of the comparison's tab do) is `workspace/compare.rs`.

use crate::config::FloatState;
use crate::layout::{Axis, Direction, Node, PaneId, keep_zoom};
use crate::named_layouts::{MadeFloat, floats_that_stay, same_shape};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// A tab as the comparison holds it: what the window's tab has.
#[derive(Clone, Debug)]
pub struct Row {
    pub id: u64,
    pub root: Node,
    pub focused: PaneId,
    pub name: Option<String>,
    pub kept_with: Option<PathBuf>,
    pub pinned: bool,
    pub zoomed: Option<PaneId>,
}

/// Where a pane stood before it was brought to the comparison.
#[derive(Clone, Debug)]
pub struct Origin {
    pub pane: PaneId,
    /// The tab it came from, as it stood with the pane in it.
    pub tab: Row,
    /// Its place in the row then.
    pub at: usize,
    /// The tab that stood before it in the row then (its number): where the tab goes if the row was changed since.
    pub after: Option<u64>,
    /// The pane was all its tab had: the tab left the row with it and is made again at the end.
    pub ended: bool,
    /// A pane it stood against, on which side, and the share of their room that it had: where it goes in a tab that changed since.
    pub beside: Option<(PaneId, Direction, f32)>,
}

/// How the floats of a tab stood before the comparison docked them: a pane that floats is in no tree, so the tab had to have it docked for the two panes to be taken out. They float again as they
/// stood when the panes are home.
#[derive(Clone, Debug)]
pub struct Floated {
    /// The tab they floated over, by its number.
    pub tab: u64,
    /// How each stood, by the number of its pane.
    pub frames: Vec<FloatState>,
    /// The pane the tab had zoomed, which docking lets go.
    pub zoomed: Option<PaneId>,
}

/// A comparison that is going on.
#[derive(Clone, Debug)]
pub struct Compare {
    /// The tab that holds the two panes.
    pub tab: u64,
    pub origins: [Origin; 2],
    /// The tab that was in front when it began, by its number: the one that is in front again at the end.
    pub front: u64,
    /// The name that the window gave the comparison's tab, if it did: a tab that stays after the end loses it while it is still this (a name that a person typed over it is theirs).
    pub named: Option<String>,
    /// The floats of the two tabs as they stood before they were docked (the window fills it in, with the tabs that had any).
    pub floated: Vec<Floated>,
}

/// What a row of the page that picks the second tab does (`Choice::Compare`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// Show the pane `first` beside the pane `second`, which stand in tabs of their own.
    Begin { first: PaneId, second: PaneId },
    /// Put the two panes back where they came from.
    End,
}

/// Why a comparison did not begin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// A pane is not in any tab of the row (it is parked, or gone), or is the same pane twice.
    NoPane,
    /// The two panes are in one tab: they are side by side already, or can be put so with the pane's own moves.
    SameTab,
}

/// What the end of a comparison did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Left {
    /// The panes that went back to a tab of theirs that is still in the row.
    pub back: Vec<PaneId>,
    /// The panes that went to a tab that is made again, because the tab they came from is no longer there.
    pub remade: Vec<PaneId>,
    /// The panes that are not in the comparison's tab any more (closed, or moved by hand): nothing is done for them.
    pub left_alone: Vec<PaneId>,
    /// The tab of the comparison stays in the row, because it holds a pane that is not one of the two.
    pub stays: bool,
}

/// The share of the room that the first pane of the comparison's tab has: even.
const SHARE: f32 = 0.5;

fn row_of(rows: &[Row], id: u64) -> Option<usize> {
    rows.iter().position(|row| row.id == id)
}

/// The pane `pane` is a leaf of, with the pane next to it at that split, the side of that pane it stood on, and the share of the two's room that it had.
fn beside_of(root: &Node, pane: PaneId) -> Option<(PaneId, Direction, f32)> {
    let Node::Split { axis, ratio, first, second, .. } = root else {
        return None;
    };
    if matches!(first.as_ref(), Node::Leaf(id) if *id == pane) {
        let side = match axis {
            Axis::Columns => Direction::Left,
            Axis::Rows => Direction::Up,
        };
        return Some((second.leaves()[0], side, *ratio));
    }
    if matches!(second.as_ref(), Node::Leaf(id) if *id == pane) {
        let side = match axis {
            Axis::Columns => Direction::Right,
            Axis::Rows => Direction::Down,
        };
        let last = *first.leaves().last().expect("a tree has a leaf");
        return Some((last, side, 1.0 - *ratio));
    }
    beside_of(first, pane).or_else(|| beside_of(second, pane))
}

fn origin_of(rows: &[Row], ix: usize, pane: PaneId) -> Origin {
    let tab = rows[ix].clone();
    Origin { pane, at: ix, after: ix.checked_sub(1).map(|before| rows[before].id), ended: tab.root.leaves().len() == 1, beside: beside_of(&tab.root, pane), tab }
}

/// How many tabs at the start of the row are pinned: a tab that is not pinned stands after them, and a pinned one among them.
fn pinned_count(rows: &[Row]) -> usize {
    rows.iter().take_while(|row| row.pinned).count()
}

/// The pane that has the keyboard in a tab after `gone` left it: the one after it where it stood, else the one before it, else the first the tab has.
fn focus_near(order: &[PaneId], gone: PaneId, root: &Node) -> PaneId {
    let at = order.iter().position(|pane| *pane == gone).unwrap_or(0);
    order.iter().skip(at + 1).chain(order.iter().take(at).rev()).copied().find(|pane| root.contains(*pane)).unwrap_or_else(|| root.leaves()[0])
}

/// Brings the panes `a` and `b`, which are in two different tabs of `rows`, into a new tab beside each other: `a` first, with the keyboard. A tab that a pane was all of leaves the row, and
/// the others keep their other panes, closing ranks. The new tab stands after the tab that `a` came from (and not among the pinned), and is the one in front. `next_id` is the number of the
/// next tab to be made, and is moved on by one.
pub fn begin(rows: &mut Vec<Row>, active: &mut usize, next_id: &mut u64, a: PaneId, b: PaneId) -> Result<Compare, Refused> {
    if a == b {
        return Err(Refused::NoPane);
    }
    let (Some(from_a), Some(from_b)) = (rows.iter().position(|row| row.root.contains(a)), rows.iter().position(|row| row.root.contains(b))) else {
        return Err(Refused::NoPane);
    };
    if from_a == from_b {
        return Err(Refused::SameTab);
    }
    let front = rows.get(*active).map_or(rows[from_a].id, |row| row.id);
    let origins = [origin_of(rows, from_a, a), origin_of(rows, from_b, b)];
    for origin in &origins {
        let ix = row_of(rows, origin.tab.id).expect("the tab is still in the row");
        if origin.ended {
            rows.remove(ix);
            continue;
        }
        let row = &mut rows[ix];
        let order = row.root.leaves();
        row.root = row.root.clone().remove(origin.pane).expect("a tab with another pane keeps a tree");
        row.zoomed = keep_zoom(row.zoomed, &row.root);
        if row.focused == origin.pane {
            row.focused = focus_near(&order, origin.pane, &row.root);
        }
    }
    let id = *next_id;
    *next_id += 1;
    let root = Node::Split { axis: Axis::Columns, ratio: SHARE, placed: true, first: Box::new(Node::Leaf(a)), second: Box::new(Node::Leaf(b)) };
    // A tab that `a` was all of is gone, and its place is where it stood once the tabs that left the row before it have closed ranks (the other pane's tab, when that was before it and left too).
    let stood = origins[0].at.saturating_sub(origins.iter().filter(|other| other.ended && other.at < origins[0].at).count());
    let after_a = row_of(rows, origins[0].tab.id).map_or_else(|| stood.min(rows.len()), |ix| ix + 1);
    let at = after_a.max(pinned_count(rows)).min(rows.len());
    rows.insert(at, Row { id, root, focused: a, name: None, kept_with: None, pinned: false, zoomed: None });
    *active = at;
    Ok(Compare { tab: id, origins, front, named: None, floated: Vec::new() })
}

/// Keep the original splits around the returning pane when the only other change was that neighbours left.
/// A different split, a new pane or a divider moved by hand still takes precedence.
fn home_shape(origin: &Origin, current: &Node) -> Option<Node> {
    let mut home = origin.tab.root.clone();
    let remaining: BTreeSet<_> = current.leaves().into_iter().collect();
    for pane in home.leaves() {
        if pane != origin.pane && !remaining.contains(&pane) {
            home = home.remove(pane)?;
        }
    }
    let without = home.clone().remove(origin.pane)?;
    same_shape(&without, current).then_some(home)
}

/// Puts the panes of the comparison back and ends it. A pane that is in the comparison's tab goes back to the tab it came from: the same shape when that tab is as it was left, else beside the pane it stood
/// against (or the first it has); a tab that is not in the row any more is made again with the pane in it, after the tab that stood before it, else at its old place. A pane that is no longer in the
/// comparison's tab was closed or moved by hand, and is left where it is. The comparison's tab goes unless something else is in it. The tab that was in front when it began is in front again.
pub fn end(rows: &mut Vec<Row>, active: &mut usize, next_id: &mut u64, compare: &Compare) -> Left {
    let mut left = Left::default();
    let Some(here) = row_of(rows, compare.tab) else {
        left.left_alone = compare.origins.iter().map(|origin| origin.pane).collect();
        return left;
    };
    // The panes that are still in the comparison's tab, in the order their tabs stood in, so that a tab that is made again finds the one that stood before it.
    let mut present: Vec<&Origin> = compare.origins.iter().filter(|origin| rows[here].root.contains(origin.pane)).collect();
    present.sort_by_key(|origin| origin.at);
    left.left_alone = compare.origins.iter().filter(|origin| !present.iter().any(|kept| kept.pane == origin.pane)).map(|origin| origin.pane).collect();
    let mut rest = Some(rows[here].root.clone());
    for origin in &present {
        rest = rest.and_then(|tree| tree.remove(origin.pane));
    }
    match rest {
        Some(rest) => {
            let row = &mut rows[here];
            let order = row.root.leaves();
            let was = row.focused;
            row.root = rest;
            row.zoomed = keep_zoom(row.zoomed, &row.root);
            if !row.root.contains(was) {
                row.focused = focus_near(&order, was, &row.root);
            }
            // What is left in the tab is the person's own: the tab is theirs now, with no name that says it is a comparison (unless the person gave it one).
            if row.name.is_some() && row.name == compare.named {
                row.name = None;
            }
            left.stays = true;
        }
        None => {
            rows.remove(here);
        }
    }
    for origin in present {
        match row_of(rows, origin.tab.id) {
            Some(ix) => {
                let row = &mut rows[ix];
                if let Some(home) = home_shape(origin, &row.root) {
                    let unchanged = same_shape(&home, &origin.tab.root);
                    row.root = home;
                    if unchanged || origin.tab.focused == origin.pane {
                        row.focused = origin.tab.focused;
                    }
                    if unchanged {
                        row.zoomed = keep_zoom(origin.tab.zoomed, &row.root);
                    }
                } else {
                    let (target, side, share) = origin
                        .beside
                        .filter(|(target, _, _)| row.root.contains(*target))
                        .unwrap_or_else(|| (row.root.leaves()[0], Direction::Right, SHARE));
                    row.root = row.root.clone().insert_leaf(target, origin.pane, side, share);
                    if origin.tab.focused == origin.pane {
                        row.focused = origin.pane;
                    }
                }
                left.back.push(origin.pane);
            }
            None => {
                // The tab it came from is not in the row: it ended with the pane, or was closed meanwhile. It is made again, with the pane alone in it.
                let mut again = origin.tab.clone();
                again.root = Node::Leaf(origin.pane);
                again.focused = origin.pane;
                again.zoomed = None;
                if row_of(rows, again.id).is_some() {
                    again.id = *next_id;
                    *next_id += 1;
                }
                let pinned = pinned_count(rows);
                let at = origin.after.and_then(|id| row_of(rows, id)).map_or(origin.at, |ix| ix + 1).min(rows.len());
                // A tab that was pinned stands among the pinned ones, and one that was not, after them.
                let at = if again.pinned { at.min(pinned) } else { at.max(pinned) };
                rows.insert(at.min(rows.len()), again);
                left.remade.push(origin.pane);
            }
        }
    }
    let front = row_of(rows, compare.front).or_else(|| row_of(rows, compare.origins[0].tab.id)).or_else(|| row_of(rows, compare.tab));
    *active = front.unwrap_or_else(|| (*active).min(rows.len().saturating_sub(1)));
    left
}

/// The panes that floated over the tabs before the comparison docked them float again, as they stood, over the tab that has them now: each leaves its tab's arrangement for the float it was, while the tab
/// keeps a pane in it and no more floats than the window allows. A pane that is not in that tab any more (closed, or moved by hand) stays where it is, and what a hand did meanwhile (the zoom, the keyboard)
/// is not undone. Call it once `end` has put the panes home; the floats come back by the tab they float over.
pub fn float_again(rows: &mut [Row], compare: &Compare) -> Vec<(u64, MadeFloat)> {
    let mut floating = Vec::new();
    for was in &compare.floated {
        let Some(row) = rows.iter_mut().find(|row| row.id == was.tab) else {
            continue;
        };
        let mut again = floats_that_stay(&mut row.root, &was.frames, &BTreeSet::new());
        if again.is_empty() {
            continue;
        }
        if row.zoomed.is_none() {
            row.zoomed = keep_zoom(was.zoomed, &row.root);
        }
        if !row.root.contains(row.focused) && !again.iter().any(|float| float.pane == row.focused) {
            row.focused = row.root.leaves()[0];
        }
        // The keyboard is never in a pane that is put away.
        again.iter_mut().filter(|float| float.pane == row.focused).for_each(|float| float.frame.minimized = false);
        floating.extend(again.into_iter().map(|float| (row.id, float)));
    }
    floating
}

#[cfg(test)]
mod tests;
