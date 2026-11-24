//! Which titles of a call name the picture of a page (`page_picture::names_a_page_picture`): the one that a browser tool took, from whichever server the tool came, and never the picture of the screen.

use crate::chat_ui::page_picture::names_a_page_picture;

#[test]
fn the_call_of_the_puppeteer_server_that_takes_a_picture_of_a_page_is_one_and_a_picture_of_the_screen_still_is_not() {
    let missed: Vec<&str> = [
        "mcp__puppeteer__puppeteer_screenshot",
        "mcp__plugin_puppeteer_puppeteer__puppeteer_screenshot",
        "puppeteer: puppeteer_screenshot",
        "Tool: puppeteer/puppeteer_screenshot",
        "puppeteer_puppeteer_screenshot",
        "Puppeteer_Screenshot",
    ]
    .into_iter()
    .filter(|title| !names_a_page_picture(title))
    .collect();
    assert!(missed.is_empty(), "these take a picture of a page and are not taken for it: {missed:?}");
    let taken: Vec<&str> = [
        "mcp__cursio__screen_screenshot",
        "screen_screenshot",
        "mcp__screenshot__take_screenshot",
        "Read puppeteer_screenshot.png",
        "mcp__puppeteer__puppeteer_navigate",
    ]
    .into_iter()
    .filter(|title| names_a_page_picture(title))
    .collect();
    assert!(taken.is_empty(), "these are no picture of a page and are taken for one: {taken:?}");
}
