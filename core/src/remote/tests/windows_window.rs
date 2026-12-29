//! A window on Windows that is asked to put Cursio on a Linux computer where no build for Linux was found beside the program (the builds for Linux are made with the
//! bundle of a Mac and come in the app there): what it says is that another kind of window is needed, in words that a person on Windows can act on and not
//! the steps of a Mac's bundle.

use super::*;

const WINDOWS: &str = "Windows x86_64";

fn exe() -> PathBuf {
    PathBuf::from(r"C:\Users\me\AppData\Local\Programs\Cursio\cursio.exe")
}

#[test]
fn a_windows_window_says_that_a_linux_computer_is_set_up_from_a_mac_or_a_linux_one() {
    for theirs in ["Linux x86_64", "Linux aarch64", "Linux arm64"] {
        let error = program_for("devbox", theirs, WINDOWS, &exe(), &[]).unwrap_err();
        assert!(error.contains("devbox") && error.contains(theirs) && error.contains("and this is a Windows x86_64 one"), "{theirs}: {error}");
        // It says what was found and not what a copy carries: the zip of Windows has the builds for Linux beside the program, and the sentence is shown only where none is there.
        assert!(error.contains("no build for Linux was found beside this program") && !error.contains("carries no build"), "{theirs}: {error}");
        assert!(error.contains("from Cursio on a Mac or on a Linux computer"), "{theirs}: {error}");
        assert!(error.contains("cargo build --release --no-default-features") && error.contains("PATH"), "the way that stays: {error}");
        // Not the steps of a Mac's bundle, which a person on Windows cannot take, and not the complaint that Cursio is not there (which offers to install it).
        assert!(!error.contains("bundle.sh") && !error.contains("rustup") && !error.contains("musl"), "{theirs}: {error}");
        assert!(!is_missing(&error) && needs_of(&error).is_none(), "{theirs}: {error}");
        // Said as a person reads it: no word of an error code, and the sentence is not cut short.
        assert!(!error.contains("os error") && error.ends_with("PATH."), "{theirs}: {error}");
    }
}

#[test]
fn a_build_for_linux_that_stands_where_the_builds_are_looked_for_is_still_sent_from_a_windows_window() {
    let scratch = crate::testkit::scratch::Scratch::new("windows-window-linux-build");
    let dirs = vec![scratch.create().to_path_buf()];
    std::fs::write(dirs[0].join("cursio-linux-x86_64"), b"ELF").unwrap();
    assert_eq!(program_for("devbox", "Linux x86_64", WINDOWS, &exe(), &dirs).unwrap(), dirs[0].join("cursio-linux-x86_64"));
    // The kind that has none in the folder is told in the same words, and a Windows computer is sent this very program.
    let said = program_for("devbox", "Linux aarch64", WINDOWS, &exe(), &dirs).unwrap_err();
    assert!(said.contains("from Cursio on a Mac or on a Linux computer"), "{said}");
    assert_eq!(program_for("pc", WINDOWS, WINDOWS, &exe(), &dirs).unwrap(), exe());
}

#[test]
fn a_mac_keeps_the_words_it_had_and_a_computer_of_another_kind_is_told_to_build_it_there() {
    let error = program_for("devbox", "Linux x86_64", "Darwin arm64", &exe(), &[]).unwrap_err();
    assert!(error.contains("bundle.sh") && error.contains("rustup target add") && !error.contains("Windows"), "{error}");
    // A computer that no build is made for is told to build it there, from Windows as from a Mac.
    let error = program_for("box", "Darwin x86_64", WINDOWS, &exe(), &[]).unwrap_err();
    assert!(error.contains("cargo build") && !error.contains("on a Mac or on a Linux computer"), "{error}");
}
