//! The words that a message shows, as the find looks for them in the text that the window draws (`plain_seen`): what Copy gives, but for the address of a link, which is written in the message and
//! not drawn.

use super::*;

#[test]
fn the_address_of_a_link_is_left_out_where_copy_keeps_it() {
    let markdown = "see [the docs](https://example.com/x) now";
    assert_eq!(plain_seen(markdown), "see the docs now");
    assert!(plain_of(markdown).contains("https://example.com/x"), "Copy gives the address after the words of the link");
}

#[test]
fn everything_else_is_as_copy_gives_it() {
    let markdown = "# Title\n\n- one *two*\n- `three`\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```rust\nlet x = 1;\n```";
    assert_eq!(plain_seen(markdown), plain_of(markdown));
}
