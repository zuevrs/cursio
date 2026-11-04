//! What the banner over the panes of a computer says while the connection to it is being mended (`build134_rex_small_words`, row 12 of Rex's 40 small
//! things: "Sessions stay open while Rex reconnects"): what is not lost, said only as far as `session::resume` makes it true. The connection of the
//! window dropping stops nothing on the computer; when the window finds the server it knew every pane asks for its screen again and shows where its
//! program is (also one that has ended); a server that is not the one it knew has no panes, so the sentence says `if the server there is still up`.

use super::*;
use crate::session::Condition;

#[test]
fn the_banner_of_a_mended_connection_says_what_stays_and_only_where_it_is_true() {
    let (headline, rest, button) = link_words("devbox", &Condition::Mending { tries: 1 }).expect("a banner");
    assert_eq!(headline, "Lost the connection to devbox. Reconnecting (try 1).");
    assert_eq!(button, "Reconnect now");
    // The old words stay, and the new ones are conditional on the server being the one the window knew.
    assert!(rest.starts_with("Typing is paused: nothing you type now is sent. What runs there is not stopped by this"), "{rest}");
    assert!(rest.contains("if the server there is still up, each pane catches up with its program"), "{rest}");
    assert!(!rest.contains('!') && !rest.contains("lost nothing") && !rest.contains("nothing is lost"), "{rest}");
}

#[test]
fn what_is_said_of_the_panes_is_not_said_when_it_is_not_being_mended() {
    // A connection that is up has no banner, and one that needs a person says what to do and promises nothing about the panes.
    assert_eq!(link_words("devbox", &Condition::Up), None);
    let stuck = Condition::Stuck { short: "host key changed", said: "Find out first.".into() };
    let (_, rest, _) = link_words("devbox", &stuck).expect("a banner");
    assert_eq!(rest, "Find out first.");
    // The name of a computer is the person's own and goes into the headline whole, whatever it is made of.
    let strange = format!("{} {}", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}", "x".repeat(5_000));
    let (headline, rest, _) = link_words(&strange, &Condition::Mending { tries: 2 }).expect("a banner");
    assert!(headline.starts_with("Lost the connection to ") && headline.ends_with(". Reconnecting (try 2)."), "the headline is built around the name");
    assert!(rest.contains("catches up with its program"), "the rest does not depend on the name");
}
