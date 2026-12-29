//! The update that a window makes of itself, run in a folder of its own (build238, item 4): a build that came in a zip is put beside the one that runs, asked who it is, made current only
//! after that, and started by the small program that stands beside the folders. The zip is made by the test; the answers of the new program are the test's own (a program that can say
//! them is a test of `says`). It opens a zip with the `tar` of the system, so this runs where that reads one: Windows and a Mac.

#![cfg(any(windows, target_os = "macos"))]

use super::beside::{Checked, check, install_around, put_beside, start, start_command, switch};
use super::says::{Language, Said};
use super::zip_tests::{release, write_zip};
use super::{CURRENT, EXE, Install, STUB};
use crate::testkit::scratch::fresh;
use std::path::Path;

fn said(version: &str, wire: u32) -> Result<Said, String> {
    Ok(Said { version: version.to_string(), wire })
}

#[test]
fn a_build_that_came_in_a_zip_is_asked_who_it_is_before_it_is_made_current_and_the_small_program_beside_the_builds_starts_it() {
    let world = fresh("win-install-beside");
    let root = world.join("Programs").join("Cursio");
    let running = root.join("0.1.0-alpha.4").join(EXE);
    std::fs::create_dir_all(running.parent().unwrap()).unwrap();
    std::fs::write(&running, b"running build").unwrap();
    std::fs::write(root.join(CURRENT), "0.1.0-alpha.4\r\n").unwrap();
    std::fs::write(root.join(STUB), b"small program").unwrap();

    // The install is found from the program that runs, and from no other: a program of a build folder (`target\release`), one that is not called `cursio.exe`, and one whose root has no
    // small program have none, and their windows say nothing of updating themselves.
    let install = install_around(&running).expect("a program in <root>\\<build>\\cursio.exe has an install");
    assert_eq!(install.root(), root);
    assert!(install_around(&world.join("target").join("release").join(EXE)).is_none());
    assert!(install_around(&root.join("0.1.0-alpha.4").join("other.exe")).is_none());
    let bare = world.join("Bare").join("0.1.0-alpha.4").join(EXE);
    std::fs::create_dir_all(bare.parent().unwrap()).unwrap();
    std::fs::write(&bare, b"a build with no small program").unwrap();
    assert!(install_around(&bare).is_none());

    // A zip comes in beside the build that runs: its folder is new, nothing is current yet, and the running build, the small program and the root are as they were.
    let zip = write_zip(&world, "cursio-0.1.0-alpha.5-windows-x64.zip", &release("0.1.0-alpha.5", b"new build"));
    put_beside(&install, "0.1.0-alpha.5", &zip).unwrap();
    assert_eq!(std::fs::read(install.exe("0.1.0-alpha.5").unwrap()).unwrap(), b"new build");
    assert_eq!(install.current().as_deref(), Some("0.1.0-alpha.4"), "putting it beside does not make it current");
    assert_eq!(std::fs::read(&running).unwrap(), b"running build");
    assert_eq!(std::fs::read(root.join(STUB)).unwrap(), b"small program", "the small program is not replaced");
    assert!(!root.join("cursio.cmd").exists(), "no launcher is written");
    // The same zip again meets the folder that is there and does not write over it; a zip of the build that runs does not write over that one either.
    put_beside(&install, "0.1.0-alpha.5", &zip).unwrap();
    let over = write_zip(&world, "cursio-0.1.0-alpha.4-windows-x64.zip", &release("0.1.0-alpha.4", b"another program"));
    put_beside(&install, "0.1.0-alpha.4", &over).unwrap();
    assert_eq!(std::fs::read(&running).unwrap(), b"running build", "the folder of a build that runs is never written over");
    // A zip that names another build than the one that was meant is refused, with words.
    assert!(put_beside(&install, "0.1.0-alpha.6", &zip).is_err());

    // Asked who it is: the version that it names must be the one that was meant, and its language is compared with the one that is spoken now.
    let ours = crate::wire::VERSION;
    let (version, same) = ("0.1.0-alpha.5".to_string(), Checked { version: "0.1.0-alpha.5".to_string(), language: Language::Same });
    let mut asked = None;
    let checked = check(&install, &version, ours, |exe: &Path| {
        asked = Some(exe.to_path_buf());
        said(&version, ours)
    });
    assert_eq!(checked, Ok(same.clone()));
    assert_eq!(asked, install.exe(&version), "the program that is asked is the one in the folder of the new build");
    let another = check(&install, &version, ours, |_| said(&version, ours + 1));
    assert_eq!(another, Ok(Checked { language: Language::Another { theirs: ours + 1 }, ..same }), "a build that speaks another language is told as such, before anything is switched");

    // A build that names another version, or cannot say, is no build to start: the words say why and its folder is taken away, so that the next try opens the zip again.
    let liar = write_zip(&world, "cursio-0.1.0-alpha.6-windows-x64.zip", &release("0.1.0-alpha.6", b"liar"));
    put_beside(&install, "0.1.0-alpha.6", &liar).unwrap();
    let wrong = check(&install, "0.1.0-alpha.6", ours, |_| said("0.1.0-alpha.9", ours)).unwrap_err();
    assert!(wrong.contains("0.1.0-alpha.6") && wrong.contains("0.1.0-alpha.9"), "{wrong}");
    assert!(!root.join("0.1.0-alpha.6").exists(), "a build that is not the one that was meant is taken away");
    put_beside(&install, "0.1.0-alpha.6", &liar).unwrap();
    let silent = check(&install, "0.1.0-alpha.6", ours, |_| Err("the new build did not answer in 30 seconds".to_string())).unwrap_err();
    assert!(silent.contains("did not answer"), "{silent}");
    assert!(!root.join("0.1.0-alpha.6").exists(), "so is one that cannot say");
    assert!(check(&install, "0.1.0-alpha.7", ours, |_| said("0.1.0-alpha.7", ours)).unwrap_err().contains("not in its folder"));

    // Made current after the checks: `current` names the new build and `previous` the one that ran, written whole; the folder of the build that runs stays as it is.
    let applied = switch(&install, "0.1.0-alpha.5").unwrap();
    assert!(applied.removed.is_empty() && applied.kept_in_use.is_empty(), "two builds are kept: {applied:?}");
    assert_eq!(install.current().as_deref(), Some("0.1.0-alpha.5"));
    assert_eq!(install.previous().as_deref(), Some("0.1.0-alpha.4"), "the old build stays for a way back");
    assert_eq!(std::fs::read(root.join(CURRENT)).unwrap(), b"0.1.0-alpha.5\r\n");
    assert_eq!(std::fs::read(&running).unwrap(), b"running build");
    assert!(switch(&install, "0.1.0-alpha.8").is_err(), "a build that is not there is not made current");
    assert_eq!(install.current().as_deref(), Some("0.1.0-alpha.5"));

    // The new window is started by the small program beside the folders, with no word, from the folder that holds it; and where it is not there, that is said in words before anything
    // is ended, and the setup is what brings it again.
    let command = start_command(&install);
    assert_eq!(command.get_program(), root.join(STUB).as_os_str());
    assert_eq!(command.get_args().count(), 0);
    assert_eq!(command.get_current_dir(), Some(root.as_path()));
    std::fs::remove_file(root.join(STUB)).unwrap();
    let missing = start(&install).unwrap_err();
    assert!(missing.contains(STUB) && missing.contains("setup"), "{missing}");
}

#[test]
fn a_build_is_not_made_current_while_the_small_program_that_starts_it_is_not_beside_the_builds() {
    let world = fresh("win-install-beside-no-stub");
    let root = world.join("Programs").join("Cursio");
    for version in ["0.1.0-alpha.4", "0.1.0-alpha.5"] {
        std::fs::create_dir_all(root.join(version)).unwrap();
        std::fs::write(root.join(version).join(EXE), version).unwrap();
    }
    std::fs::write(root.join(CURRENT), "0.1.0-alpha.4\r\n").unwrap();
    let install = Install::at(&root);

    // The restart that follows a switch is the small program's start, and with none the card says to run the setup. The pointer decides what every later start is (a double-click, the Start menu, a
    // link), so it is not moved for a restart that cannot be made: a card that says the build did not start and a pointer that already names it leave the person on a build that nothing was said of.
    let said = switch(&install, "0.1.0-alpha.5").unwrap_err();
    assert!(said.contains(STUB) && said.contains("setup"), "{said}");
    assert_eq!(install.current().as_deref(), Some("0.1.0-alpha.4"), "the next start is the build that ran");
    assert_eq!(install.previous(), None, "and no way back was written for a change that did not happen");
    std::fs::write(root.join(STUB), b"small program").unwrap();
    switch(&install, "0.1.0-alpha.5").unwrap();
    assert_eq!(install.current().as_deref(), Some("0.1.0-alpha.5"));
}
