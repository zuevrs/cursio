//! What a person is shown of Devin CLI before it is signed in, and what the first screen knows of it (the card of Devin, its fourth part). Every line below is what the
//! page of its commands and the entry of its registry say, or what the real program showed when it was run (the setup pill and the screens are in `devin_screens_tests`); no
//! program runs here, and no word of it is a guess: what no page and no run says (the words of a signed-out `session/new`, the exit code of `devin auth status`) is left out of the
//! card, and the stand-in's turns that assume it are marked as assumed.

use super::VendorId;
use super::windows::install_for;
use crate::catalogue::AuthHint;
use crate::firstrun::{GetIt, get_it_for, sign_in_line, signed_in_from};
use crate::welcome::Agent;

fn devin() -> &'static super::VendorSpec {
    VendorId::Devin.spec()
}

fn the_agent() -> Agent {
    Agent::from(VendorId::Devin)
}

/// The two lines that its page and its registry give: the installer script and the Homebrew cask.
const INSTALLER: &str = "curl -fsSL https://cli.devin.ai/install.sh | bash";
const CASK: &str = "brew install --cask devin-cli";

#[test]
fn devin_is_shown_its_installer_first_and_its_cask_after_it_and_the_first_is_the_line_the_first_screen_gives() {
    let ways: Vec<(&str, &str)> = devin().install.iter().map(|way| (way.label, way.line)).collect();
    assert_eq!(ways, [("curl", INSTALLER), ("brew", CASK)]);
    assert_eq!(get_it_for(the_agent(), false), Some(GetIt::Line(INSTALLER)), "another system than Windows: the first line of its card, as for every card");
    assert!(devin().install.iter().all(|way| !way.line.contains('\n') && !way.line.ends_with(' ')), "each is one line with no Return");
}

// Mended to the new fact (the real look of 2026-11-21: Devin's installer for Windows is the text at `https://cli.devin.ai/install.ps1`): the words said "Look at https://docs.devin.ai/cli for how to
// install it on Windows." and named the homepage of the Agents page, for no page that was read gave the installer's address. They name that address now, and still hold no command: the form that
// runs the script is on no page that was read.
#[test]
fn a_pc_is_shown_where_the_installer_of_devin_is_and_never_a_line_for_a_unix_shell() {
    // Both of its lines are for a Unix shell (`curl ... | bash`, `brew`), and no page that was read says how the installer for a PC is run: so the card says where it is.
    assert!(install_for(devin(), true).is_empty(), "no line for Windows: {:?}", install_for(devin(), true).iter().map(|way| way.line).collect::<Vec<_>>());
    let words = devin().windows.words().expect("a card that has no line for Windows has words that say where its installer is");
    // The address is the fact; the sentence around it is the window's own and is not pinned.
    assert!(words.contains("https://cli.devin.ai/install.ps1"), "{words:?}");
    assert_eq!(words.matches("://").count(), 1, "one address: {words:?}");
    for command in ["curl", "irm ", "iex", "|", "&&", "bash", "powershell", "winget", "npm", "scoop", "brew"] {
        assert!(!words.to_lowercase().contains(command), "no way that nobody here has proved: {command} in {words:?}");
    }
    assert_eq!(get_it_for(the_agent(), true), Some(GetIt::Words(words)), "the first screen and the band of a Thread are given the words");
}

#[test]
fn the_sign_in_of_devin_is_the_command_of_its_page_and_the_key_of_its_acp_server_or_its_credentials_file_says_it_is_signed_in() {
    assert_eq!(devin().sign_in, "devin auth login");
    assert_eq!(sign_in_line(the_agent()), "devin auth login", "what is typed into a terminal pane to sign in: Cursio never reads what it stores");
    // Mended to the new fact (the real look of the card): `devin acp` reads `WINDSURF_API_KEY` when it is set (its page says so), and the real program printed `Logged in (via Devin)` to
    // `devin auth status` with the file `~/.local/share/devin/credentials.toml` in its home (SEEN, 2026-11-21), so that file says it is signed in too. The rest of its folder says nothing,
    // and the exit code of `devin auth status` was not kept, so it was not asked. MENDED to the new fact: its command reference lists `devin auth status` ("Check authentication status") and it
    // ends 0 whether the person is signed in or not (its enterprise page prints `Status: not logged in ()`), so the card asks it and reads its words (`sign_in_status::devin`), never its exit code.
    const CREDENTIALS: &str = ".local/share/devin/credentials.toml";
    let check = devin().first_screen.signed_in;
    assert_eq!((check.files, check.vars, check.command), (&[CREDENTIALS][..], &["WINDSURF_API_KEY"][..], Some(&["auth", "status"][..])));
    assert_eq!(check.reads, crate::vendors::first_hour::Reads::Devin);
    assert_eq!(signed_in_from(&check, &|name| name == "WINDSURF_API_KEY", &|_| false, None), Some(true));
    assert_eq!(signed_in_from(&check, &|_| false, &|file| file == CREDENTIALS, None), Some(true), "the file that the program keeps once it is signed in");
    let settings = format!("{}/config.json", devin().default_home_rel);
    assert_eq!(signed_in_from(&check, &|_| false, &|file| file == settings, None), None, "its settings file is there on its first run, signed in or not");
    assert_eq!(signed_in_from(&check, &|_| false, &|_| false, None), None, "nothing says it is signed out: a person who is not asked is not told so");
    // Mended to the new fact (the real look of the card): its folder is `~/.config/devin`, which was SEEN and is no guess; it still says nothing of whether the program is here, because
    // a folder stays when a program is taken off, so the program has to be (the line used to say that the name of the folder was a guess).
    assert!(devin().first_screen.needs_its_program, "a folder is left behind by a program that was taken off, so a folder of that name is not proof that it is here");
}

#[test]
fn the_row_of_devin_on_the_agents_page_has_its_lines_its_key_its_sign_in_and_the_line_for_a_computer_over_ssh() {
    let entry = crate::catalogue::builtin().into_iter().find(|entry| entry.name == "Devin").expect("Devin is on the Agents page");
    assert_eq!(entry.homepage, "https://docs.devin.ai/cli");
    let lines: Vec<&str> = entry.how_to_install.iter().map(|hint| hint.command.as_str()).collect();
    assert_eq!(lines, if cfg!(windows) { Vec::new() } else { vec![INSTALLER, CASK] }, "the card's lines, in the card's order, and on Windows none");
    assert_eq!(entry.auth, [AuthHint::EnvVar("WINDSURF_API_KEY".into()), AuthHint::Terminal("devin auth login".into())]);
    assert!(entry.notes.contains("devin auth login --force-manual-token-flow"), "the line for a Computer where no browser opens: {:?}", entry.notes);
    assert!(entry.notes.contains("Computer") && entry.notes.contains("ssh"), "{:?}", entry.notes);
    assert_eq!(entry.notes.matches("--force-manual-token-flow").count(), 1, "said once: {:?}", entry.notes);
}

// Mended to the new fact (the real look of 2026-11-21): a feed was read for Devin, one JSON file whose top-level `version` is the newest, so the card has it and the test says it.
#[test]
fn devin_has_a_line_that_updates_it_a_file_that_tells_its_newest_version_and_no_version_that_is_known_to_fail() {
    assert_eq!(devin().update_line, Some("devin update"), "the command of its page that checks for updates and installs them");
    assert_eq!(devin().update_feed, super::update_feed::Feed::Manifest("https://static.devin.ai/cli/current/manifest.json"), "the file that tells its newest version");
    assert!(devin().known_bad.is_empty(), "no version of it is known to fail with Cursio: the one that was run (3000.14.30821) did what the cells say");
}
