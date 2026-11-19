//! The chip that a plugin put next to the title of a pane's head (b2701), without a window: what the window keeps of the places, the chip as the head draws it (cut for the head, whole in the
//! tooltip, a picture only when it is a file that the host kept), which tones ask the person for a look, the line of the pane's menu for a chip that had no room, and the arithmetic of the
//! head with it: the chip is the first piece to give way, so a head that lost it is the head that never had it.

use super::pane_view::{ChipFit, HeaderChips, HeaderFit, HeaderMenuDo, header_fit};
use super::plugin_places::{PLACE_LETTERS, Places, view_of};
use crate::plugin_proto::{PLACE_PANE_CHIP, PlaceChip, PluginStatus, PluginSummary, Tone, picture};

fn plugin(id: &str) -> PluginSummary {
    PluginSummary { id: id.into(), name: "Chips".into(), status: PluginStatus::Running, ..PluginSummary::default() }
}

fn chip(text: &str) -> PlaceChip {
    PlaceChip { text: text.into(), ..PlaceChip::default() }
}

#[test]
fn the_window_keeps_what_a_plugin_put_in_a_place_and_says_whether_it_changed() {
    let mut places = Places::default();
    assert!(places.set("a".into(), PLACE_PANE_CHIP.into(), Some(chip("one"))), "a chip that was not there is a change");
    assert!(!places.set("a".into(), PLACE_PANE_CHIP.into(), Some(chip("one"))), "the same chip again is not: the heads are not drawn again");
    assert!(places.set("a".into(), PLACE_PANE_CHIP.into(), Some(chip("two"))));
    assert_eq!(places.chip("a", PLACE_PANE_CHIP).map(|chip| chip.text.as_str()), Some("two"));
    assert!(places.set("b".into(), PLACE_PANE_CHIP.into(), Some(chip("other"))), "each plugin has its own chip");
    assert_eq!(places.len(), 2);
    assert!(places.set("a".into(), PLACE_PANE_CHIP.into(), None), "taking it away is a change");
    assert!(!places.set("a".into(), PLACE_PANE_CHIP.into(), None), "and taking away what is not there is none");
    assert!(places.chip("a", PLACE_PANE_CHIP).is_none() && places.chip("b", PLACE_PANE_CHIP).is_some());
    // A place that the window has no use for is not kept, so that a server cannot make it hold more than it draws.
    assert!(!places.set("a".into(), "somewhere.else".into(), Some(chip("x"))));
    assert_eq!(places.len(), 1);
    // A plugin that is no longer in the list has no chip.
    places.keep_only(&[plugin("c")]);
    assert_eq!(places.len(), 0);
}

#[test]
fn a_chip_is_cut_for_the_head_and_said_whole_in_its_tooltip() {
    let long = "w".repeat(60);
    let view = view_of(&plugin("a"), &chip(&long)).expect("a chip with words");
    assert_eq!(view.full, long, "what it says, whole");
    assert_eq!(view.label.chars().count(), PLACE_LETTERS, "the head draws {PLACE_LETTERS} letters and an ellipsis at the cut: {:?}", view.label);
    assert!(view.label.ends_with('\u{2026}'), "{:?}", view.label);
    assert_eq!(view.letters(), PLACE_LETTERS);
    assert_eq!(view.tip, long, "a chip with no tip of its own says its words in the tooltip");
    assert_eq!(view.plugin, "a");
    assert_eq!(view.plugin_name, "Chips");
    let with_tip = view_of(&plugin("a"), &PlaceChip { tip: "Push the branch".into(), ..chip("3 ahead") }).expect("a chip");
    assert_eq!((with_tip.label.as_str(), with_tip.tip.as_str()), ("3 ahead", "Push the branch"));
    // A short chip is as it is said.
    let short = view_of(&plugin("a"), &chip("ok")).expect("a chip");
    assert_eq!((short.label.as_str(), short.full.as_str(), short.letters()), ("ok", "ok", 2));
}

#[test]
fn a_chip_with_nothing_that_this_window_may_draw_has_no_view() {
    let kept = picture::kept_dir().join("plugin-10-ab.png").to_string_lossy().into_owned();
    let folder_picture = |file: &str| Some(picture::Picture { file: file.into(), width: 4, height: 4 });
    // No words, no icon, no picture.
    assert!(view_of(&plugin("a"), &chip("")).is_none());
    assert!(view_of(&plugin("a"), &chip("   ")).is_none(), "blanks say nothing");
    // A picture that is not a file of the host's own folder is not drawn: a chip that has only that has nothing to show, and one that has words shows them.
    for outside in ["/etc/hosts", "/Users/someone/Pictures/a.png", "relative.png", "../plugin-pictures/plugin-10-ab.png"] {
        let only = PlaceChip { picture: folder_picture(outside), ..chip("") };
        assert!(view_of(&plugin("a"), &only).is_none(), "{outside}: a path that the host did not keep is never opened");
        let with_words = view_of(&plugin("a"), &PlaceChip { picture: folder_picture(outside), ..chip("words") }).expect("the words are drawn");
        assert_eq!(with_words.picture, None, "{outside}");
    }
    // The host's own file is drawn, alone or with words.
    let alone = view_of(&plugin("a"), &PlaceChip { picture: folder_picture(&kept), ..chip("") }).expect("a picture alone is a chip");
    assert_eq!((alone.picture.as_deref(), alone.label.as_str()), (Some(kept.as_str()), ""));
    // An icon alone is a chip, and a name that is no icon of the window's is drawn as the plain one.
    let icon = view_of(&plugin("a"), &PlaceChip { icon: "check".into(), ..chip("") }).expect("an icon alone is a chip");
    assert!(icon.icon.is_some() && icon.label.is_empty() && icon.letters() == 0);
    assert!(view_of(&plugin("a"), &PlaceChip { icon: "no-such-icon".into(), ..chip("") }).is_some_and(|view| view.icon.is_some()));
}

#[test]
fn a_warning_or_a_fault_asks_the_person_for_a_look_and_the_other_tones_do_not() {
    for (tone, asks) in [
        (Some(Tone::Warn), true),
        (Some(Tone::Bad), true),
        (Some(Tone::Good), false),
        (Some(Tone::Info), false),
        (Some(Tone::Neutral), false),
        (Some(Tone::Accent), false),
        (None, false),
    ] {
        let view = view_of(&plugin("a"), &PlaceChip { tone, ..chip("x") }).expect("a chip");
        assert_eq!(view.asks, asks, "{tone:?}");
    }
}

#[test]
fn a_chip_that_had_no_room_has_a_line_in_the_menu_when_it_runs_a_command_and_none_when_it_does_not() {
    let with = view_of(&plugin("a"), &PlaceChip { command: Some("sync".into()), tip: "Push the branch".into(), ..chip("3 ahead") }).expect("a chip");
    let (label, key, action, enabled) = with.menu_row().expect("a chip with a command is a line of the menu");
    assert_eq!(label, "3 ahead \u{b7} Chips");
    assert_eq!(key, "plugin-a-place");
    assert_eq!(action, HeaderMenuDo::Plugin { plugin: "a".into(), action: "sync".into() });
    assert!(enabled);
    // A chip of an icon alone says its tooltip.
    let icon = view_of(&plugin("a"), &PlaceChip { command: Some("sync".into()), tip: "Push".into(), icon: "check".into(), ..chip("") }).expect("a chip");
    assert_eq!(icon.menu_row().map(|row| row.0), Some("Push \u{b7} Chips".to_string()));
    // A chip that only says something has no line: there is nothing to press.
    assert!(view_of(&plugin("a"), &chip("3 ahead")).expect("a chip").menu_row().is_none());
    assert!(view_of(&plugin("a"), &PlaceChip { command: Some(String::new()), ..chip("3 ahead") }).expect("a chip").menu_row().is_none(), "an empty command is none");
}

/// The fit of a head without the part that the chip's own state decides: its place, the room of its name and whether the name is drawn (they follow the room that is left).
fn without_the_chip(fit: HeaderFit) -> HeaderFit {
    HeaderFit { place: ChipFit::Hidden, heading_max: 0.0, name: ChipFit::Full, ..fit }
}

/// Heads of every shape that a pane has, for the arithmetic: a plain one, one with a state, one that is a manager with a sleeping Thread, one of a helper.
fn heads() -> [HeaderChips; 4] {
    [
        HeaderChips { heading_chars: 12, form: true, folder_chars: 16, branch_chars: 4, sentence_chars: 40, find: true, zoomable: true, ..Default::default() },
        HeaderChips { heading_chars: 3, form: true, state_chars: Some(9), zoomable: true, find: true, running: true, ..Default::default() },
        HeaderChips { heading_chars: 30, form: true, folder_chars: 30, branch_chars: 12, sentence_chars: 80, zoomable: true, manager: true, asleep: true, ..Default::default() },
        HeaderChips { heading_chars: 8, form: true, parent_chars: 10, zoomable: true, folder_chars: 8, ..Default::default() },
    ]
}

#[test]
fn a_head_that_lost_the_chip_is_the_head_that_never_had_it_and_nothing_is_given_up_to_keep_it() {
    for head in heads() {
        for letters in [0usize, 5, 24, 90] {
            let with = HeaderChips { place_chars: Some(letters), ..head };
            let mut gone_at = None;
            for width in (120..1600).rev().step_by(4) {
                let width = width as f32;
                let (chipped, bare) = (header_fit(width, with), header_fit(width, head));
                assert_eq!(bare.place, ChipFit::Hidden, "a head with no chip has none");
                if chipped.place == ChipFit::Hidden {
                    gone_at.get_or_insert(width);
                    assert_eq!(chipped, bare, "at {width}: the head that lost the chip is the head that never had it ({letters} letters)");
                } else {
                    assert!(gone_at.is_none(), "at {width}: the chip came back at a narrower head, it went at {gone_at:?}");
                    assert_eq!(chipped.place, ChipFit::Full, "a chip is whole or it is not there");
                    assert_eq!(without_the_chip(chipped), without_the_chip(bare), "at {width}: the chip is kept and nothing else of the head went for it");
                    assert!(chipped.heading_max <= bare.heading_max, "at {width}: the chip takes room from the name only");
                }
            }
            assert!(gone_at.is_some(), "a head of 120 points has no room for a chip of {letters} letters, whatever else it has");
        }
        assert_eq!(header_fit(1600.0, HeaderChips { place_chars: Some(24), ..head }).place, ChipFit::Full, "a wide head has room for the chip");
    }
}

#[test]
fn the_chip_takes_the_room_of_its_letters_up_to_the_most_the_head_counts_for_it() {
    let head = heads()[0];
    // The narrowest head at which the chip is drawn.
    let room_from = |letters: usize| (120..1600).find(|width| header_fit(*width as f32, HeaderChips { place_chars: Some(letters), ..head }).place == ChipFit::Full);
    let (icon, few, many) = (room_from(0).expect("an icon alone fits somewhere"), room_from(3).expect("a few letters fit somewhere"), room_from(PLACE_LETTERS).expect("the most letters fit somewhere"));
    assert!(icon < few && few < many, "the more letters the more room: {icon} < {few} < {many}");
    assert_eq!(room_from(PLACE_LETTERS * 4), Some(many), "words that the head cuts take what is drawn of them and no more");
}
