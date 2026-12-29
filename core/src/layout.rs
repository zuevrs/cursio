//! How the panes of a tab are arranged: a binary tree of splits, turned into
//! rectangles. Pure arithmetic, so it can be tested without a window.

use crate::config::{AxisState, NodeState};

pub type PaneId = u32;

/// Which way a split divides its space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Side by side.
    Columns,
    /// One above the other.
    Rows,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Rect { x, y, w, h }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Debug)]
pub enum Node {
    Leaf(PaneId),
    Split {
        axis: Axis,
        /// The share of the space the first child gets.
        ratio: f32,
        /// A hand put the divider where it is (`set_ratio`: a drag, or the keys that move a divider), and an even-out that follows a pane opening or closing
        /// leaves it there (`balance_unplaced`). A double click on the divider (`reset_ratio`) and Equalize panes (`balance`) take the mark away. It is the
        /// split's own: it goes with the split through a close, a swap and a split of a pane beside it, and a new split has none. It is not saved with the layout.
        placed: bool,
        first: Box<Node>,
        second: Box<Node>,
    },
}

/// A strip between two panes that can be dragged.
#[derive(Clone, Debug)]
pub struct Divider {
    /// Which child to take at each split, from the root down, to find the
    /// split this divider belongs to.
    pub path: Vec<bool>,
    pub axis: Axis,
    pub rect: Rect,
    /// The area the whole split occupies; a drag measures against it.
    pub parent: Rect,
}

/// A point where a divider between columns and a divider between rows meet: one ends against the other (a T), or they cross. Taking the point moves
/// every divider that meets there at once.
#[derive(Clone, Debug)]
pub struct Junction {
    /// The middle of the crossing of the gaps: the first divider's middle across it, the second's along it.
    pub at: (f32, f32),
    /// The dividers that meet there, as places in `Layout::dividers`: at least one between columns and one between rows. Where several meet at one point
    /// (the middle of four panes laid out as a grid) all of them are here.
    pub dividers: Vec<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub panes: Vec<(PaneId, Rect)>,
    pub dividers: Vec<Divider>,
    /// The points where dividers of the two ways meet, found from `dividers` (`junctions_of`).
    pub junctions: Vec<Junction>,
}

impl Layout {
    pub fn rect_of(&self, id: PaneId) -> Option<Rect> {
        self.panes
            .iter()
            .find(|(pane, _)| *pane == id)
            .map(|(_, rect)| *rect)
    }
}

/// The smallest a pane may be made by dragging a divider.
pub const MIN_PANE: f32 = 140.0;

impl Node {
    pub fn leaves(&self) -> Vec<PaneId> {
        let mut out = Vec::new();
        self.collect(&mut out);
        out
    }

    fn collect(&self, out: &mut Vec<PaneId>) {
        match self {
            Node::Leaf(id) => out.push(*id),
            Node::Split { first, second, .. } => {
                first.collect(out);
                second.collect(out);
            }
        }
    }

    /// What is saved of this arrangement: the shape, and where each pane was.
    pub fn to_state(&self, cwd_of: &dyn Fn(PaneId) -> Option<String>) -> NodeState {
        match self {
            Node::Leaf(id) => NodeState::Leaf {
                pane: *id,
                cwd: cwd_of(*id),
            },
            Node::Split {
                axis,
                ratio,
                first,
                second,
                ..
            } => NodeState::Split {
                axis: match axis {
                    Axis::Columns => AxisState::Columns,
                    Axis::Rows => AxisState::Rows,
                },
                ratio: *ratio,
                first: Box::new(first.to_state(cwd_of)),
                second: Box::new(second.to_state(cwd_of)),
            },
        }
    }

    /// Builds the arrangement back. `resolve` turns each saved pane into a
    /// pane that exists now, or into nothing when it is gone; the space of a
    /// pane that is gone goes to its neighbour.
    pub fn from_state(
        state: &NodeState,
        resolve: &mut dyn FnMut(PaneId, Option<&str>) -> Option<PaneId>,
    ) -> Option<Node> {
        match state {
            NodeState::Leaf { pane, cwd } => resolve(*pane, cwd.as_deref()).map(Node::Leaf),
            NodeState::Split {
                axis,
                ratio,
                first,
                second,
            } => {
                let first = Node::from_state(first, resolve);
                let second = Node::from_state(second, resolve);
                match (first, second) {
                    (Some(first), Some(second)) => Some(Node::Split {
                        axis: match axis {
                            AxisState::Columns => Axis::Columns,
                            AxisState::Rows => Axis::Rows,
                        },
                        ratio: ratio.clamp(0.05, 0.95),
                        // The marks are not in the saved file: the first pane that opens after a start evens every divider, as it always did.
                        placed: false,
                        first: Box::new(first),
                        second: Box::new(second),
                    }),
                    (Some(only), None) | (None, Some(only)) => Some(only),
                    (None, None) => None,
                }
            }
        }
    }

    pub fn contains(&self, id: PaneId) -> bool {
        match self {
            Node::Leaf(leaf) => *leaf == id,
            Node::Split { first, second, .. } => first.contains(id) || second.contains(id),
        }
    }

    /// Splits the pane `target`, putting `new` after it. Returns whether the
    /// target was found.
    pub fn split(&mut self, target: PaneId, new: PaneId, axis: Axis) -> bool {
        match self {
            Node::Leaf(id) if *id == target => {
                *self = Node::Split {
                    axis,
                    ratio: 0.5,
                    placed: false,
                    first: Box::new(Node::Leaf(target)),
                    second: Box::new(Node::Leaf(new)),
                };
                true
            }
            Node::Leaf(_) => false,
            Node::Split { first, second, .. } => {
                first.split(target, new, axis) || second.split(target, new, axis)
            }
        }
    }

    /// Puts the pane `new` in the place of the pane `old`, where it is: the same space, with the same neighbours.
    /// Returns whether `old` was found.
    pub fn replace(&mut self, old: PaneId, new: PaneId) -> bool {
        match self {
            Node::Leaf(id) if *id == old => {
                *id = new;
                true
            }
            Node::Leaf(_) => false,
            Node::Split { first, second, .. } => first.replace(old, new) || second.replace(old, new),
        }
    }

    /// The tree without `target`; its sibling takes the space. `None` when
    /// `target` was the only pane.
    pub fn remove(self, target: PaneId) -> Option<Node> {
        match self {
            Node::Leaf(id) if id == target => None,
            Node::Leaf(id) => Some(Node::Leaf(id)),
            Node::Split {
                axis,
                ratio,
                placed,
                first,
                second,
            } => match (first.remove(target), second.remove(target)) {
                (Some(first), Some(second)) => Some(Node::Split {
                    axis,
                    ratio,
                    placed,
                    first: Box::new(first),
                    second: Box::new(second),
                }),
                (Some(only), None) | (None, Some(only)) => Some(only),
                (None, None) => None,
            },
        }
    }

    /// Lays the tree out inside `area`, leaving `gap` between neighbours.
    pub fn layout(&self, area: Rect, gap: f32) -> Layout {
        let mut layout = Layout::default();
        self.place(area, gap, &mut Vec::new(), &mut layout);
        layout.junctions = junctions_of(&layout.dividers);
        layout
    }

    fn place(&self, area: Rect, gap: f32, path: &mut Vec<bool>, out: &mut Layout) {
        match self {
            Node::Leaf(id) => out.panes.push((*id, area)),
            Node::Split {
                axis,
                ratio,
                first,
                second,
                ..
            } => {
                let (a, bar, b) = divide(area, *axis, *ratio, gap);
                out.dividers.push(Divider {
                    path: path.clone(),
                    axis: *axis,
                    rect: bar,
                    parent: area,
                });
                path.push(false);
                first.place(a, gap, path, out);
                path.pop();
                path.push(true);
                second.place(b, gap, path, out);
                path.pop();
            }
        }
    }

    /// Moves the divider of the split at `path` so that the first child gets
    /// `ratio` of the space. It is a hand that does this (a drag, the keys that move a divider), so the split is marked as placed (`balance_unplaced` leaves it).
    pub fn set_ratio(&mut self, path: &[bool], ratio: f32) {
        match (self, path.split_first()) {
            (Node::Split { ratio: own, placed, .. }, None) => {
                *own = ratio;
                *placed = true;
            }
            (Node::Split { first, second, .. }, Some((&second_child, rest))) => {
                if second_child {
                    second.set_ratio(rest, ratio);
                } else {
                    first.set_ratio(rest, ratio);
                }
            }
            (Node::Leaf(_), _) => {}
        }
    }

    /// Resets the divider of the split at `path` to an even `0.5` (`50/50`) share,
    /// leaving other splits in the tree untouched. The split is no longer placed: the next even-out may take it where the panes' count says.
    /// Returns `true` if a split was found at `path`.
    pub fn reset_ratio(&mut self, path: &[bool]) -> bool {
        match (self, path.split_first()) {
            (Node::Split { ratio, placed, .. }, None) => {
                *ratio = 0.5;
                *placed = false;
                true
            }
            (Node::Split { first, second, .. }, Some((&second_child, rest))) => {
                if second_child {
                    second.reset_ratio(rest)
                } else {
                    first.reset_ratio(rest)
                }
            }
            (Node::Leaf(_), _) => false,
        }
    }

    /// Reads the current ratio of the split at `path`, if a split exists there.
    pub fn ratio_at(&self, path: &[bool]) -> Option<f32> {
        match (self, path.split_first()) {
            (Node::Split { ratio, .. }, None) => Some(*ratio),
            (Node::Split { first, second, .. }, Some((&second_child, rest))) => {
                if second_child {
                    second.ratio_at(rest)
                } else {
                    first.ratio_at(rest)
                }
            }
            (Node::Leaf(_), _) => None,
        }
    }

    /// Gives every pane the same room along each way it is split: a row of three is a third each, where every split at a half (what a split gives) leaves a half and
    /// two quarters. A split takes a share of its two sides that is as many panes as each side lays out along the split's own axis (a side that is split across it
    /// counts for the larger of its two), so panes of one row are even whatever the tree that holds them. What the window does for Equalize panes (Rex Beta shares
    /// a split by the count of panes too). Every divider is taken, the ones that a hand placed too, and none is placed after it: Equalize panes is that
    /// (`balance_unplaced` is what `autobalance_panes` does when a pane opens or closes).
    pub fn balance(&mut self) {
        if let Node::Split { axis, ratio, placed, first, second } = self {
            first.balance();
            second.balance();
            let (a, b) = (first.span(*axis), second.span(*axis));
            *ratio = a as f32 / (a + b) as f32;
            *placed = false;
        }
    }

    /// `balance` for a pane that opened or closed (`autobalance_panes`): a divider that a hand placed (`set_ratio`) keeps its share, and the splits
    /// below and above it are given theirs as before, so the panes on either side of it are still even among themselves.
    pub fn balance_unplaced(&mut self) {
        if let Node::Split { axis, ratio, placed, first, second } = self {
            first.balance_unplaced();
            second.balance_unplaced();
            if !*placed {
                let (a, b) = (first.span(*axis), second.span(*axis));
                *ratio = a as f32 / (a + b) as f32;
            }
        }
    }

    /// How many panes this side lays out along `axis`: one for a pane, the sum of its two sides where it is split along `axis`, the larger of them where
    /// it is split across.
    fn span(&self, axis: Axis) -> usize {
        match self {
            Node::Leaf(_) => 1,
            Node::Split { axis: along, first, second, .. } => {
                let (a, b) = (first.span(axis), second.span(axis));
                if *along == axis { a + b } else { a.max(b) }
            }
        }
    }
}

fn divide(area: Rect, axis: Axis, ratio: f32, gap: f32) -> (Rect, Rect, Rect) {
    match axis {
        Axis::Columns => {
            let usable = (area.w - gap).max(0.0);
            let first = (usable * ratio).round();
            (
                Rect::new(area.x, area.y, first, area.h),
                Rect::new(area.x + first, area.y, gap, area.h),
                Rect::new(area.x + first + gap, area.y, usable - first, area.h),
            )
        }
        Axis::Rows => {
            let usable = (area.h - gap).max(0.0);
            let first = (usable * ratio).round();
            (
                Rect::new(area.x, area.y, area.w, first),
                Rect::new(area.x, area.y + first, area.w, gap),
                Rect::new(area.x, area.y + first + gap, area.w, usable - first),
            )
        }
    }
}

/// The ratio a divider should take when the pointer is at `position` (a
/// window coordinate along the split's axis), kept so that neither side gets
/// smaller than `MIN_PANE`.
pub fn ratio_for(parent: Rect, axis: Axis, gap: f32, position: f32) -> f32 {
    let (start, total) = match axis {
        Axis::Columns => (parent.x, parent.w),
        Axis::Rows => (parent.y, parent.h),
    };
    let usable = (total - gap).max(1.0);
    let wanted = (position - start - gap / 2.0) / usable;
    let min = (MIN_PANE / usable).min(0.5);
    wanted.clamp(min, 1.0 - min)
}

/// Whether a pane that fills `rect` has the room to be split along `axis`: each of the two panes that a split makes keeps `MIN_PANE` along it, with `gap` between them. It is the same least
/// that `ratio_for` leaves a pane when a divider is dragged, so that a split does not make a pane that a divider could not have left (b4533).
pub fn room_to_split(rect: Rect, axis: Axis, gap: f32) -> bool {
    let along = match axis {
        Axis::Columns => rect.w,
        Axis::Rows => rect.h,
    };
    along >= 2.0 * MIN_PANE + gap
}

/// The pane next to `from` in `direction`, judged by where the panes are.
pub fn neighbour(layout: &Layout, from: PaneId, direction: Direction) -> Option<PaneId> {
    let origin = layout.rect_of(from)?;
    let (cx, cy) = origin.center();
    let mut best: Option<(f32, PaneId)> = None;
    for (id, rect) in &layout.panes {
        if *id == from {
            continue;
        }
        let (along, overlap) = match direction {
            Direction::Left => (origin.x - rect.right(), overlap(origin.y, origin.bottom(), rect.y, rect.bottom())),
            Direction::Right => (rect.x - origin.right(), overlap(origin.y, origin.bottom(), rect.y, rect.bottom())),
            Direction::Up => (origin.y - rect.bottom(), overlap(origin.x, origin.right(), rect.x, rect.right())),
            Direction::Down => (rect.y - origin.bottom(), overlap(origin.x, origin.right(), rect.x, rect.right())),
        };
        // Must lie on the right side (allowing for the gap) and share some
        // of the edge.
        if along < -0.5 || overlap <= 0.0 {
            continue;
        }
        let (rx, ry) = rect.center();
        let across = match direction {
            Direction::Left | Direction::Right => (ry - cy).abs(),
            Direction::Up | Direction::Down => (rx - cx).abs(),
        };
        let score = along.max(0.0) * 4.0 + across;
        if best.is_none_or(|(best_score, _)| score < best_score) {
            best = Some((score, *id));
        }
    }
    best.map(|(_, id)| id)
}

fn overlap(a0: f32, a1: f32, b0: f32, b1: f32) -> f32 {
    a1.min(b1) - a0.max(b0)
}

// ---- where dividers meet ------------------------------------------------------------------------------------------

/// The points where a divider between columns and a divider between rows meet. Their gaps are strips, and two strips meet where they touch or cross: a divider
/// that ends against another is a T, two that run through each other are a cross. A point is the middle of the crossing of the two gaps, and the dividers that
/// meet at the same point (to the half of a point the layout rounds to: the dividers inside the two halves of a grid, lined up) are ONE junction with all of them.
/// Two dividers of the same way never meet.
fn junctions_of(dividers: &[Divider]) -> Vec<Junction> {
    let mut found: Vec<Junction> = Vec::new();
    for (across, columns) in dividers.iter().enumerate().filter(|(_, divider)| divider.axis == Axis::Columns) {
        for (along, rows) in dividers.iter().enumerate().filter(|(_, divider)| divider.axis == Axis::Rows) {
            if !strips_meet(columns.rect, rows.rect) {
                continue;
            }
            let at = (columns.rect.center().0, rows.rect.center().1);
            match found.iter_mut().find(|junction| same_line(junction.at.0, at.0) && same_line(junction.at.1, at.1)) {
                Some(junction) => {
                    for member in [across, along] {
                        if !junction.dividers.contains(&member) {
                            junction.dividers.push(member);
                        }
                    }
                }
                None => found.push(Junction { at, dividers: vec![across, along] }),
            }
        }
    }
    found
}

/// Whether two strips touch or cross, to the half of a point that the layout's own rounding allows.
fn strips_meet(a: Rect, b: Rect) -> bool {
    a.x <= b.right() + 0.5 && b.x <= a.right() + 0.5 && a.y <= b.bottom() + 0.5 && b.y <= a.bottom() + 0.5
}

// ---- a divider moved by a key -------------------------------------------------------------------------------------

/// How far one press of the key that moves a divider moves it, as a share of the room the split divides (`⌃⌘` and an arrow): a twentieth, as Rex Beta
/// moves a divider five per cent of its split a press. It was a fixed 24 points, which is a twentieth of a split 480 points wide and a sliver of a wide one.
pub const RESIZE_SHARE: f32 = 0.05;

/// Whether two edges are the same line, to the half of a point that the layout's own rounding allows.
fn same_line(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

/// The divider that lies along the edge of the pane `id` that faces `toward`, if the pane has a neighbour that way: it lies in the gap that
/// the pane's edge and its neighbours' edge leave between them, and shares some of the length of that edge.
pub fn divider_beside(layout: &Layout, id: PaneId, toward: Direction) -> Option<&Divider> {
    let pane = layout.rect_of(id)?;
    layout.dividers.iter().find(|divider| {
        let rect = divider.rect;
        match toward {
            Direction::Right => divider.axis == Axis::Columns && same_line(rect.x, pane.right()) && overlap(pane.y, pane.bottom(), rect.y, rect.bottom()) > 0.0,
            Direction::Left => divider.axis == Axis::Columns && same_line(rect.right(), pane.x) && overlap(pane.y, pane.bottom(), rect.y, rect.bottom()) > 0.0,
            Direction::Down => divider.axis == Axis::Rows && same_line(rect.y, pane.bottom()) && overlap(pane.x, pane.right(), rect.x, rect.right()) > 0.0,
            Direction::Up => divider.axis == Axis::Rows && same_line(rect.bottom(), pane.y) && overlap(pane.x, pane.right(), rect.x, rect.right()) > 0.0,
        }
    })
}

/// The divider that the key for `toward` moves for the pane `id`, and whether it moves toward the SECOND child of its split (to the right
/// or down) and not the first. The divider moves the way of the arrow: the one along the edge that faces that way when the pane has a
/// neighbour there, else the one along the opposite edge (a pane at the window's edge has no divider that way, so the arrow pushes the
/// divider on its other side, and the pane gets smaller, as tmux's `resize-pane` does).
pub fn resize_divider(layout: &Layout, id: PaneId, toward: Direction) -> Option<(&Divider, bool)> {
    let opposite = match toward {
        Direction::Left => Direction::Right,
        Direction::Right => Direction::Left,
        Direction::Up => Direction::Down,
        Direction::Down => Direction::Up,
    };
    let divider = divider_beside(layout, id, toward).or_else(|| divider_beside(layout, id, opposite))?;
    Some((divider, matches!(toward, Direction::Right | Direction::Down)))
}

// ---- one pane zoomed, and a pane moved --------------------------------------------------------------------------

/// The edge of a pane that something is put against.
pub type Side = Direction;

/// Where a pane that is moved goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Against one side of another pane, which gives it half of its room.
    Beside(PaneId, Side),
    /// Into a tab of its own.
    Alone,
    /// In the place of another pane, which takes the place of this one: the two change places, each with the room and the neighbours of the
    /// other, and no ratio moves.
    Swap(PaneId),
}

/// Why a pane was not moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The pane, or the one it was to go beside, is not in the arrangement it was said to be in.
    Missing,
    /// There is nothing to do: it was to go beside itself, or to a tab of its own from a tab where it is alone.
    Nothing,
    /// It is the only pane of its tab, which would end with it; a move that says it may (`ends_tab`) goes through.
    EndsTab,
}

/// The two arrangements after a pane moved from the first to the second.
#[derive(Clone, Debug)]
pub struct Moved {
    /// What is left of the tab it came from; none when it was the only pane there, and the tab ends.
    pub from: Option<Node>,
    /// The arrangement it is in now (for `Place::Alone`, the tab it makes).
    pub to: Node,
}

impl Node {
    /// Whether `id` can be zoomed: it is one of several panes (a lone pane already has the whole tab).
    pub fn zoomable(&self, id: PaneId) -> bool {
        self.contains(id) && self.leaves().len() > 1
    }

    /// `layout`, with the pane `zoomed` taking all of `area` when it can be zoomed: the others have no rectangle and the
    /// dividers are gone, while the tree is not touched, so that every pane has its room again when it is unzoomed.
    pub fn layout_zoomed(&self, area: Rect, gap: f32, zoomed: Option<PaneId>) -> Layout {
        match zoomed.filter(|id| self.zoomable(*id)) {
            Some(id) => Layout { panes: vec![(id, area)], dividers: Vec::new(), junctions: Vec::new() },
            None => self.layout(area, gap),
        }
    }

    /// The tree with the pane `new` against the `side` of the pane `target`, taking `share` of the room that the two have
    /// between them; no other pane changes. A tree without `target` comes back as it was.
    pub fn insert_leaf(self, target: PaneId, new: PaneId, side: Side, share: f32) -> Node {
        match self {
            Node::Leaf(id) if id == target => {
                let share = share.clamp(0.05, 0.95);
                let (axis, new_first) = match side {
                    Direction::Left => (Axis::Columns, true),
                    Direction::Right => (Axis::Columns, false),
                    Direction::Up => (Axis::Rows, true),
                    Direction::Down => (Axis::Rows, false),
                };
                let (new, old) = (Box::new(Node::Leaf(new)), Box::new(Node::Leaf(id)));
                if new_first {
                    Node::Split { axis, ratio: share, placed: false, first: new, second: old }
                } else {
                    Node::Split { axis, ratio: 1.0 - share, placed: false, first: old, second: new }
                }
            }
            Node::Leaf(id) => Node::Leaf(id),
            Node::Split { axis, ratio, placed, first, second } if first.contains(target) => {
                Node::Split { axis, ratio, placed, first: Box::new(first.insert_leaf(target, new, side, share)), second }
            }
            Node::Split { axis, ratio, placed, first, second } => {
                Node::Split { axis, ratio, placed, first, second: Box::new(second.insert_leaf(target, new, side, share)) }
            }
        }
    }
}

impl Node {
    /// The tree with the panes `a` and `b` in each other's places: each has the room and the neighbours that the other had, and no ratio
    /// moves. A tree that lacks one of them (or is told the same pane twice) comes back as it was.
    pub fn swapped(&self, a: PaneId, b: PaneId) -> Node {
        fn trade(node: &Node, a: PaneId, b: PaneId) -> Node {
            match node {
                Node::Leaf(id) if *id == a => Node::Leaf(b),
                Node::Leaf(id) if *id == b => Node::Leaf(a),
                Node::Leaf(id) => Node::Leaf(*id),
                Node::Split { axis, ratio, placed, first, second } => {
                    Node::Split { axis: *axis, ratio: *ratio, placed: *placed, first: Box::new(trade(first, a, b)), second: Box::new(trade(second, a, b)) }
                }
            }
        }
        if a == b || !self.contains(a) || !self.contains(b) {
            return self.clone();
        }
        trade(self, a, b)
    }
}

/// The pane a tab keeps zoomed after its arrangement changed (a pane closed, one moved away): it stays while it is one of
/// several panes, and is let go of when it is gone or is the last.
pub fn keep_zoom(zoomed: Option<PaneId>, root: &Node) -> Option<PaneId> {
    zoomed.filter(|id| root.zoomable(*id))
}

/// Moves the pane `id` out of the tab arranged as `from`, to `place`: beside a pane of the tab arranged as `to`, or into a tab of
/// its own. Only the arrangements change (the pane's program is the window's business and does not restart), so its id stays.
/// When it is the only pane of its tab the tab ends with it, which is refused unless `ends_tab` says that was asked for.
/// A move within one tab is `rearrange`.
pub fn move_pane(from: &Node, to: Option<&Node>, id: PaneId, place: Place, ends_tab: bool) -> Result<Moved, Refused> {
    if !from.contains(id) {
        return Err(Refused::Missing);
    }
    let only = from.leaves().len() == 1;
    match place {
        Place::Alone if only => Err(Refused::Nothing),
        Place::Alone => Ok(Moved { from: from.clone().remove(id), to: Node::Leaf(id) }),
        Place::Beside(target, _) if target == id => Err(Refused::Nothing),
        Place::Swap(target) if target == id => Err(Refused::Nothing),
        // Both in one tab: the two change places in it. No tab ends and none is made, so `ends_tab` has nothing to say.
        Place::Swap(target) if from.contains(target) => {
            let both = from.swapped(id, target);
            Ok(Moved { from: Some(both.clone()), to: both })
        }
        // In two tabs: each keeps its shape and has the other's pane in the place of its own.
        Place::Swap(target) => {
            let other = to.filter(|tree| tree.contains(target) && !tree.contains(id)).ok_or(Refused::Missing)?;
            let (mut mine, mut theirs) = (from.clone(), other.clone());
            mine.replace(id, target);
            theirs.replace(target, id);
            Ok(Moved { from: Some(mine), to: theirs })
        }
        Place::Beside(target, side) => {
            let to = to.filter(|tree| tree.contains(target) && !tree.contains(id)).ok_or(Refused::Missing)?;
            if only && !ends_tab {
                return Err(Refused::EndsTab);
            }
            Ok(Moved { from: from.clone().remove(id), to: to.clone().insert_leaf(target, id, side, 0.5) })
        }
    }
}

/// Moves the pane `id` against the `side` of `target`, both in the one arrangement `root`.
pub fn rearrange(root: &Node, id: PaneId, target: PaneId, side: Side) -> Result<Node, Refused> {
    if !root.contains(id) || !root.contains(target) {
        return Err(Refused::Missing);
    }
    if id == target {
        return Err(Refused::Nothing);
    }
    let rest = root.clone().remove(id).ok_or(Refused::Missing)?;
    Ok(rest.insert_leaf(target, id, side, 0.5))
}

/// How much of a pane's width and height each edge zone takes, while a pane is carried over it.
pub const EDGE_ZONE: f32 = 0.3;

/// The four zones of a pane that a carried pane can be dropped on, as rectangles in the pane's own coordinates: the left and
/// right strips take the whole height, the top and bottom ones what is between them, and the middle belongs to none.
pub fn edge_zones(width: f32, height: f32) -> [(Side, Rect); 4] {
    let (across, down) = (width * EDGE_ZONE, height * EDGE_ZONE);
    [
        (Direction::Left, Rect::new(0.0, 0.0, across, height)),
        (Direction::Right, Rect::new(width - across, 0.0, across, height)),
        (Direction::Up, Rect::new(across, 0.0, width - 2.0 * across, down)),
        (Direction::Down, Rect::new(across, height - down, width - 2.0 * across, down)),
    ]
}

/// The middle of a pane, in the pane's own coordinates: what the four bands of `edge_zones` leave. A pane carried over it changes places with the
/// pane that it is over (`Place::Swap`).
pub fn swap_zone(width: f32, height: f32) -> Rect {
    let (across, down) = (width * EDGE_ZONE, height * EDGE_ZONE);
    Rect::new(across, down, width - 2.0 * across, height - 2.0 * down)
}

/// Whether `kind` names one of the tab layout presets (`top`, `row`, `col`, `grid`).
pub fn valid_preset(kind: &str) -> bool {
    matches!(kind, "top" | "row" | "col" | "grid")
}

/// Default root split ratio for `kind` with `count` panes when the caller does not give one.
pub fn default_ratio(kind: &str, count: usize) -> f32 {
    if count <= 1 {
        0.5
    } else {
        match kind {
            "row" | "col" => (1.0 / count as f32).clamp(0.1, 0.9),
            _ => 0.5,
        }
    }
}

fn even_along(axis: Axis, ids: &[PaneId]) -> Node {
    match ids {
        [] => Node::Leaf(0),
        [only] => Node::Leaf(*only),
        [first, rest @ ..] => Node::Split {
            axis,
            ratio: (1.0 / ids.len() as f32).clamp(0.1, 0.9),
            placed: false,
            first: Box::new(Node::Leaf(*first)),
            second: Box::new(even_along(axis, rest)),
        },
    }
}

fn preset_ids(kind: &str, ids: &[PaneId], ratio: f32) -> Node {
    let ratio = ratio.clamp(0.1, 0.9);
    let [first, rest @ ..] = ids else {
        return Node::Leaf(0);
    };
    if rest.is_empty() {
        return Node::Leaf(*first);
    }
    match kind {
        "row" => Node::Split {
            axis: Axis::Columns,
            ratio,
            placed: false,
            first: Box::new(Node::Leaf(*first)),
            second: Box::new(even_along(Axis::Columns, rest)),
        },
        "col" => Node::Split {
            axis: Axis::Rows,
            ratio,
            placed: false,
            first: Box::new(Node::Leaf(*first)),
            second: Box::new(even_along(Axis::Rows, rest)),
        },
        "grid" if ids.len() >= 3 => {
            let top_count = ids.len().div_ceil(2);
            let (top, bottom) = ids.split_at(top_count);
            Node::Split {
                axis: Axis::Rows,
                ratio,
                placed: false,
                first: Box::new(even_along(Axis::Columns, top)),
                second: Box::new(even_along(Axis::Columns, bottom)),
            }
        }
        "grid" => Node::Split {
            axis: Axis::Columns,
            ratio,
            placed: false,
            first: Box::new(Node::Leaf(*first)),
            second: Box::new(even_along(Axis::Columns, rest)),
        },
        // "top" (and the fallback): one wide pane across the top, the others in a row under it.
        _ => Node::Split {
            axis: Axis::Rows,
            ratio,
            placed: false,
            first: Box::new(Node::Leaf(*first)),
            second: Box::new(even_along(Axis::Columns, rest)),
        },
    }
}

/// Builds a preset split tree (`top`, `row`, `col`, `grid`) for `count` panes numbered `0..count` in order,
/// clamping `ratio` to `0.1..=0.9`.
#[cfg(test)]
pub fn preset(kind: &str, count: usize, ratio: f32) -> Node {
    let ids: Vec<PaneId> = (0..count.max(1) as PaneId).collect();
    preset_ids(kind, &ids, ratio)
}

/// Builds a preset split tree (`top`, `row`, `col`, `grid`) whose leaves are `panes` in order.
pub fn preset_panes(kind: &str, panes: &[PaneId], ratio: Option<f32>) -> Option<Node> {
    if panes.is_empty() {
        return None;
    }
    let ratio = ratio.unwrap_or_else(|| default_ratio(kind, panes.len()));
    Some(preset_ids(kind, panes, ratio))
}

#[cfg(test)]
#[path = "layout_keys_tests.rs"]
mod keys_tests;

#[cfg(test)]
#[path = "layout_swap_tests.rs"]
mod swap_tests;

#[cfg(test)]
#[path = "layout_balance_tests.rs"]
mod balance_tests;

#[cfg(test)]
#[path = "layout_placed_tests.rs"]
mod placed_tests;

#[cfg(test)]
#[path = "layout_junction_tests.rs"]
mod junction_tests;

#[cfg(test)]
#[path = "layout_room_tests.rs"]
mod room_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn two_columns() -> Node {
        let mut root = Node::Leaf(1);
        assert!(root.split(1, 2, Axis::Columns));
        root
    }

    #[test]
    fn splitting_puts_the_new_pane_after() {
        let mut root = two_columns();
        assert!(root.split(2, 3, Axis::Rows));
        assert_eq!(root.leaves(), vec![1, 2, 3]);
        assert!(!root.split(99, 4, Axis::Rows));
    }

    #[test]
    fn a_pane_takes_the_place_of_another_with_the_same_space() {
        let mut root = two_columns();
        root.split(2, 3, Axis::Rows);
        let area = Rect::new(0.0, 0.0, 808.0, 400.0);
        let before = root.layout(area, 8.0);
        assert!(root.replace(2, 9));
        assert_eq!(root.leaves(), vec![1, 9, 3]);
        let after = root.layout(area, 8.0);
        let place = |layout: &Layout, id| layout.panes.iter().find(|(pane, _)| *pane == id).map(|(_, rect)| *rect);
        assert_eq!(place(&before, 2), place(&after, 9), "it has the room the other had");
        assert_eq!(place(&before, 1), place(&after, 1), "and the others are where they were");
        assert!(!root.replace(2, 10), "what is not there is not replaced");
    }

    #[test]
    fn removing_gives_the_space_to_the_sibling() {
        let mut root = two_columns();
        root.split(2, 3, Axis::Rows);
        let root = root.remove(2).unwrap();
        assert_eq!(root.leaves(), vec![1, 3]);
        let root = root.remove(1).unwrap();
        assert!(matches!(root, Node::Leaf(3)));
        assert!(root.remove(3).is_none());
    }

    #[test]
    fn layout_tiles_the_area() {
        let root = two_columns();
        let layout = root.layout(Rect::new(10.0, 20.0, 408.0, 300.0), 8.0);
        assert_eq!(layout.panes.len(), 2);
        assert_eq!(layout.dividers.len(), 1);
        let (_, a) = layout.panes[0];
        let (_, b) = layout.panes[1];
        assert_eq!(a, Rect::new(10.0, 20.0, 200.0, 300.0));
        assert_eq!(b, Rect::new(218.0, 20.0, 200.0, 300.0));
        let bar = layout.dividers[0].rect;
        assert_eq!(bar, Rect::new(210.0, 20.0, 8.0, 300.0));
    }

    #[test]
    fn dragging_changes_the_ratio_within_limits() {
        let mut root = two_columns();
        let area = Rect::new(0.0, 0.0, 808.0, 400.0);
        let ratio = ratio_for(area, Axis::Columns, 8.0, 600.0);
        root.set_ratio(&[], ratio);
        let layout = root.layout(area, 8.0);
        let (_, a) = layout.panes[0];
        assert!((a.w - 596.0).abs() <= 1.0, "{a:?}");
        // Far past the edge stops at the minimum width.
        let ratio = ratio_for(area, Axis::Columns, 8.0, 5000.0);
        root.set_ratio(&[], ratio);
        let layout = root.layout(area, 8.0);
        let (_, b) = layout.panes[1];
        assert!(b.w >= MIN_PANE - 1.0, "{b:?}");
    }

    #[test]
    fn nested_dividers_carry_their_path() {
        let mut root = two_columns();
        root.split(2, 3, Axis::Rows);
        let layout = root.layout(Rect::new(0.0, 0.0, 808.0, 408.0), 8.0);
        assert_eq!(layout.dividers.len(), 2);
        assert_eq!(layout.dividers[1].path, vec![true]);
        root.set_ratio(&[true], 0.25);
        let layout = root.layout(Rect::new(0.0, 0.0, 808.0, 408.0), 8.0);
        let (_, top) = layout.panes[1];
        let (_, bottom) = layout.panes[2];
        assert!(top.h < bottom.h);
    }

    #[test]
    fn neighbours_follow_the_picture() {
        let mut root = two_columns();
        root.split(2, 3, Axis::Rows);
        let layout = root.layout(Rect::new(0.0, 0.0, 808.0, 408.0), 8.0);
        // 1 | 2 over 3
        assert_eq!(neighbour(&layout, 1, Direction::Right), Some(2));
        assert_eq!(neighbour(&layout, 3, Direction::Left), Some(1));
        assert_eq!(neighbour(&layout, 2, Direction::Down), Some(3));
        assert_eq!(neighbour(&layout, 3, Direction::Up), Some(2));
        assert_eq!(neighbour(&layout, 1, Direction::Left), None);
        assert_eq!(neighbour(&layout, 1, Direction::Up), None);
    }

    #[test]
    fn the_arrangement_survives_saving() {
        let mut root = two_columns();
        root.split(2, 3, Axis::Rows);
        let state = root.to_state(&|id| Some(format!("/dir/{id}")));
        let back = Node::from_state(&state, &mut |id, cwd| {
            assert_eq!(cwd, Some(format!("/dir/{id}").as_str()));
            Some(id + 10)
        })
        .unwrap();
        assert_eq!(back.leaves(), vec![11, 12, 13]);
    }

    #[test]
    fn a_pane_that_is_gone_gives_its_space_away() {
        let mut root = two_columns();
        root.split(2, 3, Axis::Rows);
        let state = root.to_state(&|_| None);
        let back = Node::from_state(&state, &mut |id, _| (id != 2).then_some(id)).unwrap();
        assert_eq!(back.leaves(), vec![1, 3]);
        assert!(Node::from_state(&state, &mut |_, _| None).is_none());
    }

    // ---- one pane zoomed, and a pane moved -----------------------------------------

    /// 1 beside (2 over 3).
    fn three() -> Node {
        let mut root = two_columns();
        root.split(2, 3, Axis::Rows);
        root
    }

    fn columns_of(a: PaneId, b: PaneId) -> Node {
        let mut root = Node::Leaf(a);
        assert!(root.split(a, b, Axis::Columns));
        root
    }

    fn sorted(root: &Node) -> Vec<PaneId> {
        let mut leaves = root.leaves();
        leaves.sort_unstable();
        leaves
    }

    #[test]
    fn a_zoomed_pane_has_the_whole_area_and_the_others_nothing() {
        let root = three();
        let area = Rect::new(12.0, 38.0, 808.0, 408.0);
        let before = root.layout(area, 8.0);
        let zoomed = root.layout_zoomed(area, 8.0, Some(2));
        assert_eq!(zoomed.panes, vec![(2, area)]);
        assert!(zoomed.dividers.is_empty(), "no divider is left to drag");
        assert_eq!(zoomed.rect_of(1), None);
        // The tree is as it was: unzoomed, every pane has the room it had.
        let after = root.layout_zoomed(area, 8.0, None);
        assert_eq!(before.panes, after.panes);
        assert_eq!(before.dividers.len(), after.dividers.len());
    }

    #[test]
    fn what_cannot_be_zoomed_is_not() {
        let area = Rect::new(0.0, 0.0, 808.0, 408.0);
        let root = three();
        // A pane that is not there has the layout there is, and so does a lone pane.
        assert_eq!(root.layout_zoomed(area, 8.0, Some(9)).panes.len(), 3);
        let lone = Node::Leaf(5);
        assert!(!lone.zoomable(5));
        assert_eq!(lone.layout_zoomed(area, 8.0, Some(5)).panes, vec![(5, area)]);
        assert!(root.zoomable(3) && !root.zoomable(9));
    }

    #[test]
    fn a_zoom_is_kept_while_the_pane_is_one_of_several() {
        let root = three();
        assert_eq!(keep_zoom(Some(2), &root), Some(2));
        assert_eq!(keep_zoom(None, &root), None);
        // Closed: gone from the tree, or the last one left.
        let without = root.clone().remove(2).unwrap();
        assert_eq!(keep_zoom(Some(2), &without), None);
        let lone = without.remove(1).unwrap();
        assert_eq!(keep_zoom(Some(3), &lone), None);
    }

    #[test]
    fn a_pane_put_beside_another_takes_half_its_room_and_the_others_keep_theirs() {
        let area = Rect::new(0.0, 0.0, 808.0, 408.0);
        let before = three().layout(area, 8.0);
        for (side, first) in [(Direction::Left, true), (Direction::Right, false), (Direction::Up, true), (Direction::Down, false)] {
            let after = three().insert_leaf(3, 9, side, 0.5).layout(area, 8.0);
            let (old, new, had) = (after.rect_of(3).unwrap(), after.rect_of(9).unwrap(), before.rect_of(3).unwrap());
            // The two share what the pane had.
            let (together, was) = match side {
                Direction::Left | Direction::Right => (old.w + new.w + 8.0, had.w),
                _ => (old.h + new.h + 8.0, had.h),
            };
            assert!((together - was).abs() <= 2.0, "{side:?}: {together} of {was}");
            assert_eq!(new.x < old.x || new.y < old.y, first, "{side:?}: the new pane is first on the left and above");
            // The others did not move.
            assert_eq!(after.rect_of(1), before.rect_of(1), "{side:?}");
            assert_eq!(after.rect_of(2), before.rect_of(2), "{side:?}");
        }
        // Not there: nothing changes.
        assert_eq!(three().insert_leaf(99, 9, Direction::Left, 0.5).leaves(), vec![1, 2, 3]);
    }

    #[test]
    fn a_pane_moves_to_another_tab_with_its_id_and_the_tab_it_left_closes_ranks() {
        let (from, to) = (three(), columns_of(7, 8));
        let moved = move_pane(&from, Some(&to), 2, Place::Beside(8, Direction::Right), false).unwrap();
        let left = moved.from.unwrap();
        assert_eq!(left.leaves(), vec![1, 3], "its sibling took its space");
        assert_eq!(moved.to.leaves(), vec![7, 8, 2], "after the one it went beside: the order of focus is the order of the picture");
        // Every pane is in one place and has the id it had.
        let mut all = left.leaves();
        all.extend(moved.to.leaves());
        all.sort_unstable();
        assert_eq!(all, vec![1, 2, 3, 7, 8]);
        // To the left of the one it goes beside, it comes before it.
        let moved = move_pane(&from, Some(&to), 2, Place::Beside(7, Direction::Left), false).unwrap();
        assert_eq!(moved.to.leaves(), vec![2, 7, 8]);
    }

    #[test]
    fn the_only_pane_of_a_tab_moves_only_when_the_tab_may_end() {
        let (from, to) = (Node::Leaf(4), two_columns());
        let beside = Place::Beside(1, Direction::Right);
        assert_eq!(move_pane(&from, Some(&to), 4, beside, false).unwrap_err(), Refused::EndsTab);
        let moved = move_pane(&from, Some(&to), 4, beside, true).unwrap();
        assert!(moved.from.is_none(), "the tab it came from ends");
        assert_eq!(moved.to.leaves(), vec![1, 4, 2]);
        // Taken out to a tab of its own it is there already.
        assert_eq!(move_pane(&from, None, 4, Place::Alone, true).unwrap_err(), Refused::Nothing);
    }

    #[test]
    fn a_pane_breaks_out_to_a_tab_of_its_own() {
        let moved = move_pane(&three(), None, 3, Place::Alone, false).unwrap();
        assert_eq!(moved.from.unwrap().leaves(), vec![1, 2]);
        assert!(matches!(moved.to, Node::Leaf(3)));
    }

    #[test]
    fn a_move_that_names_what_is_not_there_is_refused() {
        let (from, to) = (three(), columns_of(7, 8));
        assert_eq!(move_pane(&from, Some(&to), 9, Place::Alone, false).unwrap_err(), Refused::Missing);
        assert_eq!(move_pane(&from, Some(&to), 2, Place::Beside(99, Direction::Left), false).unwrap_err(), Refused::Missing);
        assert_eq!(move_pane(&from, None, 2, Place::Beside(7, Direction::Left), false).unwrap_err(), Refused::Missing);
        // Beside itself there is nothing to do, and into the tab it is in is the job of `rearrange`.
        assert_eq!(move_pane(&from, Some(&from), 2, Place::Beside(2, Direction::Left), false).unwrap_err(), Refused::Nothing);
        assert_eq!(move_pane(&from, Some(&from), 2, Place::Beside(3, Direction::Left), false).unwrap_err(), Refused::Missing);
    }

    #[test]
    fn a_pane_moves_to_another_side_within_its_tab() {
        let root = three();
        // 1 beside (2 over 3): 1 goes against the bottom of 3.
        let moved = rearrange(&root, 1, 3, Direction::Down).unwrap();
        assert_eq!(sorted(&moved), vec![1, 2, 3], "the same panes");
        assert_eq!(moved.leaves(), vec![2, 3, 1]);
        let layout = moved.layout(Rect::new(0.0, 0.0, 400.0, 608.0), 8.0);
        let (two, three_, one) = (layout.rect_of(2).unwrap(), layout.rect_of(3).unwrap(), layout.rect_of(1).unwrap());
        assert!(one.y > three_.y && three_.y > two.y, "{two:?} {three_:?} {one:?}");
        // Against the left of the one it was beside, it changes sides.
        assert_eq!(rearrange(&two_columns(), 2, 1, Direction::Left).unwrap().leaves(), vec![2, 1]);
        assert_eq!(rearrange(&root, 2, 2, Direction::Left).unwrap_err(), Refused::Nothing);
        assert_eq!(rearrange(&root, 2, 9, Direction::Left).unwrap_err(), Refused::Missing);
    }

    #[test]
    fn the_zones_of_a_pane_do_not_overlap_and_leave_the_middle_alone() {
        let zones = edge_zones(400.0, 300.0);
        let over = |a: &Rect, b: &Rect| overlap(a.x, a.right(), b.x, b.right()) > 0.0 && overlap(a.y, a.bottom(), b.y, b.bottom()) > 0.0;
        for (i, (_, a)) in zones.iter().enumerate() {
            for (_, b) in zones.iter().skip(i + 1) {
                assert!(!over(a, b), "{a:?} {b:?}");
            }
        }
        let at = |x: f32, y: f32| zones.iter().find(|(_, r)| x >= r.x && x < r.right() && y >= r.y && y < r.bottom()).map(|(side, _)| *side);
        assert_eq!(at(10.0, 150.0), Some(Direction::Left));
        assert_eq!(at(390.0, 150.0), Some(Direction::Right));
        assert_eq!(at(200.0, 10.0), Some(Direction::Up));
        assert_eq!(at(200.0, 290.0), Some(Direction::Down));
        assert_eq!(at(200.0, 150.0), None);
    }

    #[test]
    fn reset_ratio_equalizes_target_split_to_fifty_fifty_without_disturbing_nested_splits() {
        let mut root = three();
        root.set_ratio(&[], 0.25);
        root.set_ratio(&[true], 0.8);
        assert_eq!(root.ratio_at(&[]), Some(0.25));
        assert_eq!(root.ratio_at(&[true]), Some(0.8));

        // Resetting only the nested split at `[true]` sets it to 0.5 and leaves the root split at 0.25.
        assert!(root.reset_ratio(&[true]));
        assert_eq!(root.ratio_at(&[]), Some(0.25));
        assert_eq!(root.ratio_at(&[true]), Some(0.5));

        // Resetting the root split at `[]` sets it to 0.5 as well.
        assert!(root.reset_ratio(&[]));
        assert_eq!(root.ratio_at(&[]), Some(0.5));
        let layout = root.layout(Rect::new(0.0, 0.0, 408.0, 608.0), 8.0);
        assert_eq!(layout.rect_of(1).unwrap().w, 200.0);
        assert_eq!(layout.rect_of(2).unwrap().w, 200.0);
        assert_eq!(layout.rect_of(2).unwrap().h, 300.0);
        assert_eq!(layout.rect_of(3).unwrap().h, 300.0);

        // Resetting a leaf path returns false and changes nothing.
        assert!(!root.reset_ratio(&[false]));
    }

    #[test]
    fn presets_keep_leaves_in_order_make_one_command_a_leaf_and_clamp_ratios() {
        for kind in ["top", "row", "col", "grid"] {
            assert_eq!(preset(kind, 1, 0.5).leaves(), vec![0]);
            assert!(matches!(preset(kind, 1, 0.5), Node::Leaf(0)));
            for count in 1..=8 {
                let node = preset(kind, count, default_ratio(kind, count));
                let expected: Vec<PaneId> = (0..count as PaneId).collect();
                assert_eq!(node.leaves(), expected, "{kind} with {count} leaves");
            }
            let low = preset(kind, 4, 0.01);
            assert_eq!(low.ratio_at(&[]), Some(0.1), "{kind} clamps low ratio");
            let high = preset(kind, 4, 2.5);
            assert_eq!(high.ratio_at(&[]), Some(0.9), "{kind} clamps high ratio");
        }
        // In `top`, the first command spans the full width on top and the rest sit in a row below it.
        let top = preset_panes("top", &[21, 22, 23, 24], Some(0.5)).unwrap();
        assert_eq!(top.leaves(), vec![21, 22, 23, 24]);
        let placed = top.layout(Rect::new(0.0, 0.0, 916.0, 608.0), 8.0);
        let r21 = placed.rect_of(21).unwrap();
        let r22 = placed.rect_of(22).unwrap();
        let r23 = placed.rect_of(23).unwrap();
        let r24 = placed.rect_of(24).unwrap();
        assert_eq!(r21.w, 916.0);
        assert_eq!(r21.y, 0.0);
        assert_eq!(r22.y, r23.y);
        assert_eq!(r23.y, r24.y);
        assert!(r22.y > r21.bottom());
        assert!(r22.x < r23.x && r23.x < r24.x);
    }
}
