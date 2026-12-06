//! Item 4, signing in and the first hour: the line that is typed at a terminal, what says it is signed in (nothing does), and what a person
//! is told to install.

use super::hermes;
use crate::catalogue::AuthHint;
use crate::vendors::first_hour::SignedIn;
use crate::vendors::{VendorId, by_key, windows};
use crate::welcome::Agent;

fn agent() -> Agent {
    Agent::from(by_key("hermes").expect("a card for Hermes Agent in the registry"))
}

#[test]
fn signing_in_is_its_own_setup_at_a_terminal_and_the_first_screen_and_the_catalogue_type_that_line() {
    let spec = hermes();
    // Its page: `hermes acp --setup` is the interactive provider and model setup for ACP terminal auth, and its `initialize` offers it as a method
    // of the kind `terminal` with the argument `--setup`. A person whose model comes through a router on their own Mac goes through the same
    // setup and gives the router's address as the provider's: the card holds no key and no address.
    assert_eq!(spec.sign_in, "hermes acp --setup");
    assert_eq!(crate::firstrun::sign_in_line(agent()), "hermes acp --setup");
    let entries = crate::catalogue::builtin();
    let entry = entries.iter().find(|entry| entry.name == "Hermes Agent").expect("an entry of Hermes Agent");
    assert_eq!(entry.auth, [AuthHint::Terminal("hermes acp --setup".to_string())], "no variable that holds a key is named for it");
}

#[test]
fn nothing_says_it_is_signed_in_because_check_verifies_its_protocol_parts_and_not_a_provider() {
    let spec = hermes();
    // `hermes acp --check` verifies ACP dependencies and adapter imports. The slot of the card reads exit 0 as signed in and exit 1 as signed out,
    // so a `--check` in it would tell a person without a provider that Hermes is ready, and one with a missing Python part that they must sign in.
    assert_eq!(spec.first_screen.signed_in, SignedIn::NOTHING);
    assert_eq!(crate::firstrun::check_of(agent()), SignedIn::NOTHING);
    assert!(spec.first_screen.signed_in.command.is_none());
    assert!(spec.known_bad.is_empty(), "no saved page names a version that does not work");
    // Mended to the new fact (the real look at 0.23.2): the card asks for the version with `--version`, and no version is named as bad, so the read has nothing to compare it with yet.
    assert_eq!(spec.version_args, Some(&["--version"][..]));
}

#[test]
// Mended to the new fact (its hooks, 2026-11-22): the name said `it_tells_cursio_by_itself_because_it_has_no_hooks...`, and the test pinned the pair `welcome/one_source_tests.rs` has: no hooks, tells by itself. It has
// hooks now (the block of its `config.yaml` and the pairs of its allowlist), so it is the other half of the pair: it is set up by Cursio, the first screen's pill is offered for its pane until they are in, and what the
// plan gives it is its hooks and no skill. No event of its hooks says that it asks, so a question on its screen is read off the screen; a Thread asks exactly over its protocol.
fn with_its_hooks_it_is_set_up_by_cursio_and_a_question_on_its_screen_is_read_off_the_screen() {
    let spec = hermes();
    assert!(spec.hooks.is_some());
    assert!(!spec.first_screen.tells_by_itself, "the pair that `welcome/one_source_tests.rs` pins: hooks, does not tell by itself");
    assert!(!spec.first_screen.tells_when_it_asks, "no event about an approval was seen in its hooks");
    assert!(!spec.first_screen.needs_its_program, "its folder is its own and not an editor's");
    let gets = crate::welcome::plan::Gets::of(agent());
    assert_eq!(gets.watching, crate::welcome::plan::Watching::Writes);
    assert!(!gets.skill && !gets.note);
    // Mended to the new fact (2026-12-01, the first screen reads the card's skills cell): its cell is `Unknown` (its page puts a skill below a category folder, which the view cannot read), so the
    // reason is that Cursio does not read its skills yet; it was `NoSkillsFolder`, the one reason that every agent with no skill was given.
    // Mended to the new fact (its skills, 2026-12-06): its cell is `Has` now (the view reads the level of categories its page puts a skill in) and no skill is linked in, for its page does not say that it follows a link
    // out of `skills/`, so the reason is `SkillsNotLinked`; the pin said `SkillsNotRead`.
    assert_eq!(gets.less(), [crate::welcome::plan::Less::SkillsNotLinked], "the plan says why it is given less");
}

// Mended to the new fact (the real look of 2026-11-21): the installer at `https://hermes-agent.nousresearch.com/install.sh` is the one line of the card (the test was `no_line_to_install_it_is_shown_anywhere_
// because_its_page_gives_none`, and held that the card has none). A PC is still shown no line: that script refuses Windows, and the card says where the other one is, in words (`windows.rs`).
#[test]
fn the_one_line_to_install_it_is_its_installers_own_and_a_pc_is_shown_no_line() {
    const LINE: &str = "curl -fsSL https://hermes-agent.nousresearch.com/install.sh | bash";
    let spec = hermes();
    assert_eq!(spec.install.iter().map(|way| (way.label, way.line)).collect::<Vec<_>>(), [("curl", LINE)]);
    assert!(windows::install_for(spec, true).is_empty());
    assert_eq!(windows::install_here(spec).is_empty(), cfg!(windows));
    assert_eq!(crate::firstrun::install_line(agent()), if cfg!(windows) { None } else { Some(LINE) });
}

#[test]
fn a_refused_new_session_is_read_as_never_set_up_only_by_its_code_its_details_and_its_one_terminal_way() {
    // What 0.23.2 says when its home has no model section (the Thread's side is `acp::tests::hermes_never_set_up`): the code -32603, the details `storage_unavailable`, and the one way that
    // `initialize` listed, its terminal setup. Its log words the same refusal as a receipt that was refused, so the words alone say nothing and are never read alone.
    let quirks = hermes().acp_quirks;
    let real = serde_json::json!({"details": "storage_unavailable"});
    let only = [("hermes-setup", true)];
    assert!(quirks.start_means_setup(-32603, Some(&real), &only));
    // The ways beside which the same words are a fault like any other: two ways (the home with its model section kept lists two and starts), the right id that is no terminal way, another id, none.
    let ways: [&[(&str, bool)]; 5] = [&[("custom", false), ("hermes-setup", true)], &[("hermes-setup", true), ("hermes-setup", true)], &[("hermes-setup", false)], &[("custom", true)], &[]];
    for ways in ways {
        assert!(!quirks.start_means_setup(-32603, Some(&real), ways), "{ways:?}");
    }
    // Another code (the protocol's own `Authentication required` needs no reading), details that only begin like the real ones, the words under another name, and nothing under it.
    let wrong = [
        (-32602, Some(real.clone())),
        (-32000, Some(real.clone())),
        (-32603, Some(serde_json::json!({"details": "storage_unavailable at restore_policy"}))),
        (-32603, Some(serde_json::json!({"message": "storage_unavailable"}))),
        (-32603, Some(serde_json::json!("storage_unavailable"))),
        (-32603, None),
    ];
    for (code, data) in &wrong {
        assert!(!quirks.start_means_setup(*code, data.as_ref(), &only), "{code} {data:?}");
    }
    // No other card reads it: the default says that nothing is meant by a refusal.
    for id in VendorId::ALL.iter().copied().filter(|id| *id != VendorId::Hermes) {
        assert!(!id.spec().acp_quirks.start_means_setup(-32603, Some(&real), &only), "{}", id.spec().key);
    }
}
