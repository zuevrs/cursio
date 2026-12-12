//! What the card of a first Thread says of an install of Cursio's own that has brought nothing for a minute (`start_card::how_far`, `Fetch::idle`): the line it had, and after it how long
//! nothing new has come. The words are not pinned: the tests ask for the line as it is without the news and as it is with it.

use crate::adapters::{COUNT_FROM, STILL_FROM, install_time};
use crate::chat_ui::start_card::{Fetch, how_far};

fn fetch(secs: Option<u32>, bytes: Option<u64>, idle: Option<u32>) -> Fetch {
    Fetch { who: "Claude Code".into(), place: None, whole: true, mb: 197, secs, bytes, idle }
}

#[test]
fn an_install_that_brought_nothing_for_a_minute_says_so_after_the_line_it_had() {
    for bytes in [None, Some(8u64 << 20)] {
        let plain = how_far(&fetch(Some(125), bytes, None));
        assert_eq!(how_far(&fetch(Some(125), bytes, Some(STILL_FROM - 1))), plain, "less than a minute at one size says nothing more");
        let told = how_far(&fetch(Some(125), bytes, Some(STILL_FROM)));
        assert!(told.starts_with(&plain) && told.len() > plain.len(), "the line it had, and then what it has not had: {told}");
        assert!(told.contains(&install_time(STILL_FROM)), "for how long: {told}");
        assert_ne!(how_far(&fetch(Some(125), bytes, Some(STILL_FROM + 1))), told, "and the seconds of that go on");
    }
}

#[test]
fn the_card_that_has_not_begun_to_count_says_nothing_of_a_wait() {
    assert_eq!(how_far(&fetch(None, None, Some(600))), how_far(&fetch(None, None, None)));
    assert_eq!(how_far(&fetch(Some(COUNT_FROM - 1), None, Some(600))), how_far(&fetch(Some(COUNT_FROM - 1), None, None)), "the count begins at the third second");
}
