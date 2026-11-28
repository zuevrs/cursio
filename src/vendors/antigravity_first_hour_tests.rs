//! What a person meets in the first hour with Antigravity: the line that installs it, what a PC is told in its place, how it is signed in, and what Cursio can say before it is. The line is the one
//! its own installer gives (a real `agy acp` answered `initialize` after it); how it is signed in is its page's one sentence, "Authenticate once with an interactive `agy` session first". What no
//! page and no run says (a command that tells whether it is signed in, a version that fails) is left out, and a test below says so, so that it is added with the run that says it.

use super::first_hour::SignedIn;
use super::*;
use crate::welcome::Agent;

const LINE: &str = "curl -fsSL https://antigravity.google/cli/install.sh | bash";

fn card() -> &'static VendorSpec {
    VendorId::Antigravity.spec()
}

fn agent() -> Agent {
    Agent::all().iter().copied().find(|agent| agent.id() == VendorId::Antigravity).expect("it is one of the agents of the first screen")
}

#[test]
fn the_line_that_installs_it_is_its_installers_own_and_the_first_screen_and_the_agents_page_start_with_it() {
    let ways: Vec<(&str, &str)> = card().install.iter().map(|way| (way.label, way.line)).collect();
    assert_eq!(ways, [("curl", LINE)], "the one line that was used to install the agent that answered `initialize`");
    // A person on Windows is shown no line, for this one is for a Unix shell (the test below), so what is read here is the other systems'.
    if !cfg!(windows) {
        assert_eq!(crate::firstrun::install_line(agent()), Some(LINE), "the first screen");
        let page = crate::catalogue::builtin();
        let entry = page.iter().find(|entry| entry.name == card().display_name).expect("it is on the Agents page");
        assert_eq!(entry.how_to_install.first().map(|hint| hint.command.as_str()), Some(LINE), "the Agents page");
    }
}

// Mended to the new fact (the real look of 2026-11-21: its installer for Windows is the file at `https://antigravity.google/cli/install.ps1`): the words said "Look at https://antigravity.google for
// how to install it on Windows." and named the homepage, for no page that was read gave the installer's address. They name that address now, which is under the homepage that the Agents page links.
#[test]
fn a_pc_is_told_where_its_installer_is_in_the_place_of_the_line_because_the_line_is_for_a_unix_shell() {
    let card = card();
    let words = card.windows.install_words.expect("the card says where its installer is on a PC, for no page that was read has a line for one");
    let page = crate::catalogue::builtin();
    let entry = page.iter().find(|entry| entry.name == card.display_name).expect("it is on the Agents page");
    assert!(!entry.homepage.is_empty() && words.contains(entry.homepage.as_str()), "the address of the installer is under the page that the Agents page links: {words}");
    // The address is the fact; the sentence around it is the window's own and is not pinned.
    assert!(words.contains("https://antigravity.google/cli/install.ps1"), "the words name the address of the installer: {words}");
    assert!(super::windows::install_for(card, true).is_empty(), "on Windows the line of a Unix shell is not shown, and none is made up");
    assert_eq!(super::windows::install_for(card, false).len(), card.install.len(), "every other system has the card's lines");
    assert_eq!(card.windows.words(), Some(words), "the words are the ones that stand in the place of the line");
}

#[test]
fn it_is_signed_in_by_the_program_itself() {
    let card = card();
    assert_eq!(card.sign_in, "agy", "no page names a command that signs in: its page says to authenticate once in an interactive `agy` session");
    assert_eq!(card.sign_in, card.tui_binary);
}

#[test]
fn nothing_says_it_is_signed_in_and_only_the_versions_before_1_5_1_are_known_to_fall_short() {
    let card = card();
    // Its tokens are in the system keyring (the page of `/logout`), which Cursio never opens, and no page names a command that exits with the state of the sign-in.
    assert_eq!(card.first_screen.signed_in, SignedIn::NOTHING);
    // Mended to the new fact (2026-11-28): the one source that names a version, another app's change (1.5.0 offers Claude and GPT models only to editors that Google allowed; 1.5.1 and later do not
    // hold them back), gives the card one row, and the line that mends it is the card's own `agy update`. None was run: a version before 1.5.0 is covered by the same row and named by no source.
    assert_eq!(card.known_bad.len(), 1, "one row, the versions before 1.5.1");
    let row = &card.known_bad[0];
    assert!(row.covers("1.5.0") && row.covers("1.4.5"), "1.5.0 and what is before it are in the row");
    assert!(!row.covers("1.5.1") && !row.covers("1.5.14") && !row.covers("2.0.0"), "1.5.1 and what is after it are not");
    assert_eq!(Some(row.fix_line), card.update_line, "the Update of the page types the card's own update line");
    // Mended to the new fact (a real `agy` 1.5.11, 2026-11-21): the version flag was seen, and it has hooks to be set up, so it no longer tells how it is by itself (the pill of a pane that has none says so).
    assert_eq!(card.version_args, Some(&["--version"][..]), "`agy --version` prints `1.5.11`");
    assert!(!card.first_screen.tells_by_itself && !card.first_screen.needs_its_program, "it has hooks to set up, and its folder is its own");
    assert!(!card.first_screen.tells_when_it_asks, "none of the six events seen says that it asks: a pane reads that off its screen");
}
