//! The buttons of the card's foot are the quiet family of a row's button (`build_rail_card_inside_one_look`, his A992a and A992b: Open, Stop and Seen looked so-so, three filled
//! boxes with a word and a cap, and Stop's square was red at rest). They are `agent_row::action_button`, written once, read here by their probe names: the quiet ink at rest, no
//! colour of their own under the pointer, and Stop alone takes danger, only while the pointer is on it.

use super::card_words::drawn_card;
use super::*;
use crate::agent_row;
use crate::theme::Appearance;

#[gpui_kit::test]
fn the_buttons_of_the_foot_are_the_quiet_family_of_a_row_by_their_names(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let theme = Theme::new(Appearance::Dark);
    // A card that is done has Open and Seen; one that works has Open and Stop. Every one is `agent_row::action_button`, written once: the quiet ink at rest, no colour of its own
    // under the pointer, and Stop alone takes the colour of what it does (danger) only while the pointer is on it. What each draws is what the recipe said it drew.
    let done = plain_card(agent(1, Look::Done));
    let seen = drawn_card(cx, &done, &["rail-card", "rail-open", "rail-seen", "rail-seen-key"]);
    let inks = agent_row::inks_drawn();
    assert_eq!(inks.get("rail-open").copied(), Some((theme.text_dim, None)), "Open is quiet at rest and stays quiet under the pointer");
    assert_eq!(inks.get("rail-seen").copied(), Some((theme.text_dim, None)), "Seen is quiet too");
    assert!(!seen.has("rail-stop"), "a card that is done has no Stop: {:?}", seen.0.keys().collect::<Vec<_>>());
    let working = plain_card(agent(2, Look::Working));
    let seen = drawn_card(cx, &working, &["rail-card", "rail-open", "rail-stop"]);
    let inks = agent_row::inks_drawn();
    assert_eq!(inks.get("rail-stop").copied(), Some((theme.text_dim, Some(theme.danger))), "Stop is quiet at rest and takes danger only while the pointer is on it");
    assert!(!seen.has("rail-seen") && !seen.has("rail-seen-key"), "a card that works has no Seen and no cap for it: {:?}", seen.0.keys().collect::<Vec<_>>());
    // They stand against each other and none is a box: Stop is a picture of one size, and Open says where it goes in words (`Open Thread`), so it is as high as the picture and as wide as
    // its words need. MENDED to the new fact (the card that is about the answer): Open was a picture of one size as well.
    let (open, stop) = (seen.of("rail-open"), seen.of("rail-stop"));
    assert!(is(right(open) - stop[0], 0.0), "Stop stands against Open: {open:?} then {stop:?}");
    assert!(is(stop[2], f64::from(agent_row::BUTTON)) && is(stop[3], f64::from(agent_row::BUTTON)), "{stop:?}");
    assert!(is(open[3], f64::from(agent_row::BUTTON)) && open[2] > agent_row::BUTTON, "{open:?}");
    rail::clear_slot_controls();
}
