//! A setting that a block of its page draws inside itself (`Item::Within`, b5001): a search lists it as it lists a row, with its words and its group, and the page lays nothing out for it.

use super::*;

#[test]
fn a_setting_that_a_block_draws_is_found_by_a_search_as_a_row_is_and_in_the_place_it_has_on_the_page() {
    let items = vec![
        Item::Block { label: "A block", words: "block", body: div().into_any_element() },
        Item::Within { title: "Inside it", detail: "says what it does".to_string(), words: "inside words" },
        Item::Advanced(Advanced {
            id: "group",
            open: false,
            header: div().into_any_element(),
            items: vec![Item::Within { title: "Inside a group", detail: String::new(), words: "grouped" }],
        }),
    ];
    let mut seen = Vec::new();
    searchable(&items, None, &mut seen);
    assert_eq!(
        seen,
        [
            ("A block", String::new(), "block", None),
            ("Inside it", "says what it does".to_string(), "inside words", None),
            ("Inside a group", String::new(), "grouped", Some("group")),
        ]
    );
}
