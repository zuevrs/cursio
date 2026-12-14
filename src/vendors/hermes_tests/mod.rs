//! What the card of Hermes Agent says (`hermes.rs`) and what each part of it stands on, one file for each part: the card and the lists that
//! read it, its home and files, its sign-in and first hour, its slices, its look, what Windows is said of it and what the real look at 0.23.2 settled.
//!
//! Every test finds the card by a word that a person uses (`by_key("hermes")`) and never names its id, so each one is red where the card is
//! not there. What a test pins is what a saved page or a looked-at turn of the program said, and where a fact is not known the test pins
//! that the card says nothing of it (a value that nobody has seen is never written into a card).

use super::{VendorSpec, by_key};

mod card;
mod door;
mod home;
mod launcher;
mod sign_in;
mod skills;
// Its `/` menu is built by `chat_offer`, which the window has and the session server has not.
#[cfg(feature = "gui")]
mod slash_skills;
mod slices;
mod look;
mod power;
mod windows;
mod unknown;
mod seen;
mod read_numbers;
mod mode_kinds;
mod first_start_screen;
mod failure_words;

/// The card of Hermes Agent, as a word of a person's finds it.
fn hermes() -> &'static VendorSpec {
    by_key("hermes").expect("a card for Hermes Agent in the registry").spec()
}
