//! What the window knows of whether it can be seen and whether it has the keyboard, and what that makes of the Terminals in it.
//!
//! A shell in a tab behind the one in front, or one that nobody can look at in its own tab (a zoom leaves it out, a float is put away, the Board lies over the tab), was told that nobody looks at it (`tune_history_looking`). The window is the other half. One that cannot be seen (covered by other windows,
//! minimised, hidden, on another Space or on a display that sleeps) is drawn by nobody: the system asks it for no frame until it can be seen again, so what a pane in front asks of it, for
//! each look at what its program prints, is asked of nothing, and the pane is as much out of sight as a pane in a tab behind. A window that can be seen but has not the keyboard is looked at
//! from the side, if at all, and the toolkit draws its animations at about thirty a second at most: its panes in front are told to take in what the program prints at that pace (`Terminal::set_aside`).
//! A window of Windows that other windows cover is still one that can be seen, since the system gives no word of the covering: it has no keyboard, which is all that is known of it.
//!
//! The window is told by the system when either changes, and looks itself once a second and at each change of tab, so that a word that was not said does not leave its panes where they were.
//! Only the printing is slowed. A bell, a notice, a question, the end of a command, a title, a folder and the end of a program are told as for a pane in front, and a Thread is never told that it
//! is out of sight: what its program prints is the conversation, and it keeps its own rules for being out of sight (`ChatView::set_in_front`).

use super::*;

/// What the window knows of itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct WindowSight {
    /// The system said that the window cannot be seen. Until it says so the window is taken to be seen.
    hidden: bool,
    /// The window has had the keyboard at some look. A window that was never given it (one that is made while the person is in another program, and one that a test makes) is not taken
    /// to have lost it.
    keyed: bool,
    /// The window has not the keyboard now.
    elsewhere: bool,
    /// The Board lay over the panes when they were last told where they stand because of it (`Workspace::keep_panes_told_of_the_board`).
    covered: bool,
}

impl WindowSight {
    /// What a look at `window` shows. Whether it differs from what was known is given back.
    pub(super) fn look(&mut self, window: &Window) -> bool {
        let before = *self;
        let keyboard = crate::notify::window_active(window);
        self.hidden = !window.is_visible();
        self.keyed |= keyboard;
        self.elsewhere = !keyboard;
        *self != before
    }

    /// Whether the window can be seen, which is a pane's standing in it where it is in the tab in front.
    pub(super) fn seen(self) -> bool {
        !self.hidden
    }

    /// Whether a person can see the window and has the keyboard in another one.
    pub(super) fn aside(self) -> bool {
        self.keyed && self.elsewhere && !self.hidden
    }

    /// Tells the Terminal of a pane where it stands: in front when the pane is drawn in the tab in front of a window that can be seen, aside when that window has not the keyboard, out of sight
    /// otherwise. A pane that shows a Thread stands in front whatever the window is, and is never aside.
    pub(super) fn tell(self, terminal: &Entity<Terminal>, drawn: bool, shows_thread: bool, cx: &mut Context<Workspace>) {
        let in_front = (drawn && self.seen()) || shows_thread;
        let aside = in_front && !shows_thread && self.aside();
        terminal.update(cx, |terminal, cx| {
            terminal.set_in_front(in_front, cx);
            terminal.set_aside(aside);
        });
    }
}

impl Workspace {
    /// What tells the window that it can or cannot be seen, and that it has or has not the keyboard. Both are kept for as long as the window is.
    pub(super) fn watch_window_sight(window: &mut Window, cx: &mut Context<Self>) -> Vec<Subscription> {
        Self::start_reviews(cx);
        vec![
            cx.observe_window_visibility(window, |this, _, window, cx| this.window_sight_moved(window, cx)),
            cx.observe_window_activation(window, |this, window, cx| this.window_sight_moved(window, cx)),
        ]
    }

    /// A look at the window: what it shows of whether it can be seen and has the keyboard is what the panes are told at their next telling. Whether it differs from what was known is given back.
    pub(super) fn look_at_window(&mut self, window: &Window) -> bool {
        self.sight.look(window)
    }

    /// The system said that the window can or cannot be seen, or has or has not the keyboard: the panes are told at once, so that a window that comes back asks for what it was not
    /// told of while it was away, and one that went away stops being told of each look.
    fn window_sight_moved(&mut self, window: &Window, cx: &mut Context<Self>) {
        if crate::notify::window_active(window) && window.is_visible() {
            self.review_front(cx);
            self.catch_up_reviews(cx);
        }
        if self.look_at_window(window) {
            self.tell_the_panes_where_they_stand(cx);
        }
    }

    /// The panes of the tab in front that a person can look at. A tab's panes run whether or not they are drawn, but only these can be looked at: the Board is a panel over every one of them
    /// (they are laid out and drawn under it), a zoom gives the zoomed pane all the room and the others none (`Node::layout_zoomed`), and a float that is put away is a chip of the strip and no
    /// pane (`float/minimize.rs`). A pane that is not known to be left out counts as drawn, whatever else lies over it (a float, a panel that fills the window): it is told that it is out of
    /// sight only where it surely is.
    pub(super) fn panes_in_sight(&self) -> Vec<PaneId> {
        if self.overview.is_some() {
            return Vec::new();
        }
        let Some(tab) = self.tabs.get(self.active) else { return Vec::new() };
        let mut drawn = match layout::keep_zoom(tab.zoomed, &tab.root) {
            Some(zoomed) => vec![zoomed],
            None => tab.root.leaves(),
        };
        drawn.extend(self.float.drawn(tab.id).map(|float| float.pane));
        drawn
    }

    /// The panes are told where they stand in the frame that finds the Board come or gone, whichever way it came or went: it is opened and ended in more than one place (`open_overview`,
    /// `end_overview`, the settling of its keyboard), and a pane that is told late is one in front that asks for a drawing once a second, or one under the Board that asks for each look.
    pub(super) fn keep_panes_told_of_the_board(&mut self, cx: &mut Context<Self>) {
        let covered = self.overview.is_some();
        if std::mem::replace(&mut self.sight.covered, covered) != covered {
            self.tell_the_panes_where_they_stand(cx);
        }
    }

    /// Tells each pane's Terminal where it stands (`WindowSight::tell`), as `tune_history_looking` does at its looks, and nothing else.
    pub(super) fn tell_the_panes_where_they_stand(&mut self, cx: &mut Context<Self>) {
        let drawn = self.panes_in_sight();
        let sight = self.sight;
        for (id, pane) in self.panes.iter() {
            sight.tell(&pane.terminal, drawn.contains(id), pane.chat.is_some(), cx);
        }
    }
}
