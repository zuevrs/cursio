//! The rows of the list in motion (`b3341`).
//!
//! A press on a project's heading puts away its quiet tabs (`model::folded`) or lists them all again, and the rows go and come over `FOLD` (200 ms) where they went and came at once. The
//! press itself is the layout's own and is made at once (`Workspace.folded`); what moves is what is drawn: for the time of the move the project is listed whole, and each row that the fold puts
//! away is a box that is cut (or grown) to a share of its height with the row whole inside it, so that the rows under it come up (or go down) with the box, as the picture of a tab that was
//! closed does (`side_leaving`). A second press in the middle of a move turns it round from the share that was drawn, and no row jumps.
//!
//! The funnel turns the list to the other view, and the rows of that view cross-fade in over `SWAP` (`glide::ROW_SWAP`, b4260): the list is drawn from clear to whole by the move's own curve, and not
//! changed at once. It moves no row, so the plate, the scroll and the keys see the list they always saw.
//!
//! Where motion is not wanted (`widgets::moves()`) neither is begun, and the list is what the press made it.

use super::*;
use crate::sidebar::{Row, Section};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long the fold of a heading takes, each way: the table's 200 ms.
pub(super) const FOLD: Duration = crate::design::motion::SLOW;

/// How long the rows of the other view take to come in when the funnel turns the list (the list's own move: `glide::ROW_SWAP`).
pub(super) const SWAP: Duration = super::glide::ROW_SWAP.time;

/// A heading that was pressed: how much of its quiet rows the list shows goes from `from` to nothing (`away`) or to whole, from `since`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct FoldMove {
    pub(super) root: PathBuf,
    pub(super) since: Instant,
    /// How much of the rows was listed when the press was made: 1 for whole, 0 for none, between them where a press turned a move round.
    pub(super) from: f32,
    /// Whether the rows go away (the project is folded now) or come back.
    pub(super) away: bool,
}

impl FoldMove {
    fn done(&self, now: Instant) -> f32 {
        (now.saturating_duration_since(self.since).as_secs_f32() / FOLD.as_secs_f32()).clamp(0.0, 1.0)
    }

    /// How much of its quiet rows the project lists at `now`: from where the press found them to nothing or to whole, quick at first and settling, as what opens and shuts does.
    pub(super) fn share(&self, now: Instant) -> f32 {
        let to = if self.away { 0.0 } else { 1.0 };
        self.from + (to - self.from) * widgets::settle(self.done(now))
    }

    /// Whether the move has come to its end.
    pub(super) fn is_over(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) >= FOLD
    }
}

/// The moves that are on after a press on the heading of `root`, which `was_folded` before it, at `now`: the move of that heading begins from the share that is drawn (a press in the middle
/// of a move turns it round from there), the moves of other headings go on, and the ones that came to their end are let go.
pub(super) fn pressed(moves: &[FoldMove], root: &Path, was_folded: bool, now: Instant) -> Vec<FoldMove> {
    let from = moves.iter().find(|one| one.root == root).map_or(if was_folded { 0.0 } else { 1.0 }, |one| one.share(now));
    let mut kept: Vec<FoldMove> = moves.iter().filter(|one| one.root != root && !one.is_over(now)).cloned().collect();
    kept.push(FoldMove { root: root.to_path_buf(), since: now, from, away: !was_folded });
    kept
}

/// Whether a root of a project is one that a move is on for, and how much of its quiet rows are listed.
fn share_of(moves: &[(&Path, f32)], root: Option<&Path>) -> Option<f32> {
    let root = root?;
    moves.iter().find(|(one, _)| *one == root).map(|(_, share)| *share)
}

impl Workspace {
    /// A heading was pressed: the move of its rows begins, from where they are drawn.
    pub(super) fn begin_fold_move(&mut self, root: &Path, was_folded: bool) {
        if !widgets::moves() {
            return;
        }
        self.sidebar.folds = pressed(&self.sidebar.folds, root, was_folded, widgets::now());
    }

    /// The moves that have come to their end are let go: the frame after is the list that the presses made.
    pub(super) fn forget_fold_moves(&mut self) {
        if !self.sidebar.folds.is_empty() {
            let now = widgets::now();
            self.sidebar.folds.retain(|one| !one.is_over(now));
        }
    }

    /// The sections as the list draws them in this frame, and, for each row that a fold is putting away or bringing back, how much of it is listed now (`FoldMove::share`).
    /// With no move on, and with the heading of this computer folded (it puts away what the headings of the projects would), these are the sections of the list and no share.
    pub(super) fn sidebar_sections_drawn(&self, rows: &[Row], narrowed: bool, cx: &gpui_kit::App) -> (Vec<Section>, usize, HashMap<usize, f32>) {
        let (settled, away) = self.sidebar_sections_counted(rows, narrowed, cx);
        let now = widgets::now();
        let moving: Vec<(&Path, f32)> = self.sidebar.folds.iter().filter(|one| !one.is_over(now)).map(|one| (one.root.as_path(), one.share(now))).collect();
        if moving.is_empty() || self.computer_folded(cx) {
            return (settled, away, HashMap::new());
        }
        let is_moving = |root: &Path| moving.iter().any(|(one, _)| *one == root);
        // The project listed whole, and as the fold leaves it: what is in the first and not in the second is what the move cuts or grows.
        let whole = self.sections_counted_with(rows, narrowed, cx, Some(&|root: &Path| is_moving(root).then_some(false))).0;
        let folded = self.sections_counted_with(rows, narrowed, cx, Some(&|root: &Path| is_moving(root).then_some(true))).0;
        let same_shape = whole.len() == settled.len()
            && whole.iter().zip(&settled).all(|(a, b)| a.groups.len() == b.groups.len())
            && whole.iter().zip(&folded).all(|(a, b)| a.groups.len() == b.groups.len());
        if !same_shape {
            return (settled, away, HashMap::new());
        }
        let mut shares = HashMap::new();
        let mut drawn = whole;
        for ((section, kept), settled) in drawn.iter_mut().zip(&folded).zip(&settled) {
            for ((group, left), end) in section.groups.iter_mut().zip(&kept.groups).zip(&settled.groups) {
                let Some(share) = share_of(&moving, group.project.as_deref()).filter(|_| !group.pinned && group.headed) else {
                    continue;
                };
                for at in &group.rows {
                    if !left.rows.contains(at) {
                        shares.insert(*at, share);
                    }
                }
                // The heading says what the press made it, at once: its chevron and how many it puts away.
                group.folded = end.folded;
                group.hidden = end.hidden;
            }
        }
        (drawn, away, shares)
    }

    /// A row that a fold is putting away or bringing back: the row whole, and the lines of its panes under it, in a box that is `share` of their height, so that the rows under it come up as it is cut and
    /// go down as it grows. It is as clear as it is tall, and a little more.
    pub(super) fn side_folding(row: gpui_kit::AnyElement, lines: Option<gpui_kit::AnyElement>, whole: f32, share: f32) -> gpui_kit::AnyElement {
        div()
            .w_full()
            .flex_none()
            .h(px(whole * share))
            .overflow_hidden()
            .opacity(share * share)
            .child(div().w_full().h(px(whole)).flex_none().flex().flex_col().child(row).children(lines))
            .into_any_element()
    }

    /// The rows of the list, and what lies under them, as one thing that comes in over `SWAP` after the funnel turned the list to the other view, and is the list as it is the rest of the time.
    pub(super) fn side_swapped(&self, list: Vec<gpui_kit::AnyElement>) -> gpui_kit::AnyElement {
        let content = div().w_full().flex_none().flex().flex_col().children(list);
        let serial = self.sidebar.swaps;
        widgets::eased(widgets::moves() && serial > 0, content, ("side-swap", serial), SWAP, |content: gpui_kit::Div, done| {
            if done >= 1.0 { content } else { content.opacity(super::glide::ROW_SWAP.curve.at(done)) }
        })
    }
}
