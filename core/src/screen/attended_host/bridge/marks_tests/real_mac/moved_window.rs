//! The ring that the person sees when the shared window is moved by something other than the agent: the Mac's own adapter, over a made-up window, sees at the host's tick that the window stands
//! elsewhere than where the point was made, and the ring that was drawn from that point is taken off, with no request of the agent and nothing asked of the adapter or the window for it. A ring that was
//! made after the move, a window that is off the screen for a moment, one that was closed or replaced, and a share that was ended and begun again each keep what they had, and nothing that was found for
//! one share is acted on for another. The layers are those of `real_mac`: no window, input, capture or permission of this Mac is in any of them.

use super::*;
use crate::screen::attended_mac::OFF_SCREEN_MS;

/// The ring of a point at the Save button of the made-up window where it stands, and where it stands 30 points to the right.
fn at_save() -> ui::Highlight {
    ring((120.0, 240.0, 80.0, 28.0), "Save")
}

fn at_save_moved() -> ui::Highlight {
    ring((150.0, 240.0, 80.0, 28.0), "Save")
}

#[test]
fn a_window_moved_from_outside_takes_the_ring_off_at_the_next_tick_and_nothing_is_asked_of_the_agent_or_the_adapter() {
    let over = over();
    over.share();
    let (frame, save) = over.look("Save");
    assert_eq!(over.show(&frame, &save).0["ok"], true);
    assert_eq!(over.marking(), Some(at_save()));
    let asked = over.stage.asked().len();
    let told = Arc::new(Mutex::new(Vec::<&'static str>::new()));
    let into = told.clone();
    over.live.controller().subscribe(move |event| into.locked().push(word(event)));

    // The window stays where the point was made: the ring stays, however many ticks there are.
    for _ in 0..3 {
        over.live.poll();
    }
    assert_eq!(over.marking(), Some(at_save()));

    // Something other than the agent drags the window. No request is made; the next tick is what finds it, and the ring is taken off.
    over.stage.move_window(30.0);
    over.live.poll();
    assert_eq!(over.marking(), None, "the element is not under the ring any more");
    assert_eq!(over.stage.asked().len(), asked, "nothing was asked of the adapter for it");
    assert!(told.locked().is_empty(), "the controller heard nothing of it: {:?}", told.locked());
    assert!(matches!(over.strip.step(), ui::Step::Live(_)) && over.strip.live().paused.is_none(), "the share goes on as it was: {:?}", over.strip.step());
    assert!(over.live.controller().lease_of(THREAD).is_some(), "the window that moved is the window that was lent");

    // The ticks after it say nothing more.
    for _ in 0..2 {
        over.live.poll();
    }
    assert_eq!(over.marking(), None);
    assert!(told.locked().is_empty());
}

#[test]
fn a_point_after_the_move_rings_where_the_element_is_and_the_ring_stays_where_the_window_stays() {
    let over = over();
    over.share();
    let (frame, save) = over.look("Save");
    assert_eq!(over.show(&frame, &save).0["ok"], true);
    over.stage.move_window(30.0);
    over.live.poll();
    assert_eq!(over.marking(), None);

    // The agent looks again and points: the ring is of the place that the element has now, and it is a ring of its own, not the old one come back.
    let (frame, save) = over.look("Save");
    assert_eq!(over.marking(), None);
    let (shown, _) = over.show(&frame, &save);
    assert_eq!(shown["ok"], true, "{shown}");
    assert_eq!(over.marking(), Some(at_save_moved()));
    for _ in 0..3 {
        over.live.poll();
    }
    assert_eq!(over.marking(), Some(at_save_moved()), "the window is where the point was made");

    // It moves again, and the ring goes again: each move is found against the place of the point that was made last.
    over.stage.move_window(-30.0);
    over.live.poll();
    assert_eq!(over.marking(), None);
}

#[test]
fn a_point_made_after_the_move_and_before_the_tick_that_finds_it_is_not_taken_off() {
    let over = over();
    over.share();
    let (frame, save) = over.look("Save");
    assert_eq!(over.show(&frame, &save).0["ok"], true);

    // The window moves and the agent's point, made for where the element is now, comes first: its answer is the fresh ring, and the tick finds the window where that point was made.
    over.stage.move_window(30.0);
    let (frame, save) = over.look("Save");
    assert_eq!(over.show(&frame, &save).0["ok"], true);
    assert_eq!(over.marking(), Some(at_save_moved()));
    for _ in 0..3 {
        over.live.poll();
    }
    assert_eq!(over.marking(), Some(at_save_moved()));
}

#[test]
fn a_window_that_is_off_the_screen_for_a_moment_keeps_its_ring_and_one_that_comes_back_elsewhere_loses_it_once_it_is_listed() {
    let over = over();
    over.share();
    let (frame, save) = over.look("Save");
    assert_eq!(over.show(&frame, &save).0["ok"], true);

    // Away, as when its app is hidden or the person is in another Space: nothing is known of where it is, and the ring stays for as long as the window has its moment.
    over.stage.put_the_window_away(true);
    over.live.poll();
    over.stage.wait(OFF_SCREEN_MS / 2);
    over.live.poll();
    assert_eq!(over.marking(), Some(at_save()));
    assert!(over.ended().is_none(), "{:?}", over.strip.step());

    // Back where it was: the ring is as it was. Away again and back elsewhere: it is found when it is listed.
    over.stage.put_the_window_away(false);
    over.live.poll();
    assert_eq!(over.marking(), Some(at_save()));
    over.stage.put_the_window_away(true);
    over.live.poll();
    over.stage.move_window(30.0);
    over.stage.wait(OFF_SCREEN_MS / 2);
    over.live.poll();
    assert_eq!(over.marking(), Some(at_save()), "it is not listed, so nothing is known of where it is");
    over.stage.put_the_window_away(false);
    over.live.poll();
    assert_eq!(over.marking(), None);
    assert!(over.ended().is_none() && over.live.controller().lease_of(THREAD).is_some(), "{:?}", over.strip.step());
}

#[test]
fn a_window_that_is_closed_ends_the_share_after_its_moment_as_it_did_and_a_move_found_before_it_is_none_of_that() {
    let over = over();
    over.share();
    let (frame, save) = over.look("Save");
    assert_eq!(over.show(&frame, &save).0["ok"], true);

    over.stage.close_the_window();
    over.live.poll();
    assert_eq!(over.marking(), Some(at_save()), "a window that is not listed has a moment");
    over.stage.wait(OFF_SCREEN_MS);
    over.live.poll();
    assert_eq!(over.ended(), Some(ui::EndWhy::WindowGone), "{:?}", over.strip.step());
    assert!(over.live.controller().lease_of(THREAD).is_none());
    over.live.poll();
    assert_eq!(over.ended(), Some(ui::EndWhy::WindowGone), "the ticks after it change nothing: {:?}", over.strip.step());
}

#[test]
fn a_window_that_was_moved_and_then_replaced_ends_the_share_as_a_replaced_window_does_and_nothing_is_rung() {
    let over = over();
    over.share();
    let (frame, save) = over.look("Save");
    assert_eq!(over.show(&frame, &save).0["ok"], true);

    // The window is dragged, and before the tick that would find it another process has its number: that is what is told, at once, and the share ends as it does for a window that went.
    over.stage.move_window(30.0);
    over.stage.give_the_window_number_to_another_process();
    over.live.poll();
    assert_eq!(over.ended(), Some(ui::EndWhy::WindowGone), "{:?}", over.strip.step());
    assert!(over.live.controller().lease_of(THREAD).is_none());
    assert_eq!(over.stage.mark_left_behind(), None, "nothing was found of a mark for a window that is not the one that was lent");
}

#[test]
fn what_was_found_for_one_share_is_never_acted_on_for_the_next_one() {
    let over = over();
    over.share();
    let (frame, save) = over.look("Save");
    assert_eq!(over.show(&frame, &save).0["ok"], true);

    // The window moves, and the person stops the share before the tick that would find it: the share that is over is told nothing, and how it ended is how it ends.
    over.stage.move_window(30.0);
    let stop = over.strip.press(ui::Intent::Stop).expect("a stop asks while it goes on");
    over.bridge.request(stop);
    assert_eq!(over.ended(), Some(ui::EndWhy::Person), "{:?}", over.strip.step());
    over.live.poll();
    assert_eq!(over.ended(), Some(ui::EndWhy::Person), "the tick that follows does not change how it ended: {:?}", over.strip.step());

    // The person shares the window again, where it stands now, and the agent points: the ring is of the new place, and the ticks that follow find the window where that point was made.
    over.strip.0.locked().dismiss();
    over.share();
    let (frame, save) = over.look("Save");
    assert_eq!(over.marking(), None);
    assert_eq!(over.show(&frame, &save).0["ok"], true);
    assert_eq!(over.marking(), Some(at_save_moved()));
    for _ in 0..3 {
        over.live.poll();
    }
    assert_eq!(over.marking(), Some(at_save_moved()));
}
