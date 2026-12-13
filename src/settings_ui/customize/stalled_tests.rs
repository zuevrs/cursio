//! A read of Customize that never ends (a folder of an agent on a mount that does not answer): the page says that it reads, says after fifteen seconds that it takes longer than expected and
//! has `Try again`, which lets the read that stands still go and asks once more. Nothing is asked again by itself. The folders that the page looks at are a home that the test made, and
//! the read that stands still is the stand-in of `read_later`, which never returns.

use super::tests::Stand;
use super::*;
use crate::controls::SLOW_AFTER;
use crate::read_later::stood;
use crate::settings_ui::window_tests::{click, drawn, settings_window};
use crate::testkit::steps::wait;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_read_that_never_ends_says_so_after_fifteen_seconds_and_try_again_reads_it_once_more(cx: &mut TestAppContext) {
    let stand = Stand::new("stalled");
    stand.skill(".claude", "review", "Reads a change");
    // The folders do not answer: what the page asks of them never returns, and it has no list to show meanwhile.
    let _stalled = stood::hold();
    let before = stood::asked();
    let (_guard, handle, _view) = settings_window(cx, Page::Customize, &Config::default());
    cx.run_until_parked();
    let boxes = drawn(cx, handle);
    let first = stood::asked();
    assert!(first > before, "the page asked for its list");
    assert!(boxes.has("customize-loading"), "the page says that it reads");
    assert!(!boxes.has("customize-loading-hint") && !boxes.has("customize-try-again"), "and has no more to say at first");
    // The time is up: the block says so, and has the button that asks again; nothing is asked again by itself.
    wait(cx, SLOW_AFTER);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-loading-hint"), "it says that it takes longer than expected");
    assert!(boxes.has("customize-try-again"), "and has Try again");
    assert_eq!(stood::asked(), first, "nothing was asked again by itself");
    click(cx, handle, "customize-try-again");
    cx.run_until_parked();
    let boxes = drawn(cx, handle);
    assert_eq!(stood::asked(), first + 1, "Try again lets the read that stands still go and asks for the list once more");
    assert!(!boxes.has("customize-try-again"), "the new read has only begun");
}
