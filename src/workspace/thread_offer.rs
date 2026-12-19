//! The Thread of an agent that a person started by typing its name in a Terminal pane, offered in the same pane as ONE quiet line (`b1588`, his A1011c).
//!
//! A Terminal pane is a shell, and an agent that is typed in it runs on its own screen. The head's `Show Thread` icon is the door to the agent's Thread in the same pane, but a person
//! who typed `claude` has no reason to look for an icon in the head: they do not know that the agent has a second form here. So once the agent's own screen is up the pane says it,
//! in one line over the foot of the text at the left (where the line of a pane's size stands, `size_note`), with one button, which is that same door (`switch_form_with`), and a cross.
//!
//! WHEN it is there is one rule: the pane is a Terminal whose front program is an agent that has a Thread (`switch_offer`, from the cards of `vendors`: no list of names is kept here),
//! a person typed its name into the pane (`Terminal::typed_start`: a tab that was started with an agent's line, an agent that another agent started and a program that was in front
//! before this window took the pane were typed by nobody here), its own screen is drawn (`switch_cover::terminal_screen_is_up`, so the line never stands over a bare shell), no switch
//! is going on, and the cross was not pressed for this start of the program (`Pane::offer_closed`: a start is a program that came in front of a shell, so the next one is another).
//! It is gone when the program ends, because the pane then has no agent in front. Nothing here ever switches a pane by itself: the press is the person's.
//!
//! It takes no setting and no key: it is a line, and a line that a person does not want has its cross.

use super::*;
use crate::design::{self, Surface as _, Tone};

/// What the line is called to a script and to the tests, and what its button and its cross are called: each is followed by `-N`, `N` the pane.
pub(super) const NAME: &str = "terminal-thread-offer";
pub(super) const SHOW: &str = "terminal-thread-offer-show";
pub(super) const CLOSE: &str = "terminal-thread-offer-close";

/// How far from the left edge and from the foot of the text it stands: where `size_note::EDGE` has the line of a pane's size.
const EDGE: f32 = 12.0;

/// How far it is lifted over the line of the pane's size, which stands at the same place, where both are there.
pub(super) const LIFT: f32 = 40.0;

/// About how tall it is (its button and the room of its frame), for the arithmetic of whether the strip of chips of the floats that are put away stands over it (`lift_over_strip`).
pub(super) const HEIGHT: f32 = 32.0;

/// The least width of a pane that has it: in a narrower one the words would be most of the pane.
pub(super) const NARROWEST: f32 = 320.0;

/// The size of its words: one of the four of a floating thing (`size_note::TEXT_SIZE`).
const TEXT_SIZE: f32 = 11.0;

/// The room between its words, its button and its cross.
const GAP: f32 = 8.0;

/// What the line says of `agent`, which is named as the card of the agent names it.
pub(super) fn words(agent: &str) -> String {
    tr_f!("{agent} can show this as a Thread", agent = agent)
}

impl Workspace {
    /// The agent whose Thread the Terminal pane `id` offers, when it does (see the top of this file): its name, as the card names it.
    pub(super) fn thread_offered(&self, id: PaneId, cx: &gpui_kit::App) -> Option<String> {
        let pane = self.panes.get(&id)?;
        if pane.page || pane.browser.is_some() || pane.switching.is_some() || pane.given_up.is_some() || pane.shows_chat() {
            return None;
        }
        let terminal = pane.terminal.read(cx);
        let started = terminal.program_started()?;
        if !terminal.typed_start() || pane.offer_closed == Some(started) || !switch_cover::terminal_screen_is_up(terminal) {
            return None;
        }
        // The door is the head's: the agent that is in front and the form it goes to, which is the Thread for the screen of an agent that has both.
        let (agent, to) = self.switch_offer(id, cx)?;
        (to == Form::Chat).then_some(agent)
    }

    /// The line over the foot of the Terminal pane `id`, `width` points wide with `side` and `foot` of room round its text (`pane_body`), or none. A pane that does not offer
    /// has its names let go, so that a script does not find a line that is not drawn.
    pub(super) fn thread_offer(&self, id: PaneId, width: f32, side: f32, foot: f32, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let Some(agent) = self.thread_offered(id, cx).filter(|_| width >= NARROWEST) else {
            for each in [format!("{NAME}-{id}"), format!("{SHOW}-{id}"), format!("{CLOSE}-{id}")] {
                probe::forget_exact(&each);
            }
            return None;
        };
        let theme = self.theme;
        // The line of the pane's size stands at the same place, over the foot of the text at the left: this one is lifted over it where both are there, and over the strip of chips where that is
        // drawn over this corner of the pane, so that a person who put a float away still sees the offer and can press it.
        let ceded = if self.panes.get(&id).is_some_and(|pane| pane.view.read(cx).ceded.is_some()) { LIFT } else { 0.0 };
        let lift = ceded + self.lift_over_strip(id, side + EDGE, foot + EDGE + ceded, HEIGHT);
        let show = probe::named(
            controls::chip((SHOW, id as usize), tr!("Show Thread"), theme)
                .on(Tone::Floating)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.take_thread_offer(id, window, cx))),
            move || format!("{SHOW}-{id}"),
        );
        let close = probe::named(
            controls::small_button((CLOSE, id as usize), assets::CLOSE, theme)
                .on(Tone::Floating)
                .tip(tr!("Dismiss"), None)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.close_thread_offer(id, cx))),
            move || format!("{CLOSE}-{id}"),
        );
        let line = div()
            .elevated(&theme, design::POP.small())
            .id((NAME, id as usize))
            .absolute()
            .left(px(side + EDGE))
            .bottom(px(foot + EDGE + lift))
            .max_w(gpui_kit::relative(0.8))
            .flex()
            .items_center()
            .gap(px(GAP))
            .text_size(px(TEXT_SIZE))
            .text_color(theme.text_dim)
            // A press on the line is the line's own: the pane under it does not begin a selection.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            // In a narrow pane (the other half of a split that has the panel at its side) the sentence goes onto a second line: cut short with dots it stopped at "as a" and named no Thread.
            .child(div().min_w_0().child(SharedString::from(words(&agent))))
            .child(show)
            .child(close);
        Some(probe::named(line, move || format!("{NAME}-{id}")).into_any_element())
    }

    /// The press on the button of the line: the Thread of the agent in front opens in this pane, as the head's `Show Thread` opens it.
    fn take_thread_offer(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.switch_form_with(id, Some(Form::Chat), false, window, cx);
    }

    /// The press on the cross: the line is gone for this start of the program, and does not come back for it. The next start in the pane (the program ends and another is typed) is offered.
    fn close_thread_offer(&mut self, id: PaneId, cx: &mut Context<Self>) {
        if let Some(pane) = self.panes.get_mut(&id) {
            pane.offer_closed = pane.terminal.read(cx).program_started();
        }
        cx.notify();
    }
}
