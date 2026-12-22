//! Two plugins that add to the rows of a plugin's list (`plugin_list_slots.rs`) while one of them fails or is turned off with a row in sight and the other goes on adding, and while the plugin of the
//! list itself stops. A hand is already on its way when that happens, so a press lands on the frame that was drawn before the change: what a plugin left in a row asks nobody once that plugin is not
//! running or is no longer in the rows of a list, the add-on that is still there is asked once for its own command and for the pane of its row, the Thread in front, the rows and the scroll of the list
//! stay as they were, and what comes back is asked afresh. Everything is inert, as in the file above: plain summaries, plain places, and a half that nothing serves whose inbox says which plugin was asked
//! for which command and for which pane.

use super::*;
use crate::luau_window::Order;
use gpui_kit::InputEvent as _;
use std::sync::mpsc::Receiver;

/// The plugins as the server lists them: the list's owner running, and the add-ons `b` and `c` as they stand.
fn list_of(b: PluginStatus, c: PluginStatus) -> Vec<PluginSummary> {
    vec![owner(PluginStatus::Running, &["icon", "menu"]), add_on("b", b), add_on("c", c)]
}

/// Both add-ons run.
fn both() -> Vec<PluginSummary> {
    list_of(PluginStatus::Running, PluginStatus::Running)
}

fn broke() -> PluginStatus {
    PluginStatus::Failed("it broke".into())
}

/// One command that the window asked a plugin to run: the plugin, the command and the pane it was asked for.
type Asked = (String, String, Option<PaneId>);

/// What the window asked plugins to run since the last look, from the inbox of the half that nothing serves. Whatever else is in the inbox goes with it, so a test reads the questions that the window asked
/// of the plugin of a list before it looks here.
fn asked(inbox: &Receiver<Order>) -> Vec<Asked> {
    inbox
        .try_iter()
        .filter_map(|order| match order {
            Order::Command { plugin, command, pane } => Some((plugin, command, pane)),
            _ => None,
        })
        .collect()
}

fn ask(plugin: &str, command: &str, pane: PaneId) -> Asked {
    (plugin.to_string(), command.to_string(), Some(pane))
}

/// The middle of the icon that `who` has in the row of the tab `tab`, in the frame that is drawn now.
fn icon_of(cx: &mut TestAppContext, handle: AnyWindowHandle, tab: usize, who: &str) -> (f32, f32) {
    let name = format!("plugin-slot-icon-{tab}-{who}");
    let [x, y, width, height] = spots(cx, handle, "plugin-slot-icon-")[&name];
    (x + width / 2.0, y + height / 2.0)
}

/// `change` happens to the window and a press lands on the point `at` in the same breath, so that the press meets the frame that was drawn before the change, as a hand that was already on its way does. The
/// frame after it is drawn when both are done.
fn press_as(cx: &mut TestAppContext, (_, handle, view, _): &Opened, at: (f32, f32), change: impl FnOnce(&mut Workspace, &mut Context<Workspace>)) {
    let position = gpui_kit::point(gpui_kit::px(at.0), gpui_kit::px(at.1));
    cx.update_window(*handle, |_, window, cx| {
        view.update(cx, change);
        window.dispatch_event(
            gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1, first_mouse: false }.to_platform_input(),
            cx,
        );
        window.dispatch_event(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1 }.to_platform_input(), cx);
    })
    .expect("the window is open");
    frames(cx, *handle);
}

/// The menu of the row of `tab` is open over the lines of both add-ons when `b` becomes `gone`, and then the line `line` is pressed: what the window asked of plugins for it.
fn line_pressed_as_b_goes(cx: &mut TestAppContext, opened: &Opened, inbox: &Receiver<Order>, tab: usize, gone: PluginStatus, line: &str) -> Vec<Asked> {
    plugins_now(cx, opened, both());
    open_menu(cx, opened, tab);
    assert_eq!(menu_lines(cx, opened.1), ["tab-menu-add-on-b", "tab-menu-add-on-c"], "the menu has a line for each add-on while both run");
    plugins_now(cx, opened, list_of(gone, PluginStatus::Running));
    click(cx, opened.1, "tab-menu-", line);
    asked(inbox)
}

#[gpui_kit::test]
fn a_press_that_lands_as_an_add_on_fails_or_is_turned_off_asks_nobody_and_the_add_on_that_stands_is_asked_for_the_pane_of_its_row(cx: &mut TestAppContext) {
    let opened = four(cx);
    let (handle, view) = (opened.1, opened.2.clone());
    let inbox = plugin_runs_with(cx, handle, &view, both());
    let order = arrange(cx, &opened, both(), &["b", "c"]);
    let tab = 1;
    let pane = pane_of(cx, &view, tab);
    let before = authors_words(cx, handle);
    assert!(asked(&inbox).is_empty(), "nothing was pressed yet");

    for gone in [broke(), PluginStatus::Off] {
        plugins_now(cx, &opened, both());

        // The hand is on the icon of b, which the frame before has, when b goes.
        let at = icon_of(cx, handle, tab, "b");
        press_as(cx, &opened, at, |ws, cx| ws.set_plugins(list_of(gone.clone(), PluginStatus::Running), cx));
        assert!(asked(&inbox).is_empty(), "{gone:?}: the icon that b left was pressed, and nobody was asked");
        assert_eq!(view.read_with(cx, |ws, _| ws.active), 0, "{gone:?}: the Thread of the row was not opened either");
        assert_eq!(icons(cx, handle), expected_icons(&order, &["c"]), "{gone:?}: the frame after the press has the icons of c and none of b");
        assert_eq!(authors_words(cx, handle), before, "{gone:?}: and the list's own rows, order, badge and note are what they were");

        // The icon that stands is asked for its own command, for the pane that its row has in front.
        click(cx, handle, "plugin-slot-icon-", &format!("plugin-slot-icon-{tab}-c"));
        assert_eq!(asked(&inbox), [ask("c", "c-run", pane)], "{gone:?}: c is asked, and only c");

        // The menu of the row stands open over both lines when b goes: the line that b left asks nobody, and the line of c asks c.
        let stale = line_pressed_as_b_goes(cx, &opened, &inbox, tab, gone.clone(), "tab-menu-add-on-b");
        assert!(stale.is_empty(), "{gone:?}: the line that b left in the menu asks nobody: {stale:?}");
        let standing = line_pressed_as_b_goes(cx, &opened, &inbox, tab, gone.clone(), "tab-menu-add-on-c");
        assert_eq!(standing, [ask("c", "c-menu", pane)], "{gone:?}: the line of c asks c, for the pane that the row has in front");

        // b is back: its icon is asked afresh, as it was before.
        plugins_now(cx, &opened, both());
        assert_eq!(icons(cx, handle), expected_icons(&order, &["b", "c"]), "{gone:?}: b is back with its icons");
        click(cx, handle, "plugin-slot-icon-", &format!("plugin-slot-icon-{tab}-b"));
        assert_eq!(asked(&inbox), [ask("b", "b-run", pane)], "{gone:?}: b is asked for its own command");
    }
}

#[gpui_kit::test]
fn an_add_on_that_gives_other_words_while_the_other_is_gone_is_drawn_and_asked_for_them_and_the_other_returns_with_its_own(cx: &mut TestAppContext) {
    let opened = four(cx);
    let (handle, view) = (opened.1, opened.2.clone());
    let inbox = plugin_runs_with(cx, handle, &view, both());
    let order = arrange(cx, &opened, both(), &["b", "c"]);
    let tab = 1;
    let pane = pane_of(cx, &view, tab);

    // b goes, and c puts another command in its icon and another line in its menu.
    plugins_now(cx, &opened, list_of(broke(), PluginStatus::Running));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |ws, cx| {
            ws.plugin_place("c".into(), PLACE_PANE_CHIP.into(), Some(gift("c again", "play", "c-again")), cx);
            ws.plugin_place("c".into(), PLACE_PANE_MENU.into(), Some(gift("Do c again", "", "c-menu-again")), cx);
        })
    })
    .expect("the window is open");
    frames(cx, handle);
    assert_eq!(icons(cx, handle), expected_icons(&order, &["c"]), "only c has icons while b is gone");
    click(cx, handle, "plugin-slot-icon-", &format!("plugin-slot-icon-{tab}-c"));
    assert_eq!(asked(&inbox), [ask("c", "c-again", pane)], "the icon of c asks for what c put in it last");
    open_menu(cx, &opened, tab);
    assert_eq!(menu_lines(cx, handle), ["tab-menu-add-on-c"], "the menu has the line of c and none of b");
    click(cx, handle, "tab-menu-", "tab-menu-add-on-c");
    assert_eq!(asked(&inbox), [ask("c", "c-menu-again", pane)], "the line of c asks for what c put in it last");

    // b is back: it has its icon and its line, c keeps what it put last, and each asks for its own.
    plugins_now(cx, &opened, both());
    assert_eq!(icons(cx, handle), expected_icons(&order, &["b", "c"]), "both add-ons have their icons");
    click(cx, handle, "plugin-slot-icon-", &format!("plugin-slot-icon-{tab}-b"));
    assert_eq!(asked(&inbox), [ask("b", "b-run", pane)], "b is asked for its own command");
    click(cx, handle, "plugin-slot-icon-", &format!("plugin-slot-icon-{tab}-c"));
    assert_eq!(asked(&inbox), [ask("c", "c-again", pane)], "and c for what it put last");
    open_menu(cx, &opened, tab);
    assert_eq!(menu_lines(cx, handle), ["tab-menu-add-on-b", "tab-menu-add-on-c"], "the menu has both lines again");
    click(cx, handle, "tab-menu-", "tab-menu-add-on-b");
    assert_eq!(asked(&inbox), [ask("b", "b-menu", pane)], "the line of b asks b");
}

#[gpui_kit::test]
fn a_press_that_lands_as_the_plugin_of_the_list_stops_asks_no_add_on_and_it_is_asked_afresh_when_it_is_back_with_its_add_ons_asked_again(cx: &mut TestAppContext) {
    let opened = four(cx);
    let (handle, view) = (opened.1, opened.2.clone());
    let inbox = plugin_runs_with(cx, handle, &view, both());
    let order = arrange(cx, &opened, both(), &["b", "c"]);
    let tab = 1;
    let pane = pane_of(cx, &view, tab);
    let code_stopped = || PluginStatus::Failed("its code stopped".into());
    assert!(questions(&inbox).is_empty(), "the list stands for the picture that the window shows, so nothing is asked");

    // The menu of a row stands open over both lines when the code of the list's plugin stops: the window's own list is whole at once, and the line of c asks nobody for a row that is not the plugin's any more.
    open_menu(cx, &opened, tab);
    assert_eq!(menu_lines(cx, handle), ["tab-menu-add-on-b", "tab-menu-add-on-c"], "the menu has a line for each add-on while the list stands");
    stands(cx, &opened, both(), Some(code_stopped()));
    windows_list_alone(cx, handle, "the plugin of the list stopped with the menu of a row open");
    click(cx, handle, "tab-menu-", "tab-menu-add-on-c");
    let stale = asked(&inbox);
    assert!(stale.is_empty(), "the line of c asks nobody: {stale:?}");

    // The plugin is back: it is asked afresh, the window's own list stands until it answers, and its answer brings the rows and the icons of both add-ons back.
    stands(cx, &opened, both(), None);
    let (token, told) = only(questions(&inbox));
    windows_list_alone(cx, handle, "while the plugin that is back has not answered");
    answer(cx, &opened, token, &told);
    assert_eq!(plugin_order(cx, handle), order, "its answer brings the rows back");
    assert_eq!(icons(cx, handle), expected_icons(&order, &["b", "c"]), "and both add-ons have their icons");

    // The code stops again as a hand lands on the icon of c, in the frame that still has it: c is not asked, and no Thread is opened.
    let at = icon_of(cx, handle, tab, "c");
    press_as(cx, &opened, at, |ws, cx| {
        ws.plugin_state.luau.standing.insert("lister".to_string(), code_stopped());
        ws.set_plugins(both(), cx);
    });
    assert!(asked(&inbox).is_empty(), "the icon of c asks nobody");
    assert_eq!(view.read_with(cx, |ws, _| ws.active), 0, "no Thread was opened by the press");
    windows_list_alone(cx, handle, "the plugin of the list stopped as the press landed");
    assert!(icons(cx, handle).is_empty(), "no icon on the window's own rows, though both add-ons run");

    // It is back once more: the same, and the icon of c asks c for its own command, for the pane of the row.
    stands(cx, &opened, both(), None);
    let (token, told) = only(questions(&inbox));
    answer(cx, &opened, token, &told);
    assert_eq!(icons(cx, handle), expected_icons(&order, &["b", "c"]), "both add-ons have their icons again");
    click(cx, handle, "plugin-slot-icon-", &format!("plugin-slot-icon-{tab}-c"));
    assert_eq!(asked(&inbox), [ask("c", "c-run", pane)], "c is asked for its own command, for the pane of the row");
}

#[gpui_kit::test]
fn the_list_keeps_its_scroll_and_the_thread_in_front_while_an_add_on_and_then_the_plugin_of_the_list_fail_and_come_back(cx: &mut TestAppContext) {
    let tabs: Vec<(Vec<PaneId>, String)> = (0..40).map(|n| (vec![MANY + n], format!("thread {n}"))).collect();
    let borrowed: Vec<(&[PaneId], &str)> = tabs.iter().map(|(panes, name)| (panes.as_slice(), name.as_str())).collect();
    let opened = scene(cx, 500.0, &borrowed);
    let (handle, view) = (opened.1, opened.2.clone());
    let inbox = plugin_runs_with(cx, handle, &view, both());
    arrange(cx, &opened, both(), &["b", "c"]);

    // The list is scrolled to the middle, far from the first Thread, which is in front and has the last row.
    cx.update_window(handle, |_, _, cx| view.update(cx, |ws, _| ws.plugin_state.lists.scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-300.0))))).expect("the window is open");
    frames(cx, handle);
    let scrolled = |cx: &mut TestAppContext| cx.update(|cx| f32::from(view.read(cx).plugin_state.lists.scroll.offset().y));
    let front = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).active);
    let (at, rows, seen) = (scrolled(cx), plugin_order(cx, handle), icons(cx, handle));
    assert!(at < -100.0, "the plugin's list is scrolled down: {at}");
    assert!(!rows.is_empty() && !seen.is_empty(), "rows and their icons are in sight: {rows:?} {seen:?}");
    let same = |cx: &mut TestAppContext, who: &[&str], when: &str| {
        let now = scrolled(cx);
        assert!((now - at).abs() < 0.5, "{when}: the list is where it was scrolled to: {now} and {at}");
        assert_eq!(front(cx), 0, "{when}: the Thread in front is the one that was");
        assert_eq!(plugin_order(cx, handle), rows, "{when}: the rows in sight are the same");
        let want: Vec<String> = seen.iter().filter(|name| who.iter().any(|id| name.ends_with(&format!("-{id}")))).cloned().collect();
        assert_eq!(icons(cx, handle), want, "{when}: each add-on that runs has its icons in the rows in sight, and no other has");
    };

    // An add-on fails and comes back: the list does not move, and the plugin of the list is not asked.
    plugins_now(cx, &opened, list_of(broke(), PluginStatus::Running));
    same(cx, &["c"], "b failed");
    plugins_now(cx, &opened, both());
    same(cx, &["b", "c"], "b is back");
    assert!(questions(&inbox).is_empty(), "an add-on that fails and comes back asks the plugin of the list nothing");

    // The plugin of the list stops and comes back: the window's own list is drawn meanwhile, and the plugin's list is where it was left, on the same Thread.
    stands(cx, &opened, both(), Some(broke()));
    assert!(plugin_order(cx, handle).is_empty(), "the window's own list is drawn while the plugin of the list is gone");
    assert_eq!(front(cx), 0, "the Thread in front is the one that was while it is gone");
    stands(cx, &opened, both(), None);
    let (token, told) = only(questions(&inbox));
    let threads = told["threads"].as_array().expect("the picture lists the Threads");
    let body = grouped_rows(threads.iter().rev().map(|thread| thread["id"].as_str().expect("a Thread id").to_owned()));
    cx.update_window(handle, |_, _, cx| view.update(cx, |ws, cx| ws.plugin_list_answered(token, "lister", Ok(body), cx))).expect("the window is open");
    frames(cx, handle);
    same(cx, &["b", "c"], "the plugin of the list is back");
}
