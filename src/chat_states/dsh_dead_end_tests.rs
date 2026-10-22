//! dsh with no `tui` profile: dead-end cards and slash offers must not pretend there is a Terminal.

use super::ended::{DeadEnd, DeadEndButton, state_buttons};
use crate::chat_offer::{Offer, Talk, offers};
use crate::vendors::dsh::TestHome;

#[test]
fn a_dsh_thread_with_no_screen_has_no_open_in_terminal_on_its_dead_end_card() {
    let _home = TestHome::new("dead-end-none");
    for kind in [DeadEnd::DidNotOpen, DeadEnd::Stopped, DeadEnd::NotInstalled] {
        let buttons = state_buttons(kind, "dsh", false, false, true);
        assert!(
            !buttons.contains(&DeadEndButton::OpenInTerminal),
            "{kind:?} without a screen: {buttons:?}"
        );
    }
}

#[test]
fn a_dsh_thread_with_the_tui_profile_offers_open_in_terminal_on_its_dead_end_card() {
    let home = TestHome::new("dead-end-tui");
    home.make_the_screen();
    assert_eq!(
        state_buttons(DeadEnd::DidNotOpen, "dsh", false, false, true),
        vec![DeadEndButton::TryAgain, DeadEndButton::OpenInTerminal]
    );
}

#[test]
fn slash_commands_of_dsh_s_screen_are_offered_only_where_the_profile_exists() {
    let _home = TestHome::new("slash-none");
    let talk = Talk { who: "dsh".into(), ready: true, ..Talk::default() };
    let rows = offers(&talk, &[], "set", 40);
    assert!(
        rows.iter().all(|row| matches!(row, Offer::TerminalOnly(away) if !away.terminal)),
        "rows say the screen is not there: {rows:?}"
    );
    drop(_home);

    let home = TestHome::new("slash-tui");
    home.make_the_screen();
    let rows = offers(&talk, &[], "settings", 8);
    assert_eq!(rows[0].badge(), Some("Open in Terminal"));
}
