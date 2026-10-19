//! The three cuts (the top bar's Checkpoints popover, the rigs, tmux as tabs) leave no door behind them in the window: no menu line, chip,
//! palette command or group of the search is a way into what was cut, and what the owner kept (the Thread's end-of-turn `Undo All`, the
//! Settings page that says how much a Thread may keep) is still there.

use crate::palette::goto::Kind;
use crate::palette::{Command, Setup};
use crate::workspace::bar_menu::{MoreFacts, more_lines};
use crate::workspace::sidebar::tab_menu_items;

/// The words of every in-window menu, the palette and the groups of the search that a person can read as a door: where each is, what it
/// says (labels, the names a script knows them by) and the words that find it (the keywords of a command, which are a person's own
/// words for a thing: `checkpoint` finds `Commit`, as `worktree` finds a Worktree).
fn doors() -> Vec<(String, String, String)> {
    let mut said: Vec<(String, String, String)> = Vec::new();
    // The bar's menu, with and without each of its optional lines.
    for remote in [false, true] {
        for computers in [false, true] {
            for region_key in [None, Some("\u{2303}\u{2325}P".to_string())] {
                let facts = MoreFacts { remote, schedules: "2 automations".to_string(), region_key, computers };
                for line in more_lines(&facts) {
                    said.push(("the bar's menu".to_string(), format!("{} {} {}", line.label, line.key, line.detail.unwrap_or_default()), String::new()));
                }
            }
        }
    }
    // The menu of a tab, in each of its shapes.
    for (pinned, kept, in_project, vertical) in (0..16).map(|bits| (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0)) {
        for (label, key, _) in tab_menu_items(pinned, kept, in_project, vertical) {
            said.push(("the menu of a tab".to_string(), format!("{label} {key}"), String::new()));
        }
    }
    // The palette: every command, with the words it is found by, and the three setup rows.
    for command in Command::ALL {
        said.push(("a command of the palette".to_string(), command.title().to_string(), command.keywords().to_string()));
    }
    for setup in Setup::ALL {
        said.push(("a setup row of the palette".to_string(), format!("{} {}", setup.title(), setup.detail()), String::new()));
    }
    // The groups of the search.
    for kind in [Kind::Agent, Kind::Command, Kind::Computer, Kind::Setup, Kind::Tab, Kind::Project, Kind::Session, Kind::File, Kind::History] {
        said.push(("a group of the search".to_string(), format!("{} {}", kind.heading(), kind.slug()), String::new()));
    }
    said
}

#[test]
fn no_menu_command_or_group_of_the_search_is_a_door_to_the_checkpoints_popover_or_says_rig() {
    let said = doors();
    assert!(said.len() > 100, "the tables were read: {}", said.len());
    for (place, words, found_by) in &said {
        let lower = words.to_lowercase();
        assert!(!lower.contains("checkpoint"), "{place} still has a way into the cut Checkpoints popover: {words:?} (the Thread's `Undo All` is the one way back)");
        let rig = |text: &str| text.to_lowercase().split(|ch: char| !ch.is_alphanumeric()).any(|word| word == "rig" || word == "rigs");
        assert!(!rig(words) && !rig(found_by), "{place} still says rig, which the vocabulary has lost since `cut_rigs`: {words:?} {found_by:?}");
    }
    // The group of the search that holds the rows of the setup is called what it is.
    assert_eq!(Kind::Setup.heading(), "Setup");
    assert!(Kind::Setup.heading() != "Setup and rigs");
}

#[test]
fn nothing_the_window_draws_is_named_for_the_cut_popover_its_chip_or_a_rig() {
    // A control is known to a script by its name: the names of the cut doors are in no file of the window any more, and the name of the
    // one way back that stays (`Undo All` on the card of a turn) still is.
    let cut = ["bar-checkpoints", "chat-footer-checkpoints", "checkpoints-close", "checkpoints-popover", "palette-rig", "bar-rig", "rig-start", "rig-stop"];
    let mut kept_way_back = false;
    for (file, source) in crate::words_test::ui_sources() {
        let source = crate::words_test::without_test_items(&source);
        for name in cut {
            assert!(!source.contains(&format!("\"{name}")), "{file} still names `{name}`, a door that was cut");
        }
        kept_way_back |= source.contains("\"turn-revert-");
    }
    assert!(kept_way_back, "the Thread's end-of-turn `Undo All` (`turn-revert-N`) is the one way back, and it is no longer drawn");
}
