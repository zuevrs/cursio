//! The line under the field of a Thread (`composer.line`) and the item in the menu of a pane's head (`pane.menu`), without a window (b2607): what the window keeps of every place that a call
//! fills, the line as the strip draws it (cut for the strip, whole in the tooltip, never with a picture, never without words), the item as the menu has it (words and a command, the plugin's
//! name beside them, a key of its own), and which plugins have one: those that run, in the order of the plugins, no more than the strip and the menu have room for.

use super::pane_view::HeaderMenuDo;
use super::plugin_places::{ITEM_LETTERS, LINE_LETTERS, MAX_SHOWN_LINES, PlaceView, Places, item_view_of, items_of, line_view_of, lines_of, view_of};
use super::plugins::ButtonView;
use crate::plugin_proto::{MAX_PLACE_WORDS, MAX_SHOWN_CONTROLS, PLACE_COMPOSER_LINE, PLACE_PANE_CHIP, PLACE_PANE_MENU, PlaceChip, PluginStatus, PluginSummary, Tone, picture};

fn plugin(id: &str, status: PluginStatus) -> PluginSummary {
    PluginSummary { id: id.into(), name: format!("Name of {id}"), status, ..PluginSummary::default() }
}

fn running(id: &str) -> PluginSummary {
    plugin(id, PluginStatus::Running)
}

fn chip(text: &str) -> PlaceChip {
    PlaceChip { text: text.into(), ..PlaceChip::default() }
}

fn item(text: &str, command: &str) -> PlaceChip {
    PlaceChip { command: Some(command.into()), ..chip(text) }
}

#[test]
fn the_window_keeps_what_a_plugin_put_in_each_place_that_a_call_fills_and_in_no_other() {
    let mut places = Places::default();
    for place in [PLACE_PANE_CHIP, PLACE_COMPOSER_LINE, PLACE_PANE_MENU] {
        assert!(places.set("a".into(), place.into(), Some(chip("one"))), "{place}: a place that a call fills is kept");
        assert!(!places.set("a".into(), place.into(), Some(chip("one"))), "{place}: the same again is no change, so nothing is drawn again");
    }
    assert_eq!(places.len(), 3, "a plugin has one in each place, and the places do not share");
    assert!(places.set("a".into(), PLACE_COMPOSER_LINE.into(), None), "taking the line away is a change");
    assert!(
        places.chip("a", PLACE_COMPOSER_LINE).is_none() && places.chip("a", PLACE_PANE_MENU).is_some() && places.chip("a", PLACE_PANE_CHIP).is_some(),
        "and the other places keep theirs"
    );
    // The ground behind an empty Thread is filled by the manifest, not by a call: a server that says it is a call's place is not believed.
    assert!(!places.set("a".into(), "thread.background".into(), Some(chip("x"))));
    assert!(!places.set("a".into(), "somewhere.else".into(), Some(chip("x"))));
    assert_eq!(places.len(), 2);
    places.keep_only(&[running("b")]);
    assert_eq!(places.len(), 0, "a plugin that left the list has nothing in any place");
}

#[test]
fn a_line_is_words_cut_for_the_strip_said_whole_in_its_tooltip_and_never_a_picture() {
    let long = "w".repeat(MAX_PLACE_WORDS + 40);
    let view = line_view_of(&running("a"), &chip(&long)).expect("a line with words");
    assert_eq!(view.label.chars().count(), LINE_LETTERS, "the strip draws no more than its letters and an ellipsis at the cut: {:?}", view.label);
    assert!(view.label.ends_with('\u{2026}') && view.full.chars().count() <= MAX_PLACE_WORDS, "{:?}", view.label);
    assert_eq!(view.tip, view.full, "a line with no tip of its own says its words in the tooltip");
    let said = PlaceChip { tip: "Open the board".into(), icon: "check".into(), tone: Some(Tone::Warn), command: Some("go".into()), ..chip("3 open") };
    let with = line_view_of(&running("a"), &said).expect("a line");
    assert_eq!((with.label.as_str(), with.tip.as_str(), with.command.as_deref()), ("3 open", "Open the board", Some("go")));
    assert!(with.icon.is_some() && with.asks, "an icon and a tone are drawn as a chip's are");
    // A picture is not a line's: the host kept one for a chip, and a line that came with one is drawn as its words, without it.
    let kept = picture::kept_dir().join("plugin-10-ab.png").to_string_lossy().into_owned();
    let pictured = PlaceChip { picture: Some(picture::Picture { file: kept, width: 4, height: 4 }), ..chip("words") };
    assert_eq!(view_of(&running("a"), &pictured).expect("a chip").picture.as_deref().map(|file| file.ends_with("plugin-10-ab.png")), Some(true), "a chip does draw it");
    assert_eq!(line_view_of(&running("a"), &pictured).expect("the words are drawn").picture, None, "the window looks for no picture where the place has none");
    assert!(line_view_of(&running("a"), &PlaceChip { text: String::new(), ..pictured }).is_none(), "a picture alone is no line");
    // A line is words: an icon alone is not one, and blanks say nothing.
    assert!(line_view_of(&running("a"), &PlaceChip { icon: "check".into(), ..chip("") }).is_none());
    assert!(line_view_of(&running("a"), &chip("   ")).is_none());
    assert_eq!(line_view_of(&running("a"), &PlaceChip { command: Some(String::new()), ..chip("x") }).expect("a line").command, None, "an empty command is none");
}

#[test]
fn an_item_is_words_and_a_command_and_its_row_has_a_key_of_its_own() {
    let view = item_view_of(&running("a"), &item("Open the board", "board")).expect("an item");
    let (label, key, action, enabled) = view.item_row().expect("an item with a command is a row");
    assert_eq!(label, "Open the board \u{b7} Name of a", "the words and the plugin's name beside them");
    assert_eq!(action, HeaderMenuDo::Plugin { plugin: "a".into(), action: "board".into() });
    assert!(enabled);
    // The name that scripts know the row by differs from the chip's and from a button's, even for a button whose action is called `menu`.
    let chip_row = view_of(&running("a"), &item("a chip", "board")).and_then(|view| view.menu_row()).expect("the chip's row");
    let button = ButtonView { plugin: "a".into(), plugin_name: "Name of a".into(), action: "menu".into(), title: "a button".into(), icon: String::new() };
    assert_eq!(key, "item-a");
    assert!(chip_row.1 != key && button.menu_key() != key && chip_row.1 != button.menu_key(), "{} / {key} / {}", chip_row.1, button.menu_key());
    // A long item is cut for the menu, and an item with no words or no command is no row.
    let long = item_view_of(&running("a"), &item(&"w".repeat(ITEM_LETTERS * 2), "board")).expect("an item");
    assert_eq!(long.label.chars().count(), ITEM_LETTERS);
    assert!(item_view_of(&running("a"), &chip("words only")).is_none(), "nothing to press is no item");
    assert!(item_view_of(&running("a"), &item("", "board")).is_none(), "and a command with no words is none");
    assert!(item_view_of(&running("a"), &PlaceChip { icon: "check".into(), ..item("", "board") }).is_none(), "an icon is not the words of a row");
}

#[test]
fn the_lines_and_the_items_are_those_of_the_plugins_that_run_in_the_order_of_the_plugins() {
    let mut places = Places::default();
    let plugins = vec![plugin("off", PluginStatus::Off), running("one"), plugin("failed", PluginStatus::Failed("exited".into())), plugin("wait", PluginStatus::NeedsApproval), running("two"), running("none")];
    for id in ["off", "one", "failed", "wait", "two"] {
        places.set(id.into(), PLACE_COMPOSER_LINE.into(), Some(chip(&format!("line of {id}"))));
        places.set(id.into(), PLACE_PANE_MENU.into(), Some(item(&format!("item of {id}"), "go")));
    }
    // A plugin that put only a chip has neither.
    places.set("none".into(), PLACE_PANE_CHIP.into(), Some(chip("a chip")));
    let words = |views: Vec<PlaceView>| views.into_iter().map(|view| view.label).collect::<Vec<_>>();
    assert_eq!(words(lines_of(&plugins, &places)), ["line of one", "line of two"], "a plugin that is off, failed or waits has none: it cannot answer a press");
    assert_eq!(words(items_of(&plugins, &places)), ["item of one", "item of two"]);
}

#[test]
fn the_strip_has_room_for_so_many_lines_and_the_menu_for_so_many_items_and_the_first_plugins_have_them() {
    let (mut places, mut plugins) = (Places::default(), Vec::new());
    for at in 0..MAX_SHOWN_CONTROLS + 3 {
        let id = format!("p{at:02}");
        places.set(id.clone(), PLACE_COMPOSER_LINE.into(), Some(chip(&format!("line {at}"))));
        places.set(id.clone(), PLACE_PANE_MENU.into(), Some(item(&format!("item {at}"), "go")));
        plugins.push(running(&id));
    }
    let lines = lines_of(&plugins, &places);
    assert_eq!(lines.len(), MAX_SHOWN_LINES, "the strip is one row");
    let first: Vec<String> = (0..MAX_SHOWN_LINES).map(|at| format!("p{at:02}")).collect();
    assert_eq!(lines.iter().map(|view| view.plugin.clone()).collect::<Vec<_>>(), first, "the first plugins of the list have it");
    let items = items_of(&plugins, &places);
    assert_eq!(items.len(), MAX_SHOWN_CONTROLS, "as many items as buttons");
    assert_eq!(items[0].plugin, "p00");
}
