//! The screen button of the field's bar (`ChatView::screen_entry`): where a controller holds the lease on the desktop it stands beside the microphone, a press opens the list of windows,
//! a window chosen from it only asks (the share begins when the controller is told, on the person's yes), the button keeps its box through every state of the share, a lit button takes
//! the share back, and a bar with no room for it lists its rows. The controller is the test's own and writes down what it is asked; the windows are those of a screen that is not there
//! (`window_capture::StandIn`), so no window is looked at and no agent runs.

use super::composer_and_bar::setting;
use super::composer_axis::drawn_in;
use super::menus_and_slash::{drawn_again, names_with};
use super::mentions_and_drafts::click_on;
use super::*;
use crate::screen::attended_ui as share;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

type Drawn = BTreeMap<String, (f32, f32, f32, f32)>;

pub(super) fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(format!("share-{who}")) }
}

/// A controller of the desktop that writes down what it is asked and does nothing else, and lists the monitors it is given.
#[derive(Default)]
pub(super) struct Noted {
    asked: Mutex<Vec<share::Request>>,
    displays: Vec<share::Scope>,
}

impl share::Controller for Noted {
    fn request(&self, request: share::Request) {
        self.asked.lock().unwrap().push(request);
    }

    fn displays(&self) -> Vec<share::Scope> {
        self.displays.clone()
    }
}

/// A controller is connected to the desktop for as long as this is held (the desktop's state is the thread's own in a test), and the desktop is as it was when it is dropped, whether the
/// test ends well or not.
pub(super) struct Connected(Arc<Noted>);

impl Connected {
    pub(super) fn held() -> Self {
        Connected::with_displays(Vec::new())
    }

    /// The same, for a controller that lists these monitors.
    pub(super) fn with_displays(displays: Vec<share::Scope>) -> Self {
        crate::testkit::screen::attended_ui::reset();
        let noted = Arc::new(Noted { displays, ..Noted::default() });
        share::connect(noted.clone());
        Connected(noted)
    }

    /// What the controller was asked, in order.
    pub(super) fn asked(&self) -> Vec<share::Request> {
        self.0.asked.lock().unwrap().clone()
    }
}

impl Drop for Connected {
    fn drop(&mut self) {
        crate::testkit::screen::attended_ui::reset();
    }
}

fn middle(at: &(f32, f32, f32, f32)) -> f32 {
    at.1 + at.3 / 2.0
}

/// Whether a control is where it was and as big: its left edge and its size, not its row (the card may grow with what stands over the field).
pub(super) fn same_box(before: &(f32, f32, f32, f32), after: &(f32, f32, f32, f32)) -> bool {
    (before.0 - after.0).abs() <= 0.5 && (before.2 - after.2).abs() <= 0.5 && (before.3 - after.3).abs() <= 0.5
}

/// The share as the screen's state has it now.
pub(super) fn step() -> share::Step {
    share::with(|ui| ui.step().clone())
}

/// The windows draw again after the share changed, as the Thread's own press makes them (`changed`).
pub(super) fn redraw(cx: &mut TestAppContext) {
    cx.update(|cx| crate::chat_ui::screen_share::changed(cx));
}

#[gpui_kit::test]
fn there_is_no_screen_button_where_no_controller_holds_the_desktop(cx: &mut TestAppContext) {
    crate::testkit::screen::attended_ui::reset();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_in(window, cx, 860.0);
        assert!(!boxes.keys().any(|name| name.starts_with("chat-screen")), "no button: {:?}", names_with(&boxes, "chat-"));
        assert!(boxes.contains_key("chat-attach") && boxes.contains_key("chat-voice"), "the bar is as it was: {:?}", names_with(&boxes, "chat-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_screen_button_stands_beside_the_microphone_and_keeps_its_box_through_every_state_of_a_share(cx: &mut TestAppContext) {
    let held = Connected::held();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    let mut rest = Drawn::new();
    cx.update_window(handle, |_, window, cx| {
        rest = drawn_in(window, cx, 860.0);
        let (Some(screen), Some(mic)) = (rest.get("chat-screen"), rest.get("chat-voice")) else {
            panic!("the screen button and the microphone are drawn: {:?}", names_with(&rest, "chat-"));
        };
        assert!(screen.0 + screen.2 <= mic.0 + 0.5, "the button stands before the microphone: {screen:?} {mic:?}");
        assert!((middle(screen) - middle(mic)).abs() <= 1.0, "they are in one row: {screen:?} {mic:?}");
        // A press opens the list, and the window behind Cursio is its first row.
        click_on(window, cx, "chat-screen");
        let open = drawn_again(window, cx);
        assert!(open.contains_key("chat-screen-window"), "the list has the window behind Cursio: {:?}", names_with(&open, "chat-screen"));
        click_on(window, cx, "chat-screen-window");
    })
    .unwrap();
    cx.run_until_parked();
    let step = step();
    let share::Step::Preview(preview) = &step else { panic!("a window was chosen, so the share is asked about: {step:?}") };
    assert!(matches!(preview.scope, share::Scope::Window { id: 102, .. }), "the window that lies behind Cursio, which is not Cursio's own: {:?}", preview.scope);
    assert_eq!(preview.reach, share::Reach::Look, "it is chosen to be looked at");
    assert!(!preview.recipient.agent.is_empty(), "and it names who would be shown it");
    assert!(held.asked().is_empty(), "choosing gives nothing: {:?}", held.asked());
    redraw(cx);
    let asking = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 860.0)).unwrap();
    // The person says yes: the controller is asked and answers.
    let request = share::with(|ui| ui.intend(share::Intent::Share)).expect("a share that is asked about is begun on the person's yes");
    share::send(request);
    share::with(|ui| ui.apply(share::Event::Granted { frame: None }));
    redraw(cx);
    let going = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 860.0)).unwrap();
    for name in ["chat-attach", "chat-screen", "chat-voice"] {
        assert!(same_box(&rest[name], &asking[name]), "{name} is where it was while the share is asked about: {:?} {:?}", rest[name], asking[name]);
        assert!(same_box(&rest[name], &going[name]), "{name} is where it was while the share goes on: {:?} {:?}", rest[name], going[name]);
    }
    let asked = held.asked();
    assert!(
        matches!(asked.as_slice(), [share::Request::Grant { owner, scope: share::Scope::Window { id: 102, .. }, .. }] if owner.starts_with("thread-")),
        "the controller was asked once, for that window, by this Thread: {asked:?}"
    );
}

#[gpui_kit::test]
fn a_press_on_the_lit_button_takes_the_share_back_cancelling_a_question_and_stopping_a_share(cx: &mut TestAppContext) {
    let held = Connected::held();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    let choose = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            drawn_in(window, cx, 860.0);
            click_on(window, cx, "chat-screen");
            drawn_again(window, cx);
            click_on(window, cx, "chat-screen-window");
        })
        .unwrap();
        cx.run_until_parked();
        redraw(cx);
    };
    let press = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            drawn_in(window, cx, 860.0);
            click_on(window, cx, "chat-screen");
        })
        .unwrap();
        cx.run_until_parked();
    };
    // Asked about, not begun: the press cancels, and nothing reaches the controller.
    choose(cx);
    assert!(matches!(step(), share::Step::Preview(_)), "asked about: {:?}", step());
    press(cx);
    assert_eq!(step(), share::Step::Idle, "a press on the lit button cancels the question");
    assert!(held.asked().is_empty(), "nothing was asked of the controller: {:?}", held.asked());
    // Begun: the press stops it, here and at once, and the controller is told.
    choose(cx);
    let request = share::with(|ui| ui.intend(share::Intent::Share)).expect("begun on the person's yes");
    share::send(request);
    share::with(|ui| ui.apply(share::Event::Granted { frame: None }));
    redraw(cx);
    press(cx);
    assert!(matches!(step(), share::Step::Ended(share::Ended { why: share::EndWhy::Person, .. })), "the share is over at once, by the person: {:?}", step());
    assert_eq!(held.asked().last(), Some(&share::Request::Stop(share::EndWhy::Person)), "and the controller is told to stop: {:?}", held.asked());
}

#[gpui_kit::test]
fn a_share_that_another_thread_holds_is_said_in_the_list_and_cannot_be_taken(cx: &mut TestAppContext) {
    let _held = Connected::held();
    let elsewhere = share::Scope::Window { id: 103, app: "Safari".into(), title: "Cursio docs".into() };
    share::with(|ui| ui.choose("thread-elsewhere", share::Recipient { agent: "Claude Code".into(), computer: None }, elsewhere.clone(), share::Asked::Person)).expect("the other Thread asks");
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_in(window, cx, 860.0);
        assert!(boxes.contains_key("chat-screen"), "the button is there for every Thread: {:?}", names_with(&boxes, "chat-"));
        click_on(window, cx, "chat-screen");
        let open = drawn_again(window, cx);
        assert!(open.contains_key("chat-screen-taken"), "the list says that another Thread has it: {:?}", names_with(&open, "chat-screen"));
        assert!(!open.contains_key("chat-screen-window"), "and offers no window: {:?}", names_with(&open, "chat-screen"));
        click_on(window, cx, "chat-screen-taken");
    })
    .unwrap();
    cx.run_until_parked();
    assert!(share::with(|ui| ui.is_of("thread-elsewhere")), "the share is still that Thread's");
    assert!(matches!(step(), share::Step::Preview(preview) if preview.scope == elsewhere), "and is of the same window: {:?}", step());
}

#[gpui_kit::test]
fn a_bar_with_no_room_for_the_screen_button_lists_its_rows_and_a_row_chooses_the_window(cx: &mut TestAppContext) {
    let _held = Connected::held();
    // A Thread whose sandbox is among its settings: that is a control with no place in the one row, so the bar is the planner's, and the screen button is kept after the model, the attach and the voice
    // (`Slot::keeping`), so it is among the first rows that the dots take over. The bar of a Thread with no setting has four controls, which have room in every pane that stands: a pane under 200 points gives up,
    // and no window of the app is narrower than that, so the widths that are tried are the windows that a Thread is drawn in.
    let settings = vec![setting("model", "Model", "model", "sonnet", "Claude Sonnet 4.5"), setting("sandbox", "Sandbox", "other", "ws", "workspace-write")];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex"), Event::Settings { items: settings }]);
    let mut listed_at = None;
    // Each width is a turn of its own, as every press of a person is: what a press raises (a list that Escape puts away says so by an event) reaches its listeners when the turn ends, not between two
    // widths of one turn. With every width in one turn, the list that Escape had put away at 300 points was still open when 276 was drawn, and the click at the dots was the press that shuts it: no rows.
    // A list that is still open in what was just drawn is put away by a press on its button, the way a person who finds it open would, so the click that opens it at this width is the first of its turn.
    for width in [860.0, 420.0, 360.0, 300.0, 276.0, 260.0, 240.0, 220.0, 200.0] {
        let listed = cx
            .update_window(handle, |_, window, cx| {
                let boxes = drawn_in(window, cx, width);
                if boxes.contains_key("chat-screen") {
                    return false;
                }
                // Not in the bar: the way in is among the rows of the overflow's list, at every width that has no room for the button.
                assert!(boxes.contains_key("chat-more"), "{width}: the button is left out of the bar, so the overflow is there: {:?}", names_with(&boxes, "chat-"));
                shut_the_list(window, cx, &boxes);
                click_on(window, cx, "chat-more");
                let open = drawn_again(window, cx);
                assert!(open.contains_key("chat-screen-window"), "{width}: the list of the overflow has the rows of the screen button: {:?}", names_with(&open, "chat-"));
                window.press("escape", cx);
                window.render_frame(cx);
                true
            })
            .unwrap();
        cx.run_until_parked();
        if listed {
            listed_at.get_or_insert(width);
        }
    }
    let width = listed_at.expect("a bar that is narrow enough has the screen button behind its overflow");
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_in(window, cx, width);
        shut_the_list(window, cx, &boxes);
        click_on(window, cx, "chat-more");
        drawn_again(window, cx);
        click_on(window, cx, "chat-screen-window");
    })
    .unwrap();
    cx.run_until_parked();
    assert!(matches!(step(), share::Step::Preview(preview) if matches!(preview.scope, share::Scope::Window { id: 102, .. })), "the row of the list chooses what the button does: {:?}", step());
}

/// Puts away the list of the overflow when it is still open in what was just drawn, by a press on the button that opens it (the press toggles), the way a person who finds it open would. It is asked where the
/// screen button is no part of the bar, so the row of the screen is drawn only by that list.
fn shut_the_list(window: &mut Window, cx: &mut App, boxes: &Drawn) {
    if boxes.contains_key("chat-screen-window") {
        click_on(window, cx, "chat-more");
        drawn_again(window, cx);
    }
}

#[gpui_kit::test]
fn the_keyboard_reaches_the_screen_button(cx: &mut TestAppContext) {
    let _held = Connected::held();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        window.render_frame(cx);
        let mut reached = false;
        for _ in 0..60 {
            window.press("tab", cx);
            window.render_frame(cx);
            if crate::controls::stop_here(window).as_deref() == Some("chat-screen") {
                reached = true;
                break;
            }
        }
        assert!(reached, "Tab reaches the screen button");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_place_of_the_button_is_kept_while_the_agent_is_on_its_way_and_it_is_for_this_computer_only(cx: &mut TestAppContext) {
    let _held = Connected::held();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |this, cx| {
            let theme = this.theme;
            let kept = this.screen_entry(theme, theme.text_dim, false, true, cx);
            assert!(kept.is_some_and(|entry| entry.slot() == Slot::Screen), "a place for it while the agent is on its way");
            assert!(this.screen_entry(theme, theme.text_dim, false, false, cx).is_none(), "and none where the field is not coming");
            this.local = false;
            assert!(this.screen_entry(theme, theme.text_dim, true, false, cx).is_none(), "none for a Thread whose agent is on another computer");
        })
    })
    .unwrap();
}
