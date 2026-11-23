//! The queue of `cursio://` links (`open_paths::hand_over_urls`): what the system hands over before the window listens is kept, in order and not without end,
//! and what it hands over after goes straight through. A refused link is queued as well, for the window to say why.

use crate::deeplink::{Link, Refusal};
use crate::open_paths::{MOST_LINKS_WAITING, hand_over_urls, listen_links};
use futures::channel::mpsc::unbounded;

/// The queue is one for the whole process, so the tests that use it are one test. It hands over no address of a file: the queue of paths is another one, with a
/// test of its own that reads it whole.
#[test]
fn links_handed_over_before_the_window_listens_are_kept_in_order_up_to_a_few_and_then_go_straight_through() {
    hand_over_urls(&[
        "https://example.com/not-ours".to_string(),
        "cursio://prompt?text=first".to_string(),
        "cursio://run?cmd=ls".to_string(),
    ]);
    for number in 0..MOST_LINKS_WAITING + 4 {
        hand_over_urls(&[format!("cursio://prompt?text=more{number}")]);
    }
    let (to_the_window, mut heard) = unbounded();
    listen_links(to_the_window);
    hand_over_urls(&["cursio://review?url=https%3A%2F%2Fgithub.com%2Facme%2Fwidgets%2Fpull%2F7".to_string()]);
    let mut got = Vec::new();
    while let Ok(handed) = heard.try_recv() {
        got.push(handed);
    }
    assert_eq!(got[0], Ok(Link::Prompt("first".to_string())), "what came first is first");
    assert_eq!(got[1], Err(Refusal::Unknown), "a link that is refused is queued as well, so that the window says why");
    assert_eq!(got[2], Ok(Link::Prompt("more0".to_string())));
    assert_eq!(got.len(), MOST_LINKS_WAITING + 1, "no more than {MOST_LINKS_WAITING} are kept for a window that is not there, and the one after goes through");
    assert_eq!(got[MOST_LINKS_WAITING - 1], Ok(Link::Prompt(format!("more{}", MOST_LINKS_WAITING - 3))), "the ones over the number are lost, not the first ones");
    assert_eq!(got[MOST_LINKS_WAITING], Ok(Link::Review { owner: "acme".to_string(), repo: "widgets".to_string(), number: 7 }));
}
