//! The swipe that puts the list of vertical tabs away and brings it back (`sidebar_swipe`, build118 t4): the window's side of
//! `crate::sidebar::swipe`, which reads the gesture. The window hears every scroll event of its trackpad in the capture phase, so that no pane
//! that scrolls by the pixel or tells the wheel to its program can hide a swipe from it, and it stops none of them: a swipe is an ordinary
//! scroll to whatever is under the fingers. It tells the reader what it knows of the moment (whether the list is on the screen, a sheet or
//! a menu over the window, a program under the pointer that has the mouse) and does what the reader answers when the fingers lift.
//!
//! The list put away is the window's own memory (`SidebarState::away`): the file's `tabs` key is not changed, a restart has the list back, and
//! while it is away the bar names the tab in front and has the button that brings the list back, as it has with a list that hides itself
//! (`build130_tab_list_one_list`; a window under 480 points has the strip, as it always had). A swipe is one door to it; the first button of the
//! list's head (`hide_toggle`), the palette's `Hide the tab list` and the View menu's line are the others, and `put_the_list_away` is their one
//! rule. Every other door to the layout of the tabs (the button of the bar, the item of the View menu, the palette's two commands) brings the list
//! back before it flips anything, so a person who put it away has a way back that says what it does. The width that was dragged is kept:
//! `SidebarState::width` is written only by the drag of the list's own edge, never by a window that is made another size, so the list comes back as
//! wide as it was (`sidebar_swipe_tests`).
//!
//! It is drawn as the button draws it: the panes glide for `widgets::MOTION` when `widgets::moves()` (`follow_sidebar` sees the width go
//! from 0 to something or the other way about and does it), and none when the system asked for less motion.

use super::*;
use crate::config::SidebarSwipe;
use crate::sidebar::swipe::{Ask, Hand, Phase, Rules};
use crate::sidebar::{self as model};
use alacritty_terminal::term::TermMode;
use gpui_kit::{AnyElement, ScrollDelta, ScrollWheelEvent, TouchPhase, canvas};

impl Workspace {
    /// The ear of the swipe for the frame that is drawn: a layer that paints nothing and puts up one listener of the wheel, and no layer
    /// at all where there is nothing to hear (the gesture is off, or the tabs are along the top), so the setting off costs a window nothing.
    pub(super) fn swipe_ears(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.config.sidebar_swipe == SidebarSwipe::Off || !self.vertical() {
            return None;
        }
        let this = cx.weak_entity();
        Some(
            canvas(
                |_, _, _| {},
                move |_, (), window, _| {
                    window.on_mouse_event(move |event: &ScrollWheelEvent, phase, window, cx| {
                        // Heard before anything below can stop it, and let through: the pane under the fingers scrolls as it did.
                        if phase.capture() {
                            let width = f32::from(crate::scale::viewport(window).width);
                            let _ = this.update(cx, |workspace, cx| workspace.hear_swipe(event, width, cx));
                        }
                    });
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .into_any_element(),
        )
    }

    /// One scroll event of the window: the reader hears it with what the window knows now, and the list goes or comes when it says so.
    fn hear_swipe(&mut self, event: &ScrollWheelEvent, window_width: f32, cx: &mut Context<Self>) {
        let mode = self.config.sidebar_swipe;
        if mode == SidebarSwipe::Off || !self.vertical() {
            self.sidebar.swipe.forget();
            return;
        }
        let (precise, dx, dy) = match event.delta {
            ScrollDelta::Pixels(by) => (true, f32::from(by.x), f32::from(by.y)),
            ScrollDelta::Lines(by) => (false, by.x, by.y),
        };
        let phase = match event.touch_phase {
            TouchPhase::Started => Phase::Started,
            TouchPhase::Moved => Phase::Moved,
            TouchPhase::Ended => Phase::Ended,
            // The system took the gesture and it will not end: what was followed is dropped, as if it never was.
            TouchPhase::Cancelled => {
                self.sidebar.swipe.forget();
                return;
            }
        };
        // What the list would be if it were shown: nothing in a window under `WINDOW_LEAST`, where no gesture begins either.
        let room = self.list_room(window_width);
        // A list that hides itself is "shown" while its drawer is up: the gesture puts the drawer away and brings it (`sidebar_hide.rs`).
        let hides = self.list_hides(window_width);
        let rules = Rules {
            need_alt: mode == SidebarSwipe::WithOption,
            list_shown: if hides { self.sidebar.hiding.drawer.is_up() } else { !self.sidebar.away && room > 0.0 },
            list_width: room,
            here: room > 0.0 && !self.something_is_over() && !self.program_has_the_mouse(event.position, cx),
        };
        let design = crate::scale::design;
        // The reader is written for a list at the left: for one at the right the fingers are seen in a mirror (`sidebar::from_edge`), so a swipe from the
        // right edge towards the left is the swipe that shows the list and one across it towards the right puts it away.
        let side = self.tabs_side();
        let (dx, x) = match side {
            TabsSide::Left => (design(dx), design(f32::from(event.position.x))),
            TabsSide::Right => (-design(dx), model::from_edge(side, window_width, design(f32::from(event.position.x)))),
        };
        let hand = Hand { phase, precise, dx, dy: design(dy), x, alt: event.modifiers.alt };
        let Some(ask) = self.sidebar.swipe.hear(hand, rules) else { return };
        if hides {
            match ask {
                Ask::Hide => self.put_the_drawer_away(cx),
                Ask::Show => self.bring_the_drawer(cx),
            }
            return;
        }
        let away = ask == Ask::Hide;
        if self.sidebar.away != away {
            self.sidebar.away = away;
            // The menu of a tab belongs to the list that goes.
            self.sidebar.menu = None;
            cx.notify();
        }
    }

    /// Whether something stands over the window that has the keyboard or the pointer for itself: the palette, the overview and the gallery, a
    /// sheet of the shell, the picture viewer, a card that asks something, a menu. No swipe begins under one of them.
    fn something_is_over(&self) -> bool {
        // What covers the whole window is also what the drawer of a hidden list gives way to (`covers_the_window`); the two menus are the list's.
        self.covers_the_window() || self.mark_menu.is_some() || self.sidebar.menu.is_some()
    }

    /// Whether the pane that is under the pointer shows a program that has asked for the mouse (vim and tmux with `mouse on`, a pager that
    /// reports the wheel): the wheel is then the program's, and a swipe from the edge over it is read by nobody.
    pub(super) fn program_has_the_mouse(&self, position: gpui_kit::Point<gpui_kit::Pixels>, cx: &gpui_kit::App) -> bool {
        let (x, y) = (crate::scale::design(f32::from(position.x)), crate::scale::design(f32::from(position.y)));
        self.layout
            .panes
            .iter()
            .find(|(_, rect)| x >= rect.x && x <= rect.right() && y >= rect.y && y <= rect.bottom())
            .and_then(|(id, _)| self.panes.get(id))
            .is_some_and(|pane| !pane.shows_chat() && pane.terminal.read(cx).mode().intersects(TermMode::MOUSE_MODE))
    }

    /// Whether the list is away as the window sees it now: put away by its button, the palette or a swipe, in a window wide enough to have had it
    /// (`model::width`), and not one that hides itself (that one has its drawer and its own way back). The bar draws what it draws for it.
    pub(super) fn list_put_away(&self, window_width: f32) -> bool {
        self.vertical() && self.sidebar.away && !self.list_hides(window_width) && self.list_room(window_width) > 0.0
    }

    /// The whole list is put away: the button of the head, the palette's command and the View menu's line all come here. The file's `tabs` key and the
    /// width that was dragged are not touched. Nothing is done where there is no list in the layout: the tabs along the top, or a list that hides itself.
    pub(super) fn put_the_list_away(&mut self, cx: &mut Context<Self>) {
        if !self.vertical() || self.tabs_hide_on() || self.sidebar.away {
            return;
        }
        self.sidebar.away = true;
        // The menu of a tab belongs to the list that goes, and so does a swipe that was under way.
        self.sidebar.menu = None;
        self.sidebar.swipe.forget();
        cx.notify();
    }

    /// The list that was put away comes back; whether there was one to bring back. The button, the View menu's item and the palette's
    /// commands for the layout of the tabs ask this first.
    pub(super) fn bring_back_the_list(&mut self, cx: &mut Context<Self>) -> bool {
        if !std::mem::take(&mut self.sidebar.away) {
            return false;
        }
        cx.notify();
        true
    }

    /// The key `sidebar_swipe` was changed: a gesture that is under way is let go, and a list that was put away comes back when the gesture
    /// is turned off, for with it off the only way back would be the button.
    pub(super) fn sidebar_swipe_changed(&mut self, now: SidebarSwipe, cx: &mut Context<Self>) {
        self.sidebar.swipe.forget();
        if now == SidebarSwipe::Off {
            self.bring_back_the_list(cx);
        }
    }
}
