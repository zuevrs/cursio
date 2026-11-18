//! `[notifications] focus_mute` (b2336, his A994): the tone of the Sound cells stays quiet while a Focus of the Mac is on. It is on until the file says
//! not, it is said in the sample file and in the reference, and the switch of the page writes this key and no other.

use super::*;
use crate::config_edit::{self, Pick};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn the_tone_is_quiet_in_a_focus_unless_the_file_says_not_and_the_rest_of_the_table_is_what_it_was() {
    assert!(Config::parse("").unwrap().notifications.focus_mute);
    assert!(Config::parse("[notifications]\nbell = false\n").unwrap().notifications.focus_mute);
    let config = Config::parse("[notifications]\nfocus_mute = false\n").unwrap();
    assert!(!config.notifications.focus_mute);
    assert_eq!(config.notifications, NotificationConfig { focus_mute: false, ..NotificationConfig::default() }, "it touches nothing else of the table");
    // The other keys of the section do not turn it off, and it does not turn them off.
    let others = Config::parse("[notifications]\nbanner_buttons = false\nlimit_reset = false\nenabled = false\n").unwrap();
    assert!(others.notifications.focus_mute);
    assert!(config.notifications.banner_buttons && config.notifications.limit_reset && config.notifications.enabled);
}

#[test]
fn the_sample_file_and_the_reference_say_the_key_as_it_stands() {
    assert!(TEMPLATE.contains("# focus_mute = true\n"));
    let sample = TEMPLATE.replace("# [notifications]", "[notifications]").replace("# focus_mute = true", "focus_mute = true");
    assert!(Config::parse(&sample).unwrap().notifications.focus_mute);
    let row = REFERENCE.lines().find(|line| line.starts_with("| `[notifications]` |")).expect("the row of [notifications]");
    assert!(row.contains("`focus_mute`") && row.contains("Focus"), "docs/REFERENCE.md has no word for `focus_mute`");
}

#[test]
fn the_switch_of_the_page_writes_its_own_key_in_its_own_table_and_back() {
    let off = config_edit::apply("", &Pick::NotifyFocusMute(false).changes()).unwrap();
    assert!(off.contains("[notifications]") && off.contains("focus_mute = false"), "{off}");
    assert!(!Config::parse(&off).unwrap().notifications.focus_mute);
    let back = config_edit::apply(&off, &Pick::NotifyFocusMute(true).changes()).unwrap();
    let back = Config::parse(&back).unwrap();
    assert!(back.notifications.focus_mute && back.notifications.limit_reset && back.notifications.banner_buttons);
}
