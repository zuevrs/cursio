//! Where a pane goes that a pane of this window began (`cursio agent start`, an agent's tool, the children of a Manager).
//!
//! The owner's rule (2026-10-19, 23:33: "next to the Manager, in the same tab: the first two beside it, the rest as tabs"): the first
//! child stands to the right of the pane that began it, in its tab, and the second one under the first, so that the Manager keeps the
//! left half and the right half is a column of two. A tab is a place to look at a few things together. The third child, a window with no
//! room for panes this wide, a pane that no pane of this window began and a pane whose parent is gone are a tab behind the one in front,
//! as every pane that was started from outside was before. Nothing is asked of the person: the focus is not taken (the Manager's
//! composer keeps the keys), a zoom is not undone, nothing is announced (the pane is there, with its head, in the tab the person is
//! working in). It changes where a pane is put, and offers nothing new (the freeze of 2026-10-18 holds).
//!
//! That is the rule of `[orchestration] helpers_open = "beside"`. The default, `tab` (`design38_helpers_fold`), is the other way round: every helper is a
//! tab of its own, listed under its Manager's row (`sidebar_nest`), so the Manager keeps the whole of its window, and a helper is brought beside the
//! Manager, and sent back to a tab, by a press (`bring_beside`, `break_pane_out`) whenever there is room for it (`beside`).

use super::*;

/// How many panes a tab holds, at most, when a child joins it: the Manager and its first two children.
const BESIDE_MOST: usize = 3;
/// The least width every pane of the tab keeps after a child has joined it: what `fit_docks` keeps for all the panes of a window as it is
/// narrowed (`PANES_LEAST`), so a pane that room is made for is never narrower than the one pane a narrow window has.
pub(super) const BESIDE_WIDTH: f32 = PANES_LEAST;
/// And the least height: what a divider cannot be dragged past (`layout::MIN_PANE`).
pub(super) const BESIDE_HEIGHT: f32 = layout::MIN_PANE;

/// How the pane `kid`, which `parent` began, joins the tab that is laid out as `root` in `area`: the pane to split and the way, or none when
/// it is to be a tab of its own. `began` says which pane began a pane. The tab must hold fewer than `BESIDE_MOST` panes, and each of them,
/// the new one too, must keep `BESIDE_WIDTH` by `BESIDE_HEIGHT` with the panes laid out as they would lie unzoomed (a zoom is only
/// a way of looking: the room is what the panes get back when it is put away).
///
/// The first child goes to the right of its parent. A parent that has a child in the tab already is given the next one under that child, so
/// that the right half is one column; this costs no more width than the first child did, which is why the width asked for is the same
/// for one child and for two (two columns: 648 points of panes, 2 x 320 and the gap).
pub(super) fn beside(root: &Node, parent: PaneId, kid: PaneId, began: impl Fn(PaneId) -> Option<PaneId>, area: Rect) -> Option<(PaneId, Axis)> {
    let panes = root.leaves();
    if !panes.contains(&parent) || panes.contains(&kid) || panes.len() >= BESIDE_MOST {
        return None;
    }
    let (target, axis) = match panes.iter().find(|pane| **pane != parent && began(**pane) == Some(parent)) {
        Some(first) => (*first, Axis::Rows),
        None => (parent, Axis::Columns),
    };
    let mut joined = root.clone();
    joined.split(target, kid, axis);
    keeps_its_least(&joined, area).then_some((target, axis))
}

/// Whether every pane of a tab laid out as `root` in `area` keeps `BESIDE_WIDTH` by `BESIDE_HEIGHT`: the room that a pane is made for, in a tab that
/// shares it (`beside`), and the room that a row of panes asked for at once must have to stand in one tab (`Workspace::adopt_tab`).
pub(super) fn keeps_its_least(root: &Node, area: Rect) -> bool {
    root.layout(area, pane_gap()).panes.iter().all(|(_, rect)| rect.w >= BESIDE_WIDTH && rect.h >= BESIDE_HEIGHT)
}

impl Workspace {
    /// The rectangle the panes of a tab are laid out in, as `render` makes it for the tab in front: the window less the sidebar, the
    /// panels that have room beside the panes, and the bar (none in a window in one row, `one_row.rs`). Asked here for the tab that a pane is to join,
    /// which may be a tab behind.
    pub(super) fn panes_area(&self, window: &Window) -> Rect {
        let viewport = crate::scale::viewport(window);
        self.card_room((f32::from(viewport.width), f32::from(viewport.height))).panes
    }

    /// What a pane is called by the name it was started with (`cursio agent start --name`) when it stands in a tab that other panes share:
    /// a pane that stands beside the pane that began it has no tab of its own to carry the name, and the name of the tab is its parent's.
    /// A pane that is alone in its tab is called what its tab is called, which the person can change.
    pub(super) fn own_name(&self, id: PaneId) -> Option<&str> {
        let name = tabs::non_empty(self.panes.get(&id)?.own_name.as_deref())?;
        let shared = self.tabs.iter().find(|tab| self.float.holds(tab, id)).is_some_and(|tab| self.float.panes(tab).len() > 1);
        shared.then_some(name)
    }

    /// Where the pane that `info` tells of goes when a pane of this window began it and its tab has the room (see the top of this file):
    /// that tab, the pane to split and the way. None is a tab of its own: the pane has no parent here, or the parent is in no tab of this
    /// window, or the tab is full, or the window is too narrow.
    pub(super) fn beside_its_parent(&self, info: &PaneInfo, window: &Window) -> Option<(usize, PaneId, Axis)> {
        // A helper is a tab of its own, listed under its Manager's row, unless the person asked for the old rule (`[orchestration] helpers_open`).
        if self.config.orchestration.helpers_open != crate::config::HelpersOpen::Beside {
            return None;
        }
        let parent = info.parent.or_else(|| self.session.parent_pane(info.id)).filter(|parent| *parent != info.id)?;
        let ix = self.tab_of_pane(parent)?;
        let (target, axis) = beside(&self.tabs[ix].root, parent, info.id, |pane| self.session.parent_pane(pane), self.panes_area(window))?;
        Some((ix, target, axis))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: PaneId = 1;
    const K1: PaneId = 2;
    const K2: PaneId = 3;
    const OTHER: PaneId = 4;

    /// The panes of the tests that the Manager (pane 1) began.
    fn manager_began(pane: PaneId) -> Option<PaneId> {
        matches!(pane, 2 | 3 | 5).then_some(M)
    }

    fn columns(first: Node, second: Node) -> Node {
        Node::Split { axis: Axis::Columns, ratio: 0.5, placed: false, first: Box::new(first), second: Box::new(second) }
    }

    fn rows(first: Node, second: Node) -> Node {
        Node::Split { axis: Axis::Rows, ratio: 0.5, placed: false, first: Box::new(first), second: Box::new(second) }
    }

    /// Panes `width` x `height` wide where the window puts them (the gutter of 8 points from the left, under a bar of 44: design34 took Classic's rim of 12 to the Glass's 8).
    fn room(width: f32, height: f32) -> Rect {
        Rect::new(crate::design::GLASS_GUTTER, BAR_HEIGHT, width, height)
    }

    #[test]
    fn the_first_child_goes_to_the_right_of_its_parent() {
        assert_eq!(beside(&Node::Leaf(M), M, K1, manager_began, room(1296.0, 780.0)), Some((M, Axis::Columns)));
    }

    #[test]
    fn the_second_child_goes_under_the_first_so_that_the_right_is_a_column_of_two() {
        let tab = columns(Node::Leaf(M), Node::Leaf(K1));
        assert_eq!(beside(&tab, M, K2, manager_began, room(1296.0, 780.0)), Some((K1, Axis::Rows)));
    }

    #[test]
    fn a_tab_of_three_panes_has_no_room_for_a_fourth_whatever_they_are() {
        let full = columns(Node::Leaf(M), rows(Node::Leaf(K1), Node::Leaf(K2)));
        assert_eq!(beside(&full, M, 5, manager_began, room(2400.0, 1400.0)), None);
        // Three that are not the Manager's children are as many.
        let others = columns(Node::Leaf(M), rows(Node::Leaf(OTHER), Node::Leaf(6)));
        assert_eq!(beside(&others, M, 5, manager_began, room(2400.0, 1400.0)), None);
    }

    #[test]
    fn the_least_a_pane_keeps_is_320_wide_and_140_high_and_the_numbers_are_the_least_that_fit() {
        // The first child makes two columns: 2 x 320 and the gap of 8 is 648, and not a point less (the half that is rounded down is the
        // second one).
        let alone = Node::Leaf(M);
        assert!(beside(&alone, M, K1, manager_began, room(648.0, 780.0)).is_some());
        assert!(beside(&alone, M, K1, manager_began, room(647.0, 780.0)).is_none());
        // The second child goes under the first and takes no width: the same 648 holds for it.
        let pair = columns(Node::Leaf(M), Node::Leaf(K1));
        assert!(beside(&pair, M, K2, manager_began, room(648.0, 780.0)).is_some());
        assert!(beside(&pair, M, K2, manager_began, room(647.0, 780.0)).is_none());
        // What it does take is height: two of 140 and the gap of 8 is 288.
        assert!(beside(&pair, M, K2, manager_began, room(1296.0, 288.0)).is_some());
        assert!(beside(&pair, M, K2, manager_began, room(1296.0, 287.0)).is_none());
        // The first child keeps the whole height, so that a window that is low still has it beside.
        assert!(beside(&alone, M, K1, manager_began, room(1296.0, 140.0)).is_some());
        assert!(beside(&alone, M, K1, manager_began, room(1296.0, 139.0)).is_none());
    }

    #[test]
    fn a_window_of_890_points_holds_a_manager_and_two_children_with_the_tabs_along_the_top_and_not_with_the_sidebar() {
        // The pane area is the window less the margins: 890 - 2 x 8 along the top, and the sidebar (240) takes its column as well, which the card touches (so only the gutter at the
        // right is taken from what is left). MENDED to the new fact (design34: Classic's margins were 12 at each side and the list had a rim of 12 beside it, and the window of
        // 900 points was the one that held two and not with the sidebar; it is 890 now, the rule is the same).
        let (strip, sidebar) = (890.0 - 2.0 * crate::design::GLASS_GUTTER, 890.0 - 240.0 - crate::design::GLASS_GUTTER);
        let pair = columns(Node::Leaf(M), Node::Leaf(K1));
        assert!(beside(&Node::Leaf(M), M, K1, manager_began, room(strip, 700.0)).is_some());
        assert!(beside(&pair, M, K2, manager_began, room(strip, 700.0)).is_some());
        // 642 is 317 for each of two: under the 320 that a pane keeps, so neither child is beside, and a tab is made.
        assert!(beside(&Node::Leaf(M), M, K1, manager_began, room(sidebar, 700.0)).is_none());
    }

    #[test]
    fn a_pane_joins_only_the_tab_of_its_parent_and_only_once() {
        let tab = columns(Node::Leaf(M), Node::Leaf(OTHER));
        // The parent is not in the tab.
        assert_eq!(beside(&tab, 9, K1, manager_began, room(2400.0, 800.0)), None);
        // The pane is in it already.
        assert_eq!(beside(&tab, M, OTHER, manager_began, room(2400.0, 800.0)), None);
    }

    #[test]
    fn a_parent_with_other_panes_around_it_is_split_where_it_stands_when_every_pane_still_keeps_its_least() {
        // M beside a shell: the child goes to the right of M, and the three panes are 1/4, 1/4 and 1/2 of the row: 340 each at the
        // least needs (2 x 320 + 8) x 2 + 8 = 1304.
        let tab = columns(Node::Leaf(M), Node::Leaf(OTHER));
        assert_eq!(beside(&tab, M, K1, manager_began, room(1304.0, 700.0)), Some((M, Axis::Columns)));
        assert_eq!(beside(&tab, M, K1, manager_began, room(1296.0, 700.0)), None);
    }

    #[test]
    fn a_row_of_panes_asked_for_at_once_keeps_its_least_only_where_every_pane_has_320_by_140() {
        // One wide pane across the top and seven under it (`top`): the row of seven needs 7 x 320 and the gaps, and the two rows 2 x 140 and the gap.
        let eight = layout::preset_panes("top", &[1, 2, 3, 4, 5, 6, 7, 8], None).expect("a preset of eight");
        assert_eq!(eight.leaves().len(), 8);
        assert!(keeps_its_least(&eight, room(2400.0, 400.0)), "room for all");
        assert!(!keeps_its_least(&eight, room(1008.0, 600.0)), "a window of 1024: seven panes of 144");
        assert!(!keeps_its_least(&eight, room(2400.0, 250.0)), "two rows of 125");
        // Two panes, one over the other, are as wide as the window and half as high.
        let two = layout::preset_panes("top", &[1, 2], None).expect("a preset of two");
        assert!(keeps_its_least(&two, room(1424.0, 820.0)));
        assert!(!keeps_its_least(&two, room(1424.0, 280.0)), "two of 136");
        // `beside` asks the same of the tab it makes.
        assert_eq!(beside(&Node::Leaf(M), M, K1, manager_began, room(648.0, 140.0)), Some((M, Axis::Columns)));
    }
}

/// The window's side: a Manager's tab in a window of GPUI's test platform (stand-in panes, a closed session), the panes that it began
/// appearing as the server tells of them (`adopt`), and what the window then holds.
#[cfg(all(test, feature = "offscreen"))]
mod window_tests {
    use super::*;
    use crate::workspace::door_tests::{pane_info, quiet_workspace, tab_of};
    use crate::workspace::popover_kit::{click, spots, window};
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AnyWindowHandle, TestAppContext};

    type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

    /// A pane that `parent` began (`parent: None` is one that nobody here began), running an agent.
    fn started_by(parent: Option<PaneId>, id: PaneId) -> PaneInfo {
        PaneInfo { parent, process: "claude".to_string(), name: Some(format!("kid {id}")), ..pane_info(id) }
    }

    /// The tabs `tabs` (each a row of the panes it names), in a window `width` by `height` points, the first in front with the keys in
    /// its first pane. The Manager is the first pane of the first tab, running an agent. The window follows the rule of this file, `helpers_open = "beside"`;
    /// `open_with` is the same for the other word.
    fn open(cx: &mut TestAppContext, size: (f32, f32), tabs: &[&[PaneId]]) -> Opened {
        open_with(cx, size, tabs, crate::config::HelpersOpen::Beside)
    }

    fn open_with(cx: &mut TestAppContext, size: (f32, f32), tabs: &[&[PaneId]], helpers_open: crate::config::HelpersOpen) -> Opened {
        let tabs: Vec<Vec<PaneId>> = tabs.iter().map(|ids| ids.to_vec()).collect();
        let first = tabs[0][0];
        let (guard, handle, workspace) = window(cx, move |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            ws.config.orchestration.helpers_open = helpers_open;
            for (ix, ids) in tabs.iter().enumerate() {
                tab_of(&mut ws, ids, &format!("tab {ix}"), window, cx);
            }
            ws.active = 0;
            ws
        });
        cx.update(|cx| {
            workspace.read(cx).panes[&first].terminal.clone().update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
        });
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(size.0), gpui_kit::px(size.1)));
            window.bounds_changed(cx);
            workspace.update(cx, |ws, cx| ws.focus_current(window, cx));
            window.render_frame(cx);
        })
        .unwrap();
        (guard, handle, workspace)
    }

    /// What the server does when a pane is started from outside by a pane: it tells who began it (`Reply::Parent`), and then that the pane
    /// appeared (`News::Appeared`), which the window adopts.
    fn appears(cx: &mut TestAppContext, opened: &Opened, info: PaneInfo) {
        let (_, handle, workspace) = opened;
        cx.update_window(*handle, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                if let Some(parent) = info.parent {
                    ws.session.set_parent_pane(info.id, parent);
                }
                ws.adopt(&info, window, cx);
                ws.session.unregister(info.id);
            });
            window.render_frame(cx);
        })
        .unwrap();
    }

    /// The window as it is now: a frame is drawn, and the workspace is read.
    fn read<T>(cx: &mut TestAppContext, opened: &Opened, what: impl FnOnce(&Workspace, &Window, &gpui_kit::App) -> T) -> T {
        let (_, handle, workspace) = opened;
        let mut out = None;
        cx.update_window(*handle, |_, window, cx| {
            window.render_frame(cx);
            out = Some(what(workspace.read(cx), window, cx));
        })
        .unwrap();
        out.expect("read")
    }

    /// How the panes of a tab lie, as text: `(1 | (2 / 3))` is the pane 1 with a column of 2 over 3 to the right of it.
    fn shape(node: &Node) -> String {
        match node {
            Node::Leaf(id) => id.to_string(),
            Node::Split { axis, first, second, .. } => {
                format!("({} {} {})", shape(first), if *axis == Axis::Columns { "|" } else { "/" }, shape(second))
            }
        }
    }

    /// Whether the keys are in the pane `id` of the tab in front.
    fn has_the_keys(ws: &Workspace, id: PaneId, window: &Window, cx: &gpui_kit::App) -> bool {
        ws.panes[&id].focus_handle(cx).is_focused(window)
    }

    #[gpui_kit::test]
    fn the_first_child_stands_to_the_right_of_its_manager_in_its_tab_and_nothing_else_moves(cx: &mut TestAppContext) {
        let opened = open(cx, (1320.0, 836.0), &[&[7101]]);
        appears(cx, &opened, started_by(Some(7101), 7102));
        read(cx, &opened, |ws, window, cx| {
            assert_eq!(ws.tabs.len(), 1, "no tab was made for it");
            assert_eq!(shape(&ws.tabs[0].root), "(7101 | 7102)");
            assert_eq!((ws.active, ws.tabs[0].focused), (0, 7101), "the Manager keeps the tab in front and the keys");
            assert!(has_the_keys(ws, 7101, window, cx) && !has_the_keys(ws, 7102, window, cx), "the Manager's composer keeps the keyboard");
            assert_eq!(ws.tabs[0].zoomed, None, "the new pane is not zoomed");
            assert!(ws.tab_pill.shown().is_none(), "nothing is announced: there is no tab to tell of");
            // The Manager keeps the left half; the child has the right one, as high as the Manager.
            let (manager, kid) = (ws.layout.rect_of(7101).expect("drawn"), ws.layout.rect_of(7102).expect("drawn"));
            // The panes of 1320 are the window less the gutter of 8 at each side, 1304: two of 648 and the gap (MENDED to the new fact: Classic's margins were 12, the panes 1296 and two
            // of 644).
            let gutter = crate::design::GLASS_GUTTER;
            assert_eq!((manager.x, manager.w, manager.h), (gutter, 648.0, kid.h));
            assert_eq!((kid.x, kid.w), (gutter + 648.0 + GAP, 648.0));
        });
    }

    #[gpui_kit::test]
    fn the_second_child_stands_under_the_first_and_the_right_is_a_column_of_two(cx: &mut TestAppContext) {
        let opened = open(cx, (1320.0, 836.0), &[&[7201]]);
        appears(cx, &opened, started_by(Some(7201), 7202));
        appears(cx, &opened, started_by(Some(7201), 7203));
        read(cx, &opened, |ws, window, cx| {
            assert_eq!(ws.tabs.len(), 1);
            assert_eq!(shape(&ws.tabs[0].root), "(7201 | (7202 / 7203))");
            let (manager, first, second) =
                (ws.layout.rect_of(7201).unwrap(), ws.layout.rect_of(7202).unwrap(), ws.layout.rect_of(7203).unwrap());
            assert_eq!((first.x, first.w), (second.x, second.w), "one column");
            assert!(first.bottom() < second.y, "the first above the second");
            assert_eq!((manager.w, manager.h), (648.0, first.h + GAP + second.h), "the Manager keeps the left half, as high as the column");
            assert!(has_the_keys(ws, 7201, window, cx));
            assert!(ws.tab_pill.shown().is_none());
        });
    }

    #[gpui_kit::test]
    fn the_third_child_is_a_tab_behind_that_the_window_tells_of_as_it_always_did(cx: &mut TestAppContext) {
        let opened = open(cx, (1320.0, 836.0), &[&[7301]]);
        for kid in [7302, 7303, 7304] {
            appears(cx, &opened, started_by(Some(7301), kid));
        }
        read(cx, &opened, |ws, window, cx| {
            assert_eq!(shape(&ws.tabs[0].root), "(7301 | (7302 / 7303))", "the first two are beside it");
            assert_eq!(ws.tabs.len(), 2, "the third has a tab of its own");
            assert_eq!(ws.tabs[1].root.leaves(), vec![7304]);
            assert_eq!((ws.active, ws.tabs[0].focused), (0, 7301), "nothing was brought forward");
            assert!(has_the_keys(ws, 7301, window, cx));
            assert!(ws.tab_pill.shown().is_some(), "a tab that opened behind is told, with a way to it");
            assert_eq!(ws.tab_started_by(1, cx).as_deref(), Some("tab 0"), "its row has the branch of the Manager that began it");
        });
    }

    #[gpui_kit::test]
    fn a_window_too_narrow_for_two_panes_of_320_makes_a_tab_and_one_that_is_just_wide_enough_does_not(cx: &mut TestAppContext) {
        // 663 is 647 of panes (the window less 2 x 8): the second of two columns is 319. 664 is 648: 320 each. (MENDED to the new fact of design34: the gutter is 8 in Classic too, the
        // window was 671 and 672 with the margins of 12.)
        for (width, beside, base) in [(640.0, false, 7400), (663.0, false, 7410), (664.0, true, 7420)] {
            let opened = open(cx, (width, 700.0), &[&[base + 1]]);
            appears(cx, &opened, started_by(Some(base + 1), base + 2));
            read(cx, &opened, |ws, window, cx| {
                assert_eq!(ws.tabs.len(), if beside { 1 } else { 2 }, "window {width}");
                assert_eq!(ws.tabs[0].root.leaves().len(), if beside { 2 } else { 1 }, "window {width}");
                assert_eq!((ws.active, ws.tabs[0].focused), (0, base + 1), "window {width}");
                assert!(has_the_keys(ws, base + 1, window, cx), "window {width}");
                assert_eq!(ws.tab_pill.shown().is_some(), !beside, "window {width}: a tab behind is told, a pane beside is not");
            });
        }
    }

    #[gpui_kit::test]
    fn the_sidebar_takes_its_column_before_the_rule_asks_for_the_room(cx: &mut TestAppContext) {
        // The sidebar (240) is the column of the tabs and the card touches it: 890 - 240 - 8 is 642 of panes, which is 317 for each of two. (MENDED to the new fact of design34: the
        // window was 900 points with the margins of 12 and a rim beside the list, 636 of panes and 314 each; 900 now gives 652 and 322, which are beside.)
        let opened = open(cx, (890.0, 700.0), &[&[7501]]);
        cx.update_window(opened.1, |_, _, cx| opened.2.update(cx, |ws, _| ws.config.tabs = crate::config::TabsLayout::Vertical)).unwrap();
        appears(cx, &opened, started_by(Some(7501), 7502));
        read(cx, &opened, |ws, window, cx| {
            assert_eq!((ws.tabs.len(), ws.tabs[0].root.leaves().len()), (2, 1), "with the sidebar, 890 points is a tab");
            assert_eq!(ws.tabs[1].root.leaves(), vec![7502]);
            assert!(has_the_keys(ws, 7501, window, cx));
        });
    }

    #[gpui_kit::test]
    fn with_the_tabs_along_the_top_900_points_hold_the_manager_and_two_children(cx: &mut TestAppContext) {
        // 900 - 16 is 884 of panes: 438 for each of two columns, and the second child goes under the first.
        let opened = open(cx, (900.0, 700.0), &[&[7511]]);
        appears(cx, &opened, started_by(Some(7511), 7512));
        appears(cx, &opened, started_by(Some(7511), 7513));
        read(cx, &opened, |ws, _, _| {
            assert_eq!(ws.tabs.len(), 1);
            assert_eq!(shape(&ws.tabs[0].root), "(7511 | (7512 / 7513))");
        });
    }

    #[gpui_kit::test]
    fn a_pane_that_no_pane_of_this_window_began_is_a_tab_behind_as_before(cx: &mut TestAppContext) {
        let opened = open(cx, (1320.0, 836.0), &[&[7601]]);
        // Nobody began it (a hand at the command line).
        appears(cx, &opened, started_by(None, 7602));
        // Its parent is a pane that this window does not have (another window's, or one that is gone).
        appears(cx, &opened, started_by(Some(7699), 7603));
        read(cx, &opened, |ws, window, cx| {
            assert_eq!(ws.tabs.len(), 3);
            assert_eq!(shape(&ws.tabs[0].root), "7601");
            assert_eq!((ws.tabs[1].root.leaves(), ws.tabs[2].root.leaves()), (vec![7602], vec![7603]));
            assert_eq!((ws.active, ws.tabs[0].focused), (0, 7601), "the focus stays");
            assert!(has_the_keys(ws, 7601, window, cx));
            assert!(ws.tab_pill.shown().is_some());
        });
    }

    #[gpui_kit::test]
    fn a_child_is_beside_its_parent_when_the_parent_is_in_a_tab_that_is_behind(cx: &mut TestAppContext) {
        // The person is in the second tab; the Manager works in the first and begins a pane.
        let opened = open(cx, (1320.0, 836.0), &[&[7701], &[7711]]);
        cx.update_window(opened.1, |_, window, cx| {
            opened.2.update(cx, |ws, cx| ws.select_tab_at(1, window, cx));
        })
        .unwrap();
        appears(cx, &opened, started_by(Some(7701), 7702));
        read(cx, &opened, |ws, window, cx| {
            assert_eq!((ws.tabs.len(), ws.active), (2, 1), "the person's tab is still in front");
            assert_eq!(shape(&ws.tabs[0].root), "(7701 | 7702)", "the child is in the tab of its Manager, which is behind");
            assert!(has_the_keys(ws, 7711, window, cx), "the keys are where the person's are");
            assert!(ws.tab_pill.shown().is_none(), "no tab opened, so there is none to tell of");
        });
    }

    #[gpui_kit::test]
    fn a_zoomed_parent_stays_zoomed_and_its_child_stands_behind_it(cx: &mut TestAppContext) {
        // Two panes in the Manager's tab, the Manager zoomed; a window wide enough for three columns of the least width.
        let opened = open(cx, (1400.0, 836.0), &[&[7801, 7802]]);
        cx.update_window(opened.1, |_, window, cx| {
            opened.2.update(cx, |ws, cx| ws.toggle_zoom(7801, window, cx));
        })
        .unwrap();
        appears(cx, &opened, started_by(Some(7801), 7803));
        read(cx, &opened, |ws, window, cx| {
            let tab = &ws.tabs[0];
            assert_eq!(ws.tabs.len(), 1);
            assert_eq!(shape(&tab.root), "((7801 | 7803) | 7802)");
            assert_eq!(layout::keep_zoom(tab.zoomed, &tab.root), Some(7801), "the Manager is still zoomed");
            assert_eq!(ws.layout.panes.iter().map(|(id, _)| *id).collect::<Vec<_>>(), vec![7801], "and it is all that is drawn");
            assert!(has_the_keys(ws, 7801, window, cx));
            // What the row says of it: the Manager, its child and the pane beside the Manager are three panes of the tab, a pile, and the tab has the dot of a zoom
            // (mended in `build201_tabs_calm` t1 from two programs to three panes: the row counts the panes, as the strip's cards do).
            let row = &ws.sidebar_rows(cx)[0];
            assert_eq!(row.panes, 3, "the pile counts the child that is behind the zoomed Manager, and the pane beside it");
        });
    }

    #[gpui_kit::test]
    fn a_pane_put_beside_is_saved_and_a_restart_puts_the_panes_back_as_they_were(cx: &mut TestAppContext) {
        use crate::config::{State, TabState};
        let opened = open(cx, (1320.0, 836.0), &[&[7901]]);
        appears(cx, &opened, started_by(Some(7901), 7902));
        appears(cx, &opened, started_by(Some(7901), 7903));
        // What `Workspace::state` writes of the tab (`settings.rs`), by hand: its shape, which pane had the keys, its name.
        let saved = read(cx, &opened, |ws, _, _| {
            let tab = &ws.tabs[0];
            State {
                server_id: 999_999,
                tabs: vec![TabState {
                    root: tab.root.to_state(&|_| None),
                    focused: tab.focused,
                    name: tab.name.clone(),
                    kept_with: None,
                    pinned: false,
                    marks: Default::default(),
                    zoomed: None,
                    managers: Vec::new(),
                    agents: Default::default(),
                    floats: Vec::new(),
                    panel: None,
                }],
                ..State::default()
            }
        });
        // The same window on a new server (its panes are gone): the tab comes back with a pane for each of the three, where each was.
        cx.update_window(opened.1, |_, window, cx| {
            opened.2.update(cx, |ws, cx| {
                ws.tabs.clear();
                ws.panes.clear();
                ws.persist = true;
                ws.restore(&saved, window, cx);
                ws.save_task = None;
                ws.persist = false;
            });
        })
        .unwrap();
        read(cx, &opened, |ws, _, _| {
            assert_eq!(ws.tabs.len(), 1);
            let leaves = ws.tabs[0].root.leaves();
            assert_eq!(leaves.len(), 3);
            // The panes are new ones: the shape is read by the place each has in the row, not by its number.
            let places = shape(&ws.tabs[0].root)
                .split(|c: char| !c.is_ascii_digit())
                .filter(|word| !word.is_empty())
                .map(|word| leaves.iter().position(|leaf| leaf.to_string() == word).unwrap())
                .collect::<Vec<_>>();
            assert_eq!(places, [0, 1, 2], "the panes lie in the order they were saved in");
            assert!(
                matches!(&ws.tabs[0].root, Node::Split { axis: Axis::Columns, second, .. } if matches!(**second, Node::Split { axis: Axis::Rows, .. })),
                "the Manager at the left, a column of two at the right"
            );
        });
    }

    #[gpui_kit::test]
    fn the_pile_of_a_tab_counts_the_panes_inside_it_and_not_the_panes_that_stand_in_other_tabs(cx: &mut TestAppContext) {
        // The Manager's tab, a tab that a pane of its own began, and a tab with one agent and a shell at a prompt.
        let opened = open(cx, (1320.0, 836.0), &[&[8001], &[8011], &[8021, 8022]]);
        cx.update(|cx| {
            let terminals: Vec<_> = [8011, 8021].iter().map(|pane| opened.2.read(cx).panes[pane].terminal.clone()).collect();
            for terminal in terminals {
                terminal.update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
            }
        });
        cx.update(|cx| opened.2.read(cx).session.set_parent_pane(8011, 8001));
        read(cx, &opened, |ws, _, cx| {
            let rows = ws.sidebar_rows(cx);
            assert_eq!(rows[0].panes, 1, "a Manager alone in its tab, with a child in another tab, is one pane and no pile");
            assert_eq!(rows[1].panes, 1, "nor is the child's tab");
            assert!(rows[0].started_by.is_none() && rows[1].started_by.is_some(), "the child's tab has the branch, and the Manager's has none");
            // Mended in `build201_tabs_calm` t1 (A667): it was `0`, "an agent beside a shell at its prompt is one program", and the strip drew two cards for the same tab.
            assert_eq!(rows[2].panes, 2, "an agent beside a shell at its prompt is two panes, a pile of two, as the strip's two cards are");
            assert!(crate::sidebar::is_pile(rows[2].panes) && !crate::sidebar::is_pile(rows[0].panes));
        });
    }

    #[gpui_kit::test]
    fn two_programs_in_one_tab_are_a_pile_and_the_tab_is_the_parents_own(cx: &mut TestAppContext) {
        let both = open(cx, (1320.0, 836.0), &[&[8101]]);
        appears(cx, &both, started_by(Some(8101), 8102));
        read(cx, &both, |ws, _, cx| {
            let row = &ws.sidebar_rows(cx)[0];
            assert_eq!(row.panes, 2, "the Manager and the child beside it");
            assert!(crate::sidebar::is_pile(row.panes));
            assert!(row.started_by.is_none(), "a child beside its parent is not what the tab was begun by");
        });
    }

    #[gpui_kit::test]
    fn a_pane_beside_its_parent_is_called_what_it_was_started_with_and_not_what_the_tab_of_its_parent_is(cx: &mut TestAppContext) {
        let opened = open(cx, (1320.0, 836.0), &[&[8201]]);
        cx.update_window(opened.1, |_, _, cx| opened.2.update(cx, |ws, _| ws.tabs[0].name = Some("lead".to_string()))).unwrap();
        appears(cx, &opened, started_by(Some(8201), 8202));
        read(cx, &opened, |ws, _, cx| {
            assert_eq!(shape(&ws.tabs[0].root), "(8201 | 8202)");
            assert_eq!(ws.pane_name(8201, cx), "lead", "the Manager is called what its tab is");
            assert_eq!(ws.pane_name(8202, cx), "kid 8202", "the child is called what it was started with");
            let places: Vec<_> = ws.agents(cx).into_iter().map(|agent| (agent.key.1, agent.place)).collect();
            assert!(
                places.contains(&(8201, Some("lead".to_string()))) && places.contains(&(8202, Some("kid 8202".to_string()))),
                "the rows of the rail say it too: {places:?}"
            );
            let agents = ws.agents(cx);
            let called: Vec<_> = ws.program_lines(0, &agents, cx).into_iter().map(|line| (line.pane, line.called)).collect();
            assert!(called.contains(&(8202, Some("kid 8202".to_string()))), "so does the card of the tab, which lists both: {called:?}");
            assert!(called.contains(&(8201, None)), "the Manager is the tab's own, and the card names it as the tab does: {called:?}");
        });
    }

    #[gpui_kit::test]
    fn a_pane_alone_in_its_tab_is_called_what_the_tab_is_called(cx: &mut TestAppContext) {
        // The window is too narrow for two panes, so the child is a tab, and the person renames that tab afterwards.
        let opened = open(cx, (640.0, 700.0), &[&[8211]]);
        appears(cx, &opened, started_by(Some(8211), 8212));
        cx.update_window(opened.1, |_, _, cx| opened.2.update(cx, |ws, _| ws.tabs[1].name = Some("renamed".to_string()))).unwrap();
        read(cx, &opened, |ws, _, cx| {
            assert_eq!(ws.tabs.len(), 2);
            assert_eq!(ws.pane_name(8212, cx), "renamed");
        });
    }

    /// What the server does when `cursio tab new` starts `ids` as one tab, from the pane `parent` (or from a hand): the window is told of the group and adopts it.
    fn tab_opened(cx: &mut TestAppContext, opened: &Opened, ids: &[PaneId], parent: Option<PaneId>, layout: Option<&str>) {
        let (_, handle, workspace) = opened;
        cx.update_window(*handle, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                let panes: Vec<PaneInfo> = ids.iter().map(|id| started_by(parent, *id)).collect();
                for info in &panes {
                    if let Some(parent) = info.parent {
                        ws.session.set_parent_pane(info.id, parent);
                    }
                }
                let news = crate::session::News::TabOpened { tab: 0, name: Some("fleet".to_string()), panes, layout: layout.map(str::to_string), ratio: None, focus: false };
                ws.on_news(news, window, cx);
                for id in ids {
                    ws.session.unregister(*id);
                }
            });
            window.render_frame(cx);
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn by_default_a_helper_is_a_tab_of_its_own_and_its_manager_keeps_the_whole_window(cx: &mut TestAppContext) {
        use crate::config::HelpersOpen;
        assert_eq!(Config::default().orchestration.helpers_open, HelpersOpen::Tab, "the default is the tab");
        let opened = open_with(cx, (1320.0, 836.0), &[&[9001]], HelpersOpen::Tab);
        for kid in [9002, 9003] {
            appears(cx, &opened, started_by(Some(9001), kid));
        }
        read(cx, &opened, |ws, window, cx| {
            assert_eq!(ws.tabs.len(), 3, "each helper has a tab of its own, behind the Manager's");
            assert_eq!((ws.tabs[0].root.leaves(), ws.tabs[1].root.leaves(), ws.tabs[2].root.leaves()), (vec![9001], vec![9002], vec![9003]));
            assert_eq!((ws.active, ws.tabs[0].focused), (0, 9001), "nothing was brought forward");
            assert!(has_the_keys(ws, 9001, window, cx), "the Manager's composer keeps the keyboard");
            // The Manager has the panes' whole room: the window less the gutter of 8 at each side (it had 648 of 1304 with a helper beside it).
            let manager = ws.layout.rect_of(9001).expect("drawn");
            assert_eq!(manager.w, 1320.0 - 2.0 * crate::design::GLASS_GUTTER, "the whole width");
            assert_eq!(ws.tab_pill.shown().map(|pill| pill.tabs.len()), Some(2), "both tabs are told of in one note, with a way to them");
            assert_eq!(ws.tab_started_by(1, cx).as_deref(), Some("tab 0"), "a helper's row says which Manager began it");
        });
    }

    #[gpui_kit::test]
    fn with_beside_the_same_helpers_stand_beside_their_manager_as_before(cx: &mut TestAppContext) {
        use crate::config::HelpersOpen;
        let opened = open_with(cx, (1320.0, 836.0), &[&[9011]], HelpersOpen::Beside);
        for kid in [9012, 9013, 9014] {
            appears(cx, &opened, started_by(Some(9011), kid));
        }
        read(cx, &opened, |ws, _, _| {
            assert_eq!(shape(&ws.tabs[0].root), "(9011 | (9012 / 9013))", "the first two are beside the Manager");
            assert_eq!(ws.tabs.len(), 2, "the third is a tab");
        });
    }

    #[gpui_kit::test]
    fn eight_panes_of_one_call_are_eight_tabs_where_one_tab_would_leave_them_under_320_by_140(cx: &mut TestAppContext) {
        use crate::config::HelpersOpen;
        let ids: Vec<PaneId> = (9102..=9109).collect();
        // 1024 points: one wide pane across the top and seven in a row under it are 144 wide each. (Each window is in a block of its own: the window lock is one
        // for the whole process, and a test that opens a second window while it still holds the first waits for itself.)
        {
            let opened = open_with(cx, (1024.0, 640.0), &[&[9101]], HelpersOpen::Tab);
            tab_opened(cx, &opened, &ids, Some(9101), None);
            read(cx, &opened, |ws, _, _| {
                assert_eq!(ws.tabs.len(), 9, "the Manager's tab and one for each of the eight");
                for (at, id) in ids.iter().enumerate() {
                    assert_eq!(ws.tabs[1 + at].root.leaves(), vec![*id], "tab {}", 1 + at);
                    assert_eq!(ws.tabs[1 + at].name.as_deref(), Some(format!("kid {id}").as_str()), "each is called what it was started with");
                }
                assert_eq!(ws.active, 0, "the person stays where they were");
                assert_eq!(ws.tab_pill.shown().map(|pill| pill.tabs.len()), Some(8), "one note says that eight tabs opened");
            });
        }
        // The same call with the old word is the one tab it always was.
        {
            let beside = open_with(cx, (1024.0, 640.0), &[&[9201]], HelpersOpen::Beside);
            tab_opened(cx, &beside, &(9202..=9209).collect::<Vec<PaneId>>(), Some(9201), None);
            read(cx, &beside, |ws, _, _| {
                assert_eq!(ws.tabs.len(), 2);
                assert_eq!(ws.tabs[1].root.leaves().len(), 8, "beside keeps the whole group in one tab, whatever the room");
            });
        }
    }

    #[gpui_kit::test]
    fn two_panes_of_one_call_stay_one_tab_where_each_keeps_its_least(cx: &mut TestAppContext) {
        use crate::config::HelpersOpen;
        let opened = open_with(cx, (1440.0, 900.0), &[&[9301]], HelpersOpen::Tab);
        tab_opened(cx, &opened, &[9302, 9303], Some(9301), None);
        read(cx, &opened, |ws, _, _| {
            assert_eq!(ws.tabs.len(), 2, "one tab for the two");
            assert_eq!(ws.tabs[1].root.leaves(), vec![9302, 9303]);
        });
    }

    /// Whether the head of the pane `id` has the chip that says whose helper it is, and whether it has the button that takes it out of its Manager's tab, in a frame
    /// drawn now.
    fn doors_of(cx: &mut TestAppContext, opened: &Opened, id: PaneId) -> (bool, bool) {
        let drawn = spots(cx, opened.1, "pane-");
        (drawn.contains_key(&format!("pane-parent-{id}")), drawn.contains_key(&format!("pane-to-tab-{id}")))
    }

    /// The words of every note that a pane of the window says now.
    fn notes(ws: &Workspace) -> Vec<String> {
        ws.panes.values().filter_map(|pane| pane.note.as_ref().map(|note| note.text.clone())).collect()
    }

    #[gpui_kit::test]
    fn a_helpers_head_says_whose_it_is_and_goes_there_and_beside_its_manager_it_has_the_way_back_to_a_tab_of_its_own(cx: &mut TestAppContext) {
        use crate::config::HelpersOpen;
        let opened = open_with(cx, (1440.0, 900.0), &[&[9401]], HelpersOpen::Tab);
        appears(cx, &opened, started_by(Some(9401), 9402));
        // The helper is a tab of its own, in front: its head has the chip of its Manager, and no button, for it is in no tab with the Manager.
        cx.update_window(opened.1, |_, window, cx| opened.2.update(cx, |ws, cx| ws.select_tab_at(1, window, cx))).unwrap();
        assert_eq!(doors_of(cx, &opened, 9402), (true, false), "the chip of its Manager, and not the button");
        // A press on the chip goes to the Manager: its tab is in front and its pane has the keyboard.
        click(cx, opened.1, "pane-parent-", "pane-parent-9402");
        read(cx, &opened, |ws, window, cx| {
            assert_eq!((ws.active, ws.tabs[0].focused), (0, 9401), "the Manager's tab is in front");
            assert!(has_the_keys(ws, 9401, window, cx), "and its pane has the keyboard");
            assert_eq!(ws.beside_line(ws.tabs[1].id, cx).as_deref(), Some("Show beside tab 0"), "the helper's tab has the line of the menu, which says whose it is");
            assert_eq!(ws.beside_line(ws.tabs[0].id, cx), None, "the Manager's tab has none");
        });
        assert_eq!(doors_of(cx, &opened, 9401), (false, false), "a pane that no pane began has neither");
        // The helper is brought beside its Manager: one tab of two panes, with the keyboard in the helper that was brought.
        cx.update_window(opened.1, |_, window, cx| opened.2.update(cx, |ws, cx| ws.bring_beside(9402, window, cx))).unwrap();
        read(cx, &opened, |ws, _, _| {
            assert_eq!(ws.tabs.len(), 1, "the helper's tab ended: it was all that tab had");
            assert_eq!(shape(&ws.tabs[0].root), "(9401 | 9402)");
            assert_eq!((ws.active, ws.tabs[0].focused), (0, 9402));
            assert!(notes(ws).is_empty(), "there was room, so nothing is said: {:?}", notes(ws));
        });
        // The pane came in with the motion of a split (about 200 ms of the window's clock): the frame is drawn again after it, so that the button stands where a press finds it.
        widgets::advance_clock(std::time::Duration::from_millis(500));
        cx.update_window(opened.1, |_, window, cx| window.render_frame(cx)).unwrap();
        // Beside its Manager the head has the way back and not the chip.
        assert_eq!(doors_of(cx, &opened, 9402), (false, true), "the button, and not the chip");
        assert_eq!(doors_of(cx, &opened, 9401), (false, false));
        let heads = spots(cx, opened.1, "pane-");
        click(cx, opened.1, "pane-to-tab-", "pane-to-tab-9402");
        read(cx, &opened, |ws, _, _| {
            let ours: std::collections::BTreeMap<_, _> = heads.iter().filter(|(name, _)| name.ends_with("9402") || name.ends_with("9401")).collect();
            assert_eq!(
                ws.tabs.len(),
                2,
                "the helper has a tab of its own again; the heads were {ours:?}, the panes say {:?}, the tabs are {:?}",
                notes(ws),
                ws.tabs.iter().map(|tab| shape(&tab.root)).collect::<Vec<_>>()
            );
            assert_eq!((ws.tabs[0].root.leaves(), ws.tabs[1].root.leaves()), (vec![9401], vec![9402]));
            assert_eq!(ws.active, 1, "and it is in front, as a pane that is broken out is");
        });
        assert_eq!(doors_of(cx, &opened, 9402), (true, false), "with the chip of its Manager again");
    }

    #[gpui_kit::test]
    fn a_helper_is_not_brought_beside_a_manager_that_has_no_room_and_a_quiet_note_says_how_much_a_pane_keeps(cx: &mut TestAppContext) {
        use crate::config::HelpersOpen;
        // A window of 640: two panes of 320 and the gap are 648 of room. (Each window is in a block of its own: the window lock is one for the whole process, and a
        // test that opens a second window while it still holds the first waits for itself.)
        {
            let narrow = open_with(cx, (640.0, 700.0), &[&[9501]], HelpersOpen::Tab);
            appears(cx, &narrow, started_by(Some(9501), 9502));
            cx.update_window(narrow.1, |_, window, cx| narrow.2.update(cx, |ws, cx| ws.bring_beside(9502, window, cx))).unwrap();
            read(cx, &narrow, |ws, _, _| {
                assert_eq!((ws.tabs.len(), ws.tabs[0].root.leaves(), ws.tabs[1].root.leaves()), (2, vec![9501], vec![9502]), "nothing moved");
                let said = notes(ws);
                assert!(said.iter().any(|note| note.contains("320 by 140")), "the note has the numbers: {said:?}");
            });
        }
        // A tab of three panes has no room for a fourth, however wide the window is.
        {
            let full = open_with(cx, (2400.0, 1200.0), &[&[9601, 9602, 9603]], HelpersOpen::Tab);
            appears(cx, &full, started_by(Some(9601), 9604));
            cx.update_window(full.1, |_, window, cx| full.2.update(cx, |ws, cx| ws.bring_beside(9604, window, cx))).unwrap();
            read(cx, &full, |ws, _, _| {
                assert_eq!((ws.tabs.len(), ws.tabs[0].root.leaves().len(), ws.tabs[1].root.leaves()), (2, 3, vec![9604]), "nothing moved");
                assert!(!notes(ws).is_empty(), "and it says why");
            });
        }
        // A pane that nobody began is not a helper: there is nothing to bring.
        {
            let alone = open_with(cx, (1440.0, 900.0), &[&[9701], &[9702]], HelpersOpen::Tab);
            cx.update_window(alone.1, |_, window, cx| alone.2.update(cx, |ws, cx| ws.bring_beside(9702, window, cx))).unwrap();
            read(cx, &alone, |ws, _, _| assert_eq!(ws.tabs.len(), 2, "nothing moved"));
        }
    }
}
