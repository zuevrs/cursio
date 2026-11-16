//! The field under `What` of New automation says what goes in it (b1895, his A615): it said only `Optional`, which its neighbour `Optional, like ~/app` said
//! better. The example is something the form offers itself: the words of a card of the empty page, which an agent is asked when that card is clicked.

use super::*;

#[test]
fn the_hint_of_the_prompt_field_gives_an_example_that_a_card_of_the_page_offers() {
    assert_ne!(PROMPT_HINT, "Optional", "a bare word says nothing of what goes in");
    let example = PROMPT_HINT.strip_prefix("Optional, like ").expect("it is written as its neighbour `Optional, like ~/app` is written");
    assert!(TEMPLATES.iter().any(|template| template.about.starts_with(example)), "the example is the start of what a card of the empty page asks an agent: {example}");
}
