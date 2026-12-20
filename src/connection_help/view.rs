//! The sheet that explains a connection that does not work, drawn over the window as the sheet of Set up agents and the card of ssh are: one card on a scrim that takes the keyboard.
//!
//! It draws what `Sheet` holds and passes every press on as an event; it makes nothing itself. The window answers the events (`shell/connection_help.rs`): it opens what a step's button
//! opens, looks at the agent again, and, for the one press that prepares the draft, reads what is true at that moment, hands it to the sheet (`Sheet::press`) and makes the Thread only
//! if what was shown still holds. Escape and Cancel put the sheet away and leave the Thread, its field and its draft as they were: the keyboard goes back to the pane that had it.

use super::case::Machine;
use super::draft::Item;
use super::offer::{Help, Unavailable};
use super::sheet::{Live, Pressed, Sheet};
use super::steps::{Do, Outcome, Standing, Step};
use super::trouble::{Decision, Trouble};
use crate::design::card as anatomy;
use crate::probe::named;
use crate::scale::px;
use crate::theme::Theme;
use crate::widgets::{self, Kind};
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::{
    AnyElement, ClickEvent, Context, Div, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Window, div,
};

/// What the sheet asks of the window.
pub enum HelpEvent {
    /// The sheet is put away; the Thread and its field are as they were.
    Close,
    /// A step's button: open what it names.
    Do(Do),
    /// Look at the agent again.
    Look,
    /// Prepare the draft: the window reads what is true now before it makes anything.
    Prepare,
}

impl EventEmitter<HelpEvent> for HelpView {}

/// How wide the sheet is: the width of the sheets that stand beside it (Set up agents, the card of ssh).
const WIDTH: f32 = 460.0;

pub struct HelpView {
    focus: FocusHandle,
    theme: Theme,
    sheet: Sheet,
}

impl Focusable for HelpView {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl HelpView {
    /// The sheet of `sheet`, with the keyboard: it was asked for by a press or a command, never by itself, so it takes the keyboard whoever had it.
    pub fn new(sheet: Sheet, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let view = HelpView { focus: cx.focus_handle(), theme, sheet };
        view.take_keyboard(window, cx);
        view
    }

    pub fn take_keyboard(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    /// Which scheme the sheet is drawn in: the shell asks it to tell a sheet that wears the colours of a scheme sheet that is put away from one that wears another look.
    pub(crate) fn wears(&self) -> &'static str {
        self.theme.scheme
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        if self.theme != theme {
            self.theme = theme;
            cx.notify();
        }
    }

    pub fn sheet(&self) -> &Sheet {
        &self.sheet
    }

    pub fn describe(&self) -> String {
        self.sheet.describe()
    }

    /// The person's press to prepare the draft, read against what is true now. See `Sheet::press`.
    pub fn press(&mut self, live: &Live, cx: &mut Context<Self>) -> Pressed {
        let pressed = self.sheet.press(live);
        cx.notify();
        pressed
    }

    /// What is true now, read when something the sheet depends on changed: what is shown follows it, and a line says what changed.
    pub fn reconcile(&mut self, live: &Live, cx: &mut Context<Self>) {
        self.sheet.reconcile(live);
        cx.notify();
    }

    pub fn made(&mut self, cx: &mut Context<Self>) {
        self.sheet.made();
        cx.notify();
    }

    pub fn not_made(&mut self, why: Unavailable, cx: &mut Context<Self>) {
        self.sheet.not_made(why);
        cx.notify();
    }

    pub fn looked(&mut self, standing: Standing, cx: &mut Context<Self>) {
        self.sheet.looked(standing, &super::draft::Environment::here());
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" && !event.keystroke.modifiers.modified() {
            cx.emit(HelpEvent::Close);
            cx.stop_propagation();
        }
    }

    fn prepare(&mut self, cx: &mut Context<Self>) {
        if self.sheet.is_busy() || self.sheet.recipient().is_none() {
            return;
        }
        cx.emit(HelpEvent::Prepare);
    }

    fn toggle(&mut self, item: &Item, cx: &mut Context<Self>) {
        self.sheet.toggle(item.field);
        cx.notify();
    }

    fn button(&self, id: impl Into<SharedString>, label: &str, kind: Kind, act: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static, cx: &mut Context<Self>) -> AnyElement {
        let id: SharedString = id.into();
        let name = id.to_string();
        named(widgets::button(id, label.to_string(), kind, self.theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| act(this, window, cx))), move || name.clone())
            .into_any_element()
    }

    /// The line that says what a look at the agent found.
    fn outcome_line(&self, outcome: Outcome) -> AnyElement {
        let theme = self.theme;
        let (ink, words) = match outcome {
            Outcome::Mended => (theme.ok, tr!("It looks right now. Press Try again in the Thread.")),
            Outcome::Same => (theme.warn, tr!("It is still the same.")),
            Outcome::Unclear => (theme.text_dim, tr!("Cursio could not tell. Press Try again in the Thread to find out.")),
        };
        named(anatomy::sub(ink).child(words), || "help-outcome".to_string()).into_any_element()
    }

    /// The steps, each a sentence with at most one button that only opens something.
    fn steps(&self, steps: &[Step], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        steps
            .iter()
            .enumerate()
            .map(|(at, step)| {
                let row = div().flex().items_start().gap(px(8.0)).child(anatomy::sub(theme.text_dim).flex_1().child(step.words()));
                match step.button() {
                    Some((label, what)) => row.child(self.button(format!("help-step-{at}"), label, Kind::Secondary, move |_, _, cx| cx.emit(HelpEvent::Do(what)), cx)),
                    None => row,
                }
                .into_any_element()
            })
            .collect()
    }

    /// One field of the report: what it is, why it is there, its value, and the button that takes it out or puts it back.
    fn field_row(&self, item: &Item, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let slug = format!("{:?}", item.field).to_lowercase();
        let ink = if item.included { theme.text } else { theme.text_faint };
        let value: SharedString = if item.included { item.value.clone().into() } else { tr!("Left out").into() };
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(anatomy::label(&theme, format!("{} \u{b7} {}", item.field.label(), item.field.why())))
            .child(named(anatomy::sub(ink).child(value), {
                let slug = slug.clone();
                move || format!("help-field-{slug}")
            }));
        let toggle = if item.included { tr!("Remove") } else { tr!("Put back") };
        let item = item.clone();
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(words)
            .child(self.button(format!("help-field-toggle-{slug}"), toggle, Kind::Quiet, move |this, _, cx| this.toggle(&item, cx), cx))
            .into_any_element()
    }

    /// Where the draft would go and what it would be made of: the agent, the account it would answer under, the computer it opens on, and the report with a way to cut it down.
    fn ask_section(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let (Some(who), Some(snapshot)) = (self.sheet.recipient(), self.sheet.snapshot()) else { return Vec::new() };
        let fact = |label: &str, words: String, name: &'static str| {
            named(anatomy::fact(anatomy::label(&theme, label.to_string()), anatomy::sub(theme.text).child(SharedString::from(words))), move || name.to_string()).into_any_element()
        };
        let mut out = vec![
            anatomy::label(&theme, tr!("Ask another agent")).into_any_element(),
            anatomy::sub(theme.text_dim)
                .child(tr!("Cursio can prepare a message for an agent that works, in a Thread of its own. It opens with the message in its field and nothing is sent until you press Send there."))
                .into_any_element(),
            fact(tr!("To"), who.name.clone(), "help-to"),
            fact(tr!("Account"), who.account.words(), "help-account"),
            fact(tr!("Opens on"), Machine::ThisComputer.words(), "help-opens-on"),
            fact(tr!("The Thread"), tr!("Empty folder, no tools of Cursio's, and it asks before it does anything.").to_string(), "help-thread"),
            anatomy::label(&theme, tr!("What the message would hold")).into_any_element(),
        ];
        out.extend(snapshot.items().iter().map(|item| self.field_row(item, cx)));
        out
    }

    fn trouble_body(&self, trouble: Trouble, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let Some(offer) = self.sheet.offer().cloned() else { return Vec::new() };
        let mut body: Vec<AnyElement> = vec![named(anatomy::fact(anatomy::label(&theme, tr!("What Cursio saw")), anatomy::sub(theme.text).child(trouble.name())), || "help-trouble".to_string())
            .into_any_element()];
        body.push(anatomy::label(&theme, tr!("On this computer")).into_any_element());
        body.extend(self.steps(&offer.steps, cx));
        if offer.look_again {
            let mut row = div().flex().items_center().justify_between().gap(px(8.0));
            // Like a step, the button has its words beside it: what the last look found, or what the look is for before there was one.
            let said = match self.sheet.outcome() {
                Some(outcome) => self.outcome_line(outcome),
                None => anatomy::sub(theme.text_dim).child(tr!("After a step, check whether it helped.")).into_any_element(),
            };
            row = row.child(div().flex_1().min_w_0().child(said));
            row = row.child(self.button("help-look", tr!("Check again"), Kind::Secondary, |_, _, cx| cx.emit(HelpEvent::Look), cx));
            body.push(row.into_any_element());
        }
        body.push(anatomy::sub(theme.text_faint).child(tr!("Nothing here installs, signs in, changes a setting or sends a request.")).into_any_element());
        match &offer.help {
            Help::Ask(_) => body.extend(self.ask_section(cx)),
            Help::Local(why) => body.push(named(anatomy::sub(theme.text_dim).child(why.words()), || "help-local".to_string()).into_any_element()),
        }
        body
    }

    fn said_body(&self, words: String) -> Vec<AnyElement> {
        vec![named(anatomy::sub(self.theme.text).child(SharedString::from(words)), || "help-said".to_string()).into_any_element()]
    }

    fn foot(&self, cx: &mut Context<Self>) -> Div {
        let asks = self.sheet.recipient().is_some() && self.sheet.snapshot().is_some();
        if asks {
            anatomy::foot([
                self.button("help-cancel", tr!("Cancel"), Kind::Secondary, |_, _, cx| cx.emit(HelpEvent::Close), cx),
                self.button("help-prepare", tr!("Prepare a draft"), Kind::Primary, |this, _, cx| this.prepare(cx), cx),
            ])
        } else {
            anatomy::foot([self.button("help-close", tr!("Close"), Kind::Primary, |_, _, cx| cx.emit(HelpEvent::Close), cx)])
        }
    }
}

impl Render for HelpView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let case = self.sheet.case();
        let place = if case.machine.is_another() { case.machine.words() } else { String::new() };
        // A window with no agent named (the first run) has no name to put under the title.
        let name = if case.agent.key.is_empty() { String::new() } else { case.agent.name.clone() };
        let who = match (name.is_empty(), place.is_empty()) {
            (true, true) => None,
            (true, false) => Some(place),
            (false, true) => Some(name),
            (false, false) => Some(format!("{name} \u{b7} {place}")),
        };
        let mut lines = Vec::new();
        if let Some(who) = who {
            lines.push(anatomy::sub(theme.text_dim).child(SharedString::from(who)));
        }
        if let Some(notice) = self.sheet.notice() {
            lines.push(named(anatomy::sub(theme.warn).child(SharedString::from(notice.words())), || "help-notice".to_string()));
        }
        let body = match self.sheet.decision() {
            Decision::Trouble(trouble) => self.trouble_body(trouble, cx),
            // Under the first rung of the wait ladder nothing is said of a wait at all: a number of seconds that small would read as a fault.
            Decision::StillWorking { waited, stalls_at } if waited < crate::wait_ladder::DOOR_AT => self.said_body(tr_f!(
                "{agent} is at work. That is not a lost connection. If it stays quiet past {stalls}, Cursio offers ways out, and until then nothing here would help.",
                agent = case.agent.name,
                stalls = crate::elapsed::span(stalls_at.as_secs())
            )),
            Decision::StillWorking { waited, stalls_at } => self.said_body(tr_f!(
                "{agent} has been quiet for {waited}. That is not a lost connection: it may still be working. If it stays quiet past {stalls}, Cursio offers ways out, and until then nothing here would help.",
                agent = case.agent.name,
                waited = crate::elapsed::span(waited.as_secs()),
                stalls = crate::elapsed::span(stalls_at.as_secs())
            )),
            Decision::NotThis => self.said_body(tr!("This is not a lost connection. The card in the Thread has the buttons that fit it.").to_string()),
            Decision::Fine => self.said_body(tr!("Nothing is wrong with this connection that Cursio can see.").to_string()),
        };
        let card = anatomy::sheet_frame(&theme)
            .w(px(WIDTH))
            .max_w(gpui_kit::relative(0.94))
            .max_h(gpui_kit::relative(0.94))
            .overflow_hidden()
            .gap(px(crate::controls::MD))
            .p(px(anatomy::SHEET_PAD))
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
            .child(anatomy::head(&theme, tr!("Connection help"), lines).flex_none())
            .child(named(
                div().id("help-scroll").flex_1().min_h_0().overflow_y_scroll().child(div().flex().flex_col().flex_none().gap(px(anatomy::GAP)).children(body)),
                || "help-scroll".to_string(),
            ))
            .child(self.foot(cx).flex_none());
        named(
            div()
                .id("help-sheet")
                .focus_trap("help-trap", &self.focus)
                .key_context("ConnectionHelp")
                .track_focus(&self.focus)
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .flex()
                .justify_center()
                .items_center()
                .px(px(24.0))
                .bg(theme.scrim)
                .on_key_down(cx.listener(Self::key_down))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_, _: &MouseDownEvent, window, cx| {
                        // A press beside the card puts it away, as the sheets beside it do; `prevent_default` so the keyboard that goes back to the pane is not taken by this one's handle.
                        window.prevent_default();
                        cx.stop_propagation();
                        cx.emit(HelpEvent::Close);
                    }),
                )
                .child(widgets::arrive(card, "help-card")),
            || "help-sheet".to_string(),
        )
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod tests;
