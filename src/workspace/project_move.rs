//! Moving tabs and projects in the list at the side (`build96`, t5). The list is by project: the tabs kept with a project stand together under
//! its heading, the projects in the order of their first tab (`sidebar::sections`). Two doors move things in it.
//!
//! The keys (`Move tab up` and `Move tab down`, and the palette's two lines) move the tab in front one row inside its own project: it changes
//! places with the row above or under it, so the order of the projects, which is the order of their first tabs, is never changed by it, and a tab
//! never goes across a heading or among the pinned. At the top or the bottom of its project nothing moves. In a row of tabs along the top there
//! is no up and down: the same two keys are left and right there, as `Move tab left` and `Move tab right` are.
//!
//! The drag moves a whole project: its heading is taken and let go on the heading of another project, and it takes that project's place: from
//! above it goes under it, from below it goes over it, and the heading that it would be let go on is lit while it is carried. All its tabs go
//! together and keep their order; a drop on its own heading changes nothing, and the drag back (the project taken from where it went and let go
//! on the project that took its old place) puts everything as it was. Tabs, and the order they are kept in, are the window's own: the strip
//! shows the same order.

use super::*;
use crate::sidebar as model;
use std::collections::HashSet;

/// A project carried by its heading.
#[derive(Clone)]
pub(super) struct DraggedProject {
    pub(super) root: PathBuf,
    /// The computer whose list it stands in (none is this Mac): a project moves among the projects of its own computer.
    pub(super) machine: Option<String>,
    pub(super) label: SharedString,
}

/// The order the projects of one list stand in once `moved` takes the place of `target`: from above it goes under it, from below it goes over
/// it. None when that is the order they stand in already: a drop on its own heading, or on what is not in the list.
pub(super) fn reordered<T: Clone + PartialEq>(order: &[T], moved: &T, target: &T) -> Option<Vec<T>> {
    let (from, to) = (order.iter().position(|each| each == moved)?, order.iter().position(|each| each == target)?);
    if from == to {
        return None;
    }
    let mut now = order.to_vec();
    let carried = now.remove(from);
    now.insert(to, carried);
    Some(now)
}

/// The project that stands right under `moved` in `order`: its tabs are put in front of that project's first tab. None for the last one.
pub(super) fn follows<'a, T: PartialEq>(order: &'a [T], moved: &T) -> Option<&'a T> {
    let at = order.iter().position(|each| each == moved)?;
    order.get(at + 1)
}

/// The tabs `ids` in the order that puts the ones of `block` together, as they stood, in front of the tab `before`, or at the end when there is no
/// such tab among the others.
pub(super) fn with_block_before(ids: &[u64], block: &HashSet<u64>, before: Option<u64>) -> Vec<u64> {
    let mut rest: Vec<u64> = ids.iter().copied().filter(|id| !block.contains(id)).collect();
    let carried: Vec<u64> = ids.iter().copied().filter(|id| block.contains(id)).collect();
    let at = before.and_then(|tab| rest.iter().position(|id| *id == tab)).unwrap_or(rest.len());
    rest.splice(at..at, carried);
    rest
}

impl Workspace {
    /// The place, among the tabs, of the tab that stands `step` rows from the tab in front inside the group that tab is listed in: none at the
    /// end of the group, and none when the list does not show the tab (the eye leaves it out, or its project is folded).
    pub(super) fn row_beside_front(&self, step: isize, cx: &gpui_kit::App) -> Option<usize> {
        self.row_beside(self.active, step, cx)
    }

    /// The same for the tab at `place`, whichever tab it is (the menu of a tab moves the one it was asked on).
    pub(super) fn row_beside(&self, place: usize, step: isize, cx: &gpui_kit::App) -> Option<usize> {
        let rows = self.sidebar_rows(cx);
        let sections = model::sections(&rows, self.sidebar.activity, &[]);
        let group = sections.iter().flat_map(|section| &section.groups).find(|group| group.rows.iter().any(|at| rows[*at].place == place))?;
        let here = group.rows.iter().position(|at| rows[*at].place == place)?;
        group.rows.get(here.checked_add_signed(step)?).map(|at| rows[*at].place)
    }

    /// Whether the key or the line of the palette that moves the tab in front a row has somewhere to move it.
    pub(super) fn can_move_front_row(&self, step: isize, cx: &gpui_kit::App) -> bool {
        if self.vertical() {
            self.row_beside_front(step, cx).is_some()
        } else {
            let to = self.active as isize + step;
            to >= 0 && (to as usize) < self.tabs.len()
        }
    }

    /// The tab in front goes a row up (`step` -1) or down in the list at the side, inside its own project; along the top the same two keys are
    /// left and right. The tab stays in front.
    pub(super) fn move_front_row(&mut self, step: isize, window: &Window, cx: &mut Context<Self>) {
        if self.listed_tabs(window, cx).is_none() {
            self.move_front_tab(step, cx);
            return;
        }
        if let Some(with) = self.row_beside_front(step, cx) {
            self.swap_tabs(self.active, with, cx);
        }
    }

    /// Two tabs change places and nothing else moves; the one in front stays in front.
    pub(super) fn swap_tabs(&mut self, one: usize, other: usize, cx: &mut Context<Self>) {
        if one == other || one >= self.tabs.len() || other >= self.tabs.len() {
            return;
        }
        self.tabs.swap(one, other);
        self.active = if self.active == one {
            other
        } else if self.active == other {
            one
        } else {
            self.active
        };
        self.scroll_to_tab(self.active);
        self.touch(cx);
        cx.notify();
    }

    /// The tabs are kept in the order of `ids`, which names every one of them once; the one in front stays in front. Nothing is done when it is
    /// the order they have.
    fn set_tab_order(&mut self, ids: &[u64], cx: &mut Context<Self>) {
        let places: Vec<usize> = ids.iter().filter_map(|id| self.tabs.iter().position(|tab| tab.id == *id)).collect();
        let whole = places.len() == self.tabs.len() && places.iter().collect::<HashSet<_>>().len() == places.len();
        if !whole || places.iter().enumerate().all(|(now, was)| now == *was) {
            return;
        }
        let front = self.tabs.get(self.active).map(|tab| tab.id);
        let mut old: Vec<Option<Tab>> = std::mem::take(&mut self.tabs).into_iter().map(Some).collect();
        self.tabs = places.iter().filter_map(|ix| old[*ix].take()).collect();
        self.active = front.and_then(|id| self.tabs.iter().position(|tab| tab.id == id)).unwrap_or(0);
        self.scroll_to_tab(self.active);
        self.touch(cx);
        cx.notify();
    }

    /// The project `carried` takes the place of the project `target`: all its tabs, in the order they have, are put in front of the first tab of
    /// the project that is to stand under it, or at the end of the row when it is to be the last. A drop that leaves it where it stands does nothing.
    pub(super) fn move_project(&mut self, carried: &DraggedProject, target: &Path, cx: &mut Context<Self>) {
        let rows = self.sidebar_rows(cx);
        let sections = model::sections(&rows, self.sidebar.activity, &[]);
        let Some(section) = sections.iter().find(|section| section.machine == carried.machine) else { return };
        let projects: Vec<&model::Group> = section.groups.iter().filter(|group| !group.pinned && group.project.is_some()).collect();
        let order: Vec<PathBuf> = projects.iter().filter_map(|group| group.project.clone()).collect();
        let Some(new_order) = reordered(&order, &carried.root, &target.to_path_buf()) else { return };
        // The tab in front of which the whole project is put: the first one listed of the project that is to stand under it.
        let before = follows(&new_order, &carried.root).and_then(|next| {
            let group = projects.iter().find(|group| group.project.as_ref() == Some(next))?;
            group.rows.first().map(|at| rows[*at].tab)
        });
        let block: HashSet<u64> = rows
            .iter()
            .filter(|row| !row.pinned && row.project.as_ref() == Some(&carried.root) && row.machine == carried.machine)
            .map(|row| row.tab)
            .collect();
        let ids: Vec<u64> = self.tabs.iter().map(|tab| tab.id).collect();
        self.set_tab_order(&with_block_before(&ids, &block, before), cx);
    }

    /// The pointer moved while the project `carried` is carried, and `inside` says whether it is on the heading of `root`: that heading is lit,
    /// as the place the project would take. Every heading hears every move of a drag; the one that has the pointer says so, and the one that
    /// had it says that it has gone. A project is never lit over its own heading.
    pub(super) fn project_over_moved(&mut self, root: &Path, carried: &Path, inside: bool, cx: &mut Context<Self>) {
        if inside && root != carried {
            if self.sidebar.project_over.as_deref() != Some(root) {
                self.sidebar.project_over = Some(root.to_path_buf());
                cx.notify();
            }
        } else if self.sidebar.project_over.as_deref() == Some(root) {
            self.sidebar.project_over = None;
            cx.notify();
        }
    }

    /// The pointer moved while the tab `carried`, or the block it is carried in (`block_of`), is carried over the list, and `inside` says whether it is on the heading of `root`: that heading
    /// is lit, as it is for a project that is carried, when a drop there would bring the tabs into that project (`can_join_project`): not on the heading of the project they are in
    /// already, and not for pinned tabs. Every heading hears every move of a drag; the one that has the pointer says so, and the one that had it says that it has gone.
    pub(super) fn heading_over_tab(&mut self, root: &Path, carried: u64, inside: bool, cx: &mut Context<Self>) {
        if inside && self.can_join_project(carried, root) {
            if self.sidebar.project_over.as_deref() != Some(root) {
                self.sidebar.project_over = Some(root.to_path_buf());
                cx.notify();
            }
        } else if self.sidebar.project_over.as_deref() == Some(root) {
            self.sidebar.project_over = None;
            cx.notify();
        }
    }

    /// A tab, or the block it was carried in, was let go on the heading of `root`: it joins that project (`drop_tab_on_project`), after its last tab. What the pointer last said about a row
    /// is forgotten: the heading took the drop and no row did.
    pub(super) fn heading_tab_drop(&mut self, carried: &DraggedTab, root: &Path, cx: &mut Context<Self>) {
        self.sidebar.project_over = None;
        self.sidebar.carry = None;
        self.drop_tab_on_project(carried.id, root, cx);
        cx.notify();
    }

    /// A project was let go on the heading of `root`.
    pub(super) fn project_drop(&mut self, carried: &DraggedProject, root: &Path, cx: &mut Context<Self>) {
        self.sidebar.project_over = None;
        if carried.root != root {
            self.move_project(carried, root, cx);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(text: &str) -> Vec<String> {
        text.split_whitespace().map(str::to_string).collect()
    }

    fn put(order: &str, moved: &str, target: &str) -> Option<String> {
        reordered(&names(order), &moved.to_string(), &target.to_string()).map(|order| order.join(" "))
    }

    #[test]
    fn a_project_takes_the_place_of_the_one_it_is_let_go_on_from_above_under_it_from_below_over_it() {
        assert_eq!(put("a b c", "c", "a").as_deref(), Some("c a b"), "from below: over it");
        assert_eq!(put("a b c", "a", "c").as_deref(), Some("b c a"), "from above: under it");
        assert_eq!(put("a b c d", "d", "b").as_deref(), Some("a d b c"));
        assert_eq!(put("a b c d", "a", "c").as_deref(), Some("b c a d"));
        assert_eq!(put("a b c", "a", "b").as_deref(), Some("b a c"), "neighbours change places");
        assert_eq!(put("a b c", "b", "a").as_deref(), Some("b a c"));
    }

    #[test]
    fn a_drop_on_its_own_heading_or_on_what_is_not_in_the_list_changes_nothing() {
        assert_eq!(put("a b c", "b", "b"), None, "on its own heading");
        assert_eq!(put("a b c", "x", "a"), None);
        assert_eq!(put("a b c", "a", "x"), None);
        assert_eq!(put("a", "a", "a"), None, "a list of one");
        assert_eq!(put("", "a", "b"), None, "an empty list");
    }

    #[test]
    fn dragging_it_back_to_the_place_it_was_taken_from_puts_the_projects_back() {
        let first = names("a b c");
        // The heading that is third is let go on the one that is first.
        let moved = reordered(&first, &"c".to_string(), &"a".to_string()).unwrap();
        assert_eq!(moved.join(" "), "c a b");
        // The drag back: the project is taken from where it went and let go on the one that took its old place.
        let back = reordered(&moved, &"c".to_string(), &"b".to_string()).unwrap();
        assert_eq!(back, first, "the moved project is let go on the one that took its place");
    }

    #[test]
    fn the_project_that_follows_is_the_next_one_and_the_last_has_none() {
        let order = names("a b c");
        assert_eq!(follows(&order, &"a".to_string()), Some(&"b".to_string()));
        assert_eq!(follows(&order, &"c".to_string()), None);
        assert_eq!(follows(&order, &"x".to_string()), None);
    }

    fn ids(text: &str) -> Vec<u64> {
        text.split_whitespace().map(|id| id.parse().unwrap()).collect()
    }

    fn block(text: &str) -> HashSet<u64> {
        ids(text).into_iter().collect()
    }

    #[test]
    fn the_tabs_of_a_project_are_put_together_in_front_of_the_tab_they_are_to_stand_before() {
        assert_eq!(with_block_before(&ids("1 2 3 4 5"), &block("1 3 5"), Some(2)), ids("1 3 5 2 4"));
        assert_eq!(with_block_before(&ids("1 2 3 4 5"), &block("2 4"), Some(1)), ids("2 4 1 3 5"));
        assert_eq!(with_block_before(&ids("1 2 3 4 5"), &block("1 3 5"), None), ids("2 4 1 3 5"), "the last project goes to the end");
    }

    #[test]
    fn a_tab_to_stand_before_that_is_one_of_the_block_or_is_gone_puts_the_block_at_the_end() {
        assert_eq!(with_block_before(&ids("1 2 3"), &block("1"), Some(1)), ids("2 3 1"));
        assert_eq!(with_block_before(&ids("1 2 3"), &block("1"), Some(9)), ids("2 3 1"));
        assert_eq!(with_block_before(&ids(""), &block("1"), None), Vec::<u64>::new());
        assert_eq!(with_block_before(&ids("1 2 3"), &block(""), Some(2)), ids("1 2 3"), "an empty block is nothing to move");
    }

    #[test]
    fn two_hundred_tabs_keep_every_tab_once() {
        let all: Vec<u64> = (1..=200).collect();
        let odd: HashSet<u64> = all.iter().copied().filter(|id| id % 2 == 1).collect();
        let put = with_block_before(&all, &odd, Some(2));
        assert_eq!(put.len(), 200);
        assert_eq!(put.iter().copied().collect::<HashSet<u64>>().len(), 200);
        assert_eq!(&put[..3], &[1, 3, 5], "the whole block stands in front of tab 2");
    }
}
