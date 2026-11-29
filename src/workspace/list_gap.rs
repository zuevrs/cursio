//! The hole that the list opens for the tabs that are carried (his A1065a, `b3346`). While a row is in the air the list is laid out the way Rex Beta lays out a row
//! that is being reordered (the names of its code only, `ReorderDrag`: a working `order`, a source and a destination index, the rows that move aside): the carried rows are
//! not in the list, the rest stand in their order with ONE hole, as high as the carried rows were, at the place where a drop would put them, and the rows that the hole
//! passes slide by the height it grows or shrinks by (`glide::ROW_GLIDE`, the list's own move: the strip's gap has its own in `tab_gap.rs`). Where the carried row stood IS the hole in the
//! first frame, so nothing moves when it is picked up, and a carry that ends with nothing moved goes back to that place the same way. The hole is where a drop lands: it is
//! the drop target of its own, and a pointer that is over it (and so over no row) leaves it where it was.
//!
//! The line of a move (`side-line-N`) is the old way of saying the same, and it stays only where a hole cannot be: a row that has helpers under it or stands under a Manager
//! (its place in the family is the nest's), a group whose rows are not in the order of the tabs, and a carry that would cross from the pinned tabs to the rest.
//!
//! The model is here with no window in it (`ListGap`, `HoleAt`, the two places `own_slot` and `slot_for`), and so is how each frame reads it (`Holes`); the window's part is
//! at the end of the file.

use super::glide::{ROW_GLIDE, along};
use super::tab_hook::{Carry, Hook, landing};
use super::*;
use crate::sidebar::{Row, Section};
use crate::sidebar_nest::{Nest, nest_of};
use std::path::PathBuf;
use std::time::Instant;

/// A share of a hole that is less than this is gone: the row under it is drawn as if there were none.
const SHARE_LEAST: f32 = 0.002;

/// What puts a row into a group of the list: the pinned group is one for every project (`sidebar::sections_in`), and a project is its folder.
pub(super) type GroupKey = (bool, Option<PathBuf>);

/// Where in the list a hole stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum HoleAt {
    /// Right over the row of this tab.
    Before(u64),
    /// At the end of a group, under its last row.
    EndOf(GroupKey),
}

/// One group of the list as a carry reads it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Listed {
    pub(super) key: GroupKey,
    /// The tabs of its rows, top to bottom, and for each whether a hole may stand next to its row: it is a row of its own (no helpers under it, not a helper) in a group that
    /// is in the order of the tabs.
    pub(super) rows: Vec<(u64, bool)>,
}

/// The rows of a group that stay in the list while `carried` are away from it, top to bottom.
fn staying(group: &Listed, carried: &[u64]) -> Vec<u64> {
    group.rows.iter().map(|(tab, _)| *tab).filter(|tab| !carried.contains(tab)).collect()
}

fn group_of(groups: &[Listed], tab: u64) -> Option<&Listed> {
    groups.iter().find(|group| group.rows.iter().any(|(row, _)| *row == tab))
}

/// Whether every one of `tabs` is listed as a row of its own.
pub(super) fn all_plain(groups: &[Listed], tabs: &[u64]) -> bool {
    tabs.iter().all(|tab| group_of(groups, *tab).is_some_and(|group| group.rows.iter().any(|(row, plain)| row == tab && *plain)))
}

/// Where the hole stands while the carried rows are where they were: right over the next row of the group that stays, or at the end of the group. `anchor` is the carried
/// row that was taken up.
pub(super) fn own_slot(groups: &[Listed], carried: &[u64], anchor: u64) -> Option<HoleAt> {
    let group = group_of(groups, anchor)?;
    let at = group.rows.iter().position(|(tab, _)| *tab == anchor)?;
    let next = group.rows[at + 1..].iter().map(|(tab, _)| *tab).find(|tab| !carried.contains(tab));
    Some(next.map_or_else(|| HoleAt::EndOf(group.key.clone()), HoleAt::Before))
}

/// Where the carried rows stood, as the places that a hole has in the frame in which they are picked up, and how much of the whole hole each place has. The place of a carried row is where `own_slot`
/// puts the hole for it (right over the next row of its group that stays, or at the end of the group), and a place has the share of the height that the rows which stood in it had (`heights`: each
/// carried tab and how high its row is, with the lines of its pane under it). One row, or rows that stood side by side, have ONE place and all of the hole in it. A block of rows that were not
/// neighbours has a place for each stretch of them, so that the rows between them stay where they are when the block is picked up (`ListGap::standing_in`), and the hole is made one by gliding.
/// None where no height is known or a carried row has no place.
pub(super) fn own_places(groups: &[Listed], carried: &[u64], heights: &[(u64, f32)]) -> Option<Vec<(HoleAt, f32)>> {
    let total: f32 = heights.iter().filter(|(tab, _)| carried.contains(tab)).map(|(_, height)| *height).sum();
    if total <= 0.0 {
        return None;
    }
    let mut places: Vec<(HoleAt, f32)> = Vec::new();
    for (tab, height) in heights.iter().filter(|(tab, _)| carried.contains(tab)) {
        let slot = own_slot(groups, carried, *tab)?;
        match places.iter_mut().find(|(known, _)| *known == slot) {
            Some((_, high)) => *high += *height,
            None => places.push((slot, *height)),
        }
    }
    for (_, high) in &mut places {
        *high /= total;
    }
    Some(places)
}

/// Where the hole stands for a drop above the row of `tab` (`after` false) or under it: the rows that stay are counted without the carried ones. None for a row that is
/// carried itself and for one that is not a row of its own.
pub(super) fn slot_for(groups: &[Listed], carried: &[u64], tab: u64, after: bool) -> Option<HoleAt> {
    if carried.contains(&tab) {
        return None;
    }
    let group = group_of(groups, tab)?;
    if !group.rows.iter().any(|(row, plain)| *row == tab && *plain) {
        return None;
    }
    let rows = staying(group, carried);
    let at = rows.iter().position(|row| *row == tab)?;
    Some(rows.get(at + usize::from(after)).map_or_else(|| HoleAt::EndOf(group.key.clone()), |next| HoleAt::Before(*next)))
}

/// How many rows stand above the hole at `slot` while the carried rows are away, the groups counted down the list as one.
fn slot_index(groups: &[Listed], carried: &[u64], slot: &HoleAt) -> Option<usize> {
    let mut above = 0;
    for group in groups {
        let rows = staying(group, carried);
        match slot {
            HoleAt::Before(tab) => {
                if let Some(at) = rows.iter().position(|row| row == tab) {
                    return Some(above + at);
                }
            }
            HoleAt::EndOf(key) if *key == group.key => return Some(above + rows.len()),
            HoleAt::EndOf(_) => {}
        }
        above += rows.len();
    }
    None
}

/// Where the hole goes while the pointer rests in the middle of the row of `tab`, which the carried agent could still be added under (the hold has not run its time): right
/// beside that row, on the side that the hole is on now (`now`), and whether that is under it. The row then does not move from under the pointer, and the hold can run.
pub(super) fn near_slot(groups: &[Listed], carried: &[u64], tab: u64, now: &HoleAt) -> Option<(HoleAt, bool)> {
    let above = slot_for(groups, carried, tab, false)?;
    let below = slot_for(groups, carried, tab, true)?;
    let (here, row) = (slot_index(groups, carried, now)?, slot_index(groups, carried, &above)?);
    Some(if here <= row { (above, false) } else { (below, true) })
}

/// The hole of a carry, and how it moves from one place to the next. Its height is shared out between the places it has been at lately: a place that it left shrinks while the
/// one it goes to grows, and the shares always add up to one, so the list is as long during a move as it is before and after.
#[derive(Clone, Debug)]
pub(super) struct ListGap {
    /// The tabs that are carried.
    pub(super) carried: Vec<u64>,
    /// The tabs of the window in their order when the carry began: a drop that moved one of them ends the gap, because the rows are where the drop put them.
    pub(super) order: Vec<u64>,
    /// Where the hole stands while the carried rows are where they were.
    pub(super) own: HoleAt,
    /// Where the hole is going to stand.
    pub(super) at: HoleAt,
    /// What a drop on the hole does: the tab whose row it is beside, and whether it is under it.
    pub(super) drop: Option<(u64, bool)>,
    /// The carry is over and nothing moved: the hole goes back to where it began, and the gap is gone once it is there.
    pub(super) closing: bool,
    /// How much of the hole each place had when `at` was chosen, from the one before.
    from: Vec<(HoleAt, f32)>,
    /// How much of the hole each place is going to have: the whole of it at `at` while the carry is on, and the shares of `home` once it is given up.
    end: Vec<(HoleAt, f32)>,
    /// The places that the carried rows were taken from, and the share of each: where the hole closes to when the carry is given up, so that the rows between them are where the list puts them when
    /// the gap is over. One place for rows that stood side by side, a place for each stretch of a block that did not (`standing_in`).
    home: Vec<(HoleAt, f32)>,
    since: Instant,
}

impl ListGap {
    pub(super) fn new(carried: Vec<u64>, order: Vec<u64>, own: HoleAt, now: Instant) -> Self {
        ListGap { carried, order, at: own.clone(), from: vec![(own.clone(), 1.0)], end: vec![(own.clone(), 1.0)], home: vec![(own.clone(), 1.0)], own, drop: None, closing: false, since: now }
    }

    /// The carried rows stood in these `places` when they were picked up (`own_places`): the hole begins in each of them, as high as the rows that stood there, and the list closes it to the one at `own`
    /// by gliding, as it does for a hole that moves. The rows between two that are carried and are not neighbours keep their places in the first frame.
    pub(super) fn standing_in(self, places: Vec<(HoleAt, f32)>) -> Self {
        ListGap { from: places.clone(), home: places, ..self }
    }

    /// How far along its way the last change is: 0 at its start, 1 at its end, and 1 at once where motion is not wanted.
    fn progress(&self, now: Instant) -> f32 {
        if widgets::moves() { along(ROW_GLIDE, now.saturating_duration_since(self.since)) } else { 1.0 }
    }

    /// The hole is still on its way.
    pub(super) fn sliding(&self, now: Instant) -> bool {
        widgets::moves() && now.saturating_duration_since(self.since) < ROW_GLIDE.time
    }

    fn share_at(&self, slot: &HoleAt, t: f32) -> f32 {
        let share_in = |places: &[(HoleAt, f32)]| places.iter().find(|(known, _)| known == slot).map_or(0.0, |(_, share)| *share);
        let (start, end) = (share_in(&self.from), share_in(&self.end));
        start + (end - start) * t
    }

    pub(super) fn shares_at(&self, t: f32) -> Vec<(HoleAt, f32)> {
        let mut slots: Vec<&HoleAt> = self.from.iter().map(|(slot, _)| slot).collect();
        for (slot, _) in &self.end {
            if !slots.contains(&slot) {
                slots.push(slot);
            }
        }
        slots.into_iter().map(|slot| (slot.clone(), self.share_at(slot, t))).filter(|(_, share)| *share > SHARE_LEAST).collect()
    }

    /// How much of the hole each place has now.
    pub(super) fn shares(&self, now: Instant) -> Vec<(HoleAt, f32)> {
        self.shares_at(self.progress(now))
    }

    /// The hole is to stand at `slot` and a drop on it does `drop`. A change of place starts from what every place has now, so that a pointer that turns back in the middle of a
    /// move makes no jump.
    pub(super) fn aim(&mut self, slot: HoleAt, drop: Option<(u64, bool)>, now: Instant) -> bool {
        let t = self.progress(now);
        self.aim_at(slot, drop, now, t)
    }

    pub(super) fn aim_at(&mut self, slot: HoleAt, drop: Option<(u64, bool)>, now: Instant, t: f32) -> bool {
        self.drop = drop;
        // Going where it is going already is no change; a hole that is on its way home, to the places of the rows that were carried, is going to no one place.
        if slot == self.at && self.end.len() == 1 && self.end[0].0 == slot {
            return false;
        }
        self.from = self.shares_at(t);
        self.at = slot.clone();
        self.end = vec![(slot, 1.0)];
        self.since = now;
        true
    }

    /// The carry is over and no tab moved: the hole goes back to the places that the carried rows were taken from (`home`), by the move of the hole itself, so that the rows between them are not
    /// moved at the last: a block of rows that were not neighbours opens its hole in each of their places again, and the hole is over once the rows are where the list lays them out. It says
    /// whether there is still something to draw (the hole on its way, or already there and about to be let go of, which the caller does by the next frame).
    pub(super) fn close(&mut self, now: Instant) -> bool {
        self.closing = true;
        self.drop = None;
        let on_the_way = self.end != self.home;
        if on_the_way {
            self.from = self.shares_at(self.progress(now));
            self.at = self.own.clone();
            self.end = self.home.clone();
            self.since = now;
        }
        on_the_way || self.sliding(now)
    }

    /// A carry takes the gap up again while it is closing: the hole is to be one again, at the place that it was going to.
    pub(super) fn reopen(&mut self, now: Instant) {
        if !std::mem::take(&mut self.closing) {
            return;
        }
        let one = vec![(self.at.clone(), 1.0)];
        if self.end != one {
            self.from = self.shares_at(self.progress(now));
            self.end = one;
            self.since = now;
        }
    }
}

/// How faint a row is at the moment it is put down, before it comes up to full strength.
pub(super) const SETTLE_FROM: f32 = 0.35;

/// The rows that were let go of last, which let-go that was and when. They come into their places by a short fade that begins again for each let-go, and only while it
/// lasts: a row that is scrolled away and back later is drawn as any other.
#[derive(Clone, Debug, Default)]
pub(super) struct Settled {
    pub(super) tabs: Vec<u64>,
    pub(super) serial: u64,
    pub(super) since: Option<Instant>,
}

impl Settled {
    /// `tabs` were let go of at `now`.
    pub(super) fn let_go(&mut self, tabs: Vec<u64>, now: Instant) {
        self.tabs = tabs;
        self.serial += 1;
        self.since = Some(now);
    }

    /// Which let-go the row of `tab` is still settling from at `now`, if it is.
    pub(super) fn serial_of(&self, tab: u64, now: Instant) -> Option<u64> {
        let since = self.since?;
        (self.tabs.contains(&tab) && now.saturating_duration_since(since) < widgets::FADE * 2).then_some(self.serial)
    }
}

/// What the list reads of the gap in one frame.
#[derive(Clone, Debug)]
pub(super) struct Holes {
    carried: Vec<u64>,
    /// How high the hole is when it is whole: the carried rows and the lines of their panes under them.
    height: f32,
    shares: Vec<(HoleAt, f32)>,
    live: HoleAt,
    /// The hole stands where the line of the pointer's row would be, so that line is not drawn.
    pub(super) covers: bool,
    /// The hole is still on its way: the list asks for the next frame.
    pub(super) sliding: bool,
    /// The carried tab that is in front, and how high its row alone is: the plate that is under the row in front stands at the hole.
    pub(super) front: Option<(u64, f32)>,
}

impl Holes {
    pub(super) fn is_carried(&self, tab: u64) -> bool {
        self.carried.contains(&tab)
    }

    /// How high the hole at `slot` is now: nothing where there is none.
    pub(super) fn height_at(&self, slot: &HoleAt) -> f32 {
        self.shares.iter().find(|(known, _)| known == slot).map_or(0.0, |(_, share)| share * self.height)
    }

    /// The hole at `slot` is the one a drop lands in.
    pub(super) fn is_live(&self, slot: &HoleAt) -> bool {
        self.live == *slot
    }
}

/// What the pointer says about where the hole should be.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Wanted {
    /// Nothing is said (the pointer is in the hole, in the middle of a row that takes the tab, or between rows): the hole stays.
    Keep,
    /// A drop would change nothing, or is refused, or would be made where a line is the way to say it: the hole is where the carried rows were.
    Own,
    /// Here, and a drop on it does this.
    Slot(HoleAt, (u64, bool)),
}

/// What a state of the drop asks of the hole while the pointer is over the row of `tab`: `same_kind` says that the carried rows and that row are both pinned or both not.
pub(super) fn hole_for(hook: &Hook, tab: u64, same_kind: bool, listed: &[Listed], carried: &[u64], now: &HoleAt) -> Wanted {
    match hook {
        Hook::Takes(..) | Hook::Makes(..) => Wanted::Keep,
        // A refused hold has no hole of its own: a hole that stayed where the earlier `Move` put it would stand under the pointer, and a drop would land in it and move the tab with no
        // word said. The hole goes home, the row is under the pointer again, and a drop on it meets the refusal (`hook_drop`), which says why and moves nothing.
        Hook::Idle | Hook::Refuses(_) => Wanted::Own,
        Hook::Move { after } => match slot_for(listed, carried, tab, *after).filter(|_| same_kind) {
            Some(slot) => Wanted::Slot(slot, (tab, *after)),
            None => Wanted::Own,
        },
        // The middle of a row that the agent could be added under: the row stays where it is, so that the hold can run.
        Hook::Holds { .. } | Hook::HoldsMake { .. } => match near_slot(listed, carried, tab, now).filter(|_| same_kind) {
            Some((slot, after)) => Wanted::Slot(slot, (tab, after)),
            None => Wanted::Own,
        },
    }
}

impl Workspace {
    /// The tabs that go with the one that is taken up: the chosen ones as one block when it is chosen (`block_of`), else itself.
    pub(super) fn carried_with(&self, id: u64) -> Vec<u64> {
        self.block_of(id)
    }

    /// The groups of the list as a carry reads them.
    fn listed_groups(rows: &[Row], sections: &[Section]) -> Vec<Listed> {
        sections
            .iter()
            .flat_map(|section| section.groups.iter())
            .map(|group| {
                let places: Vec<usize> = group.rows.iter().map(|at| rows[*at].place).collect();
                let in_order = places.windows(2).all(|pair| pair[0] < pair[1]);
                let rows = group.rows.iter().enumerate().map(|(n, at)| (rows[*at].tab, in_order && *nest_of(group, n) == Nest::Alone)).collect();
                Listed { key: (group.pinned, group.project.clone()), rows }
            })
            .collect()
    }

    /// What the pointer asks of the hole: where the line would be drawn, the hole is. `now` is where the hole stands at the moment, `in_list` whether the pointer is over the list.
    fn hole_wanted(&self, carry: &Carry, hook: Option<&Hook>, listed: &[Listed], carried: &[u64], now: &HoleAt, in_list: bool) -> Wanted {
        // A heading that is lit takes the drop (`heading_tab_drop`), and two places that would take it are one too many: the hole goes home, so that the heading is the only one that is shown.
        if in_list && self.sidebar.project_over.is_some() {
            return Wanted::Own;
        }
        // Over no row: in the hole, between two rows or at a heading nothing is said and the hole stays; out of the list a drop does nothing, and the hole goes home to say so.
        let Some(over) = carry.over else { return if in_list { Wanted::Keep } else { Wanted::Own } };
        let Some(hook) = hook else { return Wanted::Keep };
        // A pinned tab stays among the pinned and one that is not among the rest: across the two the line is the old answer.
        let kind = |id: u64| self.tabs.iter().find(|tab| tab.id == id).map(|tab| tab.pinned);
        let same_kind = carried.first().is_some_and(|first| kind(*first) == kind(over.tab));
        hole_for(hook, over.tab, same_kind, listed, carried, now)
    }

    /// Which side of the row of `tab` the hole is on while it is beside that row: a drop on the row goes where the hole is, so that what is done is what was shown.
    pub(super) fn hole_side(&self, tab: u64) -> Option<bool> {
        let gap = self.sidebar.list_gap.borrow();
        gap.as_ref().filter(|gap| !gap.closing).and_then(|gap| gap.drop).filter(|(row, _)| *row == tab).map(|(_, after)| after)
    }

    /// What the list reads of the carry in this frame: which rows are away, where the hole stands and how much of it each place has. None where there is no hole (nothing is
    /// carried, or what is carried has to be shown by the line).
    pub(super) fn list_holes(&self, rows: &[Row], sections: &[Section], hook: Option<&Hook>, in_list: bool, cx: &gpui_kit::App) -> Option<Holes> {
        let now = widgets::now();
        let mut cell = self.sidebar.list_gap.borrow_mut();
        let order: Vec<u64> = self.tabs.iter().map(|tab| tab.id).collect();
        let listed = Self::listed_groups(rows, sections);
        let Some(carry) = self.sidebar.carry.as_ref() else {
            // Nothing is carried now. A drop that moved a tab left the rows where the hole was, and the gap is over with it; one that moved nothing has the hole go back.
            let gap = cell.as_mut()?;
            if gap.order != order || !widgets::moves() || !gap.close(now) {
                let carried = gap.carried.clone();
                *cell = None;
                self.sidebar.settled.borrow_mut().let_go(carried, now);
                return None;
            }
            let gap = gap.clone();
            return Some(self.holes_of(&gap, rows, false, now, cx));
        };
        let carried: Vec<u64> = self.carried_with(carry.tab).into_iter().filter(|tab| group_of(&listed, *tab).is_some()).collect();
        let own = own_slot(&listed, &carried, carry.tab).filter(|_| carried.contains(&carry.tab) && all_plain(&listed, &carried));
        let Some(own) = own else {
            *cell = None;
            return None;
        };
        if cell.as_ref().is_some_and(|gap| gap.carried != carried || gap.order != order) {
            *cell = None;
        }
        let gap = cell.get_or_insert_with(|| {
            let gap = ListGap::new(carried.clone(), order.clone(), own.clone(), now);
            // Each carried row's place is a place of the hole in the first frame (`own_places`): the rows between two that were not neighbours do not jump when the block is picked up.
            let heights: Vec<(u64, f32)> = rows.iter().filter(|row| carried.contains(&row.tab)).map(|row| (row.tab, self.side_row_height(row, cx) + self.side_each_height(row))).collect();
            match own_places(&listed, &carried, &heights) {
                Some(places) => gap.standing_in(places),
                None => gap,
            }
        });
        gap.own = own.clone();
        // A hole that goes home to one place goes to the place that is the rows' own now, as it did when it went to `own`.
        if gap.home.len() == 1 {
            gap.home = vec![(own.clone(), 1.0)];
        }
        gap.reopen(now);
        let covers = match self.hole_wanted(carry, hook, &listed, &carried, &gap.at, in_list) {
            Wanted::Keep => false,
            Wanted::Own => {
                gap.aim(own, None, now);
                false
            }
            Wanted::Slot(slot, drop) => {
                gap.aim(slot, Some(drop), now);
                true
            }
        };
        let gap = gap.clone();
        Some(self.holes_of(&gap, rows, covers, now, cx))
    }

    fn holes_of(&self, gap: &ListGap, rows: &[Row], covers: bool, now: Instant, cx: &gpui_kit::App) -> Holes {
        let (mut height, mut front) = (0.0, None);
        for row in rows.iter().filter(|row| gap.carried.contains(&row.tab)) {
            let own = self.side_row_height(row, cx);
            height += own + self.side_each_height(row);
            if row.front {
                front = Some((row.tab, own));
            }
        }
        Holes { carried: gap.carried.clone(), height, shares: gap.shares(now), live: gap.at.clone(), covers, sliding: gap.sliding(now), front }
    }

    /// The hole, `height` high. The one that a drop lands in takes the drop itself (the pointer is over it, and over no row); one that is on its way out is a space.
    pub(super) fn side_hole(&self, height: f32, live: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let hole = div().w_full().h(px(height)).flex_none();
        if !live {
            return hole.into_any_element();
        }
        let hole = hole.on_drop(cx.listener(|this, carried: &DraggedTab, _, cx| {
            cx.stop_propagation();
            this.drop_on_hole(carried, cx);
        }));
        probe::named(hole, || "side-hole".to_string()).into_any_element()
    }

    /// A tab let go over the hole: it goes where the hole is, by what the pointer last said about the row beside it. A hole that is at the tab's own place moves nothing.
    pub(super) fn drop_on_hole(&mut self, carried: &DraggedTab, cx: &mut Context<Self>) {
        self.sidebar.carry = None;
        let drop = self.sidebar.list_gap.borrow().as_ref().and_then(|gap| gap.drop);
        if let Some((over, after)) = drop.and_then(|(tab, after)| self.tabs.iter().position(|row| row.id == tab).map(|at| (at, after))) {
            self.drop_move(carried.id, over, after, cx);
        } else {
            cx.notify();
        }
    }

    /// A tab let go beside the row at `at` (above it, or under it with `after`): it goes there, and joins the group that the row is in.
    pub(super) fn drop_move(&mut self, id: u64, at: usize, after: bool, cx: &mut Context<Self>) {
        let block = self.block_of(id);
        if block.len() > 1 {
            self.drop_block_among(&block, at + usize::from(after), at, cx);
            return;
        }
        let Some(from) = self.tabs.iter().position(|tab| tab.id == id) else { return };
        let to = landing(from, at, after).min(self.tabs.len().saturating_sub(1));
        self.drop_tab_among(id, to, at, cx);
    }
}
