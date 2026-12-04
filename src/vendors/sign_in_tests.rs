//! The line that is typed into a Terminal to sign in to an agent is ONE field of its card (`fix164`, A2: `VendorSpec::sign_in`). The first screen's
//! `Sign in`, the Agents page's `Signing in:` line and the account row read that field and no table of their own, as the install lines do (A1). The
//! words are what the first screen typed before the field was made: this move changed no word for any of the nine agents that had a card then.

use super::*;

/// What each card holds, word for word as `firstrun::sign_in_line` had it. Claude Code, Codex, Cursor Agent and OpenCode have a command for it;
/// the others ask on their first screen (or have `/login` inside), so what is typed is the agent's own program. Grok's line is mended to a deliberate change
/// (2026-11-19): its enterprise page names `grok login`, and a command that ends is what brings the first screen back by itself.
/// Mended to the new fact (the card of Droid): a tenth row, and the table said nine. Droid asks on its first screen, so what is typed is its program.
const LINES: [(VendorId, &str); 13] = [
    (VendorId::Claude, "claude auth login"),
    (VendorId::Codex, "codex login"),
    (VendorId::Gemini, "gemini"),
    (VendorId::Cursor, "cursor-agent login"),
    (VendorId::Grok, "grok login"),
    (VendorId::Pi, "pi"),
    (VendorId::OpenCode, "opencode auth login"),
    (VendorId::Omp, "omp"),
    (VendorId::Dsh, "dsh"),
    (VendorId::Droid, "droid"),
    // Mended to the new fact: Hermes Agent is the eleventh card; its handshake names a way that is a terminal (`hermes acp --setup`), so that is the line.
    (VendorId::Hermes, "hermes acp --setup"),
    // Antigravity, the twelfth card: its own program, which asks on its first screen.
    (VendorId::Antigravity, "agy"),
    (VendorId::Devin, "devin auth login"),
];

#[test]
fn each_card_holds_the_line_that_the_first_screen_typed_before() {
    assert_eq!(LINES.len(), VendorId::ALL.len(), "every card is in the table");
    for (vendor, line) in LINES {
        assert_eq!(vendor.spec().sign_in, line, "{}", vendor.spec().display_name);
    }
}

#[test]
fn a_line_is_one_line_that_starts_with_the_program_of_its_card() {
    for vendor in VendorId::ALL {
        let spec = vendor.spec();
        assert!(!spec.sign_in.is_empty() && !spec.sign_in.contains(['\n', '\r']), "{}: {:?}", spec.display_name, spec.sign_in);
        assert_eq!(spec.sign_in, spec.sign_in.trim(), "{}: a line is typed whole", spec.display_name);
        assert_eq!(spec.sign_in.split_whitespace().next(), Some(spec.tui_binary), "{}: the program that is typed is the card's own", spec.display_name);
    }
}

#[test]
fn the_first_screen_and_the_agents_page_type_the_line_of_the_card() {
    let page = crate::catalogue::builtin();
    for vendor in VendorId::ALL {
        let spec = vendor.spec();
        assert_eq!(crate::firstrun::sign_in_line(crate::welcome::Agent::from(vendor)), spec.sign_in, "{}: the first screen", spec.display_name);
        // The page lists it among the ways to sign in, as the one that is gone through at a terminal.
        if let Some(entry) = page.iter().find(|entry| entry.name == spec.display_name) {
            let typed = crate::catalogue::AuthHint::Terminal(spec.sign_in.to_string());
            assert!(entry.auth.contains(&typed), "{}: the Agents page: {:?}", spec.display_name, entry.auth);
        }
    }
}

/// The four agents whose sign-in is the person's own keys or subscriptions of the model providers and not an account of the agent's own: their page in Settings has no sign-in row until the agent says that
/// it needs one (`agent_page_sign_in_place`). Every other card has an account to be signed in to.
#[test]
fn only_the_agents_that_take_the_persons_provider_keys_say_that_they_have_no_account_of_their_own() {
    let keys: Vec<&str> = VendorId::ALL.iter().filter(|vendor| vendor.spec().first_screen.takes_provider_keys).map(|vendor| vendor.spec().key).collect();
    let mut want = ["hermes", "omp", "opencode", "pi"];
    want.sort_unstable();
    let mut have = keys.clone();
    have.sort_unstable();
    assert_eq!(have, want, "{keys:?}");
}
