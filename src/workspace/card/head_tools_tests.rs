//! Which tools the head of the panel draws at each width, and the one that fills the window: the logic of the choice (`head_tool_set`, `head_plan`) and not what it looks like.

use super::{HEAD_BARE, HEAD_TOOL, HEAD_TOOLS, HeadTools, Tool, ToolPage, head_plan, head_tool_set, tools_wanted};

/// The Files page of a folder, in a window that can fill: every tool of the head.
const FILES: ToolPage = ToolPage { tree: true, folders: true, can_fill: true, filling: false };
/// The Changes page: the tool that shuts the folders is the tree's.
const CHANGES: ToolPage = ToolPage { tree: true, folders: false, can_fill: true, filling: false };
/// A panel with no folder to look in.
const NO_FOLDER: ToolPage = ToolPage { tree: false, folders: false, can_fill: true, filling: false };

/// The tools in the order they are asked for in, each as drawn or not.
fn in_order(tools: HeadTools) -> [bool; 4] {
    [tools.find, tools.more, tools.collapse, tools.fill]
}

#[test]
fn the_tools_are_asked_for_in_the_order_they_are_kept_in_and_the_one_that_fills_the_window_is_the_last() {
    assert_eq!(tools_wanted(FILES), vec![Tool::Find, Tool::More, Tool::Collapse, Tool::Fill]);
    assert_eq!(tools_wanted(FILES).len(), HEAD_TOOLS);
    assert_eq!(tools_wanted(CHANGES), vec![Tool::Find, Tool::More, Tool::Fill]);
    assert_eq!(tools_wanted(NO_FOLDER), vec![Tool::More, Tool::Fill]);
    // Where the panel cannot fill the window (a window in one row) there is no such tool, at any width.
    for page in [FILES, CHANGES, NO_FOLDER] {
        let page = ToolPage { can_fill: false, ..page };
        assert!(!tools_wanted(page).contains(&Tool::Fill));
        let mut width = 0.0;
        while width <= 700.0 {
            assert!(!head_tool_set(width, 0.0, true, page).fill, "{width}: a tool that cannot work is drawn");
            width += 1.0;
        }
    }
}

#[test]
fn narrowing_the_head_takes_the_tools_last_first_and_the_one_that_fills_goes_before_any_other() {
    let mut before = HEAD_TOOLS;
    let mut width = 700.0;
    while width >= HEAD_BARE - 1.0 {
        let tools = head_tool_set(width, 0.0, true, FILES);
        let now = tools.count();
        assert!(now <= before, "{width}: a tool is back");
        // What is kept is the front part of the order the tools are asked for in.
        let order = in_order(tools);
        assert!(order[..now].iter().all(|kept| *kept), "{width}: {tools:?} is no front part of the order");
        before = now;
        width -= 1.0;
    }
    // All four where there is room for four, and where there is room for three it is the one that fills that is not there.
    assert_eq!(head_tool_set(HEAD_BARE + 4.0 * HEAD_TOOL, 0.0, true, FILES), HeadTools { find: true, more: true, collapse: true, fill: true });
    assert_eq!(head_tool_set(HEAD_BARE + 4.0 * HEAD_TOOL - 0.5, 0.0, true, FILES), HeadTools { find: true, more: true, collapse: true, fill: false });
}

#[test]
fn the_button_is_there_in_both_states_of_the_panel_where_the_room_is_for_every_tool() {
    for width in [HEAD_BARE + 4.0 * HEAD_TOOL, 400.0, 700.0] {
        for filling in [false, true] {
            let tools = head_tool_set(width, 0.0, true, ToolPage { filling, ..FILES });
            assert!(tools.fill && tools.count() == HEAD_TOOLS, "{width} wide, filling {filling}: {tools:?}");
        }
    }
}

#[test]
fn while_the_panel_fills_the_window_its_way_back_is_the_first_tool_kept_and_is_never_left_out() {
    let filling = ToolPage { filling: true, ..FILES };
    assert_eq!(tools_wanted(filling)[0], Tool::Fill);
    // With room for one tool it is the one; with room for two, the find sign comes after it.
    assert_eq!(head_tool_set(HEAD_BARE + HEAD_TOOL, 0.0, true, filling), HeadTools { fill: true, ..HeadTools::default() });
    assert_eq!(head_tool_set(HEAD_BARE + 2.0 * HEAD_TOOL, 0.0, true, filling), HeadTools { fill: true, find: true, ..HeadTools::default() });
    // With no room at all (a head narrower than its switch) it is kept still: a panel that covers the panes has a way out in sight.
    for page in [filling, ToolPage { filling: true, ..CHANGES }, ToolPage { filling: true, ..NO_FOLDER }] {
        for close in [true, false] {
            for width in [0.0, 40.0, HEAD_BARE - 1.0, HEAD_BARE] {
                assert!(head_tool_set(width, 0.0, close, page).fill, "{width} wide, the cross drawn {close}: no way back");
            }
        }
    }
}

#[test]
fn the_tool_that_fills_the_window_takes_nothing_from_the_head_it_is_in() {
    let mut dropped_for_the_head = 0;
    for page in [FILES, CHANGES, NO_FOLDER] {
        for (digits, chip) in [(0, false), (1, false), (3, false), (0, true), (2, true), (4, true)] {
            for close in [true, false] {
                let mut width = 130.0;
                while width <= 700.0 {
                    let (tools, fit) = head_plan(width, 0.0, close, digits, chip, page);
                    let (without, fit_without) = head_plan(width, 0.0, close, digits, chip, ToolPage { can_fill: false, ..page });
                    let look = format!("{width} wide, {digits} digits, chip {chip}, the cross drawn {close}");
                    // Whatever else the head has, it has with the tool as it has it without: the tool is drawn only where that costs the count, the chip and the other tools nothing.
                    assert_eq!(fit, fit_without, "{look}: the head keeps less with the tool");
                    assert_eq!((tools.find, tools.more, tools.collapse), (without.find, without.more, without.collapse), "{look}: another tool went for it");
                    if head_tool_set(width, 0.0, close, page).fill && !tools.fill {
                        dropped_for_the_head += 1;
                    }
                    width += 1.0;
                }
            }
        }
    }
    assert!(dropped_for_the_head > 0, "the widths that were tried held a head with room for the tool and not for the count and the chip with it");
}

#[test]
fn a_panel_that_fills_the_window_keeps_the_way_back_before_the_count_and_the_chip() {
    let filling = ToolPage { filling: true, ..FILES };
    // The room that is enough for the count and the chip with three tools and not with four: the way back is drawn and the head keeps what it can.
    let mut width = 130.0;
    while width <= 700.0 {
        let (tools, _) = head_plan(width, 0.0, true, 2, true, filling);
        assert!(tools.fill, "{width}: the way back is drawn");
        width += 1.0;
    }
}
