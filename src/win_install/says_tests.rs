//! What a staged build says of itself (build238, item 3): `--wire` prints the number of the language the program speaks, a program that is asked for it is believed only when
//! it says a number, and the number is compared with the one that is spoken now. The program that is asked is a stand-in of the test's own: a `.cmd` file on Windows, a
//! script on a Mac.

use super::says::{Language, compare, version_of, wire_of};
use std::path::{Path, PathBuf};

/// A program that answers `--wire` with `wire` and `--version` with a banner line and then `version`, and ends with 3 for any other word.
#[cfg(windows)]
fn stand_in(dir: &Path, name: &str, wire: &str, version: &str) -> PathBuf {
    let path = dir.join(format!("{name}.cmd"));
    let text = format!("@echo off\r\nif \"%1\"==\"--wire\" (echo {wire}& exit /b 0)\r\nif \"%1\"==\"--version\" (echo banner& echo {version}& exit /b 0)\r\nexit /b 3\r\n");
    std::fs::write(&path, text).unwrap();
    path
}

#[cfg(unix)]
fn stand_in(dir: &Path, name: &str, wire: &str, version: &str) -> PathBuf {
    let text = format!("#!/bin/sh\ncase \"$1\" in --wire) echo {wire};; --version) echo banner; echo {version};; *) exit 3;; esac\n");
    crate::testkit::stage::executable(&dir.join(name), text)
}

/// A program that ends with an error whatever it is asked.
#[cfg(windows)]
fn failing(dir: &Path) -> PathBuf {
    let path = dir.join("failing.cmd");
    std::fs::write(&path, "@exit /b 1\r\n").unwrap();
    path
}

#[cfg(unix)]
fn failing(dir: &Path) -> PathBuf {
    crate::testkit::stage::executable(&dir.join("failing"), "#!/bin/sh\nexit 1\n")
}

#[test]
fn a_staged_build_says_its_wire_and_its_version_when_asked_and_the_wire_is_compared_with_the_one_spoken_now() {
    // The flag is the program's own: `--wire` prints the number of `wire::VERSION` and nothing else, and `--build` is what it was, the commit alone (a script reads it whole).
    assert_eq!(crate::build_stamp::wire_line(), crate::wire::VERSION.to_string());
    let main = crate::testkit::tree::read("src/main.rs");
    assert!(main.contains("Some(\"--wire\") => println!(\"{}\", version_info::wire_line())"), "main.rs does not answer --wire with the line of version_info");
    assert!(main.contains("Some(\"--build\") => println!(\"{}\", version_info::build_line())"), "--build stays the commit and nothing else");

    // What a program says is its last line, and the version is read without the name.
    let dir = crate::testkit::scratch::fresh("win-install-says");
    let program = stand_in(&dir, "new-build", "7", "cursio 9.9.9");
    assert_eq!(wire_of(&program), Ok(7), "the number that the program printed for --wire");
    assert_eq!(version_of(&program), Ok("9.9.9".to_string()), "the last line of --version, without the name");

    // A program that says a word for a number, one that ends with an error and one that is not there are each told in words, and none is taken for a build.
    let seven = stand_in(&dir, "word", "seven", "cursio 9.9.9");
    assert!(wire_of(&seven).unwrap_err().contains("no number"), "{:?}", wire_of(&seven));
    assert!(wire_of(&failing(&dir)).unwrap_err().contains("ended with an error"), "{:?}", wire_of(&failing(&dir)));
    assert!(wire_of(&dir.join("not-there")).unwrap_err().contains("new build"), "{:?}", wire_of(&dir.join("not-there")));

    // The same number keeps the panes; another asks first.
    assert_eq!(compare(crate::wire::VERSION, crate::wire::VERSION), Language::Same);
    assert_eq!(compare(crate::wire::VERSION + 1, crate::wire::VERSION), Language::Another { theirs: crate::wire::VERSION + 1 });
}
