//! The list of Threads at the side and the sections of the Board that a plugin gives, in a window (`plugin_list.rs`, `plugin_list_view.rs`, `plugin_board.rs`, `overview/trays_sections.rs`): the list
//! stands in the place of the window's own and the window keeps its foot, its search, its keys and its scroll; a press opens the Thread and the pane that the row names; every way a plugin can fail
//! (an error, a document that is wrong, no answer in time, being turned off) puts the window's own list back in the very frame that it is known, with a strip that says why; what goes stale between
//! the question and the draw is left out and what is new is added; and the plugin is asked for a picture and not once for each frame. The sections are drawn under the lanes of the Board and never in
//! the place of one, are asked for only while the Board is open, and fail as quietly. The window is GPUI's test platform with stand-in panes; a real thread and a real VM run the plugin's code, in the
//! folders of the test, and what the thread says is waited for with a deadline that only ends a hang.

use super::door_tests::{quiet_workspace, tab_of};
use super::focus_areas_tests::{front_tab, picked, press, to_the_list};
use super::foot_filter_window_tests::{later, type_in_the_pill, type_more};
use super::popover_kit::{click, spots, window};
use super::tab_list_rows_tests::{agent, set, Opened};
use super::*;
use crate::luau_window::world_tests::World;
use crate::plugin_host::{board_sections, sidebar_list};
use crate::plugin_proto::{PluginKind, PluginStatus, PluginSummary};
use crate::wire::AgentState;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::{Duration, Instant};

// The icons and menu lines that other plugins add to the rows of the list (`plugin_list_slots.rs`), with the plugins as plain data.
#[path = "plugin_list_slots_window_tests.rs"]
mod slots;

// The plugin that goes while its question is out, and comes back, with a half that nothing serves.
#[path = "plugin_list_return_window_tests.rs"]
mod returned;

// The plugin that goes while a line of it is out in two windows (its asking, its card), with its list at the side of one of them.
#[path = "plugin_list_acts_window_tests.rs"]
mod acted;

// Numbers that no other test gives a pane.
const ALPHA: PaneId = 9821;
const BETA: PaneId = 9822;
const BETA_TWO: PaneId = 9823;
const GAMMA: PaneId = 9824;
const DELTA: PaneId = 9825;
const NEWCOMER: PaneId = 9826;
/// The first of the numbers that the long lists use, one for each tab.
const MANY: PaneId = 9830;

/// A window of 1000 x `height` with the vertical list and one tab for each of `tabs` (the panes it has, and its name), the first in front.
fn scene(cx: &mut TestAppContext, height: f32, tabs: &[(&[PaneId], &str)]) -> Opened {
    let clock = crate::widgets::step_clock_in_test();
    let tabs: Vec<(Vec<PaneId>, String)> = tabs.iter().map(|(panes, name)| (panes.to_vec(), name.to_string())).collect();
    let (guard, handle, view) = window(cx, move |window, cx| {
        // The app's own keys: F6 goes to the list through them.
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for (panes, name) in &tabs {
            tab_of(&mut ws, panes, name, window, cx);
        }
        ws.active = 0;
        ws.config.tabs = crate::config::TabsLayout::Vertical;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(height)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, view, clock)
}

/// The four tabs that most tests use: `alpha`, `beta` (two panes), `gamma` and `delta`, each with an agent that is at work, `gamma`'s in want of an answer.
fn four(cx: &mut TestAppContext) -> Opened {
    let opened = scene(cx, 700.0, &[(&[ALPHA], "alpha"), (&[BETA, BETA_TWO], "beta"), (&[GAMMA], "gamma"), (&[DELTA], "delta")]);
    for pane in [ALPHA, BETA, BETA_TWO, DELTA] {
        set(cx, &opened.2, pane, agent(AgentState::Working, None));
    }
    set(cx, &opened.2, GAMMA, agent(AgentState::Waiting, Some("May I run the tests?")));
    opened
}

fn lister(status: PluginStatus) -> PluginSummary {
    PluginSummary {
        id: "lister".into(),
        name: "Lister".into(),
        kind: PluginKind::Luau,
        enabled: matches!(status, PluginStatus::Running),
        approved: true,
        status,
        sidebar_lists: vec![sidebar_list::Spec { id: "mine".into(), title: "Mine".into(), description: String::new(), api: 1, slots: Vec::new() }],
        board_sections: vec![board_sections::Spec { id: "mine".into(), title: "Mine".into(), description: String::new(), api: 1 }],
        ..PluginSummary::default()
    }
}

/// The plugin `lister` with `code`, started in the window with its list (`list`) or its section (`section`) chosen in the file, as Settings writes the choice.
fn start(cx: &mut TestAppContext, (_, handle, view, _): &Opened, world: &World, code: &str, list: bool, section: bool) {
    world.plugin("lister", code);
    world.approve("lister");
    // The half runs on a thread of its own and wakes the window's task from it, which the test platform's scheduler calls "not deterministic" unless it is told that a real thread is meant.
    cx.executor().allow_parking();
    let wanted = world.wanted(&["lister"]);
    cx.update_window(*handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let entry = ws.config.plugin.entry("lister".to_string()).or_default();
            if list {
                entry.settings.insert(sidebar_list::CHOICE_KEY.to_string(), serde_json::json!("mine"));
            }
            if section {
                entry.settings.insert(board_sections::CHOICE_KEY.to_string(), serde_json::json!(["mine"]));
            }
            ws.plugin_state.luau.here = Some(wanted);
            ws.luau_listen(window, cx);
            ws.set_plugins(vec![lister(PluginStatus::Running)], cx);
        })
    })
    .expect("the window is open");
    frames(cx, *handle);
}

fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// Waits until `ready` is true, drawing frames as the words of the thread arrive.
fn wait_for(cx: &mut TestAppContext, handle: AnyWindowHandle, what: &str, mut ready: impl FnMut(&mut TestAppContext) -> bool) {
    let by = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
    while Instant::now() < by {
        frames(cx, handle);
        if ready(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("{what} did not come in time");
}

/// The tabs that a frame draws a row of the plugin's list for, from the top.
fn plugin_order(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<usize> {
    let mut rows: Vec<(f32, usize)> = spots(cx, handle, "plugin-row-").into_iter().filter_map(|(name, at)| Some((at[1], name.strip_prefix("plugin-row-")?.parse().ok()?))).collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|(_, ix)| ix).collect()
}

/// The tabs that a frame draws a row of the window's own list for, from the top.
fn stock_order(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<usize> {
    let mut rows: Vec<(f32, usize)> = spots(cx, handle, "side-tab-").into_iter().filter_map(|(name, at)| Some((at[1], name.strip_prefix("side-tab-")?.parse().ok()?))).collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|(_, ix)| ix).collect()
}

fn names(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> Vec<String> {
    spots(cx, handle, prefix).into_keys().collect()
}

/// A list that has the waiting Threads first, each with the pane that asks, and the rest after them, as the example of the guide does.
const WAITING_FIRST: &str = r#"
function sidebar_mine(ctx)
    print("asked")
    local waiting, rest = {}, {}
    for _, thread in ipairs(ctx.threads) do
        local row = { thread = thread.id }
        if thread.state == "waiting" then
            for _, pane in ipairs(thread.panes) do
                if pane.state == "waiting" then row.pane = pane.id end
            end
            waiting[#waiting + 1] = row
        else
            rest[#rest + 1] = row
        end
    end
    return { items = { { group = "waiting", title = "Waiting", items = waiting }, { group = "rest", title = "The rest", items = rest } }, empty = "Nothing here" }
end
"#;

fn pane_of(cx: &mut TestAppContext, view: &Entity<Workspace>, tab: usize) -> PaneId {
    cx.update(|cx| view.read(cx).tabs[tab].focused)
}

#[gpui_kit::test]
fn the_plugins_list_takes_the_place_of_the_windows_and_the_foot_and_the_search_stay_the_windows(cx: &mut TestAppContext) {
    let world = World::new("plugin-list-replaces");
    let opened = four(cx);
    let (_guard, handle, view, _clock) = &opened;
    assert_eq!(stock_order(cx, *handle), [0, 1, 2, 3], "the window's own list is what stands to begin with");

    start(cx, &opened, &world, WAITING_FIRST, true, false);
    wait_for(cx, *handle, "the plugin's list", |cx| !plugin_order(cx, *handle).is_empty());
    assert_eq!(plugin_order(cx, *handle), [2, 0, 1, 3], "the Thread that waits is first, the rest follow in the window's order");
    assert!(stock_order(cx, *handle).is_empty(), "the window's own rows are not drawn beside it");
    // The hairline of each heading has a name of its own (`plugin-heading-line-N`), which is not a heading.
    let headings = names(cx, *handle, "plugin-heading-").into_iter().filter(|name| name["plugin-heading-".len()..].chars().all(|letter| letter.is_ascii_digit())).count();
    assert_eq!(headings, 2, "a heading for each group: {:?}", names(cx, *handle, "plugin-"));
    // What the window keeps: the new button and the funnel of the search at the foot are its own, and what the keys walk is what the list shows.
    assert!(!spots(cx, *handle, "new-tab").is_empty(), "the button for a new Thread is the window's");
    assert!(!spots(cx, *handle, "side-filter-open").is_empty(), "so is the search at the foot");
    assert_eq!(cx.update(|cx| view.read(cx).listed_tabs_now(cx)), Some(vec![2, 0, 1, 3]), "the keys walk the plugin's order");
}

#[gpui_kit::test]
fn the_keys_walk_the_plugins_order_and_return_opens_the_picked_thread(cx: &mut TestAppContext) {
    let world = World::new("plugin-list-keys");
    let opened = four(cx);
    let (_guard, handle, view, _clock) = &opened;
    start(cx, &opened, &world, WAITING_FIRST, true, false);
    wait_for(cx, *handle, "the plugin's list", |cx| !plugin_order(cx, *handle).is_empty());

    to_the_list(cx, *handle, view);
    press(cx, *handle, "home");
    assert_eq!(picked(cx, view), Some(2), "the first row of the plugin's list is the Thread that waits, and not the window's first tab");
    press(cx, *handle, "down");
    assert_eq!(picked(cx, view), Some(0));
    press(cx, *handle, "end");
    assert_eq!(picked(cx, view), Some(3));
    press(cx, *handle, "up");
    assert_eq!(picked(cx, view), Some(1));
    press(cx, *handle, "enter");
    assert_eq!(front_tab(cx, view), 1, "Return opens the Thread that is picked");
}

#[gpui_kit::test]
fn a_press_on_a_row_opens_its_thread_and_the_pane_that_the_row_names_has_the_keyboard(cx: &mut TestAppContext) {
    let world = World::new("plugin-list-open");
    let opened = four(cx);
    let (_guard, handle, view, _clock) = &opened;
    // Both panes of `beta` have an agent, and the second asks: the list names that one.
    set(cx, view, BETA_TWO, agent(AgentState::Waiting, Some("May I?")));
    start(cx, &opened, &world, WAITING_FIRST, true, false);
    wait_for(cx, *handle, "the plugin's list", |cx| plugin_order(cx, *handle).first() == Some(&1));
    click(cx, *handle, "plugin-row-", "plugin-row-1");
    frames(cx, *handle);
    assert_eq!(front_tab(cx, view), 1, "the Thread of the row is in front");
    assert_eq!(pane_of(cx, view, 1), BETA_TWO, "and the pane that asks has the keyboard, not the Thread's first");
    assert_eq!(plugin_order(cx, *handle).first(), Some(&1), "the list stays as the plugin made it: a press does not ask for another");
}

#[gpui_kit::test]
fn a_stack_stands_under_its_head_and_a_stale_name_is_left_out_without_a_word(cx: &mut TestAppContext) {
    let world = World::new("plugin-list-stack");
    let opened = four(cx);
    let (_guard, handle, _view, _clock) = &opened;
    // `beta` heads a stack with `delta` under it; the list also names a Thread that is not there and a pane that `alpha` has not.
    let code = r#"
        function sidebar_mine(ctx)
            local ids = {}
            for _, thread in ipairs(ctx.threads) do ids[thread.title] = thread.id end
            return { items = {
                { thread = ids.beta, items = { { thread = ids.delta } } },
                { thread = "t99999" },
                { thread = ids.alpha, pane = "p1" },
                { thread = ids.gamma },
            } }
        end
    "#;
    start(cx, &opened, &world, code, true, false);
    wait_for(cx, *handle, "the plugin's list", |cx| !plugin_order(cx, *handle).is_empty());
    assert_eq!(plugin_order(cx, *handle), [1, 3, 0, 2], "the stack's head, the Thread under it, and then the others: nothing is made of the name that is not there");
    let marks = spots(cx, *handle, "plugin-mark-");
    assert!(marks["plugin-mark-3"][0] > marks["plugin-mark-1"][0] + 4.0, "the Thread in the stack stands in under its head: {marks:?}");
    assert!(names(cx, *handle, "plugin-list-").is_empty(), "no strip: a stale name is no fault of the plugin");
}

#[gpui_kit::test]
fn an_error_puts_the_windows_list_back_in_that_frame_and_try_again_asks_once_more(cx: &mut TestAppContext) {
    let world = World::new("plugin-list-error");
    let opened = four(cx);
    let (_guard, handle, view, _clock) = &opened;
    // It answers the first question and fails at every one after it.
    let code = r#"
        calls = 0
        function sidebar_mine(ctx)
            calls = calls + 1
            print("asked " .. calls)
            if calls > 1 then error("boom") end
            local rows = {}
            for _, thread in ipairs(ctx.threads) do rows[#rows + 1] = { thread = thread.id } end
            return { items = rows }
        end
    "#;
    start(cx, &opened, &world, code, true, false);
    wait_for(cx, *handle, "the plugin's list", |cx| !plugin_order(cx, *handle).is_empty());
    // The picture changes (a Thread asks for the person), so the plugin is asked again, and it fails.
    set(cx, view, DELTA, agent(AgentState::Waiting, Some("May I?")));
    wait_for(cx, *handle, "the strip that says why", |cx| !spots(cx, *handle, "plugin-list-strip").is_empty());
    assert!(plugin_order(cx, *handle).is_empty(), "none of the plugin's rows is drawn in the frame that shows the strip");
    assert_eq!(stock_order(cx, *handle), [0, 1, 2, 3], "the window's own rows are all there in that same frame");
    let said = names(cx, *handle, "plugin-list-");
    assert!(said.contains(&"plugin-list-says".to_string()) && said.contains(&"plugin-list-again".to_string()) && said.contains(&"plugin-list-standard".to_string()), "{said:?}");

    click(cx, *handle, "plugin-list-", "plugin-list-again");
    wait_for(cx, *handle, "the second try", |_| world.log("lister").contains("asked 3"));
    // The window's list stays while it fails again, and the strip says so again.
    wait_for(cx, *handle, "the strip again", |cx| !spots(cx, *handle, "plugin-list-strip").is_empty());
    assert_eq!(stock_order(cx, *handle), [0, 1, 2, 3]);
}

#[gpui_kit::test]
fn a_document_that_is_wrong_is_refused_whole_and_the_windows_list_stays_with_a_strip(cx: &mut TestAppContext) {
    let world = World::new("plugin-list-wrong");
    let opened = four(cx);
    let (_guard, handle, _view, _clock) = &opened;
    // A tone that is none of the six.
    let code = r#"
        function sidebar_mine(ctx)
            return { items = { { thread = ctx.threads[1].id, tone = "purple" } } }
        end
    "#;
    start(cx, &opened, &world, code, true, false);
    wait_for(cx, *handle, "the strip that says why", |cx| !spots(cx, *handle, "plugin-list-strip").is_empty());
    assert_eq!(stock_order(cx, *handle), [0, 1, 2, 3], "a plugin that was written wrong has the window's own list under it");
    assert!(plugin_order(cx, *handle).is_empty());
}

#[gpui_kit::test]
fn a_plugin_that_does_not_answer_in_time_has_the_windows_list_and_a_strip(cx: &mut TestAppContext) {
    let world = World::new("plugin-list-slow");
    let opened = four(cx);
    let (_guard, handle, _view, _clock) = &opened;
    // It never comes back from its first question: the call is stopped at the limit that holds every plugin's code.
    start(cx, &opened, &world, "function sidebar_mine(ctx) while true do end end", true, false);
    wait_for(cx, *handle, "the strip that says why", |cx| !spots(cx, *handle, "plugin-list-strip").is_empty());
    assert_eq!(stock_order(cx, *handle), [0, 1, 2, 3]);
    assert!(plugin_order(cx, *handle).is_empty());
}

#[gpui_kit::test]
fn turning_the_plugin_off_puts_the_windows_list_back_at_once_and_the_choice_stays_in_the_file(cx: &mut TestAppContext) {
    let world = World::new("plugin-list-off");
    let opened = four(cx);
    let (_guard, handle, view, _clock) = &opened;
    start(cx, &opened, &world, WAITING_FIRST, true, false);
    wait_for(cx, *handle, "the plugin's list", |cx| !plugin_order(cx, *handle).is_empty());

    let wanted = world.wanted(&[]);
    cx.update_window(*handle, |_, _, cx| {
        view.update(cx, |ws, cx| {
            ws.plugin_state.luau.here = Some(wanted);
            ws.set_plugins(vec![lister(PluginStatus::Off)], cx);
        })
    })
    .expect("the window is open");
    frames(cx, *handle);
    assert!(plugin_order(cx, *handle).is_empty(), "the plugin's rows are gone in the first frame after it was turned off");
    assert_eq!(stock_order(cx, *handle), [0, 1, 2, 3]);
    assert!(spots(cx, *handle, "plugin-list-strip").is_empty(), "a plugin that was turned off has nothing to say: it was a choice");
    let kept = cx.update(|cx| sidebar_list::chosen(&view.read(cx).config).len());
    assert_eq!(kept, 1, "the file still chooses the list, so that it comes back when the plugin does");
}

#[gpui_kit::test]
fn the_choice_that_is_put_aside_is_the_windows_list_from_the_next_frame_and_nothing_asks_again(cx: &mut TestAppContext) {
    let world = World::new("plugin-list-aside");
    let opened = four(cx);
    let (_guard, handle, view, _clock) = &opened;
    start(cx, &opened, &world, WAITING_FIRST, true, false);
    wait_for(cx, *handle, "the plugin's list", |cx| !plugin_order(cx, *handle).is_empty());
    cx.update_window(*handle, |_, _, cx| view.update(cx, |ws, cx| ws.plugin_list_left("lister", cx))).expect("the window is open");
    frames(cx, *handle);
    assert_eq!(stock_order(cx, *handle), [0, 1, 2, 3]);
    assert!(plugin_order(cx, *handle).is_empty());
    let before = world.log("lister").matches("asked").count();
    set(cx, view, DELTA, agent(AgentState::Waiting, Some("May I?")));
    for _ in 0..30 {
        frames(cx, *handle);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(world.log("lister").matches("asked").count(), before, "a plugin whose list is put aside is not asked");
}

#[gpui_kit::test]
fn the_windows_own_scroll_is_kept_while_the_plugins_list_stands_and_after_it_is_gone(cx: &mut TestAppContext) {
    let world = World::new("plugin-list-scroll");
    let tabs: Vec<(Vec<PaneId>, String)> = (0..40).map(|n| (vec![MANY + n], format!("thread {n}"))).collect();
    let borrowed: Vec<(&[PaneId], &str)> = tabs.iter().map(|(panes, name)| (panes.as_slice(), name.as_str())).collect();
    let opened = scene(cx, 500.0, &borrowed);
    let (_guard, handle, view, _clock) = &opened;
    cx.update_window(*handle, |_, _, cx| {
        view.update(cx, |ws, _| ws.sidebar.scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-300.0))))
    })
    .expect("the window is open");
    frames(cx, *handle);
    let own = |cx: &mut TestAppContext| cx.update(|cx| f32::from(view.read(cx).sidebar.scroll.offset().y));
    let before = own(cx);
    assert!(before < -100.0, "the window's own list is scrolled down: {before}");

    // The plugin's list lists every Thread, in the window's order: the Thread in front is the first row, so that the list has no reason to scroll to find it.
    let code = r#"
        function sidebar_mine(ctx)
            local rows = {}
            for _, thread in ipairs(ctx.threads) do rows[#rows + 1] = { thread = thread.id } end
            return { items = rows }
        end
    "#;
    start(cx, &opened, &world, code, true, false);
    wait_for(cx, *handle, "the plugin's list", |cx| !plugin_order(cx, *handle).is_empty());
    assert!((own(cx) - before).abs() < 0.5, "the window's own list keeps its place while the plugin's stands: {} and {before}", own(cx));
    let plugins = cx.update(|cx| f32::from(view.read(cx).plugin_state.lists.scroll.offset().y));
    assert!(plugins.abs() < 1.0, "the plugin's list is at its own top, and does not take the window's place: {plugins}");

    cx.update_window(*handle, |_, _, cx| view.update(cx, |ws, cx| ws.plugin_list_left("lister", cx))).expect("the window is open");
    frames(cx, *handle);
    assert!(!stock_order(cx, *handle).is_empty());
    assert!((own(cx) - before).abs() < 0.5, "and it is where it was when the plugin's list is gone: {} and {before}", own(cx));
}

#[gpui_kit::test]
fn a_long_list_draws_only_what_is_in_sight(cx: &mut TestAppContext) {
    let world = World::new("plugin-list-long");
    let tabs: Vec<(Vec<PaneId>, String)> = (0..40).map(|n| (vec![MANY + n], format!("thread {n}"))).collect();
    let borrowed: Vec<(&[PaneId], &str)> = tabs.iter().map(|(panes, name)| (panes.as_slice(), name.as_str())).collect();
    let opened = scene(cx, 500.0, &borrowed);
    let (_guard, handle, _view, _clock) = &opened;
    // Every Thread twice over is not allowed (a Thread is named once); a line of words after each one makes the document as long as the window can hold and more.
    let code = r#"
        function sidebar_mine(ctx)
            local rows = {}
            for _, thread in ipairs(ctx.threads) do
                rows[#rows + 1] = { thread = thread.id, note = "a quiet line under the title" }
                rows[#rows + 1] = { text = "words that nothing opens" }
            end
            return { items = rows }
        end
    "#;
    start(cx, &opened, &world, code, true, false);
    wait_for(cx, *handle, "the plugin's list", |cx| !plugin_order(cx, *handle).is_empty());
    let drawn = plugin_order(cx, *handle).len();
    assert!(drawn > 3 && drawn < 25, "the rows in sight and a few over, and not the forty: {drawn}");
}

#[gpui_kit::test]
fn a_thread_that_closes_after_the_question_has_no_row_and_one_that_opens_is_listed_last_until_the_plugin_has_answered(cx: &mut TestAppContext) {
    let world = World::new("plugin-list-moves");
    let opened = four(cx);
    let (_guard, handle, view, _clock) = &opened;
    start(cx, &opened, &world, WAITING_FIRST, true, false);
    wait_for(cx, *handle, "the plugin's list", |cx| plugin_order(cx, *handle) == [2, 0, 1, 3]);

    // The Thread in front but one is closed: the window draws at once what it knows, with no row for it, before any new answer.
    cx.update_window(*handle, |_, window, cx| view.update(cx, |ws, cx| ws.close_tab_at(3, window, cx))).expect("the window is open");
    frames(cx, *handle);
    assert!(!plugin_order(cx, *handle).contains(&3), "the Thread that is gone has no row: {:?}", plugin_order(cx, *handle));

    // A new Thread is in the list as soon as it is in the window, after the plugin's own rows, until the plugin names it.
    cx.update_window(*handle, |_, window, cx| view.update(cx, |ws, cx| tab_of(ws, &[NEWCOMER], "newcomer", window, cx))).expect("the window is open");
    frames(cx, *handle);
    let rows = plugin_order(cx, *handle);
    assert!(rows.contains(&3), "the new Thread is listed (it is the tab at place 3 now): {rows:?}");
    wait_for(cx, *handle, "the plugin to have named it", |cx| plugin_order(cx, *handle).len() == 4);
}

#[gpui_kit::test]
fn what_is_typed_in_the_foot_narrows_the_plugins_list_and_a_word_that_nothing_answers_says_so(cx: &mut TestAppContext) {
    let world = World::new("plugin-list-foot");
    let opened = four(cx);
    let (_guard, handle, _view, _clock) = &opened;
    start(cx, &opened, &world, WAITING_FIRST, true, false);
    wait_for(cx, *handle, "the plugin's list", |cx| !plugin_order(cx, *handle).is_empty());
    type_in_the_pill(cx, *handle, "gam");
    assert_eq!(plugin_order(cx, *handle), [2], "only the Thread whose words have what was typed in them stays, and the group that has no Thread left goes with the others");
    type_more(cx, *handle, "zzz");
    assert!(plugin_order(cx, *handle).is_empty());
    assert!(spots(cx, *handle, "side-empty").contains_key("side-empty"), "and the list says that nothing is left, in the window's own words");
}

#[gpui_kit::test]
fn the_plugin_is_asked_for_a_picture_and_not_once_for_each_frame(cx: &mut TestAppContext) {
    let world = World::new("plugin-list-once");
    let opened = four(cx);
    let (_guard, handle, view, _clock) = &opened;
    start(cx, &opened, &world, WAITING_FIRST, true, false);
    wait_for(cx, *handle, "the plugin's list", |cx| !plugin_order(cx, *handle).is_empty());
    for _ in 0..40 {
        frames(cx, *handle);
        later(cx, *handle, Duration::from_millis(5));
    }
    assert_eq!(world.log("lister").matches("asked").count(), 1, "forty frames of the same picture were one question: {}", world.log("lister"));
    // A change of the picture is one more.
    set(cx, view, DELTA, agent(AgentState::Waiting, Some("May I?")));
    wait_for(cx, *handle, "the second question", |_| world.log("lister").matches("asked").count() == 2);
    for _ in 0..40 {
        frames(cx, *handle);
    }
    assert_eq!(world.log("lister").matches("asked").count(), 2);
}

#[gpui_kit::test]
fn a_list_that_names_nothing_says_what_the_plugin_said_and_the_window_is_not_left_empty_handed(cx: &mut TestAppContext) {
    let world = World::new("plugin-list-empty");
    let opened = four(cx);
    let (_guard, handle, _view, _clock) = &opened;
    // The plugin has nothing to list: no row, and the words of its own for it.
    start(cx, &opened, &world, "function sidebar_mine(ctx) return { items = {}, empty = 'Nothing is asking' } end", true, false);
    wait_for(cx, *handle, "the plugin's list", |cx| plugin_order(cx, *handle).len() == 4 || !spots(cx, *handle, "plugin-text-").is_empty());
    assert!(!spots(cx, *handle, "plugin-text-").is_empty(), "the plugin's own words stand where the rows would");
    assert!(spots(cx, *handle, "plugin-list-strip").is_empty(), "an empty list is no fault");
    assert!(!spots(cx, *handle, "new-tab").is_empty(), "the window's controls are all there");
}

// ---- the Board ----------------------------------------------------------------------------------------------------------------------

/// A section that lists the Threads that wait, each with the pane that asks.
const WAITING_SECTION: &str = r#"
function board_mine(ctx)
    print("asked " .. #ctx.threads)
    local rows = {}
    for _, thread in ipairs(ctx.threads) do
        if thread.state == "waiting" then
            local row = { thread = thread.id, badge = "now", tone = "warn" }
            for _, pane in ipairs(thread.panes) do
                if pane.state == "waiting" then row.pane = pane.id end
            end
            rows[#rows + 1] = row
        end
    end
    return { items = rows, empty = "nothing waits" }
end
"#;

fn open_board(cx: &mut TestAppContext, (_, handle, view, _): &Opened) {
    cx.update_window(*handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_overview(window, cx))).expect("the window is open");
    frames(cx, *handle);
}

fn board_open(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).overview.is_some())
}

#[gpui_kit::test]
fn a_section_stands_under_the_lanes_and_the_lanes_keep_their_heads(cx: &mut TestAppContext) {
    let world = World::new("plugin-board-under");
    let opened = four(cx);
    let (_guard, handle, _view, _clock) = &opened;
    open_board(cx, &opened);
    let heads = |cx: &mut TestAppContext| -> Vec<(String, [f32; 4])> { spots(cx, *handle, "overview-word-").into_iter().collect() };
    let before = heads(cx);
    assert_eq!(before.len(), 3, "the Board's own three lanes: {before:?}");

    start(cx, &opened, &world, WAITING_SECTION, false, true);
    wait_for(cx, *handle, "the section", |cx| !spots(cx, *handle, "plugin-section-row-").is_empty());
    assert_eq!(heads(cx), before, "the lanes' heads are where they were: a section is no lane and takes none's place");
    let band = spots(cx, *handle, "plugin-board-band");
    let band = band["plugin-board-band"];
    let lowest_head = before.iter().map(|(_, at)| at[1] + at[3]).fold(0.0_f32, f32::max);
    assert!(band[1] >= lowest_head, "the band is under the heads of the lanes: {band:?} under {lowest_head}");
    assert!(band[1] + band[3] <= 700.5, "and in the window: {band:?}");
    let tray = spots(cx, *handle, "plugin-section-head-");
    assert_eq!(tray.len(), 1, "one section was chosen: {tray:?}");
    assert!(!spots(cx, *handle, "plugin-section-count-0").is_empty(), "its head has the number of its Threads");
    assert!(!spots(cx, *handle, "overview-close").is_empty() && !spots(cx, *handle, "overview-new-task").is_empty(), "the Board's own controls are all there");
}

#[gpui_kit::test]
fn a_press_on_a_row_of_a_section_goes_to_the_thread_and_the_pane_that_asks_and_puts_the_board_away(cx: &mut TestAppContext) {
    let world = World::new("plugin-board-jump");
    let opened = four(cx);
    let (_guard, handle, view, _clock) = &opened;
    // `beta` has two panes with an agent in each, and the second asks.
    set(cx, view, BETA, agent(AgentState::Working, None));
    set(cx, view, BETA_TWO, agent(AgentState::Waiting, Some("May I?")));
    open_board(cx, &opened);
    start(cx, &opened, &world, WAITING_SECTION, false, true);
    wait_for(cx, *handle, "the section", |cx| !spots(cx, *handle, "plugin-section-row-").is_empty());
    let rows = names(cx, *handle, "plugin-section-row-");
    assert_eq!(rows.len(), 2, "the two Threads that wait (gamma and beta): {rows:?}");
    // The longest wait first is the plugin's to say, and this one says the window's order: beta is the first.
    click(cx, *handle, "plugin-section-row-", "plugin-section-row-0");
    frames(cx, *handle);
    assert!(!board_open(cx, view), "the Board is put away");
    assert_eq!(front_tab(cx, view), 1, "the Thread of the row is in front");
    assert_eq!(pane_of(cx, view, 1), BETA_TWO, "and the pane that asks has the keyboard");
}

#[gpui_kit::test]
fn a_section_names_only_the_threads_that_the_board_shows(cx: &mut TestAppContext) {
    let world = World::new("plugin-board-scope");
    // Three tabs have an agent in them and the fourth is a plain shell, which has no card on the Board: the plugin is told of three.
    let opened = scene(cx, 700.0, &[(&[ALPHA], "alpha"), (&[GAMMA], "gamma"), (&[DELTA], "delta"), (&[NEWCOMER], "shell")]);
    let (_guard, handle, view, _clock) = &opened;
    for pane in [ALPHA, DELTA] {
        set(cx, view, pane, agent(AgentState::Working, None));
    }
    set(cx, view, GAMMA, agent(AgentState::Waiting, Some("May I?")));
    open_board(cx, &opened);
    start(cx, &opened, &world, WAITING_SECTION, false, true);
    wait_for(cx, *handle, "the question", |_| world.log("lister").contains("asked"));
    assert!(world.log("lister").contains("asked 3"), "the Threads of the Board and no others: {}", world.log("lister"));
}

#[gpui_kit::test]
fn the_board_that_is_shut_asks_nothing_and_one_that_opens_asks_at_once(cx: &mut TestAppContext) {
    let world = World::new("plugin-board-shut");
    let opened = four(cx);
    let (_guard, handle, _view, _clock) = &opened;
    start(cx, &opened, &world, WAITING_SECTION, false, true);
    for _ in 0..40 {
        frames(cx, *handle);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!world.log("lister").contains("asked"), "nothing was asked while the Board was shut: {}", world.log("lister"));
    open_board(cx, &opened);
    wait_for(cx, *handle, "the first question", |_| world.log("lister").contains("asked"));
}

#[gpui_kit::test]
fn a_section_that_fails_is_a_quiet_tray_with_try_again_and_the_lanes_are_as_they_were(cx: &mut TestAppContext) {
    let world = World::new("plugin-board-fails");
    let opened = four(cx);
    let (_guard, handle, _view, _clock) = &opened;
    open_board(cx, &opened);
    let before: Vec<(String, [f32; 4])> = spots(cx, *handle, "overview-word-").into_iter().collect();
    start(cx, &opened, &world, "function board_mine(ctx) print('asked') error('boom') end", false, true);
    wait_for(cx, *handle, "the quiet line", |cx| !spots(cx, *handle, "plugin-section-says-").is_empty());
    assert!(!spots(cx, *handle, "plugin-section-again-0").is_empty(), "and the way to try again");
    let after: Vec<(String, [f32; 4])> = spots(cx, *handle, "overview-word-").into_iter().collect();
    assert_eq!(after.iter().map(|(name, _)| name).collect::<Vec<_>>(), before.iter().map(|(name, _)| name).collect::<Vec<_>>(), "the lanes are all there");
    click(cx, *handle, "plugin-section-again-", "plugin-section-again-0");
    wait_for(cx, *handle, "the second try", |_| world.log("lister").matches("asked").count() >= 2);
}

#[gpui_kit::test]
fn a_board_too_short_for_the_lanes_and_a_band_shows_the_lanes_only(cx: &mut TestAppContext) {
    let world = World::new("plugin-board-short");
    let opened = scene(cx, 300.0, &[(&[ALPHA], "alpha"), (&[GAMMA], "gamma")]);
    let (_guard, handle, view, _clock) = &opened;
    set(cx, view, ALPHA, agent(AgentState::Working, None));
    set(cx, view, GAMMA, agent(AgentState::Waiting, Some("May I?")));
    open_board(cx, &opened);
    start(cx, &opened, &world, WAITING_SECTION, false, true);
    wait_for(cx, *handle, "the question", |_| world.log("lister").contains("asked"));
    for _ in 0..10 {
        frames(cx, *handle);
    }
    assert!(spots(cx, *handle, "plugin-board-band").is_empty(), "no room for the band: the lanes are what the Board is for");
    assert_eq!(spots(cx, *handle, "overview-word-").len(), 3);
}
