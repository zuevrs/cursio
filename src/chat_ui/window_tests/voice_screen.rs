//! The Voice screen of a Thread (`voice_screen.rs`) in a window of GPUI's test context: its head stands from the moment a share of a window goes on, a conversation or none, and its middle takes the
//! place of the list of messages only while a conversation is tied to the Thread as well; the middle draws the picture that the agent was handed, the ring over the place it pointed at and the step
//! that was confirmed, each of them only while the share holds it; and the controls are the person's own presses on the share, which give nothing until the controller says so. The controller is
//! the test's own, the picture is a made-up one, no microphone is opened and no agent runs.

use super::composer_axis::drawn_in;
use super::menus_and_slash::{drawn_again, names_with};
use super::mentions_and_drafts::click_on;
use super::message_time::{Boxes, at};
use super::screen_picture::made_up_picture;
use super::screen_share::{Connected, hello, redraw, step};
use super::screen_strip::{begin, draw_thread, say};
use super::voice_strip::{model, show, snapshot};
use super::*;
use crate::screen::attended_ui as share;
use crate::voice::turns::Phase;

/// What the screen draws of itself, by the names that a script clicks.
fn voice_names(drawn: &Boxes) -> Vec<&String> {
    drawn.keys().filter(|name| name.starts_with("voice-")).collect()
}

/// A Thread that is in a conversation, in a share that goes on of the window behind Cursio.
fn talking_in_a_share(cx: &mut TestAppContext) -> (Connected, WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let held = Connected::held();
    let (guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    begin(cx, handle);
    show(cx, handle, &view, Some(model("Codex", snapshot(Phase::Idle))));
    (held, guard, handle, view)
}

/// The picture of a window that stood at 100,100 and was 320 by 200 points.
fn frame(id: &str) -> share::Frame {
    let picture = made_up_picture(id);
    share::Frame { id: picture.id, width: picture.width, height: picture.height, png: picture.png, at: Some(share::Rect::new(100.0, 100.0, 320.0, 200.0)) }
}

/// The agent points at a place that lies in that window, in the picture that is named.
fn point(frame: &str) -> share::Event {
    share::Event::Pointed {
        frame: Some(frame.to_string()),
        highlight: share::Highlight { rect: share::Rect::new(160.0, 140.0, 80.0, 24.0), label: "Add one".into(), says: String::new(), doing: false },
    }
}

fn clicked_add() -> share::Event {
    share::Event::Worked(share::Done { label: "Add one".into(), action: "click".into(), came: None })
}

/// What the share holds for the Thread now.
fn voice_of(view: &Entity<ChatView>) -> share::Voice {
    let owner = crate::screen::attended::thread_name(view.entity_id().as_u64());
    share::voice(&owner).expect("the Thread holds the share")
}

/// The person opens the list of a control of the head, and the window draws it.
fn opened(cx: &mut TestAppContext, handle: AnyWindowHandle, control: &str) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        click_on(window, cx, control);
        drawn_again(window, cx)
    })
    .unwrap()
}

/// The person presses a row of the list that is open.
fn pressed(cx: &mut TestAppContext, handle: AnyWindowHandle, row: &str) {
    cx.update_window(handle, |_, window, cx| click_on(window, cx, row)).unwrap();
    cx.run_until_parked();
    redraw(cx);
}

#[gpui_kit::test]
fn the_head_stands_with_a_share_that_goes_on_and_the_middle_only_where_a_conversation_is_tied_to_the_thread(cx: &mut TestAppContext) {
    let _held = Connected::held();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    // A conversation and no share: the Thread keeps its list and its card.
    show(cx, handle, &view, Some(model("Codex", snapshot(Phase::Idle))));
    let talking = draw_thread(cx, handle);
    assert!(voice_names(&talking).is_empty(), "no share goes on, so there is no screen: {:?}", voice_names(&talking));
    show(cx, handle, &view, None);
    // A share that goes on and no conversation yet: the person has the head to pause, stop or change the window from, and the Thread keeps its list.
    begin(cx, handle);
    let sharing = draw_thread(cx, handle);
    for name in ["voice-head", "voice-target", "voice-access"] {
        assert!(sharing.contains_key(name), "{name} is drawn from the moment the share begins: {:?}", voice_names(&sharing));
    }
    assert!(!sharing.contains_key("voice-middle") && !sharing.contains_key("voice-picture"), "and the list is not taken before a conversation is held: {:?}", voice_names(&sharing));
    // Both: the middle is up in place of the list.
    show(cx, handle, &view, Some(model("Codex", snapshot(Phase::Idle))));
    let up = draw_thread(cx, handle);
    for name in ["voice-head", "voice-target", "voice-access", "voice-middle"] {
        assert!(up.contains_key(name), "{name} is drawn while the share goes on in the conversation: {:?}", voice_names(&up));
    }
    // The conversation ends and the share goes on: the head stays and the middle goes; it comes again with the conversation.
    show(cx, handle, &view, None);
    let silent = draw_thread(cx, handle);
    assert!(silent.contains_key("voice-head") && !silent.contains_key("voice-middle"), "the middle goes with the conversation: {:?}", voice_names(&silent));
    show(cx, handle, &view, Some(model("Codex", snapshot(Phase::Idle))));
    assert!(draw_thread(cx, handle).contains_key("voice-middle"), "and comes with it again");
    // The share ends: the screen goes with it.
    say(cx, share::Event::Ended(share::EndWhy::Person));
    let over = draw_thread(cx, handle);
    assert!(voice_names(&over).is_empty(), "a share that is over takes the screen with it: {:?}", voice_names(&over));
}

#[gpui_kit::test]
fn a_thread_without_a_call_can_explicitly_allow_control_and_switch(cx: &mut TestAppContext) {
    let held = Connected::held();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    begin(cx, handle);
    let menu = opened(cx, handle, "voice-access");
    assert!(menu.contains_key("voice-access-work-front"));
    pressed(cx, handle, "voice-access-work-front");
    assert!(matches!(held.asked().last(), Some(share::Request::WorkAndFront { .. })));
    assert_eq!(voice_of(&view).access, share::Reach::Look);
}

#[gpui_kit::test]
fn before_a_conversation_begins_the_head_has_the_same_controls_and_its_stop_ends_the_share(cx: &mut TestAppContext) {
    let held = Connected::held();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    begin(cx, handle);
    assert_eq!(voice_of(&view).access, share::Reach::Look, "a window is lent to be looked at");
    let open = opened(cx, handle, "voice-access");
    for row in ["voice-access-work", "voice-access-look", "voice-access-pause", "voice-access-stop"] {
        assert!(open.contains_key(row), "{row} is in the list with no conversation too: {:?}", names_with(&open, "voice-"));
    }
    pressed(cx, handle, "voice-access-stop");
    assert!(matches!(held.asked().last(), Some(share::Request::Stop(_))), "the stop reaches the controller: {:?}", held.asked());
}

#[gpui_kit::test]
fn the_picture_the_ring_and_the_step_are_drawn_while_the_share_holds_them_and_go_with_it(cx: &mut TestAppContext) {
    let (_held, _guard, handle, _view) = talking_in_a_share(cx);
    let waiting = draw_thread(cx, handle);
    assert!(waiting.contains_key("voice-wait") && !waiting.contains_key("voice-picture"), "the agent has been handed nothing yet: {:?}", voice_names(&waiting));

    say(cx, share::Event::Seen(frame("f1")));
    let seen = draw_thread(cx, handle);
    assert!(seen.contains_key("voice-picture") && !seen.contains_key("voice-wait"), "what it was handed is drawn: {:?}", voice_names(&seen));
    assert!(!seen.contains_key("voice-ring") && !seen.contains_key("voice-done"), "and nothing is pointed at or done yet: {:?}", voice_names(&seen));
    // The Thread is empty, and an empty Thread's field stands in the middle of the pane: with the picture up it stands at the foot, so that the picture lies over the strip and the field.
    let (picture, foot) = (at(&seen, "voice-picture"), ["chat-call", "chat-field"].iter().filter_map(|name| seen.get(*name)).map(|found| found.1).fold(f32::MAX, f32::min));
    assert!(picture.1 + picture.3 <= foot + 0.5, "the picture lies over the strip of the conversation and the field, not under them: {picture:?} over {foot}");

    say(cx, point("f1"));
    let pointed = draw_thread(cx, handle);
    let (picture, ring) = (at(&pointed, "voice-picture"), at(&pointed, "voice-ring"));
    assert!(
        ring.0 >= picture.0 - 0.5 && ring.1 >= picture.1 - 0.5 && ring.0 + ring.2 <= picture.0 + picture.2 + 0.5 && ring.1 + ring.3 <= picture.1 + picture.3 + 0.5,
        "the ring is over the picture: {ring:?} in {picture:?}"
    );

    say(cx, clicked_add());
    let worked = draw_thread(cx, handle);
    assert!(worked.contains_key("voice-done") && worked.contains_key("voice-ring"), "the step that was confirmed stands, with the ring over what it was done to: {:?}", voice_names(&worked));

    // The next picture is what the step came to: the ring is carried over it once, the step stays, and a picture after that has neither the ring nor a claim to it.
    say(cx, share::Event::Seen(frame("f2")));
    let next = draw_thread(cx, handle);
    assert!(next.contains_key("voice-ring") && next.contains_key("voice-done"), "the ring is carried over the picture that follows the step: {:?}", voice_names(&next));
    say(cx, share::Event::Seen(frame("f3")));
    let later = draw_thread(cx, handle);
    assert!(!later.contains_key("voice-ring") && later.contains_key("voice-picture"), "and not over the one after it: {:?}", voice_names(&later));

    say(cx, share::Event::Ended(share::EndWhy::Person));
    let over = draw_thread(cx, handle);
    assert!(voice_names(&over).is_empty(), "nothing of the lease is left once it is over: {:?}", voice_names(&over));
}

#[gpui_kit::test]
fn a_spoken_request_cannot_upgrade_an_independent_window_during_a_call(cx: &mut TestAppContext) {
    let (_held, _guard, handle, view) = talking_in_a_share(cx);
    let request = |cx: &mut TestAppContext| {
        cx.update(|cx| view.update(cx, |this, cx| this.screen_needs(share::Needs { authority: true, approval: false }, cx)));
    };
    request(cx);
    assert!(matches!(step(), share::Step::Live(live) if live.asking.is_none()));
    show(cx, handle, &view, None);
    request(cx);
    let old = share::with(|ui| ui.live().unwrap().asking.as_ref().unwrap().id);
    show(cx, handle, &view, Some(model("Codex", snapshot(Phase::Idle))));
    share::with(|ui| {
        assert!(ui.live().unwrap().asking.is_none());
        assert_eq!(ui.intend(share::Intent::Allow(old)), None);
        assert_eq!(ui.live().unwrap().reach, share::Reach::Look);
    });
}

#[gpui_kit::test]
fn a_share_that_predates_the_call_cannot_give_it_control(cx: &mut TestAppContext) {
    let (held, _guard, handle, view) = talking_in_a_share(cx);
    assert_eq!(voice_of(&view).access, share::Reach::Look, "a window is lent to be looked at");
    let open = opened(cx, handle, "voice-access");
    for row in ["voice-access-work", "voice-access-look", "voice-access-pause", "voice-access-stop"] {
        assert!(open.contains_key(row), "{row} is in the list: {:?}", names_with(&open, "voice-"));
    }

    assert!(!open.contains_key("voice-access-work-front"), "a share that predates the call cannot be handed over as part of it");

    // An older share must refuse the ordinary Work press as well as Work and Front.
    pressed(cx, handle, "voice-access-work");
    assert!(!held.asked().iter().any(|ask| matches!(ask, share::Request::Work { .. })));
    assert_eq!(voice_of(&view).access, share::Reach::Look);
}

#[gpui_kit::test]
fn the_controls_of_the_head_are_the_persons_presses_and_give_nothing_before_the_controller_says_so(cx: &mut TestAppContext) {
    // Use a share owned by this Thread, not one that preceded an unrelated call.
    let held = Connected::held();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    begin(cx, handle);
    opened(cx, handle, "voice-access");
    // The right to work is the person's press and is asked of the controller; the screen says what is so until the controller answers.
    pressed(cx, handle, "voice-access-work");
    assert!(matches!(held.asked().last(), Some(share::Request::Work { .. })), "the controller was asked: {:?}", held.asked());
    assert_eq!(voice_of(&view).access, share::Reach::Look, "and nothing is given before it says so");
    say(cx, share::Event::Reach(share::Reach::Work));
    assert_eq!(voice_of(&view).access, share::Reach::Work, "what the controller said is what the screen says");

    opened(cx, handle, "voice-access");
    pressed(cx, handle, "voice-access-look");
    assert!(matches!(held.asked().last(), Some(share::Request::Look { .. })), "taking it back is asked as well: {:?}", held.asked());
    say(cx, share::Event::Reach(share::Reach::Look));
    assert_eq!(voice_of(&view).access, share::Reach::Look);

    // Pausing stands still at once, and the same row goes on again.
    opened(cx, handle, "voice-access");
    pressed(cx, handle, "voice-access-pause");
    assert!(matches!(held.asked().last(), Some(share::Request::Pause)), "the controller is told of the pause: {:?}", held.asked());
    assert!(voice_of(&view).paused.is_some(), "the share stands still");
    opened(cx, handle, "voice-access");
    pressed(cx, handle, "voice-access-pause");
    assert!(matches!(held.asked().last(), Some(share::Request::Resume)), "the same row goes on again: {:?}", held.asked());

    opened(cx, handle, "voice-access");
    pressed(cx, handle, "voice-access-stop");
    assert!(matches!(held.asked().last(), Some(share::Request::Stop(_))), "and the last row stops showing: {:?}", held.asked());
}

#[gpui_kit::test]
fn another_window_chosen_in_the_head_ends_what_was_lent_and_asks_for_a_new_go(cx: &mut TestAppContext) {
    let (held, _guard, handle, view) = talking_in_a_share(cx);
    say(cx, share::Event::Seen(frame("f1")));
    assert!(voice_of(&view).frame.is_some(), "the agent was handed a picture under the lease");
    let open = opened(cx, handle, "voice-target");
    // Selecting a different tile leaves the old lease intact until Share is pressed.
    let before = held.asked();
    assert!(open.contains_key("chat-screen-window-103"), "{:?}", names_with(&open, "chat-screen"));
    pressed(cx, handle, "chat-screen-window-103");
    assert_eq!(held.asked(), before);
    assert!(voice_of(&view).frame.is_some());
    pressed(cx, handle, "chat-screen-go");
    let requests = held.asked();
    assert!(matches!(&requests[before.len()..], [
        share::Request::Stop(share::EndWhy::Person),
        share::Request::Grant { scope: share::Scope::Window { id: 103, .. }, .. },
    ]), "{requests:?}");
    assert!(matches!(step(), share::Step::Starting(_)));
    let asking = draw_thread(cx, handle);
    assert!(voice_names(&asking).is_empty(), "the old picture is gone while the controller decides: {:?}", voice_names(&asking));
}

#[gpui_kit::test]
fn a_window_shown_from_the_call_strip_is_taken_back_when_that_call_ends(cx: &mut TestAppContext) {
    hand_over_during_call(cx, "call-screen");
}

#[gpui_kit::test]
fn the_composer_screen_control_is_hidden_during_a_call(cx: &mut TestAppContext) {
    let _connected = Connected::held();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    show(cx, handle, &view, Some(model("Codex", snapshot(Phase::Idle))));
    let open = draw_thread(cx, handle);
    // The call owns sharing on the stage while the compact composer stays available.
    assert!(!open.contains_key("chat-screen") && open.contains_key("chat-field"));
    assert!(open.contains_key("call-screen"));
}

#[gpui_kit::test]
fn ending_a_call_cancels_the_call_choice_before_consent(cx: &mut TestAppContext) {
    let held = Connected::held();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    show(cx, handle, &view, Some(model("Codex", snapshot(Phase::Idle))));
    opened(cx, handle, "call-screen");
    pressed(cx, handle, "chat-screen-window");
    // The unsubmitted choice belongs to the call. A late Share cannot grant it.
    assert!(draw_thread(cx, handle).contains_key("chat-screen-go"));
    assert_eq!(step(), share::Step::Idle);
    assert!(held.asked().is_empty());
    show(cx, handle, &view, None);
    if draw_thread(cx, handle).contains_key("chat-screen-go") {
        pressed(cx, handle, "chat-screen-go");
    }
    assert_eq!(step(), share::Step::Idle);
    assert!(held.asked().is_empty());
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn the_live_voice_channel_can_lend_and_reclaim_a_window(cx: &mut TestAppContext) {
    hand_over_with(cx, "call-screen", true);
}

fn hand_over_during_call(cx: &mut TestAppContext, control: &str) {
    hand_over_with(cx, control, false);
}

fn hand_over_with(cx: &mut TestAppContext, control: &str, direct: bool) {
    let held = Connected::held();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    let channel = |phase| {
        let local = model("Codex", snapshot(phase));
        #[cfg(target_os = "macos")]
        if direct {
            let mut active = local;
            active.what = crate::call_panel::What::Direct { scoped: false, mic: Default::default(), call: 71, stage: crate::codex_bridge::subscription::Stage::Listening, history: false, window: false };
            return active;
        }
        let _ = direct;
        local
    };
    show(cx, handle, &view, Some(channel(Phase::Idle)));
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        click_on(window, cx, control);
        drawn_again(window, cx);
        click_on(window, cx, "chat-screen-window");
    })
    .unwrap();
    cx.run_until_parked();
    redraw(cx);
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        click_on(window, cx, "chat-screen-go");
    })
    .unwrap();
    cx.run_until_parked();
    say(cx, share::Event::Granted { frame: None });
    show(cx, handle, &view, Some(channel(Phase::Waiting)));
    assert!(matches!(step(), share::Step::Live(_)));
    let menu = opened(cx, handle, "voice-access");
    assert!(menu.contains_key("voice-access-work-front"), "a call can hand its own window over in one press");
    pressed(cx, handle, "voice-access-work-front");
    assert!(matches!(held.asked().last(), Some(share::Request::WorkAndFront { .. })));
    assert_eq!(voice_of(&view).access, share::Reach::Look, "no control before the controller says yes");
    show(cx, handle, &view, None);
    assert_eq!(held.asked().last(), Some(&share::Request::Stop(share::EndWhy::Person)));
    assert!(matches!(step(), share::Step::Ended(_)));
}

#[gpui_kit::test]
fn an_open_access_menu_tracks_focus_loss_and_recovery(cx: &mut TestAppContext) {
    let (held, _guard, handle, view) = talking_in_a_share(cx);
    for _ in 0..2 {
        opened(cx, handle, "voice-access");
        say(cx, share::Event::Paused(share::PauseWhy::Away));
        pressed(cx, handle, "voice-access-pause");
        assert!(matches!(held.asked().last(), Some(share::Request::Resume)));
        say(cx, share::Event::Resumed);
        assert!(voice_of(&view).paused.is_none());
    }
    opened(cx, handle, "voice-access");
    say(cx, share::Event::Paused(share::PauseWhy::Typing));
    let before = held.asked().len();
    pressed(cx, handle, "voice-access-work");
    assert_eq!(held.asked().len(), before);
}

#[gpui_kit::test]
fn only_the_current_controlled_window_can_switch_on_recovery(cx: &mut TestAppContext) {
    let held = Connected::held();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    begin(cx, handle);
    share::with(|ui| ui.strip_is(true));
    say(cx, share::Event::Reach(share::Reach::Work));
    opened(cx, handle, "voice-access");
    say(cx, share::Event::Paused(share::PauseWhy::Away));
    pressed(cx, handle, "voice-access-pause");
    let scope = voice_of(&view).scope.unwrap();
    assert!(matches!(held.asked().last(), Some(share::Request::FrontAndResume { scope: target, .. }) if target == &scope));

    say(cx, share::Event::Resumed);
    opened(cx, handle, "voice-access");
    say(cx, share::Event::Paused(share::PauseWhy::Away));
    say(cx, share::Event::Reach(share::Reach::Look));
    pressed(cx, handle, "voice-access-pause");
    assert!(matches!(held.asked().last(), Some(share::Request::Resume)));
}
