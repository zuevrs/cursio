//! `agent list` for the two cards whose status command ends 0 whether the person is signed in or not (Cursor Agent's `status`, Devin's `auth status`): the roster reads what the
//! program SAYS (`first_hour::Reads`), and a program that says nothing the card knows is `unknown`, not `yes`. The programs are shell scripts of the test's own, never an agent.

// Every test of this file runs a shell script, so none is made where there is no `/bin/sh` (`cfg(unix)`).
#[cfg(unix)]
use super::*;

/// A stand-in with the card's own first binary that says `version` to `--version` and `words` to the status command (`status`, or `auth status`), ending 0 as the real ones do.
#[cfg(unix)]
fn stand_in(bin: &Path, name: &str, status: &str, words: &str) {
    let body = format!("if [ \"$1\" = \"--version\" ]; then echo '{name} 9.9.9'; exit 0; fi\nif [ \"$*\" = \"{status}\" ]; then printf '%s\\n' '{words}'; exit 0; fi\nexit 0");
    crate::testkit::stage::executable(&bin.join(name), format!("#!/bin/sh\n{body}\n"));
}

/// What `agent list` says of `id` when its program says `words` to `status`, in a home with no file or variable that would say yes first.
#[cfg(unix)]
fn signed_in_when(id: &str, name: &str, status: &str, words: &str) -> &'static str {
    let root = std::env::temp_dir().join(format!("cursio-roster-status-{id}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (bin, home) = (root.join("bin"), root.join("home"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    stand_in(&bin, name, status, words);
    let roster = agent_roster_in(&Config::default(), std::slice::from_ref(&bin), Some(&home), Duration::from_secs(60));
    let row = roster.iter().find(|entry| entry.id == id).expect("the card is in the roster");
    assert!(row.installed, "{id}: its stand-in is where programs are looked for");
    let signed_in = row.signed_in;
    let _ = std::fs::remove_dir_all(&root);
    signed_in
}

#[cfg(unix)]
#[test]
fn cursor_agent_is_signed_in_or_not_by_what_its_status_says_and_unknown_when_it_says_nothing_known() {
    // The key that Cursor reads from the environment says yes before anything is asked: the test is about the words, so it stands aside when the machine has one.
    if std::env::var_os("CURSOR_API_KEY").is_some() {
        return;
    }
    let binary = crate::vendors::VendorId::Cursor.spec().binaries[0];
    assert_eq!(signed_in_when("cursor", binary, "status", "Not logged in"), "no", "it ends 0 for a person who is not signed in");
    assert_eq!(signed_in_when("cursor", binary, "status", "\u{2713} Logged in as you@example.com"), "yes");
    assert_eq!(signed_in_when("cursor", binary, "status", "Logged in (unable to fetch user details)"), "unknown", "a login that cannot be used says neither");
    assert_eq!(signed_in_when("cursor", binary, "status", "Status OK"), "unknown");
}

#[cfg(unix)]
#[test]
fn devin_is_signed_in_or_not_by_what_its_auth_status_says() {
    if std::env::var_os("WINDSURF_API_KEY").is_some() {
        return;
    }
    let binary = crate::vendors::VendorId::Devin.spec().binaries[0];
    assert_eq!(signed_in_when("devin", binary, "auth status", "Not logged in"), "no");
    assert_eq!(signed_in_when("devin", binary, "auth status", "Logged in (via Devin)"), "yes");
    assert_eq!(signed_in_when("devin", binary, "auth status", "devin 3000.14.30821"), "unknown");
}
