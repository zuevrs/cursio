//! One setting, one place, without a window: what the rows that the file alone had write when they are used, read back from a file on
//! disk. (The rule itself, the pointers and the search are the window tests of `window_tests/one_place.rs`.)

use super::*;
use crate::config::ClipboardOsc52;
use crate::config_edit::{Change, Setting, save_in};

/// A file of someone's own: its comments, and the keys it has besides, must be what they were after any change of ours.
const OWN: &str = "# my own settings\ntheme = \"dark\"  # I like it so\n\n[font]\nsize = 14 # points\n\n[terminal]\n# history\nscrollback = 5000\n";

fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-one-place-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The file's text read as TOML, with one key taken out of it: what is left is what the change must not have touched.
fn without(text: &str, table: &str, key: &str) -> toml::Table {
    let mut all: toml::Table = text.parse().expect("the file is TOML");
    let from = if table.is_empty() { Some(&mut all) } else { all.get_mut(table).and_then(|inside| inside.as_table_mut()) };
    if let Some(from) = from {
        from.remove(key);
    }
    // A table that had only this key is no table: a file that never had it and a file that has it taken out are the same.
    if !table.is_empty() && all.get(table).and_then(|inside| inside.as_table()).is_some_and(|inside| inside.is_empty()) {
        all.remove(table);
    }
    all
}

/// What a key says in a file, as TOML.
fn said(text: &str, table: &str, key: &str) -> Option<toml::Value> {
    let all: toml::Table = text.parse().expect("the file is TOML");
    if table.is_empty() { all.get(key).cloned() } else { all.get(table)?.get(key).cloned() }
}

/// A switch of the settings that stood in the file alone, or on the wrong page, and now has its one row.
struct Switch {
    /// The table of the file its key is in (none for a key at the top), and the key.
    table: &'static str,
    key: &'static str,
    /// What the switch picks when it is turned on or off.
    pick: fn(bool) -> Pick,
    /// What the file says when it is on and when it is off.
    on: toml::Value,
    off: toml::Value,
    /// Whether a config that was read back says it is on.
    is_on: fn(&Config) -> bool,
}

/// A switch that is a boolean of the terminal table.
fn boolean(key: &'static str, pick: fn(bool) -> Pick, is_on: fn(&Config) -> bool) -> Switch {
    Switch { table: "terminal", key, pick, on: toml::Value::Boolean(true), off: toml::Value::Boolean(false), is_on }
}

fn the_switches() -> Vec<Switch> {
    vec![
        boolean("shell_integration", Pick::ShellIntegration, |config| config.terminal.shell_integration),
        boolean("command_blocks", Pick::CommandBlocks, |config| config.terminal.command_blocks),
        boolean("recent_paths", Pick::RecentPaths, |config| config.terminal.recent_paths),
        boolean("pane_tape", Pick::PaneTape, |config| config.terminal.pane_tape),
        boolean("resize_anchors_bottom", Pick::ResizeAnchorsBottom, |config| config.terminal.resize_anchors_bottom),
        boolean("resize_slides_rows", Pick::ResizeSlidesRows, |config| config.terminal.resize_slides_rows),
        boolean("transient_prompts", Pick::TransientPrompts, |config| config.terminal.transient_prompts),
        boolean("notify_commands", Pick::NotifyCommands, |config| config.terminal.notify_commands),
        boolean("cursor_fade", Pick::CursorFade, |config| config.terminal.cursor_fade),
        boolean("cursor_trail", Pick::CursorTrail, |config| config.terminal.cursor_trail),
        boolean("cursor_glow", Pick::CursorGlow, |config| config.terminal.cursor_glow),
        boolean("smooth_scroll", Pick::SmoothScroll, |config| config.terminal.smooth_scroll),
        boolean("overscroll", Pick::Overscroll, |config| config.terminal.overscroll),
        boolean("remote_echo", Pick::RemoteEcho, |config| config.terminal.remote_echo),
        boolean("match_program_background", Pick::MatchProgramBackground, |config| config.terminal.match_program_background),
        boolean("match_program_head", Pick::MatchProgramHead, |config| config.terminal.match_program_head),
        boolean("selection_round", Pick::SelectionRound, |config| config.terminal.selection_round),
        boolean("display_p3", Pick::DisplayP3, |config| config.terminal.display_p3),
        boolean("smooth_resize", Pick::SmoothResize, |config| config.terminal.smooth_resize),
        boolean("alt_click_moves_cursor", Pick::AltClickMovesCursor, |config| config.terminal.alt_click_moves_cursor),
        boolean("extended_palette_dark", Pick::ExtendedPaletteDark, |config| config.terminal.extended_palette_for(true)),
        boolean("extended_palette_light", Pick::ExtendedPaletteLight, |config| config.terminal.extended_palette_for(false)),
        boolean("selection_reverse", Pick::SelectionReverse, |config| config.terminal.selection_reverse),
        Switch {
            table: "terminal",
            key: "padding_colour",
            pick: |on| Pick::PaddingColour(if on { config::PaddingColour::Extend } else { config::PaddingColour::Background }),
            on: toml::Value::String("extend".into()),
            off: toml::Value::String("background".into()),
            is_on: |config| config.terminal.padding_colour == config::PaddingColour::Extend,
        },
        Switch {
            table: "font",
            key: "force_styles",
            pick: Pick::FontForceStyles,
            on: toml::Value::Boolean(true),
            off: toml::Value::Boolean(false),
            is_on: |config| config.font.force_styles,
        },
        Switch {
            table: "",
            key: "clipboard_osc52",
            pick: |on| Pick::ClipboardOsc52(if on { ClipboardOsc52::Write } else { ClipboardOsc52::Off }),
            on: toml::Value::String("write".into()),
            off: toml::Value::String("off".into()),
            is_on: |config| config.clipboard_osc52 == ClipboardOsc52::Write,
        },
    ]
}

#[test]
fn each_switch_that_the_file_alone_had_writes_its_key_and_only_its_key_and_is_read_back_off_and_on() {
    for switch in the_switches() {
        let Switch { table, key, pick, ref on, ref off, is_on } = switch;
        for start in [Some(OWN), Some(config::TEMPLATE), None] {
            let dir = folder("switch");
            let path = dir.join("cursio").join("config.toml");
            if let Some(text) = start {
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(&path, text).unwrap();
            }
            // With no file there is the template, with the change in it.
            let before = start.unwrap_or(config::TEMPLATE);
            let was_on = is_on(&Config::parse(before).unwrap());
            // First the other way from where the file has it, and then back.
            for now_on in [!was_on, was_on] {
                save_in(&path, &pick(now_on).changes()).unwrap();
                let text = std::fs::read_to_string(&path).unwrap();
                let config = Config::parse(&text).unwrap();
                let what = format!("{key} {} in {start:?}: {text}", if now_on { "on" } else { "off" });
                assert_eq!(said(&text, table, key).as_ref(), Some(if now_on { on } else { off }), "the file says it, as TOML: {what}");
                assert_eq!(is_on(&config), now_on, "and it is read back as a config: {what}");
                assert_eq!(without(&text, table, key), without(before, table, key), "nothing else of the file changed: {what}");
                let lines = text.lines().filter(|line| line.trim_start().starts_with(&format!("{key} = "))).count();
                assert_eq!(lines, 1, "the key is in the file once: {what}");
            }
            // What someone wrote of their own is still there.
            if start == Some(OWN) {
                let text = std::fs::read_to_string(&path).unwrap();
                assert!(text.contains("# my own settings") && text.contains("# I like it so") && text.contains("# history"), "{text}");
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

#[test]
fn the_switch_for_what_programs_may_do_with_the_clipboard_writes_write_when_on_and_off_when_not() {
    assert_eq!(
        Pick::ClipboardOsc52(ClipboardOsc52::Write).changes(),
        [Change::Set { table: "", key: "clipboard_osc52", value: Setting::Text("write".into()) }]
    );
    assert_eq!(
        Pick::ClipboardOsc52(ClipboardOsc52::Off).changes(),
        [Change::Set { table: "", key: "clipboard_osc52", value: Setting::Text("off".into()) }]
    );
    // A file that says nothing has programs let write, which is what the switch shows on a fresh install.
    assert_eq!(Config::parse("").unwrap().clipboard_osc52, ClipboardOsc52::Write);
}

#[test]
fn the_switches_for_the_shell_and_what_the_pane_makes_of_it_are_keys_of_the_terminal_table() {
    for (pick, key) in [
        (Pick::ShellIntegration(true), "shell_integration"),
        (Pick::CommandBlocks(true), "command_blocks"),
        (Pick::TransientPrompts(true), "transient_prompts"),
        (Pick::NotifyCommands(true), "notify_commands"),
    ] {
        assert_eq!(pick.changes(), [Change::Set { table: "terminal", key, value: Setting::Bool(true) }]);
    }
}
