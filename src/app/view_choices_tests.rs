//! The View menu's submenus of choices (b3181): where the tabs stand, the colour scheme, the style of the pane heads and the interface style. Each submenu has a line for every way,
//! each line carries the action of its way, and the tick stands on the one that the window last said is in force (`show_view_ticks`), moving when it says another. The submenus are
//! found by the actions of their lines and not by their words, so what a line says is not pinned here.

use super::*;
use crate::config::{InterfaceStyle, PaneStyle, TabsPlace};
use gpui_kit::{Action, OwnedMenuItem, TestAppContext};

/// The lines of the submenu whose first line carries `first`: each line's action and whether it is ticked.
fn choice(cx: &TestAppContext, first: &dyn Action) -> Vec<(Box<dyn Action>, bool)> {
    let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
    let view = menus.into_iter().find(|menu| menu.name.as_ref() == "View").expect("the View menu");
    let sub = view
        .items
        .into_iter()
        .find_map(|item| match item {
            OwnedMenuItem::Submenu(menu) if matches!(menu.items.first(), Some(OwnedMenuItem::Action { action, .. }) if action.partial_eq(first)) => Some(menu),
            _ => None,
        })
        .expect("the View menu has the submenu of that choice");
    sub.items
        .into_iter()
        .map(|item| match item {
            OwnedMenuItem::Action { action, checked, .. } => (action, checked),
            _ => panic!("a line of a choice is an action"),
        })
        .collect()
}

/// The ticks as a window says them, and the menus built from them (what `show_view_ticks` does when the ticks changed, in a test that has a fresh app each time).
fn say(cx: &mut TestAppContext, ticks: ViewTicks) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        show_view_ticks(ticks, cx);
        set_menus(cx);
    });
}

fn ticks(place: TabsPlace, scheme: &'static str, pane_style: PaneStyle, interface_style: InterfaceStyle) -> ViewTicks {
    ViewTicks { place, scheme, pane_style, interface_style }
}

/// The ways of a choice as actions, in order, and the ones that are ticked.
fn ways(lines: &[(Box<dyn Action>, bool)], made: &[&dyn Action]) -> Vec<usize> {
    assert_eq!(lines.len(), made.len(), "a line for every way");
    for ((action, _), expected) in lines.iter().zip(made) {
        assert!(action.partial_eq(*expected), "a line carries the action of its way");
    }
    lines.iter().enumerate().filter(|(_, (_, on))| *on).map(|(at, _)| at).collect()
}

#[gpui_kit::test]
fn the_tabs_submenu_has_the_four_places_and_the_tick_stands_on_the_one_in_force(cx: &mut TestAppContext) {
    let all = [TabsPlace::Top, TabsPlace::Bottom, TabsPlace::Left, TabsPlace::Right];
    for (at, place) in all.into_iter().enumerate() {
        say(cx, ticks(place, "dark", PaneStyle::Comfortable, InterfaceStyle::Classic));
        let lines = choice(cx, &PlaceTabs(TabsPlace::Top));
        let (a, b, c, d) = (PlaceTabs(TabsPlace::Top), PlaceTabs(TabsPlace::Bottom), PlaceTabs(TabsPlace::Left), PlaceTabs(TabsPlace::Right));
        assert_eq!(ways(&lines, &[&a, &b, &c, &d]), [at], "{place:?}: one tick, on its own line");
    }
}

#[gpui_kit::test]
fn the_pane_and_interface_submenus_tick_the_style_in_force(cx: &mut TestAppContext) {
    for (pane, look) in [(PaneStyle::Comfortable, InterfaceStyle::Glass), (PaneStyle::Compact, InterfaceStyle::Classic)] {
        say(cx, ticks(TabsPlace::Top, "dark", pane, look));
        let panes = choice(cx, &StylePanes(PaneStyle::Comfortable));
        let at = ways(&panes, &[&StylePanes(PaneStyle::Comfortable), &StylePanes(PaneStyle::Compact)]);
        assert_eq!(at, [usize::from(pane == PaneStyle::Compact)], "{pane:?}");
        let looks = choice(cx, &StyleInterface(InterfaceStyle::Glass));
        let at = ways(&looks, &[&StyleInterface(InterfaceStyle::Glass), &StyleInterface(InterfaceStyle::Classic)]);
        assert_eq!(at, [usize::from(look == InterfaceStyle::Classic)], "{look:?}");
    }
}

#[gpui_kit::test]
fn the_scheme_submenu_lists_every_scheme_of_the_picker_in_its_order_and_ticks_the_one_that_is_kept(cx: &mut TestAppContext) {
    let all = crate::theme::schemes::all();
    assert!(all.len() > 2, "the picker has more than Cursio's two");
    for kept in [all[0].id, all[1].id, all[all.len() - 1].id] {
        say(cx, ticks(TabsPlace::Top, kept, PaneStyle::Comfortable, InterfaceStyle::Classic));
        let lines = choice(cx, &PickScheme(all[0].id.to_string()));
        assert_eq!(lines.len(), all.len(), "a line for every scheme");
        for ((action, on), scheme) in lines.iter().zip(all) {
            assert!(action.partial_eq(&PickScheme(scheme.id.to_string())), "{}: the line carries its scheme", scheme.id);
            assert_eq!(*on, scheme.id == kept, "{}: the tick is on the kept scheme alone", scheme.id);
        }
    }
}

#[gpui_kit::test]
fn the_menus_are_built_again_when_a_window_says_other_ticks_and_the_tick_moves(cx: &mut TestAppContext) {
    say(cx, ticks(TabsPlace::Top, "dark", PaneStyle::Comfortable, InterfaceStyle::Classic));
    let before = choice(cx, &PlaceTabs(TabsPlace::Top));
    assert!(before[0].1 && !before[1].1);
    // The same app, another way: the menus are built again by the call itself.
    cx.update(|cx| show_view_ticks(ticks(TabsPlace::Bottom, "dark", PaneStyle::Comfortable, InterfaceStyle::Classic), cx));
    let after = choice(cx, &PlaceTabs(TabsPlace::Top));
    assert!(!after[0].1 && after[1].1, "the tick moved from Top to Bottom");
}

#[gpui_kit::test]
fn the_view_menu_has_one_door_to_where_the_tabs_stand_and_no_line_beside_it_that_turns_them(cx: &mut TestAppContext) {
    say(cx, ticks(TabsPlace::Top, "dark", PaneStyle::Comfortable, InterfaceStyle::Classic));
    let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
    let view = menus.into_iter().find(|menu| menu.name.as_ref() == "View").expect("the View menu");
    let turns = view.items.iter().any(|item| matches!(item, OwnedMenuItem::Action { action, .. } if action.partial_eq(&ToggleTabLayout)));
    assert!(!turns, "a line that turns the tabs from horizontal to vertical stands beside the submenu of their places: one door too many");
    assert_eq!(choice(cx, &PlaceTabs(TabsPlace::Top)).len(), 4, "the submenu of the places is the door");
}
