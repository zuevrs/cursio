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

#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub panes: Vec<(PaneId, Rect)>,
    pub dividers: Vec<Divider>,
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
                first,
                second,
            } => match (first.remove(target), second.remove(target)) {
                (Some(first), Some(second)) => Some(Node::Split {
                    axis,
                    ratio,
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
    /// `ratio` of the space.
    pub fn set_ratio(&mut self, path: &[bool], ratio: f32) {
        match (self, path.split_first()) {
            (Node::Split { ratio: own, .. }, None) => *own = ratio,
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

    /// Gives every split an even share again.
    pub fn equalize(&mut self) {
        if let Node::Split {
            ratio,
            first,
            second,
            ..
        } = self
        {
            *ratio = 0.5;
            first.equalize();
            second.equalize();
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
}
