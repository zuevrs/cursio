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
