//! The profiles of an agent whose two forms are profiles of one program (`VendorSpec::profile_forms`): which card has them, and that what they say is what the card's own lines say, so that a profile cannot be
//! renamed in one place and left in the other. What the window does with them is held by `sessions::dsh_screen_tests` and the tests of the doors of a pane.

use super::*;
use crate::sessions::Product;

#[test]
fn dsh_is_the_one_card_whose_forms_are_profiles() {
    for id in VendorId::ALL {
        assert_eq!(id.spec().profile_forms.is_some(), id == VendorId::Dsh, "{id:?}");
    }
}

#[test]
fn what_the_profiles_say_is_what_the_cards_own_lines_say() {
    let card = VendorId::Dsh.spec();
    let forms = card.profile_forms.expect("dsh's forms are profiles");
    assert_eq!(card.default_acp_command.map(str::to_string), Some(format!("{} {} {}", card.tui_binary, forms.flag, forms.thread)), "the Thread's line");
    assert_eq!((forms.screen_command)(), format!("{} {} {}", card.tui_binary, forms.flag, forms.screen), "the screen's line");
    assert_eq!(card.session.resume_words.to_vec(), vec![card.tui_binary, forms.flag, forms.screen, "--resume"], "going back to a session in the screen");
}

#[test]
fn a_profile_that_the_person_made_for_something_else_is_no_form() {
    let forms = VendorId::Dsh.spec().profile_forms.expect("dsh's forms are profiles");
    assert!(forms.is_a_form("acp") && forms.is_a_form("tui"));
    for other in ["sdk", "web", "headless", "work", "", "ACP", "acp "] {
        assert!(!forms.is_a_form(other), "{other:?}");
    }
}

#[test]
fn the_screen_of_an_agent_whose_forms_are_profiles_is_what_its_card_types_and_every_other_screen_is_its_program() {
    assert_eq!(Product::Dsh.terminal(None), Some(crate::vendors::dsh::screen_command()));
    for product in Product::all().iter().copied().filter(|product| *product != Product::Dsh) {
        assert_eq!(product.terminal(None).as_deref(), Some(product.key()), "{product:?}");
        assert!(product.has_screen(true) && product.has_screen(false), "{product:?}: a screen wherever its program is");
    }
    assert!(!Product::Dsh.has_screen(false), "a screen that the person makes is looked for on this computer only");
}
