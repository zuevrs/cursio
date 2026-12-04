//! The Thread's composer after the owner's A868 to A874 (`design57_composer_one_row_both_states`), one test for each of the first five faults he found: the path stands once in an
//! empty Thread, the first menu opens over its chip and the field does not move, a tab of another agent has none of the Thread's own agent's rows, no row says again what the ring
//! says, and the row of tabs has the one door to the agents that are not ready, to the Terminal and to `Add an agent`. Each reads what the window draws; the plans that the menus are
//! drawn from are held to the drawn menus in `new_room_menu` and `model_agent_tabs`, and what each tab lists is data (`agent_tabs/tests.rs`).

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::{Boxes, click_named};
use super::menus_and_slash::{close_menu, drawn_again, names_with, slash_window};
use super::model_agent_tabs::{click, lit_tab, press, seen, settings, tell, watch_picks, window_of};
use super::*;
use crate::chat_ui::agent_list::{AgentList, AgentRow};
use crate::chat_ui::branch_chip::WhereNow;
use crate::chat_ui::newroom::MenuPlace;
use std::rc::Rc;

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// The window at `width` by `height`, drawn until it settles, and the boxes of what is named in it.
fn drawn(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// `drawn` once the clock has gone past the glide of the field (200 ms), so that where the field stands is where it is laid out.
fn settled_at(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    let _ = drawn(window, cx, width, height);
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    drawn(window, cx, width, height)
}

fn at(boxes: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", names_with(boxes, "chat-")))
}

/// A Thread that the window told where its folder stands (a branch of it), so that it has the chain that says where it works.
fn with_chain(cx: &mut TestAppContext, view: &Entity<ChatView>) {
    view.update(cx, |view, _| view.set_where_source(Rc::new(|_: &gpui_kit::App| Some(WhereNow { branch: Some("main".into()), worktree: false }))));
}

/// How many chips say the folder in what is drawn: the folder of the row over the field of an empty Thread and the folder of the chain in the bar.
fn folders(boxes: &Boxes) -> usize {
    ["chat-new-folder", "chat-where-folder"].iter().filter(|name| boxes.contains_key(**name)).count()
}

#[gpui_kit::test]
fn the_path_stands_once_in_an_empty_thread_at_every_width_and_in_a_thread_with_words(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, vec![hello("Claude Code"), super::menus_and_slash::claude_settings("default")]);
    with_chain(cx, &view);
    for (width, height) in [(900.0f32, 700.0f32), (700.0, 600.0), (520.0, 600.0), (420.0, 600.0), (400.0, 600.0), (320.0, 600.0)] {
        let boxes = cx.update_window(handle, |_, window, cx| settled_at(window, cx, width, height)).unwrap();
        assert!(boxes.contains_key("chat-state-room"), "{width}x{height}: the empty Thread has its field in the middle: {:?}", names_with(&boxes, "chat-"));
        // (Mended for his A994 on b1900: in a pane under 420 the chain is the branch's name alone, the narrow Thread's door to the Branch view, and the folder is the head's to say there.)
        let alone = view.read_with(cx, |view, _| view.narrow_class()) < crate::chat_ui::narrow::Class::Wide;
        assert_eq!(folders(&boxes), usize::from(!alone), "{width}x{height}: the folder is said once, in the foot line's chain and not in a row over the field too (and not at all where the chain is the branch alone): {:?}", names_with(&boxes, "chat-"));
        // (Mended for build305, the owner's A910, way C: the row over the field is gone at every width and the chain stands in the foot line at every width, so it is the chain that says it.)
        assert!(boxes.contains_key("chat-where"), "{width}x{height}: the chain says it at every width: {:?}", names_with(&boxes, "chat-"));
        assert!(!boxes.contains_key("chat-new-folder") && !boxes.contains_key("chat-new-branch"), "{width}x{height}: and the row over the field is gone: {:?}", names_with(&boxes, "chat-new-"));
    }
    // The first message: the row is gone with the room, and the chain is what says it.
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Started], cx));
        let boxes = settled_at(window, cx, 900.0, 700.0);
        assert!(!boxes.contains_key("chat-state-room"), "the field is at the foot");
        assert_eq!(folders(&boxes), 1, "{:?}", names_with(&boxes, "chat-"));
        assert!(boxes.contains_key("chat-where-folder"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_first_menu_of_an_empty_thread_opens_over_its_chip_and_the_field_does_not_move_in_a_short_pane_either(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _clock) = window_of(cx);
    tell(cx, &view, three_ready_agents);
    let mut kept = 0;
    // A pane of 500 is not here: the menu of this agent (with its row of `Mode` under the list) is 287 points tall with the least list of three rows, and the room over the chip
    // of a field in the middle of a pane of 500 is 256, so that pane has no place over its chip and the menu goes the old way (`MenuPlace::Glide`, which `new_room_glide` holds to).
    for (width, height) in [(420.0f32, 600.0f32), (420.0, 640.0), (900.0, 700.0)] {
        let before = cx.update_window(handle, |_, window, cx| settled_at(window, cx, width, height)).unwrap();
        assert!(before.contains_key("chat-state-room"), "{width}x{height}: the room stands in the middle with no menu open: {:?}", names_with(&before, "chat-"));
        let field = at(&before, "chat-field");
        cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-setting-model")).unwrap();
        cx.run_until_parked();
        let (way, tall) = cx.update_window(handle, |_, _, cx| view.read(cx).open_menu()).unwrap().expect("the menu is open and the Thread knows it");
        let open = cx.update_window(handle, |_, window, cx| settled_at(window, cx, width, height)).unwrap();
        assert!(open.contains_key("chat-model-tabs"), "{width}x{height}: it is the first menu with its row of tabs: {:?}", names_with(&open, "chat-model"));
        assert_ne!(way, MenuPlace::Glide, "{width}x{height}: the menu is {tall} points tall and the list gave rows up to be over its chip");
        assert!((at(&open, "chat-field").1 - field.1).abs() <= 0.5, "{width}x{height}: the field's top edge is where it was while the menu is open: {field:?} {:?}", at(&open, "chat-field"));
        assert!(open.contains_key("chat-state-room"), "{width}x{height}: and the room stands in the middle");
        let menu = at(&open, "chat-model-menu");
        assert!(menu.1 >= -0.5, "{width}x{height}: the menu does not reach over the head of the pane: {menu:?}");
        assert!(names_with(&open, "chat-setting-model-").len() >= 3, "{width}x{height}: and the list keeps three rows at least: {:?}", names_with(&open, "chat-setting-model-"));
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
        let after = cx.update_window(handle, |_, window, cx| settled_at(window, cx, width, height)).unwrap();
        assert!((at(&after, "chat-field").1 - field.1).abs() <= 0.5, "{width}x{height}: and where it was after the menu is shut");
        kept += 1;
    }
    assert_eq!(kept, 3);
}

/// The list of agents of a Thread of Claude Code with Codex and Gemini CLI ready, OpenCode waiting for a sign-in, and nothing said yet (so the Terminal is a choice too).
fn three_ready_agents() -> AgentList {
    let agent = |name: &str, word: &str, in_use: bool| AgentRow {
        id: crate::catalogue::slug(name),
        name: name.into(),
        word: word.into(),
        command: String::new(),
        note: String::new(),
        lacks: String::new(),
        in_use,
        open: 0,
    };
    AgentList {
        rows: vec![agent("Claude Code", "", true), agent("Codex", "", false), agent("Gemini CLI", "", false), agent("OpenCode", "Sign in", false)],
        current: "Claude Code".into(),
        terminal: true,
        ..AgentList::default()
    }
}

#[gpui_kit::test]
fn a_tab_of_another_agent_has_none_of_the_rows_of_the_threads_own_agent_and_the_own_tab_has_them(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    let dir = crate::testkit::scratch::dir("composer-kept-lists");
    let _disk = crate::testkit::small_jobs::keep_in(&dir);
    // Codex listed two models in an earlier run: three days ago, and none in this run.
    let codex = crate::vendors::by_name("Codex").expect("Codex is a card").spec().key;
    let then = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs()).saturating_sub(3 * 24 * 3600);
    crate::testkit::small_jobs::keep_for_test(codex, &[("gpt-6.1".to_string(), "GPT-6.1".to_string()), ("gpt-6.1-mini".to_string(), "GPT-6.1 Mini".to_string())], then);
    tell(cx, &view, three_ready_agents);
    let items = settings();
    let own = cx
        .update_window(handle, |_, window, cx| {
            close_menu(window, cx);
            terminal.update(cx, |terminal, cx| terminal.hears(&[hello("Claude Code"), Event::Settings { items: items.clone() }], cx));
            view.update(cx, |_, cx| cx.notify());
            window.resize(gpui_kit::size(px(860.0), px(760.0)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            click_named(window, cx, "chat-setting-model");
            drawn_again(window, cx)
        })
        .unwrap();
    assert_eq!(lit_tab(&own), ["claude-code"], "the Thread's own agent's tab is lit when the menu opens: {:?}", names_with(&own, "chat-model"));
    assert!(own.keys().any(|name| name.starts_with("chat-effort-")), "its own tab has the strip of how much it thinks: {:?}", names_with(&own, "chat-"));
    // (Mended for the owner's A933d: the mode is the chip of the foot line and has no row in this menu, so what stands under the own tab and not under another's is the models that the
    // agent lists, with its strip.)
    let own_rows = names_with(&own, "chat-setting-model-");
    assert!(!own_rows.is_empty(), "and the models that it lists: {:?}", names_with(&own, "chat-"));
    assert!(!own.contains_key("chat-model-row-mode"), "and no row of the mode: its chip is in the foot line: {:?}", names_with(&own, "chat-model-row-"));
    // Codex's tab: the models it listed, dated, and nothing of Claude's.
    // (the press and the draw are one update here, and the menu hears of the lit tab at the end of an update: what is drawn after it is what a hand sees at its next frame)
    press(cx, handle, "right");
    let other = seen(cx, handle);
    assert_eq!(lit_tab(&other), ["codex"], "{:?}", names_with(&other, "chat-model"));
    assert_eq!(names_with(&other, "chat-model-row-"), Vec::<String>::new(), "no row of the Thread's own agent stands under another agent's tab: {:?}", names_with(&other, "chat-"));
    assert!(own_rows.iter().all(|name| !other.contains_key(name.as_str())), "nor a model of it: {:?}", names_with(&other, "chat-setting-model-"));
    assert!(!other.keys().any(|name| name.starts_with("chat-effort-")), "nor its strip of how much it thinks: {:?}", names_with(&other, "chat-"));
    assert_eq!(names_with(&other, "chat-setting-model-codex-").len(), 2, "what Codex listed: {:?}", names_with(&other, "chat-"));
    assert!(other.contains_key("chat-model-dated"), "with when it was seen: {:?}", names_with(&other, "chat-model"));
    // An agent that never listed has the one row that goes on with it.
    press(cx, handle, "right");
    let gemini = seen(cx, handle);
    assert_eq!(lit_tab(&gemini), ["gemini-cli"]);
    assert!(gemini.contains_key("chat-model-continue-gemini-cli"), "{:?}", names_with(&gemini, "chat-model"));
    assert_eq!(names_with(&gemini, "chat-model-row-"), Vec::<String>::new(), "{:?}", names_with(&gemini, "chat-"));
    // Back on the own tab the rows are back where they were.
    click(cx, handle, "chat-model-tab-claude-code");
    let back = seen(cx, handle);
    assert_eq!(names_with(&back, "chat-setting-model-"), own_rows, "the same rows in the same order: {:?}", names_with(&back, "chat-"));
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn the_menu_has_no_row_that_says_what_the_ring_says_at_any_fill_and_the_ring_is_the_one_door_to_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    let items = settings();
    for percent in [0u64, 12, 74, 75, 89, 90, 100] {
        let boxes = cx
            .update_window(handle, |_, window, cx| {
                close_menu(window, cx);
                terminal.update(cx, |terminal, cx| terminal.hears(&[hello("Claude Code"), Event::Settings { items: items.clone() }, Event::Usage { used: percent * 1_000, size: 100_000, cost: None }], cx));
                view.update(cx, |_, cx| cx.notify());
                window.resize(gpui_kit::size(px(860.0), px(760.0)));
                window.bounds_changed(cx);
                window.render_frame(cx);
                click_named(window, cx, "chat-setting-model");
                drawn_again(window, cx)
            })
            .unwrap();
        assert!(boxes.contains_key("chat-model-menu"), "{percent}%: the menu is open: {:?}", names_with(&boxes, "chat-"));
        assert!(!boxes.contains_key("chat-model-row-usage"), "{percent}%: no row says how full the context is: the ring does: {:?}", names_with(&boxes, "chat-model-row-"));
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
        let shut = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
        assert!(shut.contains_key("chat-context-ring"), "{percent}%: the ring is in the bar: {:?}", names_with(&shut, "chat-"));
    }
    // The ring opens the card that says it.
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-context-ring")).unwrap();
    let card = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(card.keys().any(|name| name.starts_with("chat-usage")), "the card of the context: {:?}", names_with(&card, "chat-"));
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn the_row_of_tabs_has_the_one_door_to_the_agents_that_are_not_ready_the_terminal_and_adding_one_and_no_row_all_agents(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    tell(cx, &view, three_ready_agents);
    let (asked, _listening) = watch_picks(&view, cx);
    let items = settings();
    let open = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            close_menu(window, cx);
            terminal.update(cx, |terminal, cx| terminal.hears(&[hello("Claude Code"), Event::Settings { items: items.clone() }], cx));
            view.update(cx, |_, cx| cx.notify());
            window.resize(gpui_kit::size(px(860.0), px(760.0)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            click_named(window, cx, "chat-setting-model");
            drawn_again(window, cx)
        })
        .unwrap()
    };
    let boxes = open(cx);
    assert!(boxes.contains_key("chat-model-tab-more"), "the `+` is the last of the tabs: {:?}", names_with(&boxes, "chat-model-tab"));
    assert!(!boxes.contains_key("chat-model-row-agent"), "no row `All agents` says the tabs again: {:?}", names_with(&boxes, "chat-model-row-"));
    let tabs = names_with(&boxes, "chat-model-tab-").into_iter().filter(|name| !name.ends_with("-lit")).collect::<Vec<_>>();
    assert_eq!(tabs.last().map(String::as_str), Some("chat-model-tab-more"), "{tabs:?}");
    // Under the `+`: the Terminal, the agent that waits for a sign-in, and the way to add one.
    click(cx, handle, "chat-model-tab-more");
    let more = seen(cx, handle);
    assert_eq!(lit_tab(&more), ["more"], "{:?}", names_with(&more, "chat-model"));
    for door in ["chat-agent-terminal", "agent-list-opencode", "chat-agent-add"] {
        assert!(more.contains_key(door), "{door} is a row of the `+`: {:?}", names_with(&more, "chat-"));
    }
    assert!(!more.contains_key("agent-list-codex"), "an agent that is ready is a tab and not a row: {:?}", names_with(&more, "agent-list-"));
    assert_eq!(names_with(&more, "chat-model-row-"), Vec::<String>::new(), "and nothing of the Thread's own agent stands under it");
    // A press on a row asks the window as the row of the old list did, and ends the menu.
    click(cx, handle, "agent-list-opencode");
    cx.run_until_parked();
    assert_eq!(*asked.borrow(), ["agent opencode alt=false"], "the Thread goes to the agent that waits for a sign-in, which the window answers with its own sheet");
    let gone = seen(cx, handle);
    assert!(!gone.contains_key("chat-model-tabs"), "the menu is done: {:?}", names_with(&gone, "chat-model"));
    asked.borrow_mut().clear();
    let _ = open(cx);
    click(cx, handle, "chat-model-tab-more");
    click(cx, handle, "chat-agent-add");
    cx.run_until_parked();
    assert_eq!(*asked.borrow(), ["agent add-an-agent alt=false"], "`Add an agent` is told to the window by its own id");
    // Each of the doors is a stop of the keys: Return takes the lit row.
    asked.borrow_mut().clear();
    let _ = open(cx);
    click(cx, handle, "chat-model-tab-more");
    press(cx, handle, "down");
    press(cx, handle, "enter");
    cx.run_until_parked();
    assert_eq!(*asked.borrow(), ["agent terminal alt=false"], "the first row is the Terminal, and Return takes it");
}
