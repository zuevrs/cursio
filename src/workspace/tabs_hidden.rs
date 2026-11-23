//! The third word of `tabs_hide`, `hidden` (his A1046b, 2026-11-21): the tabs hide as they do with `auto`, and the pointer is taken out of it. With `auto` the pointer at the edge of the window brings the list's
//! drawer or the strip (`sidebar_hide.rs`, `strip_hide.rs`); with `hidden` the pointer at the edge does nothing at all, so what is drawn is the window's bar and its panes until a hand asks. Both are fed the pointer
//! as one that is never at the edge (`hear_pointer`, `hear_strip_pointer`); everything else is the machinery of `auto`, which is why a third word costs this file and not a third copy of the rule.
//!
//! The hands that bring the tabs back are the palette's `Reveal the tabs` (`reveal_the_tabs`, below), the View menu's `Show or Hide Tab List` (`on_toggle_tab_list`: it brings the strip or the drawer, and puts it
//! away when it is up), F6 for the list's drawer (`go_to_area`, where the list is an area of its own while it hides) and a swipe of two fingers for the list (`swipe_mode`: on whatever `sidebar_swipe` says,
//! as with `auto`). A person who chose `hidden` is never locked out: the palette is on the bar, which the setting leaves alone, and its row says the way back in a line (`terminal_page::hidden_words`).
//! What the View menu's line, F6 and the swipe brought stays until Escape, a press in a pane or the same door puts it away (`sidebar::hide::Cause::Hand`). What `Reveal the tabs` brought is a PEEK (b3171, Rex's
//! `Reveal Toolbar`): it goes by itself after three seconds (`sidebar::hide::PEEK`), unless the pointer is in it (then it is the pointer's, as with `auto`); Escape and a press in a pane put it away at once.
//! Both are the rule of `auto`'s drawer and nothing is made up: the three seconds are what his survey says of Rex's `Reveal Toolbar` (A1065b). The edge itself is the rule's with a depth of nothing (`Reach::edge`),
//! so the pointer at the edge of the window brings nothing, but the pointer in a drawer that a hand or a peek brought is read as it is with `auto`.

use super::*;
use crate::config::TabsHide;

impl Workspace {
    /// Whether the palette offers `Reveal the tabs`: the tabs are `hidden` and neither the list's drawer nor the strip is on show. Said wherever the tabs stand, as the other words of the setting are.
    pub(super) fn reveal_is_offered(&self) -> bool {
        self.config.tabs_hide == TabsHide::Hidden && !self.sidebar.hiding.drawer.is_up() && !self.strip_is_up()
    }

    /// `Reveal the tabs`: the list's drawer comes where the tabs are in the list, and the strip where they are along the top or the foot, for a PEEK (b3171, Rex's `Reveal Toolbar`): they go by themselves
    /// `sidebar::hide::PEEK` (three seconds) after they came. A pointer that comes into them keeps them, as it does with `auto` (it goes 400 ms after the pointer has left the drawer, at once when the pointer is past the
    /// margin of the strip), and Escape and a press in a pane put them away at once. It only looks: the doors that bring the tabs and keep them are the View menu's line, F6 and the swipe (`Cause::Hand`).
    pub(super) fn reveal_the_tabs(&mut self, cx: &mut Context<Self>) {
        let now = widgets::now();
        if self.strip_hides() {
            self.sidebar.hiding.strip.drawer.peek(now);
            self.arm_the_strip_timer(cx);
            cx.notify();
        } else if self.tabs_hide_on() {
            self.sidebar.hiding.drawer.peek(now);
            self.arm_the_drawer_timer(cx);
            cx.notify();
        }
    }
}
