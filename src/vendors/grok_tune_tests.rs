//! What the Grok card says of how Grok is started, updated, signed in to, installed and read, one test for each fact. The words are those of Grok's own
//! documentation (docs.x.ai/build: the headless page, the enterprise page, the sessions page and the CLI reference) and of the handshake of Grok 1.0.89;
//! a fact that no page settles is not on the card, and the test that says so stands here too.

use super::update_feed::Feed;
use super::{VendorId, VendorSpec};

fn grok() -> &'static VendorSpec {
    VendorId::Grok.spec()
}

/// The entry of Grok in the table of the agents, as the window reads it: its own screen is the entry, its Thread is the twin.
fn entry() -> crate::agents::Agent {
    crate::agents::candidates(&crate::config::Config::default()).into_iter().find(|agent| agent.name == "Grok").expect("Grok is a known agent")
}

#[test]
fn a_thread_of_grok_is_started_with_no_update_check_and_its_own_screen_is_not() {
    let grok = entry();
    // The screen is the program a person types: it updates as that person chose, so its line is the plain `grok`.
    assert_eq!(grok.command, "grok");
    // The headless page says that a start for automation passes `--no-auto-update`: a background check for an update can stall the start.
    let thread = grok.twin.as_deref().and_then(crate::agents::acp_command_of).expect("Grok has a Thread");
    assert_eq!(thread, "grok --no-auto-update agent stdio");
    assert_eq!(crate::agents::chat_command_of("Grok"), Some("grok --no-auto-update agent stdio"));
    // The flag goes between the program and its subcommand, and the program that has to be installed is still `grok`.
    assert_eq!(crate::agents::needs_over_acp("Grok"), Some("grok"));
}

#[test]
fn grok_says_where_it_is_updated_and_with_which_line() {
    // The registry names the package `@xai-official/grok`, and the CLI reference lists `grok update`: the feed is where the newest version is told and
    // the line is what the Agents page types for it.
    assert_eq!(grok().update_feed, Feed::Npm("@xai-official/grok"));
    assert_eq!(grok().update_line, Some("grok update"));
}

#[test]
fn grok_is_asked_for_its_version_with_the_word_its_reference_lists() {
    // The CLI reference lists `grok version`; no page says that `grok --version` is understood, so the flag is not tried.
    assert_eq!(grok().version_args, Some(&["version"][..]));
}

// ---- item 2: how Grok is signed in to and how its version is read ------------------------------------------------------------------------------------------

use crate::welcome::Agent;

#[test]
fn grok_is_signed_in_to_with_the_command_that_its_enterprise_page_names_and_the_first_screen_types_it() {
    assert_eq!(grok().sign_in, "grok login");
    assert_eq!(crate::firstrun::sign_in_line(Agent::Grok), "grok login");
    // A command that ends brings the first screen back by itself, as it does after Codex's `codex login`: it is not Grok's own first screen that asks how.
    assert_eq!(crate::firstrun::sign_in_note(Agent::Grok), crate::firstrun::sign_in_note(Agent::Codex));
}

#[test]
fn grok_is_got_with_the_npm_line_of_the_registry_and_its_row_on_the_agents_page_says_where_to_look() {
    // The registry's entry for Grok is the npm package `@xai-official/grok`, and `npm install` of it gave the program that answered `initialize`; no other line is on a page.
    let ways: Vec<(&str, &str)> = grok().install.iter().map(|way| (way.label, way.line)).collect();
    assert_eq!(ways, [("npm", "npm install -g @xai-official/grok")]);
    // The first screen and the band of a Thread show it (the card says nothing of Windows, so it is shown there as it is).
    for windows in [false, true] {
        assert_eq!(crate::firstrun::get_it_for(Agent::Grok, windows), Some(crate::firstrun::GetIt::Line("npm install -g @xai-official/grok")), "windows={windows}");
    }
    // The Agents page: the row has a page to look at (the documentation of Grok Build) and signs in with the line of the card.
    let page = crate::catalogue::builtin();
    let entry = page.iter().find(|entry| entry.name == "Grok").expect("Grok is on the Agents page");
    assert_eq!(entry.homepage, "https://docs.x.ai/build");
    assert!(entry.auth.contains(&crate::catalogue::AuthHint::Terminal("grok login".to_string())), "{:?}", entry.auth);
}

/// A stand-in `grok` in a folder of its own: it writes down the words it was started with, and says a version for the word `version` and for no other.
#[cfg(unix)]
fn stand_in_grok(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("cursio-grok-tune-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let asked = dir.join("asked");
    let program = crate::testkit::stage::executable(
        &dir.join("grok"),
        format!("#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nif [ \"$1\" = \"version\" ]; then echo 'grok 1.0.89'; fi\n", asked.display()),
    );
    (program, asked)
}

#[cfg(unix)]
#[test]
fn the_first_screen_asks_grok_for_its_version_with_the_word_of_its_card_and_with_no_other() {
    let (program, asked) = stand_in_grok("first-screen");
    match crate::firstrun::probe(Agent::Grok, &program, None) {
        crate::firstrun::Probe::Answered { version, .. } => assert_eq!(version.as_deref(), Some("grok 1.0.89")),
        other => panic!("it answered: {other:?}"),
    }
    assert_eq!(std::fs::read_to_string(&asked).unwrap().lines().collect::<Vec<_>>(), ["version"], "only the version was asked, with the word of the card");
    let _ = std::fs::remove_dir_all(program.parent().unwrap());
}

#[cfg(unix)]
#[test]
fn the_agents_page_reads_the_version_of_grok_with_the_same_word() {
    let (program, _) = stand_in_grok("page");
    let bin = program.parent().unwrap().to_path_buf();
    let roster = crate::catalogue::agent_roster_in(&crate::config::Config::default(), std::slice::from_ref(&bin), None, std::time::Duration::from_secs(60));
    let grok = roster.iter().find(|entry| entry.id == "grok").expect("Grok is on the page");
    assert!(grok.installed);
    assert_eq!(grok.version.as_deref(), Some("grok 1.0.89"));
    let _ = std::fs::remove_dir_all(bin);
}
