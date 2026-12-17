//! A press that ends the pick. While a pick is on the page is the picker's: it takes its own mouse and its keys, and the window's own controls are what is left to the person. One who goes to use one of
//! them (a tab, the pill of the corner, the address, another pane) has stopped picking, and a pick that stays on behind that is a state that nothing shows: the button stays lit in a card that may be out of
//! sight, and the page eats its clicks when the card comes back. So a press that comes up anywhere but on the page ends the pick, as Escape does (`annotate_end`).
//!
//! The page is the system's and not the window's: a press on it is told by the system's watch of presses (`web::Event::Pressed`) and never comes to the window's own input, so what the window's input
//! hears of a press is a press on its own controls. One listener of the window (`native_sentinel`) takes the lifts of the left button before any control does, and the end is decided only AFTER the press went
//! through the controls (`cx.defer_in`): the pick button has done what it does by then (it ends the pick, which is the person's own end and is not said to be a press elsewhere, and it does not start
//! it again) and what is still on is what nothing else ended. Shift-clicks on the page are the page's, so a pick that Shift keeps on is not touched by them.

use super::*;

/// What the window's log says when a press outside the page ended the pick, between the line of the pick turned on and the two of its end (`native_reconcile`): a line in lower case with no
/// punctuation, as the log's own words are, so that the next window of his tells which of the ways to end a pick ended it.
pub(super) const ENDED_BY_A_PRESS: &str = "pick ended by a press outside the page";

impl Workspace {
    /// A lift of the left button came to the window while a pick was on, at `at`: unless it is over the page (the stand-in of a window test sends the page's own presses too, and they are the page's),
    /// the pick ends, the foot says so, and the window's log says what ended it. A pick that something else ended meanwhile (the button, Escape) is not ended twice.
    pub(super) fn native_pick_lifted(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, cx: &mut Context<Self>) {
        if !self.browser.annotate.is_on() {
            return;
        }
        // The page is where the system's view is: a page of a chosen width leaves the pane's ground at its sides, and a press there is not on it.
        let (left, top, width, height) = self.native_page_place();
        let (x, y) = (f32::from(at.x), f32::from(at.y));
        if self.browser_shown() && x >= left && x < left + width && y >= top && y < top + height {
            return;
        }
        self.annotate_end(cx);
        self.browser_say(tr!(annotating::STOPPED_ELSEWHERE).to_string(), Notice::Info, cx);
        window_says(ENDED_BY_A_PRESS);
    }
}
