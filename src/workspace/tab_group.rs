//! The tabs that are chosen together (`tab_select.rs`) are answered as one by the menu of a chosen tab (b4161; Rex Beta has `Mute Tabs`, `Move Tabs Left` and `Move into Current Tab`
//! for the tabs that are chosen). A right press on one of several chosen tabs opens the menu of the group: each line says how many tabs it is for and acts on all of them, and the
//! lines that are for one tab alone (its name, its mark, its pin) are not offered, as they would act on one tab while the menu speaks of several. Carrying one of the chosen tabs
//! already carries them all (`tab_ops.rs`, `block_of`); what is here is what the menu does with them.
//!
//! What is arithmetic stands at the top, with its own tests: the order the tabs take when the group goes a place (`stepped`, `stepped_order`) and the lines of the menu (`group_lines`).
//! The window's part is `impl Workspace` under them.

use super::sidebar::{TabDo, tab_menu_look};
use super::*;
use crate::sidebar as model;

/// What the menu of a group says of it, read when the menu is opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct GroupMenu {
    /// How many tabs are chosen.
    pub(super) count: usize,
    /// Every one of them is muted, so that the line lets them speak again (in any other case the line mutes them all).
    pub(super) muted: bool,
    /// Whether the group has a place to go back (left, or up) and forward (right, or down).
    pub(super) back: bool,
    pub(super) forward: bool,
    /// How many of them can go into the tab in front: all of them but that tab, when it is one of them.
    pub(super) into_front: usize,
    /// The window has a project that they are not all in already, so that the line that moves them to a project is there (`tab_to_project.rs`, b4266).
    pub(super) to_project: bool,
}

/// One line of that menu: its words, the name that scripts know it by, what it does, and whether it can be pressed. The names are the ones of the lines of one tab's menu, so that
/// a script that presses `tab-menu-mute` presses it for the group.
pub(super) type Line = (String, &'static str, TabDo, bool);

/// The lines of the menu of a group of tabs, in the order they stand: mute (or let speak again), the two that move it (up and down where the tabs are in the list, `by_list`, left and
/// right along the strip), the one that puts them into the tab in front, and under a hairline the one that closes them. The words are the line of one tab with the count in it.
pub(super) fn group_lines(group: &GroupMenu, by_list: bool) -> Vec<Line> {
    let count = group.count;
    let mut lines: Vec<Line> = Vec::new();
    lines.push(if group.muted {
        (tr_n!(count, "Unmute {n} tab", "Unmute {n} tabs"), "unmute", TabDo::Unmute, true)
    } else {
        (tr_n!(count, "Mute {n} tab", "Mute {n} tabs"), "mute", TabDo::Mute, true)
    });
    if by_list {
        lines.push((tr_n!(count, "Move {n} tab up", "Move {n} tabs up"), "move-up", TabDo::MoveBack, group.back));
        lines.push((tr_n!(count, "Move {n} tab down", "Move {n} tabs down"), "move-down", TabDo::MoveForward, group.forward));
    } else {
        lines.push((tr_n!(count, "Move {n} tab left", "Move {n} tabs left"), "move-left", TabDo::MoveBack, group.back));
        lines.push((tr_n!(count, "Move {n} tab right", "Move {n} tabs right"), "move-right", TabDo::MoveForward, group.forward));
    }
    if group.into_front > 0 {
        let joining = group.into_front;
        lines.push((tr_n!(joining, "Move {n} tab into current tab", "Move {n} tabs into current tab"), "into-front", TabDo::MergeIntoFront, true));
    }
    if group.to_project {
        lines.push((tr_n!(count, "Move {n} tab to project\u{2026}", "Move {n} tabs to project\u{2026}"), "move-to-project", TabDo::MoveToProject, true));
    }
    lines.push((tr_n!(count, "Close {n} tab", "Close {n} tabs"), "close", TabDo::Close, true));
    lines
}

/// The line of that menu that writes one reply for the Threads that the chosen tabs hold, as the sheet of `reply_sheet.rs` does: only where two or more Threads are among them (one is the Thread's
/// own field), and it stands over the line that closes them. It says how many Threads it is for, not how many tabs: a tab with a Thread beside a Browser is one Thread, and a tab that shows two is two.
pub(super) fn reply_line(threads: usize) -> Option<Line> {
    (threads >= 2).then(|| (tr_n!(threads, "Reply to {n} Thread\u{2026}", "Reply to {n} Threads\u{2026}"), "reply", TabDo::Reply, true))
}

/// The order that `chosen` (a flag for each place) stands in once its tabs go a place, as one block that keeps the order its tabs had: the old place of each, in the new order
/// (`tabs::block_order`). Going back (`step` below 0) the block begins one other tab earlier than its first tab did, going forward it ends one other tab later than its last tab
/// did; tabs that stood apart come together there. The order that nothing was chosen in is the one they have, and so is a block that stands at the end it goes to.
pub(super) fn stepped(chosen: &[bool], step: isize) -> Vec<usize> {
    let block: Vec<usize> = (0..chosen.len()).filter(|ix| chosen[*ix]).collect();
    let (Some(first), Some(last)) = (block.first().copied(), block.last().copied()) else {
        return (0..chosen.len()).collect();
    };
    // How many of the tabs that stay stand before the first of the block, and before the last of it.
    let before_first = first;
    let before_last = last + 1 - block.len();
    let at = if step < 0 { before_first.saturating_sub(1) } else { before_last + 1 };
    tabs::block_order(chosen.len(), &block, at)
}

/// The order of `len` tabs once the chosen ones go a place in each of `regions` (the places of the tabs that move among themselves, each in the order they stand in: a pinned and an
/// unpinned tab never trade places, and in the list the tabs of one group are a region): the old place of each, in the new order, as `reorder_tabs` takes it. A tab that is in no
/// region stays where it is, and so does a tab that the choice does not name. None when no tab changes its place, which is how the line of the menu knows it has nowhere to go.
pub(super) fn stepped_order(len: usize, regions: &[Vec<usize>], chosen: &[bool], step: isize) -> Option<Vec<usize>> {
    let mut order: Vec<usize> = (0..len).collect();
    for region in regions {
        let flags: Vec<bool> = region.iter().map(|place| chosen.get(*place).copied().unwrap_or(false)).collect();
        for (slot, from) in stepped(&flags, step).into_iter().enumerate() {
            order[region[slot]] = region[from];
        }
    }
    order.iter().enumerate().any(|(new, old)| new != *old).then_some(order)
}

impl Workspace {
    /// The ids of the tabs that are chosen together with `tab`, in the order they stand in: none when `tab` is not one of them (its menu is its own).
    pub(super) fn chosen_group(&self, tab: u64) -> Vec<u64> {
        if !self.chosen.has(tab) {
            return Vec::new();
        }
        let ids: Vec<u64> = self.tabs.iter().map(|candidate| candidate.id).filter(|id| self.chosen.has(*id)).collect();
        if ids.len() < 2 { Vec::new() } else { ids }
    }

    /// The places of the tabs that go a place among themselves, by region: along the strip the pinned tabs and the others, in the list the rows of each of its groups (the ones that
    /// the list shows, as `row_beside` has them). A list that a sort puts in order has no place of a tab to go to, so it has no region.
    fn step_regions(&self, by_list: bool, cx: &gpui_kit::App) -> Vec<Vec<usize>> {
        if by_list {
            if self.list_sort_now() != crate::config::ListSort::Tabs {
                return Vec::new();
            }
            let rows = self.sidebar_rows(cx);
            model::sections(&rows, self.sidebar.activity, &[])
                .iter()
                .flat_map(|section| &section.groups)
                .map(|group| {
                    let mut places: Vec<usize> = group.rows.iter().map(|at| rows[*at].place).collect();
                    places.sort_unstable();
                    places
                })
                .collect()
        } else {
            let pinned: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
            let front = tabs::pinned_count(&pinned);
            vec![(0..front).collect(), (front..self.tabs.len()).collect()]
        }
    }

    /// The order the tabs take when the tabs `ids` go a place (`step` -1: left or up, 1: right or down), or none when they have nowhere to go that way.
    pub(super) fn group_order(&self, ids: &[u64], step: isize, by_list: bool, cx: &gpui_kit::App) -> Option<Vec<usize>> {
        let chosen: Vec<bool> = self.tabs.iter().map(|tab| ids.contains(&tab.id)).collect();
        stepped_order(self.tabs.len(), &self.step_regions(by_list, cx), &chosen, step)
    }

    /// The tabs `ids` go a place as one block; the tab in front stays in front and the choice stays. Where there is no place to go nothing moves.
    pub(super) fn move_chosen(&mut self, ids: &[u64], step: isize, by_list: bool, cx: &mut Context<Self>) {
        if let Some(order) = self.group_order(ids, step, by_list, cx) {
            self.reorder_tabs(&order, cx);
        }
    }

    /// The tabs `ids` go into the tab in front, one after the other in the order they stand in, as one tab does (`merge_tab_into_front`); the tab in front stays in front. The choice
    /// is what is left of it: the tabs that are gone are let go of.
    pub(super) fn merge_tabs_into_front(&mut self, ids: &[u64], window: &mut Window, cx: &mut Context<Self>) {
        let joining: Vec<u64> = self.tabs.iter().map(|tab| tab.id).filter(|id| ids.contains(id)).collect();
        for id in joining {
            self.merge_tab_into_front(id, window, cx);
        }
        self.forget_gone_chosen();
        cx.notify();
    }

    /// Opens the menu of the chosen tabs where a right press on `tab`, one of them, asked for it (`open_tab_menu`). The keyboard goes to it, to be given back when it is closed.
    pub(super) fn open_chosen_menu(&mut self, tab: u64, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let ids = self.chosen_group(tab);
        if ids.is_empty() {
            return;
        }
        let by_list = self.listed_tabs(window, cx).is_some();
        let front = self.tabs.get(self.active).map(|tab| tab.id);
        let group = GroupMenu {
            count: ids.len(),
            muted: self.muted.all(&ids),
            back: self.group_order(&ids, -1, by_list, cx).is_some(),
            forward: self.group_order(&ids, 1, by_list, cx).is_some(),
            into_front: ids.iter().filter(|id| Some(**id) != front).count(),
            to_project: self.can_move_to_a_project(tab),
        };
        let mut lines = group_lines(&group, by_list);
        if let Some(reply) = reply_line(self.reply_thread_count(&ids, cx)) {
            let before_close = lines.iter().position(|(_, _, what, _)| *what == TabDo::Close).unwrap_or(lines.len());
            lines.insert(before_close, reply);
        }
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let popup = crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = menu.min_w(px(236.0));
            for (label, key, what, enabled) in lines.clone() {
                if what == TabDo::Close {
                    menu = menu.separator();
                }
                let line_this = this.clone();
                // The list's two lines of moving have the pictures of up and down where the strip's have left and right.
                let look = match (what, by_list) {
                    (TabDo::MoveBack, true) => controls::MenuLook { icon: Some(assets::CHEVRON_UP), ..tab_menu_look(what) },
                    (TabDo::MoveForward, true) => controls::MenuLook { icon: Some(assets::CHEVRON_DOWN), ..tab_menu_look(what) },
                    _ => tab_menu_look(what),
                };
                let label = SharedString::from(label);
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| {
                        probe::named(controls::menu_line(label.clone(), look.clone(), enabled, theme), move || format!("tab-menu-{key}"))
                    })
                    .on_click(move |_, window, cx| {
                        line_this.update(cx, |this, cx| this.group_menu_do(what, tab, window, cx)).ok();
                    })
                    .disabled(!enabled),
                );
            }
            menu
        });
        self.show_tab_menu("tab-menu", Some(tab), at, popup, window, cx);
    }

    /// Does what was picked in the menu of the chosen tabs, and closes the menu.
    fn group_menu_do(&mut self, what: TabDo, tab: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        let ids = self.chosen_group(tab);
        let by_list = self.listed_tabs(window, cx).is_some();
        match what {
            TabDo::Mute => self.set_tabs_muted(&ids, true, cx),
            TabDo::Unmute => self.set_tabs_muted(&ids, false, cx),
            TabDo::MoveBack => self.move_chosen(&ids, -1, by_list, cx),
            TabDo::MoveForward => self.move_chosen(&ids, 1, by_list, cx),
            TabDo::MergeIntoFront => self.merge_tabs_into_front(&ids, window, cx),
            TabDo::MoveToProject => self.open_move_to_project(tab, window, cx),
            TabDo::Reply => self.open_reply_for_tabs(&ids, window, cx),
            TabDo::Close => self.request_close_chosen(false, window, cx),
            _ => {}
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `len` places with the ones in `chosen` flagged.
    fn flags(len: usize, chosen: &[usize]) -> Vec<bool> {
        (0..len).map(|ix| chosen.contains(&ix)).collect()
    }

    /// The tabs `a`, `b`, `c` ... as an order of old places says they stand.
    fn letters(order: &[usize]) -> String {
        order.iter().map(|ix| char::from(b'a' + u8::try_from(*ix).expect("a few tabs"))).collect()
    }

    #[test]
    fn a_block_goes_a_place_either_way_as_one_and_keeps_the_order_its_tabs_had() {
        // a b c d e, with b and c chosen.
        let chosen = flags(5, &[1, 2]);
        assert_eq!(letters(&stepped(&chosen, -1)), "bcade", "the block went left past a");
        assert_eq!(letters(&stepped(&chosen, 1)), "adbce", "and right past d");
        // Three apart from the others, and one tab alone, go the same way.
        assert_eq!(letters(&stepped(&flags(6, &[2, 3, 4]), -1)), "acdebf");
        assert_eq!(letters(&stepped(&flags(4, &[1]), 1)), "acbd");
    }

    #[test]
    fn a_block_at_the_end_it_goes_to_has_no_place_and_the_other_way_it_has() {
        let identity = |len: usize| (0..len).collect::<Vec<usize>>();
        assert_eq!(stepped(&flags(4, &[0, 1]), -1), identity(4), "the block at the start has no left");
        assert_eq!(stepped(&flags(4, &[2, 3]), 1), identity(4), "the block at the end has no right");
        assert_eq!(stepped(&flags(4, &[0, 1, 2, 3]), 1), identity(4), "all of them have nowhere to go");
        assert_eq!(letters(&stepped(&flags(4, &[0, 1]), 1)), "cabd");
        assert_eq!(letters(&stepped(&flags(4, &[2, 3]), -1)), "acdb");
    }

    #[test]
    fn nothing_chosen_leaves_the_order_as_it_is() {
        assert_eq!(stepped(&flags(3, &[]), -1), vec![0, 1, 2]);
        assert_eq!(stepped(&flags(3, &[]), 1), vec![0, 1, 2]);
        assert_eq!(stepped(&[], 1), Vec::<usize>::new());
    }

    #[test]
    fn tabs_that_stand_apart_come_together_at_the_first_of_them_going_back_and_at_the_last_of_them_going_forward() {
        // a b c d e, with b and d chosen: back they stand where b stood less one, forward they end where d stood plus one.
        let apart = flags(5, &[1, 3]);
        assert_eq!(letters(&stepped(&apart, -1)), "bdace");
        assert_eq!(letters(&stepped(&apart, 1)), "acebd");
        // At the front but not together, the lines still have something to do: the second comes up to the first.
        assert_eq!(letters(&stepped(&flags(4, &[0, 2]), -1)), "acbd");
        assert_eq!(letters(&stepped(&flags(4, &[1, 3]), 1)), "acbd");
    }

    #[test]
    fn each_region_steps_by_itself_and_what_is_in_none_stays_where_it_is() {
        // Seven tabs: the places 0 and 1 are one region (the pinned), 2, 4 and 6 another (a project whose tabs are not side by side) and 3 and 5 a third.
        let regions = vec![vec![0, 1], vec![2, 4, 6], vec![3, 5]];
        // Choosing the tabs at 4 and 6 and stepping back: they take the places 2 and 4, and the tab that was at 2 goes to 6; the other regions are as they were.
        assert_eq!(stepped_order(7, &regions, &flags(7, &[4, 6]), -1), Some(vec![0, 1, 4, 3, 6, 5, 2]));
        // They are the last of their region: no place forward, and nothing else was chosen.
        assert_eq!(stepped_order(7, &regions, &flags(7, &[4, 6]), 1), None);
        // A choice in two regions steps in both: the first of the pinned goes behind its neighbour and the middle of the project goes to the end.
        assert_eq!(stepped_order(7, &regions, &flags(7, &[0, 4]), 1), Some(vec![1, 0, 2, 3, 6, 5, 4]));
        // A tab that no region has is not moved by anything, and with no region nothing can move.
        assert_eq!(stepped_order(7, &[vec![0, 1]], &flags(7, &[5, 6]), -1), None);
        assert_eq!(stepped_order(7, &[], &flags(7, &[1, 2]), -1), None);
    }

    #[test]
    fn the_strips_two_regions_never_trade_a_pinned_tab_for_one_that_is_not() {
        // Two pinned tabs, then three: the choice of the second pinned and the first of the rest stays inside each.
        let regions = vec![vec![0, 1], vec![2, 3, 4]];
        let chosen = flags(5, &[1, 2]);
        assert_eq!(stepped_order(5, &regions, &chosen, 1), Some(vec![0, 1, 3, 2, 4]), "the pinned one is the last of its own, the other goes on");
        assert_eq!(stepped_order(5, &regions, &chosen, -1), Some(vec![1, 0, 2, 3, 4]), "the pinned one goes back and the other is the first of its own");
    }

    /// The lines of a menu as the words, names and flags they say.
    fn said(lines: &[Line]) -> Vec<(String, &'static str, bool)> {
        lines.iter().map(|(label, key, _, on)| (label.clone(), *key, *on)).collect()
    }

    #[test]
    fn the_lines_of_a_group_say_how_many_tabs_they_are_for_and_the_move_with_no_place_is_not_pressed() {
        let group = GroupMenu { count: 3, muted: false, back: false, forward: true, into_front: 2, to_project: false };
        assert_eq!(
            said(&group_lines(&group, false)),
            [
                ("Mute 3 tabs".to_string(), "mute", true),
                ("Move 3 tabs left".to_string(), "move-left", false),
                ("Move 3 tabs right".to_string(), "move-right", true),
                ("Move 2 tabs into current tab".to_string(), "into-front", true),
                ("Close 3 tabs".to_string(), "close", true),
            ]
        );
        // In the list the two are up and down.
        let in_list = said(&group_lines(&group, true));
        assert_eq!((in_list[1].0.as_str(), in_list[1].1), ("Move 3 tabs up", "move-up"));
        assert_eq!((in_list[2].0.as_str(), in_list[2].1), ("Move 3 tabs down", "move-down"));
    }

    #[test]
    fn a_group_that_is_all_muted_lets_them_speak_and_one_tab_in_front_of_two_is_said_in_the_singular() {
        let group = GroupMenu { count: 2, muted: true, back: true, forward: true, into_front: 1, to_project: false };
        let lines = group_lines(&group, false);
        assert_eq!(said(&lines)[0], ("Unmute 2 tabs".to_string(), "unmute", true));
        assert_eq!(lines[0].2, TabDo::Unmute);
        assert_eq!(said(&lines)[3].0, "Move 1 tab into current tab", "two are chosen and one of them is the tab in front: one goes in");
        // None to put in (they cannot be none, but the line is not offered with nothing to say): no such line.
        let none = GroupMenu { into_front: 0, ..group };
        assert!(group_lines(&none, false).iter().all(|(_, key, _, _)| *key != "into-front"));
    }

    #[test]
    fn the_lines_do_what_the_one_tabs_menu_does_for_each_of_the_chosen_tabs() {
        let group = GroupMenu { count: 4, muted: false, back: true, forward: true, into_front: 3, to_project: false };
        let whats: Vec<TabDo> = group_lines(&group, false).into_iter().map(|(_, _, what, _)| what).collect();
        assert_eq!(whats, [TabDo::Mute, TabDo::MoveBack, TabDo::MoveForward, TabDo::MergeIntoFront, TabDo::Close]);
    }
}
