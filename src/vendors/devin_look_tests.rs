//! The look of Devin CLI (the card of Devin, its sixth part): the mark that tells it in a tab, and the words it is shown under. Nothing here is a colour that was guessed: no icon of
//! Devin is on the Mac that this card was made on, so the mark has no colour of its own and is drawn in the colour of the text, as a mark whose original has none is, and its card
//! says so in `source`. The colours of its effort card are the card's own (`effort_look_tests` holds them apart from every other agent's).

use super::{MarkInk, VendorId};

fn devin() -> &'static super::VendorSpec {
    VendorId::Devin.spec()
}

#[test]
fn the_mark_of_devin_has_no_colour_of_its_own_and_its_card_says_why() {
    assert_eq!(devin().mark.ink, MarkInk::Mono, "a colour that was not sampled from its original icon is not made up");
    assert!(devin().mark.source.contains("not sampled"), "{:?}", devin().mark.source);
    assert_eq!(devin().logo, "cursio/logo-devin.svg", "the one-colour logo that the Agents page and the tabs have always shown for it");
    assert_eq!(super::by_logo(devin().logo), Some(VendorId::Devin), "the tile that is handed the logo asks the card of Devin how it is inked");
}

#[test]
fn devin_is_shown_under_its_own_name_and_the_chip_says_the_same() {
    assert_eq!((devin().display_name, devin().chip_label), ("Devin", "Devin"));
    // The words of the rows that start it: its own screen is `Devin`, and the Thread beside it is `Devin (ACP)`.
    assert_eq!(super::by_key("Devin (ACP)"), Some(VendorId::Devin));
    for shown in [devin().display_name, devin().chip_label] {
        assert!(!shown.contains("CLI") && !shown.contains("Cognition"), "{shown}: the name a person says, with no vendor and no program word");
    }
}

#[cfg(feature = "gui")]
#[test]
fn a_tab_that_runs_devin_wears_the_mark_of_its_card_in_the_colour_of_the_text() {
    assert_eq!(crate::mark::auto_logo("Devin"), Some(devin().logo));
    assert_eq!(crate::mark::auto_logo("devin-cli"), Some(devin().logo));
    assert_eq!(crate::mark::agent_of("my devin"), Some(VendorId::Devin), "a name that has the word is the card's");
    assert_eq!(crate::mark::auto_rgb("devin"), crate::workspace::SHELL_GREY, "the number of a mark with no colour is the grey of a shell");
    let face = crate::widgets::Face::Logo(devin().logo);
    assert_eq!(crate::mark::ink_of(&face, crate::widgets::Tint::from(crate::mark::auto_rgb("devin"))), MarkInk::Mono);
}
