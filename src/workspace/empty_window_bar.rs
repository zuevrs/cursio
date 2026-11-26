//! The window with no tab keeps more than its card (`build156_when_things_go_away`, D1 to D3; the owner's A574 «и когда табов нет - есть страница с предложением
//! создать», after Tern, which says `Every tab closed.` and keeps its whole top bar, and Rex, which keeps its list's head over `No Sessions`).
//!
//! D1: the first thing the window says is what happened, in Tern's words, and a quiet button gives the tab that was closed back (the key and the palette's line of the
//! same name were the only way; a person who has just closed the last tab looks for a button). D2: the bar stays. Its buttons that have a door in a window with no
//! tab are the Sessions button (the one search, narrowed to the sessions: the panel of them is not drawn here, and a button that toggled it would show nothing), the
//! plus (a new tab, and the list of the tabs that were closed under a right press) and the search; what the person hid stays hidden. The buttons that open what this
//! window does not draw are not in it, so none of them is a click that does nothing: the Board and a new task (sheets that are made from a tab's folder), the files
//! (the panel of a pane's folder), the one menu (the browser, the automations and the like) and the layout of the strip and of the list (there is neither). D3: the
//! first head of the panes that carried the way back for a list that was put away (`one_row.rs`, build149) is not here with no pane, and the bar is the window's own;
//! a tab that comes back takes the row again, with none of this bar's names left.

use super::*;
use crate::keymap::live::{keys_or, tip_keys};

/// The sentence that the window says first, in Tern's words: what happened, before what to do.
pub(super) const EVERY_TAB_CLOSED: &str = tr_const!("Every tab closed.");

/// The quiet button that gives the tab that was closed back, in the words of the palette's line and the menu's (`Command::ReopenClosedTab`).
pub(super) const REOPEN: &str = tr_const!("Reopen closed tab");

impl Workspace {
    /// The window's three buttons in the window with no tab, the rule of the window with tabs (`chrome_pill.rs`): while the key says `hover` they are away at rest and come as one pill at
    /// the top right under the pointer, so the bar keeps no room for them at rest and the room of the pill while it is there (`caption::room`). It is said before the bar is made, which reads
    /// the room, and it gives what draws the pill and its ears. None on a Mac, whose buttons are the system's at the left end of the bar and stay where they are, and where the buttons are not hidden.
    pub(super) fn empty_chrome(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<chrome_pill::Frame> {
        if !crate::caption::windows_window() {
            return None;
        }
        // No head of a pane stands in this window's row, whatever the last frame with tabs wrote of them: the pill is on the middle of the bar's own row.
        self.note_head_row(false, false, &[], None, 0.0);
        self.chrome_frame(window, cx)
    }

    /// The bar of the window with no tab, `bar_h` high, from the traffic lights to the right edge: Sessions, the free part to take the window by, the search, and the
    /// plus. It is the same row that the bar of a window with tabs has (`render_bar`: its room at the left, its gap, its buttons), with the buttons that have a door
    /// here, and a button that the person hid (`chrome_buttons`) is hidden here too.
    pub(super) fn empty_bar(&self, bar_h: f32, window: &Window, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        let hidden = self.config.bar_buttons();
        let pad_left = left_room(window.is_fullscreen(), crate::scale::factor());
        // A menu that is open (the closed tabs under the plus) keeps the tips of the buttons from standing over it, as in the bar of a window with tabs.
        let tips = self.sidebar.menu.is_none();
        let sessions = (!hidden.has("sessions")).then(|| {
            probe::named(
                controls::bar_button("sessions", assets::HISTORY, theme)
                    .when(tips, |button| button.tooltip(widgets::tip(tr!("Sessions"), None, tip_keys("go-to-session", "\u{21e7}\u{2318}S"), theme)))
                    // The panel of the sessions is not drawn in this window: the same sessions are the rows of the one search.
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.run_command(Command::GoToSession, window, cx))),
                || "sessions".to_string(),
            )
        });
        let plus = (!hidden.has("new-tab")).then(|| {
            probe::named(
                controls::bar_button("new-tab", assets::PLUS, theme)
                    .when(tips, |button| button.tooltip(widgets::tip(tr!("New tab"), Some(tr!("Right click: closed tabs")), tip_keys("new-tab", "\u{2318}T"), theme)))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.run_command(Command::NewTab, window, cx)))
                    // The way back for a tab that was closed, with the mouse: the list of them, to pick one from (it says so in a line that does nothing when there is none).
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|this, event: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.open_closed_menu(event.position, window, cx);
                        }),
                    ),
                || "new-tab".to_string(),
            )
        });
        let search = (!hidden.has("palette")).then(|| {
            probe::named(
                controls::bar_button("palette", assets::SEARCH, theme)
                    .when(tips, |button| button.tooltip(widgets::tip(tr!("Search"), None, tip_keys("command-palette", "\u{2318}P"), theme)))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_palette(window, cx))),
                || "palette".to_string(),
            )
        });
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(bar_h))
            .pl(px(pad_left))
            // The three buttons of a Windows window stand over the right end of this row (`caption.rs`), and the search keeps clear of them.
            .pr(px(INSET + crate::caption::room(window)))
            .flex()
            .items_center()
            .gap(px(crate::design::rhythm::BETWEEN_THINGS))
            // The window has no title bar of its own to drag it by: the traffic lights' room and the free part of the bar do the job, as they do with tabs.
            .when(!window.is_fullscreen(), |this| {
                this.child(crate::caption::drags_the_window(div().absolute().top_0().left_0().w(px(pad_left - 8.0)).h_full()))
            })
            .children(sessions)
            .child(probe::named(
                div()
                    .id("empty-bar-free")
                    .flex_1()
                    .h_full()
                    .map(crate::caption::drags_the_window)
                    // The free part of the bar is where the window is dressed: a right press opens Customize View, as it does with tabs.
                    .on_mouse_down(MouseButton::Right, self.customize_on_right_press(cx)),
                || "empty-bar-free".to_string(),
            ))
            // The plus is the last button of the bar, after the search, as it is in the window with tabs (b3931, his A1099c: his picture of Rex Beta's bar has the search, then the plus).
            .children(search)
            .children(plus)
    }

    /// The quiet button that brings the tab that was closed back, under the two that make a new one, with the key of the line of the same name. A window that
    /// remembers no closed tab (the list is empty: a window that was quit empty and opened again, or one whose list was used up) has none: a button that has nothing
    /// to give back would be a click that says `No tab was closed lately` over a window that could have shown the way on.
    pub(super) fn empty_reopen(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if self.closed.is_empty() {
            return None;
        }
        Some(
            probe::named(
                widgets::button("empty-reopen", tr!(REOPEN), widgets::Kind::Quiet, self.theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.run_command(Command::ReopenClosedTab, window, cx)))
                    .children(keys_or("reopen-closed-tab", "\u{21e7}\u{2318}T").map(|keys| div().ml(px(6.0)).opacity(0.7).child(keys))),
                || "empty-reopen".into(),
            )
            .into_any_element(),
        )
    }
}
