//! What the computer that the window is on is called, where its owner has given it no name: `This Mac` on a Mac, and a PC's own word on Windows. The lists of tabs, the
//! Computers page, the palette and the sentence that says where no agent was found all say it through here, so that they say one thing (`os_words` has the two forms and
//! a test that reads them).

/// As the name of the computer in a list: `This Mac` on a Mac and in a test of the window, `This PC` on Windows.
pub fn in_a_list() -> &'static str {
    tr!(crate::os_words::system_words(tr_const!("This Mac")))
}

/// Inside a sentence: `this Mac` on a Mac and in a test of the window, `this PC` on Windows.
pub fn in_a_sentence() -> &'static str {
    tr!(crate::os_words::system_words(tr_const!("this Mac")))
}

/// The line that says a thing is on a computer (`On devbox`). The word that a list has for this one (`This Mac`, or nothing) is a name with a capital, and no sentence can put it after `On` in every
/// language (`На Этот Mac`): this computer is said as a sentence says it (`On this Mac`, `На этом Mac`), and a computer the person named by its name.
pub fn on(name: &str) -> String {
    let name = name.trim();
    if name.is_empty() || name == in_a_list() {
        return tr!(crate::os_words::system_words(tr_const!("On this Mac"))).to_string();
    }
    tr_f!("On {name}", name = name)
}

mod hardware;

/// What this computer has left to spend, which the hold that keeps the Mac awake reads: the battery, the charge and the heat.
pub mod power;

/// What kind of machine this computer is, which decides the picture that stands for it where the lists name it (`picture`): a laptop, or a computer for a desk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Laptop,
    Desktop,
}

/// The kind that a machine is, from whether the system lists an internal battery for it.
pub(crate) fn kind_from(has_battery: bool) -> Kind {
    if has_battery { Kind::Laptop } else { Kind::Desktop }
}

/// The picture of a kind in the assets.
pub fn picture_of(kind: Kind) -> &'static str {
    match kind {
        Kind::Laptop => crate::assets::LAPTOP,
        Kind::Desktop => crate::assets::DESKTOP,
    }
}

/// What this computer is: read from the system once and kept, since a machine does not turn into the other kind while the window is open.
#[cfg(not(any(test, feature = "offscreen")))]
pub fn kind() -> Kind {
    static KIND: std::sync::OnceLock<Kind> = std::sync::OnceLock::new();
    *KIND.get_or_init(hardware::kind_now)
}

/// What a test or a scripted run says this computer is: a laptop, as a test is a Mac's on every system (`in_a_list`), because a picture that followed the Mac that draws it would differ
/// from one Mac to the next and could not be compared. A script that draws both says `CURSIO_THIS_MAC_KIND=desktop` (or `laptop`), and one that checks the read on the machine it runs on
/// says `real`, which is the system's own answer.
#[cfg(any(test, feature = "offscreen"))]
pub fn kind() -> Kind {
    use std::env::var;
    match var("CURSIO_THIS_MAC_KIND").ok().as_deref() {
        Some("desktop") => Kind::Desktop,
        Some("real") => hardware::kind_now(),
        _ => Kind::Laptop,
    }
}

/// The picture that stands for this computer in a list, a chip and a menu: a laptop's, or the monitor of a computer with no battery.
pub fn picture() -> &'static str {
    picture_of(kind())
}

#[cfg(test)]
mod language_tests;

#[cfg(test)]
mod tests {
    /// A sentence of a page that has the computer in it says it through one word (`in_a_sentence`, or `os_words::system_words("this Mac")` where this module is not built), so
    /// that a PC reads `this PC` where a Mac reads `this Mac`. A `this Mac` typed into a line of these files would be a Mac's on every system.
    #[test]
    fn the_sentences_of_the_pages_that_name_this_computer_say_it_through_the_one_word_and_keep_no_mac_of_their_own() {
        let files = [
            ("src/settings_ui/computers.rs", include_str!("settings_ui/computers.rs")),
            ("src/settings_ui/customize.rs", include_str!("settings_ui/customize.rs")),
            ("src/settings_ui/plugins_page.rs", include_str!("settings_ui/plugins_page.rs")),
            ("core/src/remote.rs", include_str!("../core/src/remote.rs")),
        ];
        for (name, text) in files {
            // What is after the tests of a file is not what a page says.
            let code = text.split("\n#[cfg(test)]").next().unwrap_or(text);
            for (at, line) in code.lines().enumerate() {
                let line = line.trim_start();
                if line.starts_with("//") {
                    continue;
                }
                let said = line.split("//").next().unwrap_or(line).replace("system_words(\"this Mac\")", "");
                assert!(
                    !said.contains("this Mac") && !said.contains("This Mac") && !said.contains("your Mac"),
                    "{name}:{}: a line says the computer in a Mac's words, and a PC reads them too: say it through `this_computer::in_a_sentence`: {line}",
                    at + 1
                );
            }
        }
    }

    /// What stands for this computer follows the hardware: a battery makes a laptop and none a computer for a desk, each with a picture of its own, and a test says laptop whatever Mac it
    /// runs on (a picture that followed the machine that draws it could not be compared from one Mac to the next).
    #[test]
    fn a_battery_makes_a_laptop_and_none_a_desk_computer_each_with_a_picture_of_its_own_and_a_test_is_a_laptops() {
        use super::{Kind, kind_from, picture, picture_of};
        assert_eq!((kind_from(true), kind_from(false)), (Kind::Laptop, Kind::Desktop));
        assert_eq!((picture_of(Kind::Laptop), picture_of(Kind::Desktop)), (crate::assets::LAPTOP, crate::assets::DESKTOP));
        assert_eq!(picture(), crate::assets::LAPTOP, "the window of a test is a laptop's on every Mac");
        assert_eq!(crate::computer_looks::asset_for(None, false), picture(), "this Mac, with no picture chosen, is what it is");
        assert_eq!(crate::computer_looks::asset_for(Some("desktop"), true), crate::assets::DESKTOP, "and a computer over ssh may be given the monitor");
    }

    /// The read of the power sources runs on a Mac and answers one of the two kinds (which one depends on the machine, so only that it answers and does not trip over what it frees).
    #[cfg(target_os = "macos")]
    #[test]
    fn the_read_of_the_power_sources_answers_with_a_kind_and_is_the_same_twice() {
        let first = super::hardware::kind_now();
        assert!(matches!(first, super::Kind::Laptop | super::Kind::Desktop));
        assert_eq!(super::hardware::kind_now(), first, "the machine does not change between two reads");
    }

    #[test]
    fn the_two_ways_to_say_this_computer_are_the_macs_in_a_test_of_the_window_and_say_pc_on_windows() {
        assert_eq!((super::in_a_list(), super::in_a_sentence()), ("This Mac", "this Mac"), "the window of a test is a Mac's on every system");
        assert_eq!(crate::os_words::system_words_as(true, "This Mac"), "This PC");
        assert_eq!(crate::os_words::system_words_as(true, "this Mac"), "this PC");
        // The line of a computer that is reached is made of the same word, so a PC says `Same version as this PC`, and a Mac and a test say it as they did.
        assert_eq!(crate::remote::same_version_line(), "Same version as this Mac");
    }
}