//! The List as wide rows (build6_board_decide, S5): one 72-point row for each agent under the Board's three heads, every height of it said in
//! one place (`ListLayout`), a row that asks with its decision in it (the card's own buttons, pressed by the card's own function), 60 rows
//! that scroll to the end and back, and the keys that walk the rows and bring each into sight. The windows are of GPUI's test platform with
//! plain panes that say how they stand (no program starts).

use super::list::{LIST_CARD, LIST_HEAD, LIST_ROW, ListLayout, list_offers, list_reveal, list_view_h, offer_letters};
use super::*;
use crate::waiting::{Choice, Risk};

fn choice(label: &str, risk: Risk) -> Choice {
    Choice { id: String::new(), label: label.to_string(), risk }
}

#[test]
fn every_head_and_row_of_the_list_lies_where_the_one_layout_says() {
    // A row is the card of the Board laid wide, 64 points, and the air under it, 8: twice the 36 it was, as the owner's picture has it.
    assert_eq!((LIST_ROW, LIST_CARD, LIST_HEAD), (72.0, 64.0, 36.0));
    assert_eq!(LIST_ROW - LIST_CARD, design::SM);
    // Two rows under Needs you, none under Running (its one line takes 24), three under Done.
    let layout = ListLayout::of([2, 0, 3]);
    assert_eq!(layout.rows_top(0), LIST_HEAD, "the first head is at the top of the page and its rows come right under it");
    assert_eq!(layout.row_top(0, 1), LIST_HEAD + LIST_ROW);
    // The second section begins after the first's rows and the 8 points between sections; a section with no row is its head and its line.
    let second = LIST_HEAD + 2.0 * LIST_ROW + design::SM;
    assert_eq!(layout.rows_top(1), second + LIST_HEAD);
    let third = second + LIST_HEAD + 24.0 + design::SM;
    assert_eq!(layout.rows_top(2), third + LIST_HEAD);
    assert_eq!(layout.row_top(2, 2), third + LIST_HEAD + 2.0 * LIST_ROW);
    // The page ends with the air under its last row and the margin of the page.
    assert_eq!(layout.total(), third + LIST_HEAD + 3.0 * LIST_ROW + PANEL_PAD);
    assert_eq!(layout.max_scroll(300.0), layout.total() - 300.0);
    assert_eq!(layout.max_scroll(10_000.0), 0.0, "a page that fits in its room does not scroll");
}

#[test]
fn the_rows_that_are_built_and_the_spacers_round_them_are_the_whole_of_a_section() {
    for rows in [0usize, 1, 7, 100] {
        let layout = ListLayout::of([3, rows, 3]);
        for view_top in [0.0, 300.0, 1800.0, 6000.0, 20000.0] {
            let (first, last, before, after) = layout.slice(1, view_top, 700.0);
            assert!(first <= last && last <= rows, "{rows} rows at {view_top}: {first}..{last}");
            let built = (last - first) as f32 * LIST_ROW;
            // What is built and what stands in for the rest is as long as the rows are, to the point.
            let total = before + built + after;
            if rows == 0 {
                assert_eq!(total, 0.0);
            } else if first < last {
                assert!((total - rows as f32 * LIST_ROW).abs() < 1e-3, "{rows} rows at {view_top}: {before} + {built} + {after}");
            }
            // The spacer over the first built row is where that row lies, from the first row of the section.
            if first < last {
                assert!((before - first as f32 * LIST_ROW).abs() < 1e-3, "{before} for {first} rows over");
            }
        }
    }
}

#[test]
fn the_keys_bring_a_row_into_sight_only_when_it_is_not_and_bring_a_first_row_with_its_head() {
    // Two rows under Needs you, three under Working, one under Done (the last holds what was Review and what was Done).
    let laid = Laid { by_state: [vec![0, 1], vec![2, 3, 4], Vec::new(), vec![5]], ..Laid::default() };
    let layout = ListLayout::of_laid(&laid);
    let room = 300.0;
    assert_eq!(list_reveal(&laid, 0, 0.0, room), None, "the first row and its head are in sight");
    assert_eq!(list_reveal(&laid, 2, 0.0, room), None, "a row of the next section whose head is in sight too");
    // The fourth row is under the foot of the room: the page goes down by what lets its card end at the foot.
    let row = layout.row_top(1, 1);
    assert_eq!(list_reveal(&laid, 3, 0.0, room), Some(row + LIST_CARD - room));
    // The last row is far down: the page goes as far as the room lets it, not past its end.
    let to = list_reveal(&laid, 5, 0.0, room).expect("it is out of sight");
    assert!(to <= layout.max_scroll(room) && to > 0.0, "{to}");
    // Going back up, a first row comes with the head over it, so that the page is at its top for the very first.
    assert_eq!(list_reveal(&laid, 0, to, room), Some(0.0));
    assert_eq!(list_reveal(&laid, 2, to, room), Some(layout.row_top(1, 0) - LIST_HEAD), "the first row of the second section comes with its head");
    // A tab that is not a row of the List (a shell) is not scrolled to.
    assert_eq!(list_reveal(&laid, 9, 0.0, room), None);
    // The room the List scrolls in is what is under the line over it, and not less than 160.
    assert_eq!(list_view_h(800.0), 800.0 - HEADER_H);
    assert_eq!(list_view_h(100.0), 160.0);
}

#[test]
fn a_row_has_buttons_for_up_to_three_offers_and_never_loses_the_way_to_refuse_or_picks_three_for_no_reason() {
    let yes = choice("Yes", Risk::Allow);
    let always = choice("Yes, and don't ask again", Risk::Always);
    let no = choice("No", Risk::Deny);
    let maybe = choice("Maybe", Risk::Neutral);
    assert_eq!(list_offers(&[]), None, "an agent that offers nothing to press keeps its Open");
    assert_eq!(list_offers(std::slice::from_ref(&yes)), Some(vec![0]));
    assert_eq!(list_offers(&[yes.clone(), always.clone(), no.clone()]), Some(vec![0, 1, 2]), "the three of Claude Code's dialog are all in the row");
    // A permission with a longer list: the first two and the last, which refuses.
    assert_eq!(list_offers(&[yes.clone(), always.clone(), maybe.clone(), no.clone()]), Some(vec![0, 1, 3]));
    assert_eq!(list_offers(&[yes.clone(), always.clone(), maybe.clone(), maybe.clone(), no.clone()]), Some(vec![0, 1, 4]));
    // A question with many answers, or a list that does not end in a refusal: no three are chosen for the person; the click opens the tab.
    assert_eq!(list_offers(&[maybe.clone(), maybe.clone(), maybe.clone(), maybe.clone()]), None);
    assert_eq!(list_offers(&[yes.clone(), always.clone(), maybe.clone(), yes.clone()]), None);
    assert_eq!(list_offers(&[no.clone(), maybe.clone(), maybe.clone(), no.clone()]), None, "a list that begins by refusing is not a permission");
}

#[test]
fn the_words_of_the_buttons_are_cut_to_the_room_the_row_has_and_to_no_fewer_than_six_letters() {
    // Claude Code's three: `Yes` and two sentences. In the room of a window of 900 or more (the List stops at 880) all of them fit as the
    // card says them (26 letters at most); in a narrower one the sentences are cut, the short one is not.
    let counts = [3, 44, 49];
    let room = |card_w: f32| card_w - 2.0 * CARD_PAD - 20.0 - 2.0 * design::MD - 200.0;
    assert_eq!(offer_letters(&counts, room(832.0)), 26, "832 is the card of a window of 880 and more");
    let narrow = offer_letters(&counts, room(592.0));
    assert!((10..26).contains(&narrow), "a window of 640 cuts the words a little: {narrow}");
    assert_eq!(offer_letters(&counts, 0.0), 6, "no room at all: six letters and an ellipsis");
    // What is chosen fits side by side, as far as the least allows.
    let fits = |letters: usize| counts.iter().map(|&n| super::ask::button_w_of(n.min(letters))).sum::<f32>() + 2.0 * design::SM;
    assert!(fits(narrow) <= room(592.0) && (narrow == 26 || fits(narrow + 1) > room(592.0)), "{narrow} is the most that fits");
}

#[cfg(feature = "offscreen")]
mod window_tests {
    use super::super::height_tests::window_with_threads;
    use super::super::names_tests::{Opened, attach_seen_tab, open, pane_info, quiet_workspace, status_of};
    use super::*;
    use crate::chat::Input;
    use crate::chat_ui::ChatView;
    use crate::wire::AgentState;
    use crate::workspace::popover_kit;
    use gpui_kit::TestAppContext;

    /// The padding at each side of the words of a button (`widgets::button`): what the box of its probe leaves out.
    const BUTTON_PAD: f32 = 14.0;

    /// What Claude Code draws when it asks leave to run a command: three offers, read off the pane's screen.
    const DIALOG: &str = "\r\n Bash command\r\n\r\n   cargo test --release\r\n   Run the unit tests\r\n\r\n Do you want to proceed?\r\n \u{276f} 1. Yes\r\n   2. Yes, and don't ask again for cargo commands\r\n   3. No, and tell Claude what to do differently (esc)\r\n";

    /// A window `size` wide and high, with the workspace that `make` builds in it.
    fn sized_window(cx: &mut TestAppContext, (width, height): (f32, f32), make: impl FnOnce(&mut Window, &mut Context<Workspace>) -> Workspace + 'static) -> Opened {
        let guard = crate::probe::lock_window();
        let options = gpui_kit::WindowOptions {
            window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
                gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
                gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)),
            ))),
            ..Default::default()
        };
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(options, cx, move |window, cx| cx.new(|cx| make(window, cx))).expect("a window")
        });
        (guard, handle, view)
    }

    /// Writes `text` on the screen of the pane, as the program in it would.
    fn draw(cx: &mut TestAppContext, workspace: &gpui_kit::Entity<Workspace>, pane: PaneId, text: &str) {
        use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
        let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
        cx.update(|cx| {
            terminal.update(cx, |terminal, _| {
                let mut term = terminal.term.lock();
                Processor::<StdSyncHandler>::new().advance(&mut *term, text.as_bytes());
            })
        });
    }

    /// The boxes of the rows and of the buttons in them, by their names.
    fn rows_and_buttons(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle) -> std::collections::BTreeMap<String, [f32; 4]> {
        let mut boxes = popover_kit::spots(cx, handle, "overview-");
        boxes.extend(popover_kit::spots(cx, handle, "board-choose-"));
        boxes
    }

    /// Sixty tabs of a Terminal agent: every sixth waits (ten, and each shows the dialog of `DIALOG` on its screen, so its row has three
    /// offers), three of every six work (thirty) and two are done (twenty). The panes are `400` and on, the tabs are named `agent N`.
    fn sixty_rows(cx: &mut TestAppContext, size: (f32, f32)) -> Opened {
        let opened = sized_window(cx, size, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            for n in 0..60u32 {
                let pane = 400 + n;
                let (state, words) = match n % 6 {
                    0 => (AgentState::Waiting, "Needs approval: Run cargo test"),
                    1..=3 => (AgentState::Working, "Working"),
                    _ => (AgentState::Done, "done"),
                };
                let info = pane_info(pane, "claude", Some(status_of(state, words, "run the tests", pane as u64)));
                attach_seen_tab(&mut ws, &info, Some(&format!("agent {n}")), window, cx);
            }
            ws.active = 0;
            ws
        });
        for n in (0..60u32).step_by(6) {
            draw(cx, &opened.2, 400 + n, DIALOG);
        }
        cx.run_until_parked();
        opened
    }

    /// The tabs of each section of the List and where its rows lie, as the window lays them.
    fn laid_out(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> ([Vec<usize>; LANES], ListLayout) {
        workspace.update(cx, |ws, cx| {
            let agents = ws.agents(cx);
            let laid = ws.board_layout(&agents, cx);
            (lanes_of(&laid.by_state), ListLayout::of_laid(&laid))
        })
    }

    /// The page taken `down` points from its top, as the wheel would.
    fn scroll_to(cx: &mut TestAppContext, (_, handle, workspace): &Opened, down: f32) {
        handle
            .update(cx, |_, _, cx| {
                workspace.update(cx, |ws, cx| {
                    let overview = ws.overview.as_ref().expect("the overview is open");
                    overview.scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-down)));
                    cx.notify();
                });
            })
            .expect("the window is open");
    }

    /// How far the page is taken now, how far it can be, and how high the room it scrolls in is, all in points.
    fn scrolled(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> (f32, f32, f32) {
        workspace.read_with(cx, |ws, _| {
            let overview = ws.overview.as_ref().expect("the overview is open");
            (-f32::from(overview.scroll.offset().y), f32::from(overview.scroll.max_offset().y), list_view_h(overview.room))
        })
    }

    fn card(ix: usize) -> String {
        format!("overview-card-{ix}")
    }

    fn at_of(lanes: &[Vec<usize>; LANES], ix: usize) -> (usize, usize) {
        lanes.iter().enumerate().find_map(|(lane, members)| members.iter().position(|&member| member == ix).map(|at| (lane, at))).expect("a row of the List")
    }

    /// A key of the overview, as the keyboard says it.
    fn key(cx: &mut TestAppContext, (_, handle, workspace): &Opened, name: &str) {
        let event = gpui_kit::KeyDownEvent { keystroke: gpui_kit::Keystroke::parse(name).expect("a key"), is_held: false, prefer_character_input: false };
        handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.overview_key(&event, window, cx))).expect("the window is open");
    }

    fn cursor(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> usize {
        workspace.read_with(cx, |ws, _| ws.overview.as_ref().map_or(usize::MAX, |overview| overview.cursor))
    }

    #[gpui_kit::test]
    fn sixty_rows_scroll_to_the_end_and_back_and_each_lies_where_the_one_layout_says(cx: &mut TestAppContext) {
        let opened = sixty_rows(cx, (1440.0, 900.0));
        open(cx, &opened, ViewMode::List);
        let (lanes, layout) = laid_out(cx, &opened);
        assert_eq!(lanes.iter().map(Vec::len).collect::<Vec<_>>(), [10, 30, 20], "ten wait, thirty work and twenty are done: one row for each of the 60");
        let (first, last) = (lanes[0][0], *lanes[2].last().expect("a row that is done"));

        // At the top: the first row is drawn and the last is not, and only the rows in view are built.
        let at_top = popover_kit::spots(cx, opened.1, "overview-card-");
        assert!(at_top.contains_key(&card(first)), "the first row is drawn at the top");
        assert!(!at_top.contains_key(&card(last)), "the last row is not drawn at the top");
        assert!(at_top.len() <= 24, "only the rows in view (and two each way) are built, got {}", at_top.len());
        // Each row is as high as the layout counts a card, and lies where the layout puts it, counted from the first.
        let (lane0, at0) = at_of(&lanes, first);
        let first_top = at_top[&card(first)][1];
        for (name, [_, top, _, height]) in &at_top {
            let ix: usize = name.trim_start_matches("overview-card-").parse().expect("a row's name ends in its tab");
            let (lane, at) = at_of(&lanes, ix);
            assert_eq!(*height, LIST_CARD, "{name} is a card of 64 points");
            let said = layout.row_top(lane, at) - layout.row_top(lane0, at0);
            assert!((top - first_top - said).abs() < 0.5, "{name} lies {} from the first row and the layout says {said}", top - first_top);
        }

        // At the end: the page goes as far as the layout says it is long, the last row is drawn whole and the first is not drawn.
        scroll_to(cx, &opened, 1.0e6);
        let at_end = popover_kit::spots(cx, opened.1, "overview-card-");
        let (down, most, view_h) = scrolled(cx, &opened);
        assert!((most - layout.max_scroll(view_h)).abs() < 0.5, "the page scrolls through {most} and the layout counted {}", layout.max_scroll(view_h));
        assert!((down - most).abs() < 0.5, "the wheel went to the end: {down} of {most}");
        assert!(at_end.contains_key(&card(last)) && !at_end.contains_key(&card(first)), "the last row is drawn at the end and the first is not");
        let [_, top, _, height] = at_end[&card(last)];
        assert!(top + height <= 900.0 + 0.5, "the last row ends inside the window: {top} + {height}");
        assert!(at_end.len() <= 24, "only the rows in view are built at the end too, got {}", at_end.len());

        // And back: the first row is where it was, to the point, and the last is gone again.
        scroll_to(cx, &opened, 0.0);
        let again = popover_kit::spots(cx, opened.1, "overview-card-");
        assert_eq!(again.get(&card(first)), at_top.get(&card(first)), "the first row is where it was");
        assert!(!again.contains_key(&card(last)), "the last row is not drawn again");
    }

    #[gpui_kit::test]
    fn the_keys_walk_the_rows_in_the_order_they_are_drawn_and_each_row_they_come_to_is_in_sight(cx: &mut TestAppContext) {
        let opened = sixty_rows(cx, (1440.0, 900.0));
        open(cx, &opened, ViewMode::List);
        let (lanes, _) = laid_out(cx, &opened);
        let order: Vec<usize> = lanes.iter().flatten().copied().collect();
        let (area_top, area_bottom) = opened.2.read_with(cx, |ws, _| {
            let top = ws.bar_height() + HEADER_H;
            (top, top + list_view_h(ws.overview.as_ref().map_or(0.0, |overview| overview.room)))
        });
        assert_eq!(cursor(cx, &opened), order[0], "the keys begin on the tab in front, the first row");
        for (step, &ix) in order.iter().enumerate().skip(1) {
            key(cx, &opened, "down");
            assert_eq!(cursor(cx, &opened), ix, "step {step}: the next row in the order of the sections");
            let drawn = popover_kit::spots(cx, opened.1, "overview-card-");
            let [_, top, _, height] = *drawn.get(&card(ix)).unwrap_or_else(|| panic!("step {step}: the row {ix} of the keys is not drawn"));
            assert!(top >= area_top - 0.5 && top + height <= area_bottom + 0.5, "step {step}: row {ix} is at {top}..{} and the page is {area_top}..{area_bottom}", top + height);
        }
        // Past the last row it is the first, and the page is at its top for it.
        key(cx, &opened, "down");
        assert_eq!(cursor(cx, &opened), order[0]);
        assert_eq!(scrolled(cx, &opened).0, 0.0, "the first row comes with its head, so the page is at its top");
        // Up from the first row it is the last, and the page is taken down to it: its card ends at the foot of the room, so what is left under
        // it is the air under the row and the margin of the page.
        key(cx, &opened, "up");
        assert_eq!(cursor(cx, &opened), *order.last().expect("a last row"));
        let (down, most, _) = scrolled(cx, &opened);
        assert!(down > 0.0 && most - down <= (LIST_ROW - LIST_CARD) + PANEL_PAD + 0.5, "{down} of {most}");
    }

    #[gpui_kit::test]
    fn a_terminal_agent_that_asks_has_its_three_offers_in_its_one_row_and_a_press_is_the_cards_press(cx: &mut TestAppContext) {
        let opened = sized_window(cx, (1440.0, 900.0), |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            let waits = pane_info(380, "claude", Some(status_of(AgentState::Waiting, "Needs approval: Run cargo test", "Run the tests", 380)));
            attach_seen_tab(&mut ws, &waits, Some("terminal agent"), window, cx);
            let busy = pane_info(381, "claude", Some(status_of(AgentState::Working, "Working", "Run the tests", 381)));
            attach_seen_tab(&mut ws, &busy, Some("busy"), window, cx);
            ws.active = 1;
            ws
        });
        draw(cx, &opened.2, 380, DIALOG);
        open(cx, &opened, ViewMode::List);
        let said = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let log = said.clone();
        let _listening = cx.update(|cx| {
            cx.subscribe(&opened.2, move |_, event: &WorkspaceEvent, _| {
                if let WorkspaceEvent::BoardAnswer { pane, option, label } = event {
                    log.borrow_mut().push((*pane, *option, label.clone()));
                }
            })
        });
        let boxes = rows_and_buttons(cx, opened.1);
        let row = boxes["overview-card-0"];
        assert_eq!(row[3], LIST_CARD, "an ask is one row of the List, as high as any other");
        let buttons: Vec<[f32; 4]> = (0..3).map(|at| *boxes.get(&format!("board-choose-0-{at}")).unwrap_or_else(|| panic!("no button for offer {at}: {:?}", boxes.keys()))).collect();
        assert!(!boxes.contains_key("board-choose-0-3"), "one button for each of the three offers");
        for button in &buttons {
            assert!(button[1] >= row[1] && button[1] + button[3] <= row[1] + row[3], "a button stands inside the row: {button:?} in {row:?}");
            assert!((button[1] + button[3] / 2.0 - (row[1] + row[3] / 2.0)).abs() < 1.0, "and in the middle of it");
        }
        // A named box is the content of the button (`probe::named` adds a child, which lies inside the button's own padding): the button ends
        // `BUTTON_PAD` after it.
        let end = buttons[2][0] + buttons[2][2] + BUTTON_PAD;
        assert!((end - (row[0] + row[2] - CARD_PAD)).abs() < 1.0, "the buttons are at the end of the row: they end {end}, the row's padding is at {}", row[0] + row[2] - CARD_PAD);
        assert!(buttons[0][0] < buttons[1][0] && buttons[1][0] < buttons[2][0], "in the agent's order");
        // The words of the row keep their room: the first button begins well after the row's left edge.
        assert!(buttons[0][0] - row[0] >= 200.0, "{buttons:?}");
        // The press is the card's press: one event for the shell, with the pane, the offer and the words it was drawn with.
        popover_kit::click(cx, opened.1, "board-choose-", "board-choose-0-1");
        assert_eq!(&*said.borrow(), &[(380, 1, "Yes, and don't ask again for cargo commands".to_string())]);
        assert_eq!(opened.2.read_with(cx, |ws, _| ws.active), 1, "the press does not take the person to the tab");
    }

    #[gpui_kit::test]
    fn a_thread_that_asks_is_answered_from_its_row_as_from_its_card(cx: &mut TestAppContext) {
        let opened = window_with_threads(cx, (1440.0, 900.0), 370, 1, 1);
        open(cx, &opened, ViewMode::List);
        let boxes = rows_and_buttons(cx, opened.1);
        assert_eq!(boxes["overview-card-0"][3], LIST_CARD);
        assert!((0..3).all(|at| boxes.contains_key(&format!("board-choose-0-{at}"))), "the three offers of the Thread are in its row: {:?}", boxes.keys());
        assert!(!boxes.keys().any(|name| name.starts_with("board-choose-1-")), "the Thread that only works asks nothing");
        ChatView::forget_told();
        popover_kit::click(cx, opened.1, "board-choose-", "board-choose-0-2");
        assert_eq!(ChatView::said_so(), [Input::Answer { ask: 1, choice: Some(2) }], "the row's Reject is what the Thread's own Reject tells its agent");
    }

    #[gpui_kit::test]
    fn five_asks_are_five_rows_with_their_buttons_inside_them_in_a_big_window_and_in_a_narrow_one(cx: &mut TestAppContext) {
        for (n, size) in [(0u32, (1440.0, 900.0)), (1, (900.0, 600.0))] {
            let opened = window_with_threads(cx, size, 410 + 10 * n, 5, 2);
            open(cx, &opened, ViewMode::List);
            let boxes = rows_and_buttons(cx, opened.1);
            for ix in 0..5usize {
                let row = *boxes.get(&card(ix)).unwrap_or_else(|| panic!("{size:?}: row {ix} is not drawn: {:?}", boxes.keys()));
                assert_eq!(row[3], LIST_CARD, "{size:?}: row {ix} is one row of 64 points, as high as the others");
                for at in 0..3 {
                    let button = boxes[&format!("board-choose-{ix}-{at}")];
                    assert!(button[0] - BUTTON_PAD >= row[0] && button[0] + button[2] + BUTTON_PAD <= row[0] + row[2] + 0.5, "{size:?}: button {at} of row {ix} stands inside it: {button:?} in {row:?}");
                    assert!(button[1] >= row[1] && button[1] + button[3] <= row[1] + row[3], "{size:?}: and inside it from above to below");
                }
                // The words keep a room of their own beside the buttons.
                let first = boxes[&format!("board-choose-{ix}-0")];
                assert!(first[0] - row[0] >= 200.0, "{size:?}: the title and the sentence keep their room: {first:?} in {row:?}");
            }
        }
    }

    #[gpui_kit::test]
    fn the_heads_say_the_three_lanes_of_the_board_and_the_describe_of_the_list_says_so_too(cx: &mut TestAppContext) {
        let opened = sixty_rows(cx, (1440.0, 900.0));
        open(cx, &opened, ViewMode::List);
        let described = super::super::lanes_tests::described(cx, &opened);
        let head = |prefix: &str| described.lines().find(|line| line.starts_with(prefix)).unwrap_or_else(|| panic!("no `{prefix}` in:\n{described}")).to_string();
        // MENDED to the new fact (build157, item 8): the head of the lane of an agent that works says Working.
        assert!(head("overview heads: ").starts_with("overview heads: Needs you 10 | Working 30 | Done 20"), "{described}");
        assert!(head("overview trays: ").starts_with("overview trays: Needs you ["), "{described}");
        assert_eq!(head("overview trays: ").matches(" | ").count(), 2, "three sections, and no fourth: {}", head("overview trays: "));
        // The heads are drawn, one for each lane, one under the other, each over its rows.
        let boxes = popover_kit::spots(cx, opened.1, "overview-word-");
        let words: Vec<[f32; 4]> = ["needs-input", "working", "idle-done"].iter().map(|slug| boxes[&format!("overview-word-{slug}")]).collect();
        assert!(words[0][1] < words[1][1] && words[1][1] < words[2][1], "{words:?}");
    }
}
