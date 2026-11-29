//! The row under the last row of a Thread when a plugin that checks turns holds the end of the turn (`b1508`, his A828: «проверка после хода»).
//!
//! A plugin that said `checks_turns = true` may hold a turn from being Done, with a reason (`server_turn_check`). The pane says it as it says any wait
//! (`Needs you`, and the rail's second line says `Held by <plugin>: <reason>`), and the Thread says the same words once more, quietly, where the eye
//! already is: under the last row, as the live line stands while the agent works. It is no row of the list: `Spans`, the find and the selection do not
//! know it, it hangs under the last row in the room that the list keeps there (`room`, as `live_line::hang` does), and the live line and a hold never stand
//! together (the line is while the agent works, a hold is after its turn ended).
//!
//! A plain `hold` is words only: what the person does about it is to talk to the agent, which ends the hold when the agent begins a new turn. An `ask`
//! is a hold that also asks `Done?`, with two buttons: `Done anyway` lets the turn count done (the server says the Done it kept, once, and the normal
//! notice of a finished turn comes) and `Tell the agent` puts the plugin's reason into the field as a DRAFT, which is never sent by itself: the hold
//! stays until the person sends it or says `Done anyway`. The person's `Done anyway` is the only way a plugin's hold is let go (`Request::TurnRelease`).
//!
//! What is decided here is plain data (`room`, `words`), so that a test needs no window.

use super::*;
use crate::wire::TurnHold;
use std::rc::Rc;
use crate::design::{Form, Shaped};

/// Where the window says which hold stands on this Thread's pane, asked in every frame (`Workspace::turn_hold_of`); none until the window has said:
/// no hold is ever drawn.
pub(super) type Source = Rc<dyn Fn(&App) -> Option<TurnHold>>;

/// The air between the bottom of the last row and the hold.
const AIR: f32 = 4.0;
/// The box of the line that says the hold, and of the line of the question under it.
const LINE: f32 = 24.0;
/// The air between the two lines.
const GAP: f32 = 4.0;

/// The room that the hold takes under the last row: the air over it and its line, and for an `ask` the line of the question and its buttons, or two lines
/// where the Thread is too narrow for the question and both buttons on one (`stacked`).
pub(super) fn room(hold: &TurnHold, stacked: bool) -> f32 {
    let lines = 1 + match (hold.ask, stacked) {
        (false, _) => 0,
        (true, false) => 1,
        (true, true) => 2,
    };
    AIR + lines as f32 * LINE + (lines - 1) as f32 * GAP
}

/// Whether the question and the buttons of an `ask` stand on two lines. `Done?` and the two buttons need about 310 points, and a Thread in a pane under 420
/// points (not `Wide`, `narrow`) may have less than that between its margins: there `Done?` and `Done anyway` stand on one line and `Tell the agent` under
/// them, so that no button is ever cut or pushed out of the pane.
pub(super) fn stacked(class: super::narrow::Class) -> bool {
    class < super::narrow::Class::Wide
}

/// What the hold says, as the rail's second line says it.
pub(super) fn words(hold: &TurnHold) -> String {
    crate::turn_check::line(&hold.plugin, &hold.reason)
}

/// What `Tell the agent` puts in the field: the plugin's reason as it gave it, and where it gave none the words of the hold.
pub(super) fn draft(hold: &TurnHold) -> String {
    let reason = hold.reason.trim();
    if reason.is_empty() { words(hold) } else { reason.to_string() }
}

impl ChatView {
    /// The window tells how to ask which hold stands on this Thread's pane (`Source`). Without it no hold is drawn.
    pub fn set_hold_source(&mut self, source: Source) {
        self.placing.hold = Some(source);
    }

    /// The hold that stands on this Thread's pane now.
    pub(super) fn turn_hold(&self, cx: &App) -> Option<TurnHold> {
        self.placing.hold.as_ref().and_then(|source| source(cx))
    }

    /// `Tell the agent`: the plugin's reason goes into the field as a draft, on a new line after what is written there, and is not sent.
    pub(super) fn tell_the_agent(&mut self, hold: &TurnHold, window: &mut Window, cx: &mut Context<Self>) {
        self.add_text(&draft(hold), window, cx);
    }
}

/// The row with the hold hung under its own bottom edge, when it is the last row that is drawn (`last`) and a hold stands. The caller puts this whole in the
/// box that the end of the list glides in (`glide::tail`), as `live_line::hang` is put, so that the hold goes up with the row.
pub(super) fn under(row: AnyElement, last: bool, hold: Option<&TurnHold>, theme: Theme, view: &WeakEntity<ChatView>, stacked: bool) -> AnyElement {
    let Some(hold) = hold.filter(|_| last) else { return row };
    div()
        .relative()
        .w_full()
        .child(row)
        .child(div().absolute().top(relative(1.0)).left_0().right_0().pt(px(AIR)).child(hold_el(hold, theme, view, stacked)))
        .into_any_element()
}

fn hold_el(hold: &TurnHold, theme: Theme, view: &WeakEntity<ChatView>, stacked: bool) -> AnyElement {
    let dim = dim(theme);
    let said = words(hold);
    let says = crate::graphemes::head(&crate::probe::slug(&said, || "held".to_string()), 64).to_string();
    let line = div()
        .h(px(LINE))
        .flex()
        .items_center()
        // At the text edge, where the words of the rows over it begin.
        .pl(px(super::user_box::TEXT_IN))
        .text_size(px(THREAD_META))
        .text_color(dim)
        .child(named(named(div().min_w_0().truncate().child(SharedString::from(said)), || "turn-hold-words".to_string()), move || format!("turn-hold-says-{says}")));
    let mut column = div().w_full().flex().flex_col().gap(px(GAP)).child(line);
    if hold.ask {
        column = column.child(question_el(hold, theme, view, stacked));
    }
    named(in_column(column), || "turn-hold".to_string()).into_any_element()
}

/// `Done?` and its two buttons, under the line that says why. The buttons are what the other words that are buttons in the Thread are (`cards::edits_card`):
/// `Tell the agent` a tone, as the one thing that changes nothing for good, and `Done anyway` the quiet word. They stand on one line, and on two where the
/// Thread is narrow (`stacked`): `Done?` and `Done anyway`, and `Tell the agent` under them.
fn question_el(hold: &TurnHold, theme: Theme, view: &WeakEntity<ChatView>, stacked: bool) -> AnyElement {
    let (release, tell) = (view.clone(), view.clone());
    let draft = hold.clone();
    let button = |id: &'static str, label: &'static str, kind: widgets::Kind| {
        widgets::button(id, label, kind, theme)
            .h(px(LINE))
            .px(px(S3))
            .shaped(Form::Chip)
            .text_size(px(THREAD_META))
            .tab_stop(true)
            .key_context(crate::controls::stop_context(id.to_string()))
    };
    let line = || div().h(px(LINE)).flex().items_center().gap(px(S1)).pl(px(super::user_box::TEXT_IN));
    let question = named(div().flex_none().mr(px(S1)).text_size(px(THREAD_META)).text_color(theme.text).child(tr!("Done?")), || "turn-hold-question".to_string());
    let done = named(
        button("turn-hold-done-anyway", tr!("Done anyway"), widgets::Kind::Quiet).on_click(move |_: &ClickEvent, _, cx| {
            release.update(cx, |_, cx| cx.emit(ChatEvent::TurnRelease)).ok();
        }),
        || "turn-hold-done-anyway".to_string(),
    );
    let tell_the_agent = named(
        button("turn-hold-tell-agent", tr!("Tell the agent"), widgets::Kind::Secondary).on_click(move |_: &ClickEvent, window, cx| {
            let draft = draft.clone();
            tell.update(cx, |this, cx| this.tell_the_agent(&draft, window, cx)).ok();
        }),
        || "turn-hold-tell-agent".to_string(),
    );
    if stacked {
        div().w_full().flex().flex_col().gap(px(GAP)).child(line().child(question).child(done)).child(line().child(tell_the_agent)).into_any_element()
    } else {
        line().child(question).child(done).child(tell_the_agent).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(ask: bool, reason: &str) -> TurnHold {
        TurnHold { plugin: "Tests".into(), reason: reason.into(), ask }
    }

    #[test]
    fn a_hold_takes_a_line_of_room_and_an_ask_one_more_for_its_question_and_two_in_a_narrow_thread() {
        assert_eq!(room(&held(false, "red"), false), AIR + LINE);
        assert_eq!(room(&held(false, "red"), true), AIR + LINE, "a plain hold is one line wherever it stands");
        assert_eq!(room(&held(true, "red"), false), AIR + LINE + GAP + LINE);
        assert_eq!(room(&held(true, "red"), true), AIR + LINE + GAP + LINE + GAP + LINE, "the buttons go under the question where there is no room beside it");
    }

    #[test]
    fn only_a_wide_thread_has_the_question_and_both_buttons_on_one_line() {
        use super::super::narrow::Class;
        assert!(!stacked(Class::Wide));
        assert!(stacked(Class::Medium) && stacked(Class::Small) && stacked(Class::Tiny));
    }

    #[test]
    fn the_hold_says_what_the_rail_says_and_the_draft_is_the_reason_and_nothing_added() {
        assert_eq!(words(&held(true, "the tests are red")), "Held by Tests: the tests are red");
        assert_eq!(words(&held(false, "")), "Held by Tests");
        assert_eq!(draft(&held(true, "the tests are red")), "the tests are red");
        assert_eq!(draft(&held(true, "  ")), "Held by Tests", "where the plugin gave no reason the draft is the words of the hold");
    }
}
