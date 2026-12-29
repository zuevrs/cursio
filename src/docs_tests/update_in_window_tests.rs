//! What a person is told of the update from the window on Windows (build238, item 5) is what the card says and what the program does. The words of the card are in
//! `src/workspace/update_window.rs`, a window module, so its text is read, as the other tests of these pages read a source: they run headless too. The places that tell of
//! the update are section 7 and section 6 of `docs/INSTALL.md`, the `Read me first.txt` of the zip, the page `README.md` and the row `Download updates` of the About page.
//! They say the card's own words for its buttons and its states, that only `Install updates automatically` restarts it by itself, that the panes keep running, that the launcher and the small program are not
//! replaced from the window and what to do when a release says so, and where the steps by hand are left; and none of them speaks in the words of the machinery.

use super::{root, section};
use crate::win_install::{CURRENT, LAUNCHER, STUB};

fn read(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative)).unwrap_or_else(|error| panic!("{relative}: {error}"))
}

/// A text with its line ends taken for spaces: where a line breaks is not what is held.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The words that a source file says on a line of code, between quotes (a comment says none): what a person can read in the window.
fn strings_of(source: &str) -> Vec<&str> {
    source.lines().filter(|line| !line.trim_start().starts_with("//")).flat_map(|line| line.split('"').skip(1).step_by(2)).collect()
}

#[test]
fn the_texts_say_the_update_from_the_window_in_the_words_of_its_card_and_hold_to_what_the_program_does() {
    // The words of the card: its buttons, its state when the file is whole, and what it says is not replaced. A word that the card changes fails here and says which texts to mend.
    let card = read("src/workspace/update_window.rs");
    let said_by_the_card = strings_of(&card);
    for word in ["Update", "Restart to update", "Update and end the panes", "Not now", "Downloaded and checked. ", "Downloading", "Checking the new build"] {
        assert!(said_by_the_card.iter().any(|said| said.starts_with(word)), "the card of the update from the window does not say `{word}` any more: mend the texts that name it");
    }
    assert!(card.contains("When a release says so, run the setup again."), "the card does not say what to do when a release changes the launcher or the small program");

    // Section 7 of the install page: the part for Windows, before the steps by hand.
    let install = read("docs/INSTALL.md");
    let update = section(&install, "7. Update");
    let (before, by_hand) = update.split_once("\n### By hand\n").expect("section 7 has no part `By hand`");
    let windows = flat(before.split_once("**On Windows** the card does the steps").expect("section 7 has no part for the card of Windows before `By hand`").1);
    let read_me = flat(&read("release/windows/Read me first.txt"));
    for (name, text) in [("section 7 of docs/INSTALL.md", &windows), ("the read-me of the zip", &read_me)] {
        // Mended to the new fact (`install_updates` is on unless the file says `false`, so these pages no longer say that nothing restarts by itself unless you turn it on): they say that only that switch restarts it.
        for said in ["Restart to update", "Downloaded and checked", "restarts by itself only through", "keep running", "for a way back", "run the setup again", LAUNCHER, STUB] {
            assert!(text.contains(said), "{name} does not say `{said}` of the update from the window");
        }
    }
    // What only the install page says: the buttons that ask about the panes, the language of the server, what `current` is, and that three versions stay.
    let current = format!("`{CURRENT}`");
    for said in ["Update and end the panes", "Not now", "cursio --wire", current.as_str(), "Quit and end all panes", "three stay"] {
        assert!(windows.contains(said), "section 7 of docs/INSTALL.md does not say `{said}` of the update from the window");
    }
    assert!(crate::help().contains("--wire"), "`cursio --wire` is not in the help of the program, and section 7 says that the new build is asked it");
    assert_eq!(crate::remote_update::KEPT, 3, "section 7 says that three versions stay, and the program keeps another number");
    // The steps by hand are what is left: said so where they begin, in the part of section 7 that holds them, and in the read-me.
    let by_hand = flat(by_hand);
    assert!(by_hand.contains("also what is left when the download of the card is refused") && by_hand.contains("the fallback for the card"), "the part `By hand` does not say that it is what is left");
    assert!(read_me.contains("By hand, when the card does not come") && read_me.contains("download was refused"), "the read-me does not say that the steps by hand are for a card that does not come");
    // Section 6 and the pages that said that Windows downloads nothing or that Cursio never replaces itself say what the card does now.
    let leaves = flat(section(&install, "6. What leaves your Mac"));
    assert!(leaves.contains("On Windows it is the same with the zip of the release") && leaves.contains("cursio-<version>-windows-x64.zip.sha256"), "section 6 does not say what Windows asks for");
    // Mended to the new place (A881): what the card does on Windows is said in `docs/WINDOWS.md` (the README's old `## On Windows`, moved word for word), and
    // the README, which keeps one sentence about Windows, must still not say that Windows downloads nothing.
    let windows_page = flat(&read("docs/WINDOWS.md"));
    let readme = flat(&read("README.md"));
    assert!(
        windows_page.contains("**Restart to update**") && !windows_page.contains("it downloads nothing on Windows") && !readme.contains("it downloads nothing on Windows"),
        "a page says that Windows downloads nothing, or `docs/WINDOWS.md` does not say what the card does"
    );
    assert!(!read("core/src/config/windows_template.txt").contains("leave key download_updates"), "the settings file of Windows leaves out the key of the download, which runs there now");
    // The first half of this pin held the words of the row for Windows, `and Cursio never restarts by itself`. The row says that Cursio restarts by itself only through the switch (on until the person turns it off) since the
    // switch is on from the start, and a pin of the words of a row is deleted when a change breaks it, so it is gone and the half that still holds stays.
    let about = read("src/settings_ui/about_page.rs");
    assert!(about.contains("Cursio never installs or replaces itself"), "the words of the row `Download updates` of the About page for a build that cannot install itself are gone");

    // His words, not the machinery's: no `Chat` or `Workspace` in what is said of it.
    let mut texts = vec![("section 7 of docs/INSTALL.md", windows.clone()), ("the read-me of the zip", read_me)];
    texts.extend(said_by_the_card.iter().map(|said| ("the card", said.to_string())));
    for (name, text) in &texts {
        for word in ["Chat", "Workspace"] {
            assert!(!text.contains(word), "{name} says `{word}`, which is not his word: Thread, Tab and Pane");
        }
    }
}
