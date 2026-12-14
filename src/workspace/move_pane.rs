//! A pane moved: to another tab, out to a tab of its own, or against another pane of its tab. By the menu of the pane, or by carrying
//! its header and dropping it where it should go. Only the arrangement of the tabs changes: the pane is the same pane (its program runs
//! on, and the rail, which knows panes by their number, still finds it), and the server, which knows panes and not tabs, is told
//! nothing. How the trees are cut and joined is `layout::move_pane`; this is the window's side of it. A window is one computer's,
//! so every tab it has is on the same computer as the pane: a pane of another computer can only go to a tab of that computer.

use super::menus::MenuLine;
use super::*;
use crate::layout::{Place, Refused, Side};

/// A pane's header, carried.
#[derive(Clone)]
pub(super) struct DraggedPane {
    pub id: PaneId,
    pub label: SharedString,
}

/// How many other tabs the menu of a pane lists to move it to; with more, the rest are a drag away.
const MENU_TABS: usize = 12;

/// How long a tab's name may be in the menu of a pane.
const MENU_NAME: usize = 30;

/// What the line of a tab says at its end when the pane is all that tab has: the move takes the tab with it.
pub(super) const CLOSES_TAB: &str = tr_const!("closes tab");

/// The word a side of a pane goes by in the names the scripts know its drop zone by.
pub(super) fn side_word(side: Side) -> &'static str {
    match side {
        Side::Left => "left",
        Side::Right => "right",
        Side::Up => "top",
        Side::Down => "bottom",
    }
}

/// Where the tab that a pane breaks out into stands: after the tab it came from, and not among the pinned tabs unless that one is pinned
/// (a pinned tab is first in the row, and a tab that is not pinned is not).
fn break_out_at(from: usize, pinned: usize) -> usize {
    (from + 1).max(pinned)
}

/// The pane that has the keyboard in a tab after `gone` left it: the one the keyboard was in before `gone` (`trail`: the panes in the order they had it, the newest first, as
/// `pane_trail` keeps them), so that a pane that was opened to look at something gives the keyboard back to the pane it was opened from; with no such pane in the tab, the one that was
/// after it, else the one before it.
pub(super) fn focus_after(order: &[PaneId], gone: PaneId, remaining: &[PaneId], trail: &[PaneId]) -> Option<PaneId> {
    let position = order.iter().position(|pane| *pane == gone)?;
    let came_from = trail.iter().copied().find(|pane| *pane != gone && remaining.contains(pane));
    came_from.or_else(|| order.iter().skip(position + 1).chain(order.iter().take(position).rev()).copied().find(|pane| remaining.contains(pane)))
}

/// A tab's name as the menu says it: not longer than a line of it.
fn menu_name(name: &str) -> String {
    if name.chars().count() <= MENU_NAME {
        name.to_string()
    } else {
        format!("{}\u{2026}", crate::graphemes::head(name, MENU_NAME - 1).trim_end())
    }
}

/// What the menu of a pane has to say of moving it, as lines.
#[derive(Default)]
pub(super) struct Moves {
    pub zoom: Option<MenuLine>,
    /// One line for each other tab the pane can go to, in the order of the row.
    pub tabs: Vec<MenuLine>,
    pub break_out: Option<MenuLine>,
    /// `Float pane` for a tiled pane, `Dock pane` for a float (`float::Hand`).
    pub float: Option<MenuLine>,
    /// `New floating pane` (b2273, `float/fresh.rs`): greyed with its reason where the tab keeps three floats already.
    pub new_float: Option<MenuLine>,
}

/// The names of the tabs of the list as the list says them: a name that more than one tab has is numbered, "api", "api 2", "api 3", in
/// the order of the row, so that two lines are never the same words. A number that another tab already has in its own name is skipped.
pub(super) fn numbered(names: &[String]) -> Vec<String> {
    let mut given: Vec<String> = Vec::new();
    for name in names {
        let (mut label, mut count) = (name.clone(), 1);
        while given.contains(&label) || (count > 1 && names.contains(&label)) {
            count += 1;
            label = format!("{name} {count}");
        }
        given.push(label);
    }
    given
}

impl Workspace {
    /// The tab a pane is in, by its place in the row.
    pub(super) fn tab_of_pane(&self, id: PaneId) -> Option<usize> {
        self.tabs.iter().position(|tab| self.float.holds(tab, id))
    }

    /// Every tab but the one at `from`, each with the name that a list of tabs gives it: the title that the strip and the Board say for it (`tab_titles`: `api` and `api · 2`, or what its agent was asked), so
    /// that a tab is called one thing wherever it is told, and not "api 2" here for the one that the strip calls `api · 3` (counting the others only, the number moved with the tab that the pane is in).
    /// `cut` shortens a name to the room of its list, before the last guard (`numbered`) tells apart two that still read alike.
    pub(super) fn other_tab_names(&self, from: usize, cut: impl Fn(&str) -> String, cx: &gpui_kit::App) -> Vec<(usize, String)> {
        let titles = self.tab_titles(&self.agents(cx), cx);
        let others: Vec<usize> = (0..self.tabs.len()).filter(|ix| *ix != from).collect();
        let names: Vec<String> = others.iter().map(|ix| cut(titles.get(*ix).map_or("", String::as_str))).collect();
        others.into_iter().zip(numbered(&names)).collect()
    }

    /// What the menu of a pane has besides what is done to its screen: zoom, a move to each other tab and a break out to a tab of its own (the list that "Move to…" opens), and the lines
    /// that float it.
    pub(super) fn move_lines(&self, id: PaneId, cx: &gpui_kit::App) -> Moves {
        let mut moves = Moves::default();
        let Some(from) = self.tab_of_pane(id) else {
            return moves;
        };
        let alone = self.float.panes(&self.tabs[from]).len() == 1;
        moves.zoom = self.zoom_state(id).map(|zoomed| {
            let (label, key, icon) = if zoomed { (tr!("Unzoom pane"), "unzoom", menus::picture::UNZOOM) } else { (tr!("Zoom pane"), "zoom", menus::picture::ZOOM) };
            MenuLine::new(label, key, crate::keymap::live::shown("zoom-pane"), menus::LineDo::Pane(PaneDo::Zoom)).with_icon(icon)
        });
        let hand = self.float_hand(id);
        let (float_key, float_icon) = if hand == float::Hand::Return { ("float-return", menus::picture::FLOAT_BACK) } else { ("float", menus::picture::FLOAT) };
        // A pane that can never pop out (it is the split of its tab, or a Browser) has no line to grey, beside the line that starts a float of its own; one whose tab keeps three floats already has it,
        // greyed, and the tip says why.
        moves.float = (!hand.is_never()).then(|| MenuLine {
            enabled: hand.why_not().is_none(),
            why_not: hand.why_not(),
            ..MenuLine::new(hand.words(), float_key, crate::keymap::live::shown("pop-out-pane"), menus::LineDo::Pane(PaneDo::Float)).with_icon(float_icon)
        });
        moves.new_float = self.new_float_line(id);
        for (ix, name) in self.other_tab_names(from, menu_name, cx).into_iter().take(MENU_TABS) {
            // The only pane of a tab takes the tab with it: the line says so, in plain faint words at its end, and choosing it is the
            // asking for it.
            let note = if alone { tr!(CLOSES_TAB) } else { "" };
            let tab = self.tabs[ix].id;
            moves.tabs.push(MenuLine { note, ..MenuLine::new(name, format!("move-{ix}"), "", menus::LineDo::Pane(PaneDo::MoveTo(tab))).with_icon(menus::picture::TAB) });
        }
        if !alone {
            moves.break_out = Some(MenuLine::new(tr!("New tab"), "break-out", "", menus::LineDo::Pane(PaneDo::BreakOut)).with_icon(menus::picture::NEW_TAB));
        }
        moves
    }

    /// Moves the pane `id` into the tab with the id `tab` and goes there with it: it stands to the right of the pane that has the
    /// keyboard there. `ends_tab` is the asking for the move of a pane that is all its tab has.
    pub(super) fn move_pane_to_tab(&mut self, id: PaneId, tab: u64, ends_tab: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(to) = self.tabs.iter().position(|other| other.id == tab) else {
            return;
        };
        // A float is in no tree, so it is no pane to stand beside: the one it floats over is.
        let target = self.float.lead(&self.tabs[to]);
        self.move_pane_to(id, Some(to), Place::Beside(target, Side::Right), ends_tab, window, cx);
    }

    /// A pane carried to the chip or the row of the tab at `ix`: it goes into that tab, beside the pane that has the keyboard there. The
    /// only pane of a tab takes its tab with it: the two tabs are one afterwards (Tern's "a tab's only pane onto another tab merges the
    /// two", `t2`, his word on the drop). Its own tab takes nothing: it is where it is.
    pub(super) fn drop_pane_on_tab(&mut self, id: PaneId, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(ix).map(|tab| tab.id) else {
            return;
        };
        if self.tab_of_pane(id) == Some(ix) {
            return;
        }
        self.move_pane_to_tab(id, tab, true, window, cx);
    }

    /// Whether letting the pane that is carried go on the tab at `ix` would do something: it is another tab than the pane's own.
    pub(super) fn pane_would_join(&self, ix: usize) -> bool {
        self.carrying.is_some_and(|id| self.tab_of_pane(id) != Some(ix))
    }

    /// Whether letting the pane that is carried go on the plus or on the free end of the strip would do something: it has company in its
    /// tab (a pane that is alone in its tab has a tab of its own already).
    pub(super) fn pane_would_break_out(&self) -> bool {
        self.carrying.is_some_and(|id| match self.tab_of_pane(id).and_then(|home| self.tabs.get(home)) {
            Some(tab) => self.float.panes(tab).len() > 1,
            // A card of the pile has no tab: dropped on the plus it makes one.
            None => self.is_parked(id),
        })
    }

    /// A pane carried against a side of another pane (of the tab in front): it stands there.
    pub(super) fn drop_pane_on_edge(&mut self, id: PaneId, target: PaneId, side: Side, window: &mut Window, cx: &mut Context<Self>) {
        let Some(to) = self.tab_of_pane(target) else {
            return;
        };
        self.move_pane_to(id, Some(to), Place::Beside(target, side), false, window, cx);
    }

    /// A pane carried over a corner of another pane (of the tab in front): it pops out as a float, in the corner of the TAB that is nearest to
    /// that corner of that pane (`float_model::tab_corner_for`); a float that is carried goes to that corner.
    pub(super) fn drop_pane_on_corner(&mut self, id: PaneId, target: PaneId, corner: float::Corner, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(area), Some(rect)) = (drop_preview::area_of(&self.layout), self.layout.rect_of(target)) else {
            return;
        };
        self.float_to(id, float::model::tab_corner_for(area, rect, corner), window, cx);
    }

    /// A pane carried over the middle of another pane: the two change places.
    pub(super) fn drop_pane_on_swap(&mut self, id: PaneId, target: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(to) = self.tab_of_pane(target) else {
            return;
        };
        self.move_pane_to(id, Some(to), Place::Swap(target), false, window, cx);
    }

    /// The pane `id` taken out of its tab into a tab of its own, which stands after it. A pane that is alone in its tab is in
    /// one of its own already, and nothing happens.
    pub(super) fn break_pane_out(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.move_pane_to(id, None, Place::Alone, false, window, cx);
    }

    /// The pane `id` taken out into a tab of its own that stands at `at` among the tabs that there were: before the one that was there, and `at` as many as there were tabs for the end. A drop on
    /// the strip or the list says where (`pane_place.rs`); the menu's `Break pane out to a tab` has its tab after the pane's own (`break_pane_out`). A pane that is alone in its tab has one already,
    /// and nothing moves.
    pub(super) fn break_pane_out_at(&mut self, id: PaneId, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.tabs.len();
        self.break_pane_out(id, window, cx);
        if self.tabs.len() == before + 1
            && let Some(made) = self.tabs.get(self.active).map(|tab| tab.id)
        {
            self.move_tab(made, at.min(before), cx);
            // The card that was in the hand lands in the place of the new chip, when it was let go on the strip (`strip_landing.rs`).
            let on_the_strip = self.in_strip_row(window.mouse_position());
            self.begin_landing(made, park::ghost::take_box(), on_the_strip);
        }
    }

    /// The pane of the tab at `ix` that another pane of this window began, which stands in another tab, and the pane that began it: the tab of a helper, and
    /// its Manager (`Show beside` in the tab's menu). None for a tab that is not a helper's.
    pub(super) fn helper_of_tab(&self, ix: usize) -> Option<(PaneId, PaneId)> {
        let tab = self.tabs.get(ix)?;
        let mut ids = vec![tab.focused];
        ids.extend(self.float.panes(tab).into_iter().filter(|id| *id != tab.focused));
        ids.into_iter().find_map(|id| self.manager_of_pane(id).filter(|manager| !self.float.holds(tab, *manager)).map(|manager| (id, manager)))
    }

    /// The line of the menu of the tab `tab` that brings its helper beside the helper's Manager (`Show beside claude`); none for a tab that is not a helper's.
    pub(super) fn beside_line(&self, tab: u64, cx: &gpui_kit::App) -> Option<String> {
        let ix = self.tabs.iter().position(|candidate| candidate.id == tab)?;
        let (_, manager) = self.helper_of_tab(ix)?;
        Some(tr_f!("Show beside {}", menu_name(&self.pane_name(manager, cx))))
    }

    /// The helper `id` brought beside its Manager: out of its tab into the Manager's, where the room that `kids_beside::beside` asks for is there (at most three
    /// panes in the tab, each keeping the least width and height). The tab it leaves ends if the helper was all it had. Where there is no room nothing moves and
    /// a quiet note says what the room must be, with the numbers.
    pub(super) fn bring_beside(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(manager) = self.manager_of_pane(id) else {
            return;
        };
        let (Some(from), Some(to)) = (self.tab_of_pane(id), self.tab_of_pane(manager)) else {
            return;
        };
        if from == to {
            return;
        }
        let area = self.panes_area(window);
        let Some((target, axis)) = kids_beside::beside(&self.tabs[to].root, manager, id, |pane| self.session.parent_pane(pane), area) else {
            let name = menu_name(&self.pane_name(manager, cx));
            // The sizes are made into words first: a hole with a spec is not filled from a table.
            let (width, height) = (format!("{:.0}", kids_beside::BESIDE_WIDTH), format!("{:.0}", kids_beside::BESIDE_HEIGHT));
            self.say_here(tr_f!("No room beside {name}: a tab holds three panes at most, each {width} by {height} points or more", name = name, width = width, height = height), false, cx);
            return;
        };
        let side = match axis {
            Axis::Columns => Side::Right,
            Axis::Rows => Side::Down,
        };
        self.move_pane_to(id, Some(to), Place::Beside(target, side), true, window, cx);
    }

    /// The whole of a move. `to` is the tab it goes into (the place of it in the row), or none for a tab of its own.
    pub(super) fn move_pane_to(&mut self, id: PaneId, to: Option<usize>, place: Place, ends_tab: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(from) = self.tab_of_pane(id) else {
            // A pane that is parked has no tab: a card that is dropped is dealt where the drop says.
            self.deal_parked(id, to, place, window, cx);
            return;
        };
        // A float is in no tree: it joins the tree of its own tab first (beside the pane it floats over) and the move goes on from there as
        // the move of a tiled pane; the last tiled pane of a tab that has floats docks the first float first, so that the tab keeps a tree.
        if !self.dock_float(from, id) {
            self.dock_beside_last(from, id);
        }
        if let Place::Swap(target) = place {
            self.swap_panes(id, target, window, cx);
            return;
        }
        // Within one tab it is put elsewhere in the same arrangement.
        if to == Some(from) {
            let Place::Beside(target, side) = place else {
                return;
            };
            let Ok(root) = layout::rearrange(&self.tabs[from].root, id, target, side) else {
                return;
            };
            let tab = &mut self.tabs[from];
            tab.root = root;
            tab.focused = id;
            tab.zoomed = layout::keep_zoom(tab.zoomed, &tab.root);
            self.after_move(window, cx);
            return;
        }
        let moved = match layout::move_pane(&self.tabs[from].root, to.map(|ix| &self.tabs[ix].root), id, place, ends_tab) {
            Ok(moved) => moved,
            Err(Refused::EndsTab) => {
                self.say_here(
                    tr!("This is the only pane of its tab, so moving it closes the tab: use Move to in its menu").to_string(),
                    true,
                    cx,
                );
                return;
            }
            Err(_) => return,
        };
        // The tab it goes into is found by its id from here on: the one it leaves may be gone, and the places shift.
        let into = to.map(|ix| self.tabs[ix].id);
        match moved.from {
            Some(root) => {
                let tab = &mut self.tabs[from];
                let order = tab.root.leaves();
                tab.root = root;
                let remaining = tab.root.leaves();
                if tab.focused == id {
                    tab.focused = focus_after(&order, id, &remaining, self.nav.trail.order()).unwrap_or(remaining[0]);
                }
                tab.zoomed = layout::keep_zoom(tab.zoomed, &tab.root);
            }
            // It was all that tab had: the tab ends, with nothing in it to lose (so it is not "closed").
            None => {
                let ended = self.tabs.remove(from);
                self.float.forget_tab(ended.id);
            }
        }
        match into {
            Some(tab) => {
                let Some(ix) = self.tabs.iter().position(|other| other.id == tab) else {
                    return;
                };
                let joined = &mut self.tabs[ix];
                joined.root = moved.to;
                joined.focused = id;
                // A tab that had a pane zoomed shows all of its panes again, the one that came among them.
                joined.zoomed = None;
                self.active = ix;
                self.scroll_to_tab(ix);
            }
            None => {
                let pinned = self.tabs.iter().take_while(|tab| tab.pinned).count();
                let at = break_out_at(from, pinned).min(self.tabs.len());
                let tab = self.next_tab;
                self.next_tab += 1;
                self.tabs.insert(at, Tab { id: tab, root: moved.to, focused: id, name: None, kept_with: None, pinned: false, zoomed: None });
                self.active = at;
                self.arrived = Some(tab);
                self.scroll_to_tab(at);
            }
        }
        self.after_move(window, cx);
    }

    /// The panes `id` and `target` change places, in one tab or between two: each has the room and the neighbours that the other had, and the
    /// keyboard goes with the pane that was carried. In a tab that is not the one it came from, the tab it came from keeps its shape with
    /// the other pane in the place of its own.
    fn swap_panes(&mut self, id: PaneId, target: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(from), Some(to)) = (self.tab_of_pane(id), self.tab_of_pane(target)) else {
            return;
        };
        let moved = layout::move_pane(&self.tabs[from].root, (from != to).then(|| &self.tabs[to].root), id, Place::Swap(target), false);
        let Ok(moved) = moved else {
            return;
        };
        let Some(mine) = moved.from else {
            return;
        };
        if from == to {
            let tab = &mut self.tabs[from];
            tab.root = moved.to;
            tab.focused = id;
            tab.zoomed = layout::keep_zoom(tab.zoomed, &tab.root);
        } else {
            let left = &mut self.tabs[from];
            left.root = mine;
            if left.focused == id {
                left.focused = target;
            }
            left.zoomed = layout::keep_zoom(left.zoomed.map(|zoomed| if zoomed == id { target } else { zoomed }), &left.root);
            let joined = &mut self.tabs[to];
            joined.root = moved.to;
            joined.focused = id;
            joined.zoomed = None;
            self.active = to;
            self.scroll_to_tab(to);
        }
        self.after_move(window, cx);
    }

    pub(super) fn after_move(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    /// The zones of the pane `id` that a carried pane can be dropped on, over it: one against each edge, and the middle, where the two change
    /// places. They are there only while a pane is carried (a Finder file dropped on a pane is the terminal's to take), and not over the pane
    /// that is carried. They take the drop and draw nothing: what is shown is the box that says what the drop does (`drop_preview`).
    pub(super) fn drop_zones(&self, id: PaneId, rect: Rect, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        if self.carrying.is_none_or(|carried| carried == id) {
            return Vec::new();
        }
        let mut zones: Vec<(&'static str, Rect, Option<Side>)> =
            layout::edge_zones(rect.w, rect.h).into_iter().map(|(side, zone)| (side_word(side), zone, Some(side))).collect();
        zones.push(("swap", layout::swap_zone(rect.w, rect.h), None));
        let mut elements: Vec<gpui_kit::AnyElement> = zones
            .into_iter()
            .enumerate()
            .map(|(n, (word, zone, side))| {
                probe::named(
                    div()
                        .id(("drop-edge", id as usize * 5 + n))
                        .absolute()
                        .left(px(zone.x))
                        .top(px(zone.y))
                        .w(px(zone.w))
                        .h(px(zone.h))
                        .on_drop(cx.listener(move |this, carried: &DraggedPane, window, cx| {
                            cx.stop_propagation();
                            match side {
                                Some(side) => this.drop_pane_on_edge(carried.id, id, side, window, cx),
                                None => this.drop_pane_on_swap(carried.id, id, window, cx),
                            }
                        })),
                    move || format!("drop-edge-{id}-{word}"),
                )
                .into_any_element()
            })
            .collect();
        // The four corners come after the bands, so they are in front of them and take the drop first: a pane let go in a corner pops out.
        // They are there for a pane that can (not for a card of the pile, which is dealt into the split, nor for a tab that holds three).
        let corners = if self.carried_may_float() { float::model::corner_zones(rect.w, rect.h).to_vec() } else { Vec::new() };
        for (n, (corner, zone)) in corners.into_iter().enumerate() {
            elements.push(
                probe::named(
                    div()
                        .id(("drop-corner", id as usize * 4 + n))
                        .absolute()
                        .left(px(zone.x))
                        .top(px(zone.y))
                        .w(px(zone.w))
                        .h(px(zone.h))
                        .on_drop(cx.listener(move |this, carried: &DraggedPane, window, cx| {
                            cx.stop_propagation();
                            this.drop_pane_on_corner(carried.id, id, corner, window, cx);
                        })),
                    move || format!("drop-corner-{id}-{}", corner.word()),
                )
                .into_any_element(),
            );
        }
        elements
    }
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "offscreen")]
    use crate::testkit::wire::pane_info_for_test;

    #[test]
    fn the_keyboard_goes_to_the_pane_after_the_one_that_left_else_the_one_before() {
        assert_eq!(focus_after(&[1, 2, 3], 2, &[1, 3], &[]), Some(3));
        assert_eq!(focus_after(&[1, 2, 3], 3, &[1, 2], &[]), Some(2));
        assert_eq!(focus_after(&[1, 2, 3], 1, &[2, 3], &[]), Some(2));
        // A pane that was not there leaves nobody to go to.
        assert_eq!(focus_after(&[1, 2], 9, &[1, 2], &[]), None);
    }

    #[test]
    fn the_keyboard_goes_back_to_the_pane_it_was_in_before_the_one_that_left() {
        // Pane 2 was opened from pane 1, and pane 3 stands after it: closing 2 gives the keyboard back to 1, not to the neighbour.
        assert_eq!(focus_after(&[1, 2, 3], 2, &[1, 3], &[2, 1, 3]), Some(1));
        // The panes of other tabs, and the pane that left, are in the trail too and are passed over.
        assert_eq!(focus_after(&[1, 2, 3], 2, &[1, 3], &[2, 9, 3, 1]), Some(3));
        // A trail that has no pane of the tab left gives way to the neighbours.
        assert_eq!(focus_after(&[1, 2, 3], 2, &[1, 3], &[2, 9]), Some(3));
        assert_eq!(focus_after(&[1, 2, 3], 3, &[1, 2], &[3]), Some(2));
    }

    #[test]
    fn a_tab_that_a_pane_breaks_out_into_stands_after_its_source_and_never_among_the_pinned() {
        assert_eq!(break_out_at(0, 0), 1);
        assert_eq!(break_out_at(2, 1), 3);
        // The source is pinned, and so are the tabs after it: the new one is first of the others.
        assert_eq!(break_out_at(0, 2), 2);
    }

    #[test]
    fn the_sides_have_the_words_the_scripts_say() {
        let words: Vec<&str> = [Side::Left, Side::Right, Side::Up, Side::Down].into_iter().map(side_word).collect();
        assert_eq!(words, ["left", "right", "top", "bottom"]);
    }

    #[test]
    fn tabs_with_one_name_are_numbered_in_the_order_of_the_row() {
        let names = |words: &[&str]| words.iter().map(|word| word.to_string()).collect::<Vec<_>>();
        assert_eq!(numbered(&names(&["api", "web", "api", "api", "web"])), ["api", "web", "api 2", "api 3", "web 2"]);
        // Names that are all different are as they are.
        assert_eq!(numbered(&names(&["api", "web", "docs"])), ["api", "web", "docs"]);
        assert!(numbered(&[]).is_empty());
        // A number that another tab already has in its own name is not given again: no two lines say the same words.
        let tricky = numbered(&names(&["api", "api", "api 2"]));
        assert_eq!(tricky, ["api", "api 3", "api 2"]);
        let mut sorted = tricky.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), tricky.len());
    }

    #[test]
    fn a_long_name_is_cut_to_a_line_of_the_menu() {
        assert_eq!(menu_name("api"), "api");
        let long = "x".repeat(60);
        let cut = menu_name(&long);
        assert_eq!(cut.chars().count(), MENU_NAME);
        assert!(cut.ends_with('\u{2026}'));
    }

    #[cfg(feature = "offscreen")]
    fn test_pane_info(id: PaneId) -> PaneInfo {
        PaneInfo { pid: id + 100, cwd: Some("/tmp".to_string()), ..pane_info_for_test(id) }
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn a_pane_lists_its_move_lines_breaks_out_moves_between_tabs_and_offers_drop_zones_when_another_pane_is_carried(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use crate::workspace::popover_kit;

        let (_guard, handle, workspace) = popover_kit::window(cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            let mut ws = Workspace::new(scheme, Config::default(), session, State::default(), None, machines, window, cx);
            ws._scan = None;
            ws._quiet = None;
            ws._news = None;
            ws.files.watch = None;
            ws.projects.watch = None;
            let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
            for id in ids {
                ws.session.unregister(id);
            }
            ws.tabs.clear();
            ws.panes.clear();

            for id in [1, 2, 3] {
                let attached = ws.attach_pane(&test_pane_info(id), window, cx);
                ws.session.unregister(attached);
            }
            ws.tabs.push(Tab {
                id: 10,
                root: Node::Split {
                    axis: Axis::Columns,
                    ratio: 0.5,
                    placed: false,
                    first: Box::new(Node::Leaf(1)),
                    second: Box::new(Node::Leaf(2)),
                },
                focused: 2,
                name: Some("work".to_string()),
                kept_with: None,
                pinned: false,
                zoomed: None,
            });
            ws.tabs.push(Tab {
                id: 20,
                root: Node::Leaf(3),
                focused: 3,
                name: Some("logs".to_string()),
                kept_with: None,
                pinned: false,
                zoomed: None,
            });
            ws.next_tab = 30;
            ws.active = 0;
            ws
        });

        let _ = handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                // In a split tab, `move_lines` offers zoom, move to the other tab, and break out.
                let split_moves = ws.move_lines(2, cx);
                assert!(split_moves.zoom.is_some());
                assert_eq!(split_moves.tabs.len(), 1);
                assert_eq!(split_moves.tabs[0].note, "");
                assert!(split_moves.break_out.is_some());

                // In a single-pane tab, `move_lines` notes `CLOSES_TAB` and offers no break out.
                let alone_moves = ws.move_lines(3, cx);
                assert!(alone_moves.zoom.is_none());
                assert_eq!(alone_moves.tabs.len(), 1);
                assert_eq!(alone_moves.tabs[0].note, CLOSES_TAB);
                assert!(alone_moves.break_out.is_none());

                // Drop zones appear over a pane only while another pane is being carried.
                let rect = Rect { x: 0.0, y: 0.0, w: 400.0, h: 300.0 };
                assert!(ws.drop_zones(1, rect, cx).is_empty());
                ws.carrying = Some(1);
                assert!(ws.drop_zones(1, rect, cx).is_empty());
                // The four bands and the middle, and the four corners where the carried pane can pop out (a tab of two panes can).
                assert_eq!(ws.drop_zones(2, rect, cx).len(), 9);
                // The only pane of another tab cannot pop out of its tab's split: no corners, the five zones it always had.
                ws.carrying = Some(3);
                assert_eq!(ws.drop_zones(2, rect, cx).len(), 5);
                ws.carrying = None;

                // Breaking pane 2 out puts it in a new tab right after tab 0 and leaves pane 1 focused in tab 0.
                ws.break_pane_out(2, window, cx);
                assert_eq!(ws.tabs.len(), 3);
                assert_eq!(ws.tabs[0].root.leaves(), vec![1]);
                assert_eq!(ws.tabs[0].focused, 1);
                assert_eq!(ws.tabs[1].root.leaves(), vec![2]);
                assert_eq!(ws.active, 1);

                // Moving pane 2 into tab 20 (now at index 2) closes its single-pane tab and joins it to pane 3.
                ws.move_pane_to_tab(2, 20, true, window, cx);
                assert_eq!(ws.tabs.len(), 2);
                assert_eq!(ws.tabs[1].id, 20);
                assert_eq!(ws.tabs[1].root.leaves(), vec![3, 2]);
                assert_eq!(ws.tabs[1].focused, 2);
            });
        });
    }
}
