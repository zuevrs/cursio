//! The words that stop an update of Windows, in the language of the window: a zip that is refused, the `tar` that could not open it, the new build that did not answer, the small program that is
//! gone. The card puts them after `The update stopped:`, and the words of the Mac's own update (`mac_install`) had Russian rows while these were shown in English in a Russian window.

use super::beside::{check, start};
use super::says::{Said, version_of, wire_of};
use super::unzip::{check_names, could_not_read, only_what_was_named};
use super::{EXE, Install};
use crate::i18n::{Lang, forced::speak};
use crate::testkit::scratch::fresh;
use crate::testkit::stage_windows::program;
use std::path::Path;

/// Whether the words have a letter of the Russian alphabet in them.
fn in_russian(words: &str) -> bool {
    words.chars().any(|letter| matches!(letter, '\u{410}'..='\u{44f}' | '\u{401}' | '\u{451}'))
}

/// What each of the sentences says, in the order that the part is written, as the window shows it after `The update stopped:`.
fn refusals(world: &Path) -> Vec<(&'static str, String)> {
    let many: Vec<String> = (0..300).map(|number| format!("9.9.9/file{number}")).collect();
    let root = world.join("opened");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("stranger"), b"not named").unwrap();
    vec![
        ("the zip holds nothing", check_names("9.9.9", &[]).unwrap_err()),
        ("too many names", check_names("9.9.9", &many).unwrap_err()),
        ("a path that is not plain", check_names("9.9.9", &["9.9.9/\u{e9}.txt".to_string()]).unwrap_err()),
        ("a path that leaves its folder", check_names("9.9.9", &["9.9.9/../x".to_string()]).unwrap_err()),
        ("a name outside the folder of the build", check_names("9.9.9", &["other/cursio.exe".to_string()]).unwrap_err()),
        ("no program in the zip", check_names("9.9.9", &["9.9.9/LICENSE".to_string()]).unwrap_err()),
        ("a file that the list did not name", only_what_was_named(&root, &["9.9.9/cursio.exe".to_string()]).unwrap_err()),
        ("tar said a line", could_not_read(b"tar.exe: Truncated input file\n")),
        ("tar said nothing", could_not_read(b"")),
    ]
}

#[test]
fn the_sentences_about_a_zip_that_is_refused_are_said_in_russian_in_a_window_that_speaks_it_and_in_english_as_they_were() {
    let world = fresh("win-install-words-zip");
    let english = refusals(&world);
    for (what, words) in &english {
        assert!(!in_russian(words), "{what}: {words}");
        assert!(words.starts_with("the zip") || words.starts_with("tar could not read the zip"), "{what}: {words}");
    }
    let _speaking = speak(Lang::Ru);
    for (what, words) in refusals(&world) {
        assert!(in_russian(&words), "{what} is shown in English in a Russian window: {words}");
    }
}

#[test]
fn the_sentences_about_the_new_build_and_the_small_program_are_said_in_russian_in_a_window_that_speaks_it() {
    let world = fresh("win-install-words-build");
    let root = world.join("Programs").join("Cursio");
    let install = Install::at(&root);
    let ours = crate::wire::VERSION;
    let words = |install: &Install| -> Vec<(&'static str, String)> {
        // A build that is not in its folder, one that says it is another, and a small program that is not beside the builds.
        let missing = check(install, "9.9.8", ours, |_| Ok(Said { version: "9.9.8".to_string(), wire: ours })).unwrap_err();
        // A check that fails takes the folder of the build away, so each round makes it again.
        std::fs::create_dir_all(install.root().join("9.9.9")).unwrap();
        std::fs::write(install.root().join("9.9.9").join(EXE), b"a program").unwrap();
        let liar = check(install, "9.9.9", ours, |_| Ok(Said { version: "9.9.7".to_string(), wire: ours })).unwrap_err();
        vec![("not in its folder", missing), ("says it is another", liar), ("no small program", start(install).unwrap_err())]
    };
    for (what, said) in words(&install) {
        assert!(!in_russian(&said), "{what}: {said}");
    }
    let _speaking = speak(Lang::Ru);
    for (what, said) in words(&install) {
        assert!(in_russian(&said), "{what} is shown in English in a Russian window: {said}");
        assert!(said.contains("9.9") || said.contains("cursio-launch.exe"), "{what} lost what it names: {said}");
    }
}

#[test]
fn what_the_new_build_does_when_it_is_asked_who_it_is_is_said_in_russian_in_a_window_that_speaks_it() {
    let world = fresh("win-install-words-says");
    let ends = program(&world, "ends", "#!/bin/sh\nexit 1\n", "exit /b 1");
    let silent = program(&world, "silent", "#!/bin/sh\nexit 0\n", "exit /b 0");
    let word = program(&world, "word", "#!/bin/sh\necho seven\n", "echo seven");
    let none = world.join("not-there");
    let asked = || -> Vec<(&'static str, String)> {
        vec![
            ("ended with an error", version_of(&ends).unwrap_err()),
            ("said nothing", version_of(&silent).unwrap_err()),
            ("said a word for a number", wire_of(&word).unwrap_err()),
            ("was not found", version_of(&none).unwrap_err()),
        ]
    };
    for (what, said) in asked() {
        assert!(!in_russian(&said) && said.starts_with("the new build"), "{what}: {said}");
    }
    let _speaking = speak(Lang::Ru);
    for (what, said) in asked() {
        assert!(in_russian(&said), "{what} is shown in English in a Russian window: {said}");
        assert!(!said.contains("the new build"), "{what} has the noun of the English sentence in a Russian window: {said}");
    }
}

/// The sentence about a zip that opened to nothing, which needs the `tar` of the system.
#[cfg(any(windows, target_os = "macos"))]
#[test]
fn a_zip_that_opens_to_a_program_with_nothing_in_it_is_said_in_russian_in_a_window_that_speaks_it() {
    use super::zip_tests::{release, write_zip};
    let world = fresh("win-install-words-empty");
    let install = Install::at(world.join("Programs").join("Cursio"));
    let zip = write_zip(&world, "empty.zip", &release("9.9.9", b""));
    let english = install.stage_zip("9.9.9", &zip).unwrap_err().to_string();
    assert!(english.starts_with("the zip did not open to a 9.9.9/cursio.exe"), "{english}");
    let _speaking = speak(Lang::Ru);
    let russian = install.stage_zip("9.9.9", &zip).unwrap_err().to_string();
    assert!(in_russian(&russian) && russian.contains("9.9.9/cursio.exe"), "{russian}");
}
