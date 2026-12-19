//! What other plugins fill in the rows of a plugin's list (`plugin_list_slots.rs`), as logic only: who may fill which room, and that an add-on that fails, is off, or gives nothing the room can
//! use costs the other add-ons and the list nothing. The plugins here are plain summaries and the places hold plain data; nothing runs and no window is drawn.

use super::plugin_list_slots::{MenuLine, Slots, slots_of};
use super::plugin_places::{PlaceView, Places};
use crate::plugin_host::sidebar_list::{self, Spec};
use crate::plugin_proto::{PLACE_PANE_CHIP, PLACE_PANE_MENU, PlaceChip, PluginKind, PluginStatus, PluginSummary};

fn plugin(id: &str, status: PluginStatus) -> PluginSummary {
    PluginSummary {
        id: id.into(),
        name: format!("Plugin {id}"),
        kind: PluginKind::Luau,
        enabled: matches!(status, PluginStatus::Running),
        approved: true,
        status,
        ..PluginSummary::default()
    }
}

fn list(slots: &[&str]) -> Spec {
    Spec { id: "mine".into(), title: "Mine".into(), api: 1, slots: slots.iter().map(|slot| slot.to_string()).collect(), ..Spec::default() }
}

fn chip(text: &str, icon: &str, command: Option<&str>) -> PlaceChip {
    PlaceChip { text: text.into(), icon: icon.into(), command: command.map(str::to_string), ..PlaceChip::default() }
}

fn ids(plugins: &[&str]) -> Vec<String> {
    plugins.iter().map(|id| id.to_string()).collect()
}

/// The places of `who`, each with a chip that has an icon and a command, and an item that has words and a command.
fn filled(who: &[&str]) -> Places {
    let mut places = Places::default();
    for id in who {
        assert!(places.set(id.to_string(), PLACE_PANE_CHIP.into(), Some(chip(&format!("{id} chip"), "play", Some(&format!("{id}-run"))))));
        assert!(places.set(id.to_string(), PLACE_PANE_MENU.into(), Some(chip(&format!("{id} item"), "", Some(&format!("{id}-menu"))))));
    }
    places
}

fn owners(views: &[PlaceView]) -> Vec<&str> {
    views.iter().map(|view| view.plugin.as_str()).collect()
}

fn running(who: &[&str]) -> Vec<PluginSummary> {
    who.iter().map(|id| plugin(id, PluginStatus::Running)).collect()
}

#[test]
fn a_list_that_names_no_room_is_given_nothing_whoever_was_chosen() {
    let places = filled(&["b", "c"]);
    let got = slots_of(&running(&["lister", "b", "c"]), &places, "lister", &list(&[]), &ids(&["b", "c"]));
    assert_eq!(got, Slots::default());
}

#[test]
fn a_plugin_that_was_not_put_into_the_lists_fills_no_room() {
    let places = filled(&["b", "c"]);
    let plugins = running(&["lister", "b", "c"]);
    let nobody = slots_of(&plugins, &places, "lister", &list(&["icon", "menu"]), &[]);
    assert_eq!(nobody, Slots::default(), "turning a plugin on does not put it into a list");
    let only_c = slots_of(&plugins, &places, "lister", &list(&["icon", "menu"]), &ids(&["c"]));
    assert_eq!((owners(&only_c.icons), owners(&only_c.items)), (vec!["c"], vec!["c"]));
}

#[test]
fn only_the_room_that_the_list_names_is_filled() {
    let places = filled(&["b"]);
    let plugins = running(&["lister", "b"]);
    let icon = slots_of(&plugins, &places, "lister", &list(&["icon"]), &ids(&["b"]));
    assert_eq!((owners(&icon.icons), icon.items.len()), (vec!["b"], 0));
    let menu = slots_of(&plugins, &places, "lister", &list(&["menu"]), &ids(&["b"]));
    assert_eq!((menu.icons.len(), owners(&menu.items)), (0, vec!["b"]));
}

#[test]
fn two_add_ons_stand_apart_and_one_that_fails_leaves_the_other_exactly_as_it_was() {
    let places = filled(&["b", "c"]);
    let room = list(&["icon", "menu"]);
    let opted = ids(&["b", "c"]);
    let whole = slots_of(&running(&["lister", "b", "c"]), &places, "lister", &room, &opted);
    assert_eq!((owners(&whole.icons), owners(&whole.items)), (vec!["b", "c"], vec!["b", "c"]), "both fill the room, in the order of the plugins");

    for broken in [PluginStatus::Failed("it broke".into()), PluginStatus::Off, PluginStatus::NeedsApproval, PluginStatus::Invalid("bad".into()), PluginStatus::SafeMode, PluginStatus::Building] {
        let plugins = vec![plugin("lister", PluginStatus::Running), plugin("b", broken.clone()), plugin("c", PluginStatus::Running)];
        let got = slots_of(&plugins, &places, "lister", &room, &opted);
        assert_eq!(got.icons, whole.icons[1..], "c's icon is the very one it was while b was {broken:?}");
        assert_eq!(got.items, whole.items[1..], "c's line is the very one it was while b was {broken:?}");
    }

    // The other way about: c fails and b stands, and a plugin that is no longer there at all is the same as one that failed.
    let plugins = vec![plugin("lister", PluginStatus::Running), plugin("b", PluginStatus::Running), plugin("c", PluginStatus::Failed("it broke".into()))];
    let got = slots_of(&plugins, &places, "lister", &room, &opted);
    assert_eq!((got.icons, got.items), (whole.icons[..1].to_vec(), whole.items[..1].to_vec()));
    let gone = slots_of(&running(&["lister", "c"]), &places, "lister", &room, &opted);
    assert_eq!((gone.icons, gone.items), (whole.icons[1..].to_vec(), whole.items[1..].to_vec()));
}

#[test]
fn an_add_ons_gift_that_the_room_cannot_use_leaves_the_others_their_place() {
    let mut places = filled(&["c"]);
    // `b` has only words in its chip (no icon, so no icon for the row) and an item with no command (no line for the menu).
    places.set("b".into(), PLACE_PANE_CHIP.into(), Some(chip("Ready", "", None)));
    places.set("b".into(), PLACE_PANE_MENU.into(), Some(chip("Only words", "", None)));
    let got = slots_of(&running(&["lister", "b", "c"]), &places, "lister", &list(&["icon", "menu"]), &ids(&["b", "c"]));
    assert_eq!((owners(&got.icons), owners(&got.items)), (vec!["c"], vec!["c"]));
    // And a plugin that put nothing in a place has nothing in it.
    let silent = slots_of(&running(&["lister", "d", "c"]), &places, "lister", &list(&["icon", "menu"]), &ids(&["d", "c"]));
    assert_eq!((owners(&silent.icons), owners(&silent.items)), (vec!["c"], vec!["c"]));
}

#[test]
fn the_plugin_that_owns_the_list_is_not_its_own_add_on() {
    let places = filled(&["lister", "b"]);
    let got = slots_of(&running(&["lister", "b"]), &places, "lister", &list(&["icon", "menu"]), &ids(&["lister", "b"]));
    assert_eq!((owners(&got.icons), owners(&got.items)), (vec!["b"], vec!["b"]));
}

#[test]
fn a_row_wears_a_few_icons_and_a_menu_has_a_few_lines_and_the_first_plugins_keep_them() {
    let names = ["a1", "a2", "a3", "a4", "a5", "a6"];
    let places = filled(&names);
    let mut plugins = running(&names);
    plugins.push(plugin("lister", PluginStatus::Running));
    let got = slots_of(&plugins, &places, "lister", &list(&["icon", "menu"]), &ids(&names));
    assert_eq!(owners(&got.icons), &names[..sidebar_list::MOST_ICONS]);
    assert_eq!(owners(&got.items), &names[..sidebar_list::MOST_MENU_LINES]);
}

#[test]
fn a_line_for_the_menu_has_the_words_the_plugins_name_and_the_command_that_a_press_runs() {
    let mut places = Places::default();
    places.set("b".into(), PLACE_PANE_MENU.into(), Some(chip("Run the tests", "", Some("run-tests"))));
    let got = slots_of(&running(&["lister", "b"]), &places, "lister", &list(&["menu"]), &ids(&["b"]));
    let blank = crate::assets::BLANK;
    assert_eq!(
        got.menu_lines(),
        vec![MenuLine { words: "Run the tests \u{b7} Plugin b".to_string(), plugin: "b".to_string(), command: "run-tests".to_string(), icon: blank }],
        "a line that has no picture of its own keeps the room of one"
    );
    assert!(Slots::default().menu_lines().is_empty());
}
