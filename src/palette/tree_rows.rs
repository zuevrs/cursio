//! The pages of the one search that are a tree: the list a `#` opens, and the navigator of the panes. The window tells the palette how its tabs hang together (`Shape`: which tabs belong to which project, which
//! panes to which tab), the palette lists them in the order of a tree (`tree::forest`), folds what is folded, and with words typed lists what the words found with what it hangs from
//! (`tree::plan`). The rows are the rows of the other lists, found and run the same way; what a row says more is where it stands (`Palette::treed`, which `rows` draws as an indent, a fold sign and the lines of the tree).

use super::tree::{self, Fold, Node, Step, Treed};
use super::*;
use std::collections::HashSet;

/// What names a thing of the tree: the tab by its place in the window, a pane by its number, a project by its folder. None for a row that is no part of a tree.
pub(super) fn node_key(choice: &Choice) -> Option<String> {
    match choice {
        Choice::Tab(index) => Some(format!("tab:{index}")),
        Choice::Pane(id) => Some(format!("pane:{id}")),
        Choice::Project(root) => Some(format!("project:{}", root.display())),
        _ => None,
    }
}

/// How the tabs of a window hang together, as the window tells the palette: a row for each project that holds a tab of it, which the rows of its tabs hang from; and for each tab or pane the row of the thing
/// it hangs from (the project for a tab that is in one, the tab for a pane of a tab that has several). A tab that is in no project and a pane that is alone in its tab hang from nothing and stand at the top.
#[derive(Clone, Debug, Default)]
pub struct Shape {
    groups: Vec<Entry>,
    parents: HashMap<String, String>,
    /// The row that the navigator opens on: the pane or the tab in front.
    front: Option<String>,
}

impl Shape {
    pub fn new() -> Shape {
        Shape::default()
    }

    /// The row of a project that holds tabs of the window.
    pub fn group(&mut self, entry: Entry) {
        self.groups.push(entry);
    }

    /// `child` hangs from `from`. A row that is not a tab, a pane or a project hangs from nothing.
    pub fn hang(&mut self, child: &Choice, from: &Choice) {
        if let (Some(child), Some(from)) = (node_key(child), node_key(from)) {
            self.parents.insert(child, from);
        }
    }

    /// The row that is lit when the navigator opens: the pane in front, or its tab.
    pub fn in_front(&mut self, choice: &Choice) {
        self.front = node_key(choice);
    }
}

/// How deep a page of the tree is open when it opens: the search lists the projects open and the tabs folded (a tab with several panes is one row with a fold sign), the navigator lists everything.
pub(super) const SEARCH_OPEN_TO: usize = 1;
const NAVIGATOR_OPEN_TO: usize = 2;

impl Palette {
    /// The navigator of the panes: every project of the window with its tabs, and under a tab that has several panes each of them, open all the way; typing narrows it to what was found, and a row goes there.
    /// `entries` are the rows of the tabs and of the panes, those of the computers that need a new try and the `New tab` that stands at its foot; `shape` says how they hang together and which is in front.
    pub fn navigator(entries: Vec<Entry>, shape: Shape, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut palette = Self::build(entries, tr!("Go to a pane"), None, None, theme, window, cx);
        palette.navigator = true;
        palette.folds = tree::Folds::new(NAVIGATOR_OPEN_TO);
        let front = shape.front.clone();
        palette.shape = shape;
        palette.rank();
        if let Some(at) = front.and_then(|front| palette.treed.iter().position(|row| row.key == front)) {
            palette.selected = at;
            palette.keep_selected_in_view();
        }
        palette
    }

    /// Whether this is the navigator of the panes.
    pub fn is_navigator(&self) -> bool {
        self.navigator
    }

    /// The window says how its tabs hang together: the list is made again for it. A page that was just opened has the light on the best match of the words it was opened with, as one that words are typed in has
    /// (`fresh`); one that is open has it stay on its row where that still has one.
    pub fn set_tree(&mut self, shape: Shape, fresh: bool, cx: &mut Context<Self>) {
        self.shape = shape;
        let chosen = self.chosen_node();
        self.rank_with(&self.query(cx));
        self.selected = match (fresh, self.best) {
            (true, best) => best.unwrap_or(0),
            (false, _) => chosen.and_then(|chosen| self.treed.iter().position(|row| row.key == chosen)).unwrap_or(self.selected),
        };
        self.keep_selected_in_view();
        cx.notify();
    }

    /// What names the row that is lit, when it is a thing of a tree.
    fn chosen_node(&self) -> Option<String> {
        self.treed.get(self.selected).map(|row| row.key.clone())
    }

    /// The rows of a tree for the words typed (`words` is empty with nothing typed): the things that were found and what they hang from, in the order of a tree, or everything with the folds as they are.
    /// What the page lists is what its kind lists in the one search (tabs, panes and projects) and, in the navigator, the computers that need a new try; a project that holds tabs of the window is its group's row and stands once.
    pub(super) fn grow_tree(&mut self, words: &str) {
        // Where nothing hangs from anything the list stays what the search made of it, the best match first: only a tree comes in the order of a tree. The navigator makes its list here whatever it holds.
        if !self.navigator && self.shape.groups.is_empty() && self.shape.parents.is_empty() {
            return;
        }
        let typing = !words.trim().is_empty();
        let groups: HashSet<String> = self.shape.groups.iter().filter_map(|group| node_key(&group.choice)).collect();
        let navigator = self.navigator;
        let listed = |entry: &Entry| {
            (entry.choice.kind().is_some_and(|kind| Narrow::Tabs.wants(kind)) && !entry.choice.quiet_at_rest()) || (navigator && matches!(entry.choice, Choice::Reconnect(_)))
        };
        // A project that the window holds tabs of is that group's row, and stands once: the group's is the one that is kept.
        let stands_for_a_group = |entry: &Entry| matches!(entry.choice, Choice::Project(_)) && node_key(&entry.choice).is_some_and(|key| groups.contains(&key));
        let mut seen: HashSet<String> = HashSet::new();
        let mut pool: Vec<Entry> = Vec::new();
        for entry in self.entries.iter().filter(|entry| listed(entry) && !stands_for_a_group(entry)).chain(self.shape.groups.iter()) {
            if node_key(&entry.choice).is_some_and(|key| !seen.insert(key)) {
                continue;
            }
            pool.push(entry.clone());
        }
        let hits: HashMap<usize, (usize, Row)> = if typing {
            goto::rank_keyed(words, pool.iter().map(keyed), goto::NARROWED_MOST, goto::Reach::Any)
                .best
                .iter()
                .enumerate()
                .map(|(order, found)| (found.at, (order, row_for(&pool[found.at], found, words, ""))))
                .collect()
        } else {
            HashMap::new()
        };
        let items: Vec<(String, Option<String>)> = pool
            .iter()
            .enumerate()
            .map(|(at, entry)| {
                let key = node_key(&entry.choice).unwrap_or_else(|| format!("row:{at}"));
                let parent = self.shape.parents.get(&key).cloned();
                (key, parent)
            })
            .collect();
        let order = tree::forest(&items);
        let nodes: Vec<Node> = order.iter().map(|(at, parent)| Node { key: items[*at].0.clone(), parent: *parent, found: !typing || hits.contains_key(at) }).collect();
        let mut hits = hits;
        let (mut rows, mut treed): (Vec<(usize, Row)>, Vec<Treed>) = (Vec::new(), Vec::new());
        let mut best: Option<(usize, usize)> = None;
        for planned in tree::plan(&nodes, typing, &self.folds) {
            let at = order[planned.node].0;
            let (rank, row) = match hits.remove(&at) {
                Some((rank, row)) => (rank, row),
                None => (usize::MAX, Row::plain(pool[at].clone())),
            };
            if rank != usize::MAX && best.is_none_or(|(first, _)| rank < first) {
                best = Some((rank, rows.len()));
            }
            rows.push((rank, row));
            treed.push(Treed { key: nodes[planned.node].key.clone(), place: planned.place });
        }
        // A list in which nothing hangs from anything is the plain list that it was, with no room kept for a fold sign; with words typed it is the best match first, as every other list is.
        if treed.iter().all(|row| row.place.depth == 0 && row.place.fold == Fold::Leaf) {
            treed.clear();
            best = None;
            if typing {
                rows.sort_by_key(|(rank, _)| *rank);
            }
        }
        self.rows = rows.into_iter().map(|(_, row)| row).collect();
        self.treed = treed;
        self.best = best.map(|(_, row)| row);
    }

    /// Left and Right, with nothing typed, on a page that is a tree: Left folds what is open and goes up to what a row hangs from, Right unfolds what is folded and goes into what is open. With words typed the
    /// keys are the field's (the caret), and so they are where the tree has nothing to do with them. True when the key is used up.
    pub(super) fn tree_taken(&mut self, right: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.treed.is_empty() || self.ask.is_some() || !self.field.read(cx).text().is_empty() || !self.focus_handle(cx).contains_focused(window, cx) {
            return false;
        }
        let step = if right { tree::right(&self.treed, self.selected) } else { tree::left(&self.treed, self.selected) };
        let Some(step) = step else { return false };
        match step {
            Step::Light(at) => self.light(at, cx),
            Step::Fold(key) => self.fold_to(&key, true, cx),
            Step::Unfold(key) => self.fold_to(&key, false, cx),
        }
        true
    }

    /// The thing of this key is folded, or unfolded, and the list is made again for it with the row that was lit still lit.
    fn fold_to(&mut self, key: &str, folded: bool, cx: &mut Context<Self>) {
        let Some(depth) = self.treed.iter().find(|row| row.key == key).map(|row| row.place.depth) else { return };
        self.folds.set(key, depth, folded);
        let chosen = self.chosen_node();
        self.rank_with(&self.query(cx));
        self.selected = chosen.and_then(|chosen| self.treed.iter().position(|row| row.key == chosen)).unwrap_or(0);
        self.keep_selected_in_view();
        cx.notify();
    }

    /// The fold sign of a row was pressed: the row is folded if it is open and unfolded if it is folded. Words typed list what was found, folded or not, and the sign does nothing then.
    pub(super) fn fold_row(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(treed) = self.treed.get(row).cloned() else { return };
        match treed.place.fold {
            Fold::Open if treed.place.live => self.fold_to(&treed.key, true, cx),
            Fold::Folded => self.fold_to(&treed.key, false, cx),
            _ => {}
        }
    }

    /// What the foot says of the fold keys, for the row that is lit: only where Left and Right do something to it.
    pub(super) fn fold_hint(&self) -> Option<(&'static str, &'static str)> {
        let row = self.treed.get(self.selected)?;
        match row.place.fold {
            Fold::Open if row.place.live => Some(("\u{2190}", tr_const!("fold"))),
            Fold::Folded => Some(("\u{2192}", tr_const!("unfold"))),
            _ => None,
        }
    }
}
