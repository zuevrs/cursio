//! The ladder of `Set update automation...` (his b4163, `update_levels.rs`): where the three switches of Settings, About stand on it, what a pick of a step writes, and that what is written is read back as the step that was
//! picked. No window: the text of a file and the settings it makes. A PC is a test that says so (`as_a_pc`): the tests of a window are a Mac's.

use super::update_levels::{Level, can_install, values};
use super::*;
use crate::config_edit::apply;
use crate::keymap::windows::as_a_pc;

fn parsed(text: &str) -> Config {
    Config::parse(text).expect("a config")
}

#[test]
fn a_mac_has_three_steps_and_a_pc_has_a_fourth() {
    assert!(!can_install(), "the tests of a window are a Mac's");
    assert_eq!(Level::all(false), [Level::Off, Level::Look, Level::Download]);
    as_a_pc(|| {
        assert!(can_install());
        assert_eq!(Level::all(true), [Level::Off, Level::Look, Level::Download, Level::Install]);
    });
}

#[test]
fn the_settings_stand_on_the_step_that_their_switches_make() {
    // The file, and the step it stands on for a Mac and for a PC. Mended to the new fact (`install_updates` is on unless the file says `false`): a file that says nothing stands on the install step
    // where the build can install itself, and a Mac that cannot has no such step.
    for (file, mac, pc) in [
        ("", Level::Download, Level::Install),
        ("check_updates = false\n", Level::Off, Level::Off),
        // The download and the install are the look's own: with the look off nothing else counts.
        ("check_updates = false\ndownload_updates = false\ninstall_updates = true\n", Level::Off, Level::Off),
        ("download_updates = false\n", Level::Look, Level::Look),
        ("download_updates = false\ninstall_updates = true\n", Level::Look, Level::Look),
        // A Mac has no row for the install, so its key is no step there.
        ("install_updates = true\n", Level::Download, Level::Install),
        ("install_updates = false\n", Level::Download, Level::Download),
    ] {
        let config = parsed(file);
        assert_eq!(Level::of(&config, false), mac, "{file:?} on a Mac");
        assert_eq!(Level::of(&config, true), pc, "{file:?} on a PC");
    }
}

#[test]
fn a_pick_is_read_back_as_the_step_that_was_picked_from_any_file() {
    for can in [false, true] {
        for start in ["", "check_updates = false\n", "download_updates = false\n", "install_updates = true\n", "check_updates = false\ndownload_updates = false\ninstall_updates = true\n"] {
            for level in Level::all(can) {
                let text = apply(start, &level.pick(can).changes()).expect("the file takes it");
                assert_eq!(Level::of(&parsed(&text), can), level, "{level:?} from {start:?} (a PC: {can})");
            }
        }
    }
}

#[test]
fn off_keeps_the_words_for_the_download_and_the_install_and_the_other_steps_say_all_they_stand_for() {
    // With the look off the page keeps the file's words for the download and the install, and so does the pick.
    let off = parsed(&apply("download_updates = false\ninstall_updates = true\n", &Level::Off.pick(true).changes()).unwrap());
    assert!(!off.check_updates());
    assert!(!off.download_updates() && off.install_updates, "the words of the look's own switches are kept while it is off");
    // `Look` turns the download and the install off: it is the look alone.
    let look = parsed(&apply("install_updates = true\n", &Level::Look.pick(true).changes()).unwrap());
    assert!(look.check_updates() && !look.download_updates() && !look.install_updates);
    // `Download` has the install off, and `Install` has all three on.
    let download = parsed(&apply("check_updates = false\ninstall_updates = true\n", &Level::Download.pick(true).changes()).unwrap());
    assert!(download.check_updates() && download.download_updates() && !download.install_updates);
    let install = parsed(&apply("check_updates = false\ndownload_updates = false\n", &Level::Install.pick(true).changes()).unwrap());
    assert!(install.check_updates() && install.download_updates() && install.install_updates);
}

#[test]
fn a_build_that_cannot_install_leaves_the_key_of_the_install_alone() {
    for level in Level::all(false) {
        let text = apply("", &level.pick(false).changes()).unwrap();
        assert!(!text.contains("install_updates"), "{level:?}: {text}");
    }
}

/// The row `Update automatically` of Settings (his b6167) names a step by `Level::label`, and the list under its chip is told one step from another by that word alone.
#[test]
fn every_step_has_a_word_of_its_own_for_the_row_of_settings() {
    let words: Vec<&str> = Level::all(true).into_iter().map(Level::label).collect();
    assert!(words.iter().all(|word| !word.trim().is_empty()), "{words:?}");
    let mut once = words.clone();
    once.sort_unstable();
    once.dedup();
    assert_eq!(once.len(), words.len(), "two steps are called by one word: {words:?}");
}

#[test]
fn the_list_has_one_step_in_use_and_every_step_has_a_pick_of_its_own() {
    for file in ["", "check_updates = false\n", "download_updates = false\n"] {
        let steps = values(&parsed(file));
        assert_eq!(steps.iter().filter(|step| step.on).count(), 1, "one step is in use: {file:?}");
        for (at, one) in steps.iter().enumerate() {
            assert!(!one.label.trim().is_empty());
            for other in &steps[at + 1..] {
                assert_ne!(one.pick, other.pick, "{file:?}: two steps with one pick");
            }
        }
    }
}
