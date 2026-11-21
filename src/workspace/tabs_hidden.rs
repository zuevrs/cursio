//! The third word of `tabs_hide`, `hidden` (his A1046b, 2026-11-21): the tabs hide as they do with `auto`, and the pointer is taken out of it. With `auto` the pointer at the edge of the window brings the list's
//! drawer or the strip (`sidebar_hide.rs`, `strip_hide.rs`); with `hidden` the pointer at the edge does nothing at all, so what is drawn is the window's bar and its panes until a hand asks. Both are fed the pointer
//! as one that is never at the edge (`hear_pointer`, `hear_strip_pointer`); everything else is the machinery of `auto`, which is why a third word costs this file and not a third copy of the rule.
//!
//! The hands that bring the tabs back are the palette's `Reveal the tabs` (`reveal_the_tabs`, below), the View menu's `Show or Hide Tab List` (`on_toggle_tab_list`: it brings the strip or the drawer, and puts it
//! away when it is up), F6 for the list's drawer (`go_to_area`, where the list is an area of its own while it hides) and a swipe of two fingers for the list (`swipe_mode`: on whatever `sidebar_swipe` says,
//! as with `auto`). A person who chose `hidden` is never locked out: the palette is on the bar, which the setting leaves alone, and its row says the way back in a line (`terminal_page::hidden_words`).
//! What a hand brought stays until Escape, a press in a pane or the same door puts it away (`sidebar::hide::Cause::Hand`); how Rex Beta puts its own revealed bar away again is not known (the data marks
//! it `?`), so this is the rule of `auto`'s by-hand drawer and nothing is made up.

use super::*;
use crate::config::TabsHide;

impl Workspace {
    /// Whether the palette offers `Reveal the tabs`: the tabs are `hidden` and neither the list's drawer nor the strip is on show. Said wherever the tabs stand, as the other words of the setting are.
    pub(super) fn reveal_is_offered(&self) -> bool {
        self.config.tabs_hide == TabsHide::Hidden && !self.sidebar.hiding.drawer.is_up() && !self.strip_is_up()
    }

    /// `Reveal the tabs`: the list's drawer comes where the tabs are in the list, and the strip where they are along the top or the foot. It is a hand's door, so what it brings stays until it is put away.
    /// It only brings: the one that comes and goes is the View menu's line.
    pub(super) fn reveal_the_tabs(&mut self, cx: &mut Context<Self>) {
        if self.strip_hides() {
            self.sidebar.hiding.strip.drawer.bring();
            cx.notify();
        } else if self.tabs_hide_on() {
            self.bring_the_drawer(cx);
        }
    }
}
