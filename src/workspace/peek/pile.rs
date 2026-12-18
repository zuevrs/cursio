//! The review as ONE list: every changed file is a card, in the order of the Changes list, and the person scrolls through all of them. What this holds is the list itself and no drawing: which
//! cards there are (`Entry`), which one is the current one (the card whose head is at the top of the list), what each one remembers (`folded`), where the person was when they went away
//! (`Place`) and how the cards follow a Changes list that changed (`splice_plan`). The window's methods that read the cards, draw them and move through them are in `cards`.
//!
//! The current card's `Peek` is not in its entry but in `Card::peek`, where the keys, the notes and the find have always looked for it; the entry of the current card has none while it is
//! current (`make_current` moves it in and out). A card that was never near the eye has no `Peek` at all: `Entry` keeps what its head needs and the card is read when it is first drawn.

use super::*;
use gpui_kit::{ListAlignment, ListOffset, ListState};
use std::collections::HashMap;
use std::ops::Range;

/// The most cards whose change is kept read at one time, besides the current one: the cards far from the eye are let go of and read again if the person goes back.
pub(super) const MOST_WARM: usize = 24;

/// What the list is of.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(in crate::workspace) enum Of {
    /// The changes of the project's working tree, as the Changes list shows them.
    Changes,
    /// One file that is not among them: a file of a submodule, or one that was asked for by its name.
    Alone,
    /// What one older turn changed.
    Turn(u32),
    /// What one commit changed.
    Commit(String),
    /// What separates two commits, from the first one's tree to the second's: the commits as they were picked.
    Compare(String, String),
}

/// Where a card's change is read from, and how: what `card_peek`, `card_peek_past` and `card_peek_commit` each need to make the `Peek` of a file.
#[derive(Clone, Debug)]
pub(in crate::workspace) enum Src {
    /// A file of the working tree, with the part of it that is asked for (none for all).
    Change(crate::disk::Change, Option<gitops::Scope>),
    /// A file of an older turn.
    Turn(u32, super::super::card::turn_pick::TurnFile),
    /// A file of a commit, as the page of the Branch view lists it.
    Commit { oid: String, path: String, kind: gitops::Kind },
    /// A file that differs between two commits, as the page of the comparison lists it: the commits as they were picked, and where a renamed file was (`before`).
    Compare { from: String, to: String, path: String, kind: gitops::Kind, before: Option<String> },
}

/// What tells one card from another: the file and the part of it (the same file is two cards where it is staged and changed again).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(in crate::workspace) struct Key {
    pub(in crate::workspace) path: String,
    pub(in crate::workspace) part: u8,
}

/// The part of a file that a card shows, as a number that goes in a key.
pub(in crate::workspace) fn part_of(scope: Option<gitops::Scope>) -> u8 {
    match scope {
        None => 0,
        Some(gitops::Scope::Unstaged) => 1,
        Some(gitops::Scope::Staged) => 2,
        Some(gitops::Scope::BranchBase) => 3,
        Some(gitops::Scope::Head) => 4,
    }
}

/// One card of the list.
pub(in crate::workspace) struct Entry {
    pub(in crate::workspace) src: Src,
    pub(in crate::workspace) path: String,
    pub(in crate::workspace) mark: files::Mark,
    /// The name a renamed file had.
    pub(in crate::workspace) from: Option<String>,
    pub(in crate::workspace) scope: Option<gitops::Scope>,
    /// What the Changes list counted for the file: what the head of a card says before the change itself was read.
    pub(in crate::workspace) count: Option<diff::Count>,
    /// The card is folded to its head.
    pub(in crate::workspace) folded: bool,
    /// The change as it was read, once the card was near the eye; none for the current card (it is in `Card::peek`) and for a card that never was.
    pub(in crate::workspace) peek: Option<Peek>,
}

impl Entry {
    /// A card that was never read, of a change of the working tree, of an older turn or of a commit.
    pub(in crate::workspace) fn new(src: Src, count: Option<diff::Count>) -> Entry {
        let (path, mark, from, scope) = match &src {
            Src::Change(change, scope) => (change.path.clone(), change.mark, change.from.clone(), *scope),
            Src::Turn(_, file) => (file.change.path.clone(), super::super::card::turn_group::mark_of(file.change.kind), file.change.from.clone(), None),
            Src::Commit { path, kind, .. } => (path.clone(), super::super::card::commit_page::mark(*kind), None, None),
            Src::Compare { path, kind, before, .. } => (path.clone(), super::super::card::commit_page::mark(*kind), before.clone(), None),
        };
        Entry { src, path, mark, from, scope, count, folded: false, peek: None }
    }

    pub(in crate::workspace) fn key(&self) -> Key {
        Key { path: self.path.clone(), part: part_of(self.scope) }
    }

    /// The card without what was read of its change: what a card that has to stay although its file has left the list is made again from.
    pub(in crate::workspace) fn bare(&self) -> Entry {
        Entry {
            src: self.src.clone(),
            path: self.path.clone(),
            mark: self.mark,
            from: self.from.clone(),
            scope: self.scope,
            count: self.count,
            folded: self.folded,
            peek: None,
        }
    }
}

/// Where the person was in a list: the card whose head was at the top, and how far under that head the top of the lines was.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::workspace) struct Place {
    pub(in crate::workspace) key: Key,
    pub(in crate::workspace) offset: f32,
}

/// What a list that is put away is kept as, for as long as the window runs: where the person was, and which cards they folded.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::workspace) struct Kept {
    pub(in crate::workspace) place: Option<Place>,
    pub(in crate::workspace) folded: Vec<Key>,
}

/// The most lists whose place is kept: a window that was used for long does not hold the place of every review it ever opened.
pub(in crate::workspace) const MOST_PLACES: usize = 40;

/// What a window keeps of the lists that were put away: for each project and kind of list, the place and the folds that it had.
#[derive(Default)]
pub(in crate::workspace) struct Places {
    kept: Vec<((PathBuf, Of), Kept)>,
}

impl Places {
    /// Keeps what a list holds when it is put away; the oldest of the lists that are kept goes when there are too many.
    pub(in crate::workspace) fn put(&mut self, root: PathBuf, of: Of, kept: Kept) {
        self.kept.retain(|(at, _)| *at != (root.clone(), of.clone()));
        self.kept.push(((root, of), kept));
        if self.kept.len() > MOST_PLACES {
            self.kept.remove(0);
        }
    }

    /// What a list of this project and kind kept, when it was put away.
    pub(in crate::workspace) fn get(&self, root: &Path, of: &Of) -> Option<&Kept> {
        self.kept.iter().find(|((at, kind), _)| at == root && kind == of).map(|(_, kept)| kept)
    }
}

/// How the list stood when it was last drawn: the card at its top, how far into that card the top of the list was, and how tall the room of the list was, all in design points (the
/// cards that are drawn by the next frame ask it for which of their rows are near the eye).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::workspace) struct View {
    pub(in crate::workspace) top: usize,
    pub(in crate::workspace) offset: f32,
    pub(in crate::workspace) height: f32,
    /// How far under the top of the list the card after the top one begins, once it was measured: the head that stays at the top is pushed up by it.
    pub(in crate::workspace) next: Option<f32>,
}

/// The list.
pub(in crate::workspace) struct Pile {
    pub(in crate::workspace) root: PathBuf,
    pub(in crate::workspace) of: Of,
    pub(in crate::workspace) entries: Vec<Entry>,
    /// The cards, as the list element measures and draws them.
    pub(in crate::workspace) list: ListState,
    /// The current card: the one whose head is at the top of the list (or the one that has to stay current while a note is being written in it).
    pub(in crate::workspace) at: usize,
    /// How the list stood when it was last drawn.
    pub(in crate::workspace) view: std::cell::Cell<View>,
    /// When the list was last made again from the Changes list.
    pub(in crate::workspace) followed: std::cell::Cell<Option<Instant>>,
    /// The findings of the reviews that stand in this list, each on the card of the file it names (`finding_view`); made again with every frame.
    pub(in crate::workspace) findings: std::cell::RefCell<Vec<super::finding_view::Placed>>,
    /// What each card had of the findings when it was last measured, so that one that gained or lost a finding is measured again.
    pub(in crate::workspace) found: std::cell::RefCell<Vec<u64>>,
    /// The card that the list element is building now: a row that is built for it knows whose it is when the pointer moves over it later.
    pub(in crate::workspace) drawing: std::cell::Cell<usize>,
    /// The card that the person chose (a press in it, a click in the Changes list, `[` and `]`): where the list ends before it can be brought to the top, it stays the current one while it is in sight.
    pub(in crate::workspace) asked: Option<usize>,
}

impl Pile {
    pub(in crate::workspace) fn new(root: PathBuf, of: Of, entries: Vec<Entry>, at: usize) -> Pile {
        let list = ListState::new(entries.len(), ListAlignment::Top, px(400.0));
        let at = at.min(entries.len().saturating_sub(1));
        Pile {
            root,
            of,
            entries,
            list,
            at,
            view: std::cell::Cell::new(View::default()),
            followed: std::cell::Cell::new(None),
            findings: Default::default(),
            found: Default::default(),
            drawing: Default::default(),
            asked: None,
        }
    }

    pub(in crate::workspace) fn keys(&self) -> Vec<Key> {
        self.entries.iter().map(Entry::key).collect()
    }

    /// How many files the list has: a file that stands in it by two cards (the part that is staged and the part that is not) is one, as it is in the Changes list.
    pub(in crate::workspace) fn files(&self) -> usize {
        let mut seen = std::collections::HashSet::new();
        self.entries.iter().filter(|entry| seen.insert(entry.path.as_str())).count()
    }

    pub(in crate::workspace) fn position(&self, key: &Key) -> Option<usize> {
        self.entries.iter().position(|entry| entry.key() == *key)
    }

    /// The card whose head is at the top of the list now: the item that the top of the list is in.
    pub(in crate::workspace) fn top(&self) -> usize {
        self.list.logical_scroll_top().item_ix.min(self.entries.len().saturating_sub(1))
    }

    /// Where the person is: the card at the top and how far into it the top of the list is.
    pub(in crate::workspace) fn place(&self) -> Option<Place> {
        let top = self.list.logical_scroll_top();
        let entry = self.entries.get(top.item_ix)?;
        Some(Place { key: entry.key(), offset: crate::scale::design(f32::from(top.offset_in_item)).max(0.0) })
    }

    /// What this list keeps when it is put away.
    pub(in crate::workspace) fn kept(&self) -> Kept {
        Kept { place: self.place(), folded: self.entries.iter().filter(|entry| entry.folded).map(Entry::key).collect() }
    }

    /// Brings the list to a place: the card with the key, `offset` under the top of it. A card that is not in the list any more is the first one. Whether the card was found.
    pub(in crate::workspace) fn go_to_place(&self, place: &Place) -> bool {
        let found = self.position(&place.key);
        self.list.scroll_to(ListOffset { item_ix: found.unwrap_or(0), offset_in_item: crate::scale::px(if found.is_some() { place.offset } else { 0.0 }) });
        found.is_some()
    }

    /// The cards that are on the screen now, as the list element measured them when it last drew: from the top one down to the last that begins above the foot of the list.
    pub(in crate::workspace) fn visible(&self) -> Range<usize> {
        let top = self.top();
        let foot = self.list.viewport_bounds().bottom();
        let mut end = top + 1;
        while end < self.entries.len() && self.list.bounds_for_item(end).is_some_and(|bounds| bounds.top() < foot) {
            end += 1;
        }
        top..end.min(self.entries.len())
    }

    /// Whether the list is scrolled as far as it goes: what is left under the room of the list is nothing. A list that is shorter than its room is always at its end.
    pub(in crate::workspace) fn at_end(&self) -> bool {
        let scrolled = -f32::from(self.list.scroll_px_offset_for_scrollbar().y);
        let most = f32::from(self.list.max_offset_for_scrollbar().y);
        scrolled >= most - 2.0
    }

    /// Brings the card `ix` to the top of the list: its head stands where the list begins.
    pub(in crate::workspace) fn go_to(&self, ix: usize) {
        if ix < self.entries.len() {
            self.list.scroll_to(ListOffset { item_ix: ix, offset_in_item: px(0.0) });
        }
    }
}

/// Whether the card that the person chose stays the current one although it is not the card at the top: the list ends before that card can be brought there (`at_end`), and it is in sight
/// (`seen`). A list that can still move takes the card at its top for the current one, as it does for every card that was not chosen.
pub(in crate::workspace) fn asked_stays(asked: Option<usize>, at: usize, seen: &Range<usize>, at_end: bool) -> bool {
    at_end && asked == Some(at) && seen.contains(&at)
}

/// How a list of cards that was `old` becomes the list `new`, as the one stretch of the list that the list element has to be told of (`ListState::splice`): the cards that stand the same at
/// the start and at the end are kept, and what is between is replaced. None where the two are the same.
pub(in crate::workspace) fn splice_plan(old: &[Key], new: &[Key]) -> Option<(Range<usize>, usize)> {
    let before = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let room = old.len().min(new.len()) - before;
    let after = old.iter().rev().zip(new.iter().rev()).take(room).take_while(|(a, b)| a == b).count();
    let old_range = before..old.len() - after;
    let new_count = new.len() - before - after;
    (!old_range.is_empty() || new_count > 0).then_some((old_range, new_count))
}

/// Where the person goes on when the card that they are in has no card of its own in the list that was made again, and the file is in it by another part: what was left to stage is staged
/// now, so the Staged card is the file and the card of what was left is empty. The place in `fresh` of the card that takes its place, or none where the file is not in the list at all.
pub(in crate::workspace) fn heir_of(current: &Key, fresh: &[Key]) -> Option<usize> {
    fresh.iter().position(|key| key.path == current.path)
}

/// The cards of a list that changed, taken from the old ones where the same file is still there (its read change, its fold) and made new where it is not.
pub(in crate::workspace) fn carry_over(old: Vec<Entry>, new: Vec<Entry>) -> Vec<Entry> {
    let mut old: HashMap<Key, Entry> = old.into_iter().map(|entry| (entry.key(), entry)).collect();
    new.into_iter()
        .map(|fresh| match old.remove(&fresh.key()) {
            Some(mut kept) => {
                // What git says now: the mark and where a renamed file was from; the change that was read stays until it is read again.
                kept.mark = fresh.mark;
                kept.from = fresh.from;
                kept.src = fresh.src;
                kept.count = fresh.count;
                kept
            }
            None => fresh,
        })
        .collect()
}

/// Which cards are let go of when more than `MOST_WARM` are read: the ones farthest from `near`, never `near` itself and never one for which `keep` says so. Their numbers.
pub(in crate::workspace) fn let_go(warm: &[usize], near: usize, keep: impl Fn(usize) -> bool) -> Vec<usize> {
    if warm.len() <= MOST_WARM {
        return Vec::new();
    }
    let mut far: Vec<usize> = warm.iter().copied().filter(|ix| *ix != near && !keep(*ix)).collect();
    far.sort_by_key(|ix| std::cmp::Reverse(ix.abs_diff(near)));
    far.truncate(warm.len() - MOST_WARM);
    far
}
