//! The picks of the selection's colours (`terminal.selection_bg`, `terminal.selection_fg`, build108 t3) as the file takes them: a colour is written as
//! `"#rrggbb"` in the terminal table, taking it out gives the key back to the look, and nothing else of a person's own file moves.

use super::*;
use crate::config::ColourSetting;
use crate::config_edit::{Change, Setting, save_in};

const OWN: &str = "# my own settings\ntheme = \"dark\"  # I like it so\n\n[terminal]\n# history\nscrollback = 5000\n";

#[test]
fn a_colour_is_written_as_hex_in_the_terminal_table_and_none_takes_the_key_out() {
    let blue = ColourSetting([0x26, 0x4f, 0x78]);
    assert_eq!(Pick::SelectionBg(Some(blue)).changes(), [Change::Set { table: "terminal", key: "selection_bg", value: Setting::Text("#264f78".into()) }]);
    assert_eq!(Pick::SelectionFg(Some(ColourSetting([255, 255, 255]))).changes(), [Change::Set { table: "terminal", key: "selection_fg", value: Setting::Text("#ffffff".into()) }]);
    assert_eq!(Pick::SelectionBg(None).changes(), [Change::Unset { table: "terminal", key: "selection_bg" }]);
    assert_eq!(Pick::SelectionFg(None).changes(), [Change::Unset { table: "terminal", key: "selection_fg" }]);
}

#[test]
fn the_colours_go_into_a_file_of_someones_own_and_come_out_of_it_again_and_it_is_read_back() {
    for start in [Some(OWN), Some(config::TEMPLATE), None] {
        let dir = std::env::temp_dir().join(format!("cursio-selection-picks-{}-{}", std::process::id(), start.map_or(0, str::len)));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("cursio").join("config.toml");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        if let Some(text) = start {
            std::fs::write(&path, text).unwrap();
        }
        let blue = ColourSetting([0x26, 0x4f, 0x78]);
        save_in(&path, &Pick::SelectionBg(Some(blue)).changes()).unwrap();
        save_in(&path, &Pick::SelectionFg(Some(ColourSetting([255, 255, 255]))).changes()).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!((config.terminal.selection_bg, config.terminal.selection_fg), (Some(blue), Some(ColourSetting([255, 255, 255]))), "{start:?}: {text}");
        assert_eq!(text.lines().filter(|line| line.trim_start().starts_with("selection_bg = ")).count(), 1, "the key is in the file once: {text}");
        if start == Some(OWN) {
            assert!(text.contains("# my own settings") && text.contains("# I like it so") && text.contains("# history"), "what someone wrote is still there: {text}");
        }
        save_in(&path, &Pick::SelectionBg(None).changes()).unwrap();
        save_in(&path, &Pick::SelectionFg(None).changes()).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!((config.terminal.selection_bg, config.terminal.selection_fg), (None, None), "{start:?}: {text}");
        assert!(!text.lines().any(|line| line.trim_start().starts_with("selection_bg =") || line.trim_start().starts_with("selection_fg =")), "{text}");
        // What the file said before is what it says now, for every other key.
        assert_eq!(config.terminal.scrollback, Config::parse(start.unwrap_or(config::TEMPLATE)).unwrap().terminal.scrollback);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
