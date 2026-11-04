//! The palette's line that puts the pane in front in its other form (`Switch Claude Code to Terminal`, `build133` t5) says the key of the switch at its right,
//! as the head's button's tip and the line of the `...` menu do: the button can be hidden now (the calm set hides it), and the line and the key are what a person
//! who hid it has left. A person who gave the key another chord sees the other one, and one who took it away sees none.

use super::*;
use crate::config::KeysConfig;
use crate::keymap::live::remember;
use crate::theme::Appearance;

fn own(rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig { rows: rows.iter().map(|(id, chords)| (id.to_string(), chords.iter().map(|chord| chord.to_string()).collect())).collect(), ..KeysConfig::default() }
}

/// The title of the one line that switches Claude Code to the other form, and the keys that the palette draws at its right.
fn the_line(cx: &mut gpui_kit::TestAppContext, chat: bool) -> (String, Option<String>) {
    let (_handle, palette) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| Palette::chat_agents(vec![Entry::switch("Claude Code", chat)], "none".to_string(), Theme::new(Appearance::Dark), window, cx))
        })
        .expect("a window")
    });
    cx.update(|cx| {
        let lines = palette.read(cx).lines();
        let line = lines.first().expect("the one line");
        let keys = match &line.trailing {
            Trailing::Command { keys, .. } => keys.clone(),
            _ => None,
        };
        (line.title.to_string(), keys)
    })
}

#[gpui_kit::test]
fn the_line_that_switches_the_pane_says_the_key_of_the_switch_in_both_directions(cx: &mut gpui_kit::TestAppContext) {
    let _guard = crate::probe::lock_window();
    remember(&KeysConfig::default());
    assert_eq!(the_line(cx, false), ("Switch Claude Code to Terminal".to_string(), Some("\u{2303}\u{2318}T".to_string())));
    assert_eq!(the_line(cx, true), ("Switch Claude Code to Thread".to_string(), Some("\u{2303}\u{2318}T".to_string())));
}

#[gpui_kit::test]
fn a_key_that_a_person_gave_is_the_one_the_line_says_and_a_key_taken_away_leaves_the_line_with_none(cx: &mut gpui_kit::TestAppContext) {
    let _guard = crate::probe::lock_window();
    remember(&own(&[("switch-form", &["cmd-alt-j"])]));
    assert_eq!(the_line(cx, false).1.as_deref(), Some("\u{2325}\u{2318}J"));
    remember(&own(&[("switch-form", &[])]));
    assert_eq!(the_line(cx, false).1, None, "no key, so the palette's line is the one door that is left, and it says nothing at its right");
    remember(&KeysConfig::default());
}
