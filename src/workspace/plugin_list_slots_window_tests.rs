//! The rows of a plugin's list at the side with the icons and the menu lines that other plugins add to them (`plugin_list_slots.rs`), in a window: the room that the list leaves is filled only by the
//! plugins that the person put into the lists, each add-on stands on its own, one that fails takes only its own icon and line, and the list that its author made is the same before and after. Plugins that go
//! in one update take each only its own, and a list that failed is not asked again for the sake of a plugin that is none of its own. Everything is
//! inert: the plugins are plain summaries, what they put in the places is plain data, the list's document is an answer of the shape that the guide gives put into the window's hands, and no plugin code, thread
//! or agent runs. The press on an icon or a line asks a plugin for a command, which has no server to answer here (`asked_lately` says what was asked).

use super::returned::{answer, only, plugin_runs_with, questions, stands, windows_list_alone};
use super::*;
use crate::plugin_list::document;
use crate::plugin_list::provider::Provider;
use crate::plugin_proto::{PLACE_PANE_CHIP, PLACE_PANE_MENU, PlaceChip};

// An add-on or the plugin of the list that fails or is turned off while a press is already on its way, and the scroll and the Thread in front of the list through it.
#[path = "plugin_list_dead_add_on_window_tests.rs"]
mod dead_add_on;

/// The plugin that owns the list `mine`, with the room that it leaves in each row.
pub(super) fn owner(status: PluginStatus, room: &[&str]) -> PluginSummary {
    let mut plugin = lister(status);
    plugin.sidebar_lists[0].slots = room.iter().map(|word| word.to_string()).collect();
    plugin
}

pub(super) fn add_on(id: &str, status: PluginStatus) -> PluginSummary {
    PluginSummary {
        id: id.into(),
        name: format!("Add-on {id}"),
        kind: PluginKind::Luau,
        enabled: matches!(status, PluginStatus::Running),
        approved: true,
        status,
        capabilities: vec!["places".into()],
        ..PluginSummary::default()
    }
}

fn gift(text: &str, icon: &str, command: &str) -> PlaceChip {
    PlaceChip { text: text.into(), icon: icon.into(), command: Some(command.into()), ..PlaceChip::default() }
}

/// Keep the same group and note on recovery. A flat answer would change which rows fit at the same scroll offset.
fn grouped_rows(threads: impl Iterator<Item = String>) -> serde_json::Value {
    let lines: Vec<_> = threads.enumerate().map(|(at, thread)| {
        if at == 0 {
            serde_json::json!({ "thread": thread, "badge": "3m", "note": "its own words", "tone": "warn" })
        } else {
            serde_json::json!({ "thread": thread })
        }
    }).collect();
    serde_json::json!({ "items": [{ "group": "all", "title": "All", "items": lines }] })
}

/// The window as a person leaves it once they chose the list `mine` of `lister`, put `opted` into the lists (the key that Settings writes), and `b` and `c` filled their places; the list's answer stands,
/// made for the picture that the window shows now. Gives the tabs in the order that the answer has them, which is not the window's own.
pub(super) fn arrange(cx: &mut TestAppContext, (_, handle, view, _): &Opened, plugins: Vec<PluginSummary>, opted: &[&str]) -> Vec<usize> {
    let order = cx
        .update_window(*handle, |_, _, cx| {
            view.update(cx, |ws, cx| {
                ws.config.plugin.entry("lister".to_string()).or_default().settings.insert(sidebar_list::CHOICE_KEY.to_string(), serde_json::json!("mine"));
                for id in opted {
                    ws.config.plugin.entry(id.to_string()).or_default().settings.insert(sidebar_list::ADD_ON_KEY.to_string(), serde_json::json!(true));
                }
                ws.set_plugins(plugins, cx);
                for id in ["b", "c"] {
                    ws.plugin_place(id.into(), PLACE_PANE_CHIP.into(), Some(gift(&format!("{id} icon"), "play", &format!("{id}-run"))), cx);
                    ws.plugin_place(id.into(), PLACE_PANE_MENU.into(), Some(gift(&format!("Do {id}"), "", &format!("{id}-menu"))), cx);
                }
                let frame = ws.plugin_frame(cx);
                let snapshot = ws.plugin_snapshot(&frame);
                let reversed: Vec<u64> = frame.in_list.iter().rev().copied().collect();
                let body = grouped_rows(reversed.iter().map(|tab| plugin_list::thread_id(*tab)));
                let doc = document::parse(&body, &snapshot.known()).expect("a document as the guide says it");
                let mut provider = Provider::new();
                provider.sent(1, snapshot.fingerprint(), snapshot.known(), Instant::now());
                assert!(provider.answered(1, Ok(doc)), "the answer is to the question that is out");
                ws.plugin_state.lists.providers.insert(plugin_list::Place::Side { plugin: "lister".into(), list: "mine".into() }, provider);
                reversed.iter().map(|tab| frame.rows[frame.by_tab[tab]].place).collect::<Vec<usize>>()
            })
        })
        .expect("the window is open");
    frames(cx, *handle);
    order
}

/// Another list of plugins, as the server tells it: what each is now.
fn plugins_now(cx: &mut TestAppContext, (_, handle, view, _): &Opened, plugins: Vec<PluginSummary>) {
    cx.update_window(*handle, |_, _, cx| view.update(cx, |ws, cx| ws.set_plugins(plugins, cx))).expect("the window is open");
    frames(cx, *handle);
}

/// The plugins that are put into the lists, as the file says: no other.
fn opt(cx: &mut TestAppContext, (_, handle, view, _): &Opened, who: &[&str]) {
    cx.update_window(*handle, |_, _, cx| {
        view.update(cx, |ws, cx| {
            for id in ["b", "c"] {
                ws.config.plugin.entry(id.to_string()).or_default().settings.insert(sidebar_list::ADD_ON_KEY.to_string(), serde_json::json!(who.contains(&id)));
            }
            cx.notify();
        })
    })
    .expect("the window is open");
    frames(cx, *handle);
}

pub(super) fn icons(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    names(cx, handle, "plugin-slot-icon-")
}

/// The icons that `who` has in the rows of `order`, by the names that the scripts know them by, as `names` gives them.
pub(super) fn expected_icons(order: &[usize], who: &[&str]) -> Vec<String> {
    let mut want: Vec<String> = order.iter().flat_map(|ix| who.iter().map(move |id| format!("plugin-slot-icon-{ix}-{id}"))).collect();
    want.sort();
    want
}

/// What the list's author wrote in the rows, as a frame draws it: the order of the rows, and the badge and the note that the document gave.
fn authors_words(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (Vec<usize>, Vec<String>, Vec<String>) {
    (plugin_order(cx, handle), names(cx, handle, "plugin-badge-"), names(cx, handle, "plugin-note-"))
}

fn open_menu(cx: &mut TestAppContext, (_, handle, view, _): &Opened, tab: usize) {
    cx.update_window(*handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let id = ws.tabs[tab].id;
            ws.open_tab_menu(id, gpui_kit::point(gpui_kit::px(40.0), gpui_kit::px(120.0)), window, cx);
        })
    })
    .expect("the window is open");
    frames(cx, *handle);
}

fn close_menu(cx: &mut TestAppContext, (_, handle, view, _): &Opened) {
    cx.update_window(*handle, |_, window, cx| view.update(cx, |ws, cx| ws.close_tab_menu(window, cx))).expect("the window is open");
    frames(cx, *handle);
}

fn menu_lines(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    names(cx, handle, "tab-menu-add-on-")
}

#[gpui_kit::test]
fn the_icons_of_the_add_ons_that_the_person_chose_stand_in_every_row_and_the_list_stays_what_its_author_made_it(cx: &mut TestAppContext) {
    let opened = four(cx);
    let handle = opened.1;
    let plugins = vec![owner(PluginStatus::Running, &["icon", "menu"]), add_on("b", PluginStatus::Running), add_on("c", PluginStatus::Running)];
    let order = arrange(cx, &opened, plugins, &["b", "c"]);
    assert!(stock_order(cx, handle).is_empty(), "the plugin's list is what is drawn, not the window's own");
    assert_eq!(plugin_order(cx, handle), order, "the rows stand in the order that the list's author gave them");
    assert_eq!(icons(cx, handle), expected_icons(&order, &["b", "c"]), "each of the two add-ons has its icon in each of the four rows");

    let all = spots(cx, handle, "plugin-");
    for ix in &order {
        let row = all[&format!("plugin-row-{ix}")];
        let (b, c) = (all[&format!("plugin-slot-icon-{ix}-b")], all[&format!("plugin-slot-icon-{ix}-c")]);
        for icon in [b, c] {
            assert!(
                icon[0] >= row[0] && icon[0] + icon[2] <= row[0] + row[2] && icon[1] >= row[1] && icon[1] + icon[3] <= row[1] + row[3],
                "the icon stands inside its row: {icon:?} in {row:?}"
            );
        }
        assert!(b[0] < c[0], "the add-ons stand in the order of the plugins");
    }
    assert!(all.contains_key(&format!("plugin-badge-{}", order[0])) && all.contains_key(&format!("plugin-note-{}", order[0])), "the badge and the note of the list's author are in the row they gave them to");
}

#[gpui_kit::test]
fn an_add_on_that_fails_takes_only_its_own_icon_and_the_other_and_the_list_stand_as_they_stood(cx: &mut TestAppContext) {
    let opened = four(cx);
    let handle = opened.1;
    let room = ["icon", "menu"];
    let order = arrange(cx, &opened, vec![owner(PluginStatus::Running, &room), add_on("b", PluginStatus::Running), add_on("c", PluginStatus::Running)], &["b", "c"]);
    let before = authors_words(cx, handle);
    assert_eq!(icons(cx, handle), expected_icons(&order, &["b", "c"]));

    plugins_now(cx, &opened, vec![owner(PluginStatus::Running, &room), add_on("b", PluginStatus::Failed("it broke".into())), add_on("c", PluginStatus::Running)]);
    assert_eq!(icons(cx, handle), expected_icons(&order, &["c"]), "b's icons are gone from every row and c's are where they were");
    assert_eq!(authors_words(cx, handle), before, "the list's own rows, order, badge and note are what they were");
    assert!(stock_order(cx, handle).is_empty(), "the plugin's list is still what is drawn: the failure was not the list's");

    // The other one fails and the first is back: the same, the other way about.
    plugins_now(cx, &opened, vec![owner(PluginStatus::Running, &room), add_on("b", PluginStatus::Running), add_on("c", PluginStatus::Failed("it broke".into()))]);
    assert_eq!(icons(cx, handle), expected_icons(&order, &["b"]));
    assert_eq!(authors_words(cx, handle), before);

    // And a plugin that is taken away is no different from one that failed.
    plugins_now(cx, &opened, vec![owner(PluginStatus::Running, &room), add_on("c", PluginStatus::Running)]);
    assert_eq!(icons(cx, handle), expected_icons(&order, &["c"]));
    assert_eq!(authors_words(cx, handle), before);
}

#[gpui_kit::test]
fn nothing_is_added_unless_the_person_chose_it_and_the_list_has_room(cx: &mut TestAppContext) {
    let opened = four(cx);
    let handle = opened.1;
    let plugins = vec![owner(PluginStatus::Running, &["icon", "menu"]), add_on("b", PluginStatus::Running), add_on("c", PluginStatus::Running)];
    let order = arrange(cx, &opened, plugins, &["b", "c"]);
    let before = authors_words(cx, handle);

    opt(cx, &opened, &["c"]);
    assert_eq!(icons(cx, handle), expected_icons(&order, &["c"]), "a plugin that was not put into the lists has no icon, though it is on and has put one in its place");
    opt(cx, &opened, &[]);
    assert!(icons(cx, handle).is_empty(), "no plugin is put into a list by being turned on");
    assert_eq!(authors_words(cx, handle), before);

    // A list that leaves no room is given nothing, whoever is put into the lists.
    opt(cx, &opened, &["b", "c"]);
    assert_eq!(icons(cx, handle), expected_icons(&order, &["b", "c"]));
    plugins_now(cx, &opened, vec![owner(PluginStatus::Running, &[]), add_on("b", PluginStatus::Running), add_on("c", PluginStatus::Running)]);
    assert!(icons(cx, handle).is_empty(), "a list that names no room has none");
    open_menu(cx, &opened, 1);
    assert!(menu_lines(cx, handle).is_empty(), "nor in the menu");
    assert_eq!(authors_words(cx, handle), before);
}

#[gpui_kit::test]
fn the_menu_of_a_row_has_a_line_for_each_add_on_and_a_failed_one_has_none_while_the_other_keeps_its_line(cx: &mut TestAppContext) {
    let opened = four(cx);
    let handle = opened.1;
    let room = ["icon", "menu"];
    arrange(cx, &opened, vec![owner(PluginStatus::Running, &room), add_on("b", PluginStatus::Running), add_on("c", PluginStatus::Running)], &["b", "c"]);

    open_menu(cx, &opened, 1);
    assert_eq!(menu_lines(cx, handle), ["tab-menu-add-on-b", "tab-menu-add-on-c"]);
    let seen = spots(cx, handle, "tab-menu-");
    assert!(seen["tab-menu-add-on-b"][1] < seen["tab-menu-add-on-c"][1], "the lines stand in the order of the plugins");
    assert!(seen["tab-menu-add-on-c"][1] < seen["tab-menu-close"][1], "the lines that close stay at the foot, after the add-ons'");
    close_menu(cx, &opened);

    plugins_now(cx, &opened, vec![owner(PluginStatus::Running, &room), add_on("b", PluginStatus::Failed("it broke".into())), add_on("c", PluginStatus::Running)]);
    open_menu(cx, &opened, 1);
    assert_eq!(menu_lines(cx, handle), ["tab-menu-add-on-c"], "b's line is gone and c's stands");
    assert!(spots(cx, handle, "tab-menu-close").contains_key("tab-menu-close"), "the lines of the window's own menu are all still there");
}

#[gpui_kit::test]
fn a_press_on_an_icon_or_a_line_asks_that_add_on_for_its_command_and_opens_nothing_else(cx: &mut TestAppContext) {
    let opened = four(cx);
    let (handle, view) = (opened.1, opened.2.clone());
    let order = arrange(cx, &opened, vec![owner(PluginStatus::Running, &["icon", "menu"]), add_on("b", PluginStatus::Running), add_on("c", PluginStatus::Running)], &["b", "c"]);
    assert_eq!(cx.update(|cx| view.read(cx).active), 0, "the first Thread is in front to begin with");

    click(cx, handle, "plugin-slot-icon-", &format!("plugin-slot-icon-{}-b", order[1]));
    let (asked, front) = view.read_with(cx, |ws, _| (ws.plugin_state.asked_lately(), ws.active));
    assert_eq!(asked, [("b".to_string(), "b-run".to_string())], "b was asked for its own command, and c was not");
    assert_eq!(front, 0, "the press on an icon does not open the Thread of its row");

    open_menu(cx, &opened, 2);
    click(cx, handle, "tab-menu-", "tab-menu-add-on-c");
    let (asked, menu_open) = view.read_with(cx, |ws, _| (ws.plugin_state.asked_lately(), ws.sidebar.menu.is_some()));
    assert_eq!(asked.last(), Some(&("c".to_string(), "c-menu".to_string())), "the line asked c for the command it put in the menu place: {asked:?}");
    assert!(!menu_open, "the menu closes when a line is pressed");
}

#[gpui_kit::test]
fn while_the_windows_own_list_is_drawn_the_add_ons_add_nothing(cx: &mut TestAppContext) {
    let opened = four(cx);
    let handle = opened.1;
    let view = opened.2.clone();
    arrange(cx, &opened, vec![owner(PluginStatus::Running, &["icon", "menu"]), add_on("b", PluginStatus::Running), add_on("c", PluginStatus::Running)], &["b", "c"]);
    assert!(!icons(cx, handle).is_empty());

    // The list's own plugin fails: the window's rows come back in that frame, with nothing of the add-ons on them.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |ws, cx| {
            for provider in ws.plugin_state.lists.providers.values_mut() {
                provider.refused("it broke".into());
            }
            cx.notify();
        })
    })
    .expect("the window is open");
    frames(cx, handle);
    assert_eq!(stock_order(cx, handle), [0, 1, 2, 3], "the window's own list is back");
    assert!(icons(cx, handle).is_empty(), "no icon on the window's own rows");
    open_menu(cx, &opened, 1);
    assert!(menu_lines(cx, handle).is_empty(), "no line in the menu of the window's own rows");
}

/// Why each list that failed says it did: nothing for a list that stands or is asked for.
fn faults(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<String> {
    cx.update(|cx| view.read(cx).plugin_state.lists.providers.values().filter_map(|provider| provider.fault().map(|fault| fault.why.clone())).collect())
}

/// Whether the strip under the rows offers `Try again`, which it does where the plugin of a list that failed runs.
fn offers_try_again(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    names(cx, handle, "plugin-list-").contains(&"plugin-list-again".to_string())
}

#[gpui_kit::test]
fn a_list_that_failed_is_not_asked_again_for_a_plugin_that_is_not_its_own_and_is_when_its_own_plugin_changes(cx: &mut TestAppContext) {
    let opened = four(cx);
    let (handle, view) = (opened.1, opened.2.clone());
    let room = ["icon", "menu"];
    let list_of = |b: PluginStatus| vec![owner(PluginStatus::Running, &room), add_on("b", b), add_on("c", PluginStatus::Running)];
    let inbox = plugin_runs_with(cx, handle, &view, list_of(PluginStatus::Running));
    arrange(cx, &opened, list_of(PluginStatus::Running), &["b", "c"]);
    assert!(questions(&inbox).is_empty(), "the list stands for the picture that the window shows, so nothing is asked");

    // The plugin of the list fails: the window's own list is drawn at once, with the strip that says why and offers `Try again`.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |ws, cx| {
            for provider in ws.plugin_state.lists.providers.values_mut() {
                provider.refused("it broke".into());
            }
            cx.notify();
        })
    })
    .expect("the window is open");
    frames(cx, handle);
    assert_eq!(faults(cx, &view), ["it broke"], "the list failed, for its own words");
    assert_eq!(stock_order(cx, handle), [0, 1, 2, 3], "the window's own list is drawn");
    assert!(offers_try_again(cx, handle), "with the strip that says why: {:?}", names(cx, handle, "plugin-list-"));

    // Other plugins fail, come back and go, one update after the other. None of them is the plugin of the list, so what it failed at stands, its strip stays, and nothing asks it again.
    let others = [
        vec![owner(PluginStatus::Running, &room), add_on("b", PluginStatus::Failed("it broke".into())), add_on("c", PluginStatus::Running)],
        vec![owner(PluginStatus::Running, &room), add_on("b", PluginStatus::Running), add_on("c", PluginStatus::Failed("it broke".into()))],
        vec![owner(PluginStatus::Running, &room), add_on("c", PluginStatus::Running)],
        vec![owner(PluginStatus::Running, &room)],
    ];
    for (n, list) in others.into_iter().enumerate() {
        plugins_now(cx, &opened, list);
        assert_eq!(faults(cx, &view), ["it broke"], "after the update {n}: the list still stands failed");
        assert!(offers_try_again(cx, handle), "after the update {n}: and its strip still stands");
        assert_eq!(stock_order(cx, handle), [0, 1, 2, 3], "after the update {n}: the window's own list is still what is drawn");
        assert!(questions(&inbox).is_empty(), "after the update {n}: the plugin of the list is not asked again for the change of another plugin");
    }

    // Its own plugin is written again and approved as other code, which starts its code afresh: what it failed at is forgiven, and it is asked once for the picture as it stands.
    let other_code = PluginSummary { pin: Some("manifest-2:code-2".into()), ..owner(PluginStatus::Running, &room) };
    plugins_now(cx, &opened, vec![other_code, add_on("b", PluginStatus::Running), add_on("c", PluginStatus::Running)]);
    assert!(faults(cx, &view).is_empty(), "the failure is forgiven");
    assert!(!offers_try_again(cx, handle), "the strip is gone while the plugin is asked");
    only(questions(&inbox));
}

#[gpui_kit::test]
fn plugins_that_go_in_one_update_take_each_only_its_own_and_what_is_left_comes_back_with_the_list(cx: &mut TestAppContext) {
    let opened = four(cx);
    let (handle, view) = (opened.1, opened.2.clone());
    let room = ["icon", "menu"];
    let running = || vec![owner(PluginStatus::Running, &room), add_on("b", PluginStatus::Running), add_on("c", PluginStatus::Running)];
    let inbox = plugin_runs_with(cx, handle, &view, running());
    let order = arrange(cx, &opened, running(), &["b", "c"]);
    assert!(questions(&inbox).is_empty(), "the list stands for the picture that the window shows, so nothing is asked");
    let before = authors_words(cx, handle);
    assert_eq!(icons(cx, handle), expected_icons(&order, &["b", "c"]), "each add-on has its icon in each row");

    // Both add-ons fail in one update: both sets of icons go, and the list and its author's words stand as they stood.
    plugins_now(cx, &opened, vec![owner(PluginStatus::Running, &room), add_on("b", PluginStatus::Failed("it broke".into())), add_on("c", PluginStatus::Failed("it broke".into()))]);
    assert!(icons(cx, handle).is_empty(), "both went, so no icon is left");
    assert_eq!(authors_words(cx, handle), before, "the list's own rows, order, badge and note are what they were");
    assert!(stock_order(cx, handle).is_empty(), "the plugin's list is still what is drawn: the failure was not the list's");

    // The code of the list's plugin stops in the same update as an add-on fails, and the other add-on runs: the window's own list is whole and has nothing of anybody's on its rows or in their menu.
    stands(
        cx,
        &opened,
        vec![owner(PluginStatus::Running, &room), add_on("b", PluginStatus::Failed("it broke".into())), add_on("c", PluginStatus::Running)],
        Some(PluginStatus::Failed("its code stopped".into())),
    );
    windows_list_alone(cx, handle, "the plugin of the list and an add-on went in one update");
    let says = names(cx, handle, "plugin-list-");
    assert!(says.contains(&"plugin-list-says".to_string()) && !says.contains(&"plugin-list-again".to_string()), "the strip says that the plugin is not running, with no `Try again`: {says:?}");
    assert!(icons(cx, handle).is_empty(), "no icon on the window's own rows, though one add-on runs");
    open_menu(cx, &opened, 1);
    assert!(menu_lines(cx, handle).is_empty(), "no line in the menu of the window's own rows");
    close_menu(cx, &opened);

    // The plugin of the list is back and the add-on that failed is not: the window asks afresh, and the answer brings the list back with the icons of the add-on that runs and none of the other.
    stands(cx, &opened, vec![owner(PluginStatus::Running, &room), add_on("b", PluginStatus::Failed("it broke".into())), add_on("c", PluginStatus::Running)], None);
    let (token, told) = only(questions(&inbox));
    windows_list_alone(cx, handle, "while the plugin that is back has not answered");
    answer(cx, &opened, token, &told);
    assert_eq!(plugin_order(cx, handle), [3, 2, 1, 0], "its answer brings the list's rows back");
    assert_eq!(icons(cx, handle), expected_icons(&order, &["c"]), "the add-on that runs has its icons and the one that failed has none");

    // The add-on that failed is back: both stand again.
    plugins_now(cx, &opened, running());
    assert_eq!(icons(cx, handle), expected_icons(&order, &["b", "c"]));
}
