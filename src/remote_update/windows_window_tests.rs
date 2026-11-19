//! The update of a Linux computer from a window on Windows where no build for Linux was found beside the program: it says what `remote::install` says
//! (one sentence for both doors, `remote::linux_from_windows`) and sends nothing.

use super::*;

fn platform(said: &str) -> Platform {
    Platform::parse(said).expect("a kind of computer")
}

#[test]
fn a_windows_window_says_that_a_linux_computer_is_updated_from_a_mac_or_a_linux_one_and_sends_nothing() {
    let (ours, exe) = (platform("Windows amd64"), Path::new(r"C:\Users\me\AppData\Local\Programs\Cursio\cursio.exe"));
    for said in ["Linux x86_64", "Linux aarch64"] {
        let error = program_for("me@devbox", &platform(said), &ours, exe, &[]).unwrap_err();
        let sentence = crate::remote::linux_from_windows("me@devbox", &platform(said).says(), &ours.says());
        assert_eq!(error, format!("{sentence} Nothing was sent."), "the same sentence as when it is set up");
        assert!(error.contains("from Cursio on a Mac or on a Linux computer"), "{said}: {error}");
        assert!(error.contains("no build for Linux was found beside this program") && !error.contains("carries no build"), "the same words: {said}: {error}");
        assert!(!error.contains("bundle.sh") && !error.contains("rustup"), "{said}: {error}");
        assert!(crate::remote::needs_of(&error).is_none(), "{said}: {error}");
    }
}

#[test]
fn a_mac_and_a_windows_computer_are_told_what_they_were() {
    let (mac, windows) = (platform("Darwin arm64"), platform("Windows amd64"));
    let exe = Path::new("/the/program/of/this/mac");
    let error = program_for("me@devbox", &platform("Linux aarch64"), &mac, exe, &[]).unwrap_err();
    assert!(error.contains("bundle.sh") && error.contains("rustup target add aarch64-unknown-linux-musl") && !error.contains("Windows"), "{error}");
    // A Windows window sends a Windows computer this program, and a kind that has no build is told to build it there.
    assert_eq!(program_for("me@pc", &windows, &windows, exe, &[]).unwrap(), exe);
    let error = program_for("me@bsd", &platform("FreeBSD amd64"), &windows, exe, &[]).unwrap_err();
    assert!(error.contains("cursio-freebsd-x86_64") && !error.contains("on a Mac or on a Linux computer"), "{error}");
}
