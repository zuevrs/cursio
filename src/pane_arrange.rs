//! The arithmetic of arranging panes from a command line (`cursio pane split|move|swap|resize`; the window's side is `workspace/arrange.rs`): which way a side divides, whether a pane has the room to be split or to
//! have another put against it, and which divider a resize moves and to where. Pure, so that a test holds each of them with no window, and the window and the tests ask the same functions.
//! The words that the window answers with are `says.rs`.

use crate::layout::{self, Axis, Direction, Node, PaneId, RESIZE_SHARE, Rect};
use crate::wire::Edge;

/// What the window says of what it arranged, in the words that the command line prints (`says.rs`).
pub mod says;

/// The side of a pane that an edge names, as the layout calls it.
pub fn side_of(edge: Edge) -> Direction {
    match edge {
        Edge::Left => Direction::Left,
        Edge::Right => Direction::Right,
        Edge::Up => Direction::Up,
        Edge::Down => Direction::Down,
    }
}

/// The way a split divides when a pane is put against `edge`: side by side for the left and right, one above the other for the top and bottom.
pub fn axis_of(edge: Edge) -> Axis {
    match edge {
        Edge::Left | Edge::Right => Axis::Columns,
        Edge::Up | Edge::Down => Axis::Rows,
    }
}

/// The share of a split that a number of per cent says (5 to 95), as the layout takes it.
pub fn share_of_percent(percent: u32) -> f32 {
    percent as f32 / 100.0
}

/// Whether a pane that fills `rect` has the room to be split along `axis` so that the new pane takes `share` of what the two have between them (the layout's own least for either: `MIN_PANE`, with `gap` between). At a half it is
/// `layout::room_to_split`.
pub fn room_for_split(rect: Rect, axis: Axis, gap: f32, share: f32) -> bool {
    let along = match axis {
        Axis::Columns => rect.w,
        Axis::Rows => rect.h,
    };
    let usable = (along - gap).max(0.0);
    usable * share.min(1.0 - share) >= layout::MIN_PANE
}

/// Whether the pane `target`, in the tab arranged as `root`, has the room for another pane to be put against its `edge`: half of what it has, each half keeping the least.
pub fn room_beside(root: &Node, area: Rect, gap: f32, target: PaneId, edge: Edge) -> bool {
    root.layout(area, gap).rect_of(target).is_some_and(|rect| layout::room_to_split(rect, axis_of(edge), gap))
}

/// The way from the root of a tree to the pane `id`: at each split, false for the first child and true for the second, as a divider's `path` names its split. None where the pane is not in the tree.
pub fn path_to(root: &Node, id: PaneId) -> Option<Vec<bool>> {
    match root {
        Node::Leaf(leaf) => (*leaf == id).then(Vec::new),
        Node::Split { first, second, .. } => {
            if let Some(mut path) = path_to(first, id) {
                path.insert(0, false);
                Some(path)
            } else {
                let mut path = path_to(second, id)?;
                path.insert(0, true);
                Some(path)
            }
        }
    }
}

/// A divider that a resize moves, and where to.
#[derive(Debug, Clone, PartialEq)]
pub struct Resized {
    /// The split whose divider moves (`Node::set_ratio`).
    pub path: Vec<bool>,
    /// The share that the first child of that split gets.
    pub ratio: f32,
    /// The divider is not where it was: it was not already at its limit.
    pub changed: bool,
    /// The divider stands between panes side by side, so that the width of the panes is what it changes (else it is their height).
    pub wide: bool,
}

/// What a resize by steps moves: the divider that the key for `toward` moves for the pane `id` (`layout::resize_divider`, the way `⌃⌘` and an arrow do), `steps` steps of a twentieth of the room of its split, kept so that
/// neither side is under the least. A pane with no neighbour has no divider to move.
pub fn stepped(root: &Node, area: Rect, gap: f32, id: PaneId, toward: Direction, steps: u32) -> Result<Resized, String> {
    let layout = root.layout(area, gap);
    let Some((divider, to_second)) = layout::resize_divider(&layout, id, toward) else {
        return Err(format!("pane {id} has no neighbour, so no divider to move: it is the only pane of its tab"));
    };
    let (middle, room) = match divider.axis {
        Axis::Columns => (divider.rect.x + divider.rect.w / 2.0, divider.parent.w),
        Axis::Rows => (divider.rect.y + divider.rect.h / 2.0, divider.parent.h),
    };
    let step = RESIZE_SHARE * (room - gap).max(1.0) * steps as f32;
    let moved = middle + if to_second { step } else { -step };
    let ratio = layout::ratio_for(divider.parent, divider.axis, gap, moved);
    let before = root.ratio_at(&divider.path).unwrap_or(ratio);
    Ok(Resized { path: divider.path.clone(), ratio, changed: (before - ratio).abs() >= 1e-4, wide: divider.axis == Axis::Columns })
}

/// What a resize to a share moves: the divider of the innermost split above the pane `id` that divides along the width (`wide`) or the height, so that the pane has `percent` per cent of the width or the height of the tab,
/// kept so that neither side is under the least (a share that its split cannot give is the nearest that it can: `share_of` says what the pane has afterwards).
pub fn shared(root: &Node, area: Rect, gap: f32, id: PaneId, wide: bool, percent: u32) -> Result<Resized, String> {
    if !(5..=95).contains(&percent) {
        return Err(format!("{percent} per cent is not a share of a tab: it is from 5 to 95"));
    }
    let axis = if wide { Axis::Columns } else { Axis::Rows };
    let Some(path) = path_to(root, id) else {
        return Err(format!("pane {id} is not one of the panes that share the room of its tab"));
    };
    let layout = root.layout(area, gap);
    let found = (0..path.len())
        .rev()
        .find_map(|depth| layout.dividers.iter().find(|divider| divider.path == path[..depth] && divider.axis == axis).map(|divider| (depth, divider)));
    let Some((depth, divider)) = found else {
        let (side, whole) = if wide { ("beside it", "width") } else { ("above or below it", "height") };
        return Err(format!("pane {id} has no neighbour {side}, so it already has the whole {whole} of its tab"));
    };
    let (total, room) = if wide { (area.w, divider.parent.w) } else { (area.h, divider.parent.h) };
    let usable = (room - gap).max(1.0);
    let wanted = total * share_of_percent(percent) / usable;
    let first = if path[depth] { 1.0 - wanted } else { wanted };
    let least = (layout::MIN_PANE / usable).min(0.5);
    let ratio = first.clamp(least, 1.0 - least);
    let before = root.ratio_at(&divider.path).unwrap_or(ratio);
    Ok(Resized { path: divider.path.clone(), ratio, changed: (before - ratio).abs() >= 1e-4, wide })
}

/// How many per cent of the width (`wide`) or the height of the tab the pane `id` has when the tab is arranged as `root`; none where it is not one of the panes that share the room.
pub fn share_of(root: &Node, area: Rect, gap: f32, id: PaneId, wide: bool) -> Option<u32> {
    let rect = root.layout(area, gap).rect_of(id)?;
    let (own, whole) = if wide { (rect.w, area.w) } else { (rect.h, area.h) };
    (whole > 0.0).then(|| (own / whole * 100.0).round() as u32)
}

#[cfg(test)]
#[path = "pane_arrange_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "pane_arrange_more_tests.rs"]
mod more_tests;
