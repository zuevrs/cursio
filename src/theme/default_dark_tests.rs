//! The dark look that a new person gets (`Theme::dark`, the scheme `dark`, "Cursio Dark"): a person who chose it has its id in the saved settings, so the id and the name stay,
//! the id still finds the scheme, and the window wears what `Theme::dark` writes out. How it looks is not held here.

use super::*;

#[test]
fn the_default_dark_look_keeps_its_id_and_its_name_so_that_a_saved_choice_finds_it() {
    let scheme = schemes::default_for(Appearance::Dark);
    assert_eq!((scheme.id, scheme.name), ("dark", "Cursio Dark"), "the id and the name stay: a person who chose the look gets it again");
    assert_eq!(schemes::find("dark").map(|found| found.id), Some("dark"));
    assert_eq!(Theme::from_scheme(scheme), Theme::dark(), "the window wears the colours that `Theme::dark` writes out");
}
