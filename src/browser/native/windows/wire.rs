//! What the system's web view tells the window, and the one rule of it: a handler that the system calls only turns what it was told into an `Event` and pushes it (`tell`), so that no callback of the system runs
//! window code.
//!
//! Every call that finishes later takes a handler: an object of COM that the host implements and the system calls back (the environment that is asked for, the controller of a page, each event of a page, the result of a
//! script, a picture of the page). The binding makes them: `XHandler::create(Box::new(closure))`, where the closure is `FnOnce` for the one answer to a call (the binding takes it out when it is called, so a second
//! call does nothing) and `FnMut` for an event that comes many times (added with `add_X(&handler, &mut token)`, and taken away with `remove_X(token)` when what it was added to is let go of). The host makes none
//! of them itself: the binding's macro for COM objects (`#[implement]`) writes the paths of a crate that Cursio does not depend on. A handler is called on the thread that made it, which is the window's single-threaded
//! apartment: from the message loop that the window runs, or inside the call that asked. Both were measured with a real runtime: the environment's handler ran inside the call, and the controller's (which starts the
//! browser's own process) about a second after the call had returned, from the application's own loop, on the same thread. So a closure need not be `Send`, and nothing here may rely on the one or the other.
//!
//! What a closure does with what it is given: it turns it into plain values (a COM object belongs to its thread and does not go in an `Event`: the host keeps it in state of its own that the closure shares, the way
//! `runtime` keeps the environment), and says what the window has to hear through `tell`. It never takes the window, never waits for anything and never pumps messages (a wait that pumps the loop of the
//! window runs its other handlers inside this one). The files that make handlers do not name the window at all, and a test reads them for it.

use super::super::{Event, Events};
use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// The one door of every handler. `make` turns what the system said into the event that the window is to hear, or into none where the window has no use for it; the event is put in the queue and the window is woken.
/// Whatever came of `make`, the system is answered that all is well: what a handler does is no failure of the system's own call, and a panic must not cross into the system (a panic out of a function that the system
/// calls ends the whole program), so one is told to the window as the end of the web view (`Event::Down`).
pub(super) fn tell(events: &Events, make: impl FnOnce() -> Option<Event>) -> windows::core::Result<()> {
    match catch_unwind(AssertUnwindSafe(make)) {
        Ok(Some(event)) => events.push(event),
        Ok(None) => {}
        Err(panic) => events.push(Event::Down { why: format!("a handler of the web view panicked: {}", panic_words(panic.as_ref())) }),
    }
    Ok(())
}

/// `tell` for a handler that has more than one thing to say of what the system said (a page that changed in more than one way): the events are put in the queue in order, the window is woken for each, and a panic is
/// told as one event of the end of the web view, with none of what `make` had not finished saying.
pub(super) fn tell_all(events: &Events, make: impl FnOnce() -> Vec<Event>) -> windows::core::Result<()> {
    match catch_unwind(AssertUnwindSafe(make)) {
        Ok(told) => told.into_iter().for_each(|event| events.push(event)),
        Err(panic) => events.push(Event::Down { why: format!("a handler of the web view panicked: {}", panic_words(panic.as_ref())) }),
    }
    Ok(())
}

/// What a panic said, where it said it in words.
fn panic_words(panic: &(dyn Any + Send)) -> &str {
    panic.downcast_ref::<&str>().copied().or_else(|| panic.downcast_ref::<String>().map(String::as_str)).unwrap_or("it said nothing in words")
}

#[cfg(test)]
mod tests {
    use super::super::stand_in;
    use super::*;
    use webview2_com::NewBrowserVersionAvailableEventHandler;
    use windows::core::IUnknown;

    fn down(why: &str) -> Event {
        Event::Down { why: why.to_string() }
    }

    /// The words of what was told, for the tests that look at them.
    fn told_in_words(events: &Events) -> Vec<String> {
        events.take().iter().map(|event| stand_in::why_down(event).to_string()).collect()
    }

    #[test]
    fn a_handler_tells_the_window_by_an_event_and_answers_the_system_that_all_is_well() {
        let (events, mut woken) = stand_in::listening();
        let answered = tell(&events, || Some(down("it ended")));
        assert!(answered.is_ok());
        assert_eq!(events.take(), vec![down("it ended")]);
        assert!(woken.try_recv().is_ok(), "the window is woken to read it");
        assert!(events.take().is_empty(), "an event is read once");
    }

    #[test]
    fn what_the_window_has_no_use_for_is_not_told_and_does_not_wake_it() {
        let (events, mut woken) = stand_in::listening();
        assert!(tell(&events, || None).is_ok());
        assert!(events.take().is_empty());
        assert!(woken.try_recv().is_err(), "nothing was queued to wake the window for");
    }

    #[test]
    fn a_handler_that_panics_is_told_to_the_window_and_does_not_cross_into_the_system() {
        let (events, _woken) = stand_in::listening();
        assert!(tell(&events, || panic!("a text of the handler")).is_ok());
        assert!(tell(&events, || panic!("{}", 7)).is_ok());
        let told = told_in_words(&events);
        assert_eq!(told.len(), 2);
        assert!(told[0].contains("panicked") && told[0].contains("a text of the handler"), "{}", told[0]);
        assert!(told[1].contains("panicked") && told[1].contains('7'), "{}", told[1]);
    }

    #[test]
    fn the_queue_is_filled_from_any_thread_and_wakes_the_window_for_each_event() {
        fn is_thread_safe<T: Send + Sync>() {}
        is_thread_safe::<Events>();
        let (events, mut woken) = stand_in::listening();
        std::thread::scope(|scope| {
            for n in 0..4 {
                let events = events.clone();
                scope.spawn(move || {
                    assert!(tell(&events, || Some(down(&format!("from the thread {n}")))).is_ok());
                });
            }
        });
        let mut told = told_in_words(&events);
        told.sort();
        assert_eq!(told, ["from the thread 0", "from the thread 1", "from the thread 2", "from the thread 3"]);
        let mut wakes = 0;
        while woken.try_recv().is_ok() {
            wakes += 1;
        }
        assert_eq!(wakes, 4, "one wake for each event");
    }

    #[test]
    fn a_handler_of_an_event_that_comes_many_times_pushes_one_event_each_time() {
        // The pattern for every event of a page, tried on the binding's handler of an event of the environment (the stand-in of the environment is the sender).
        let (events, _woken) = stand_in::listening();
        let (environment, _released) = stand_in::environment("157.0.4341.60");
        let mut times = 0;
        let kept = events.clone();
        let handler = NewBrowserVersionAvailableEventHandler::create(Box::new(move |_sender, _arguments| {
            times += 1;
            let time = times;
            tell(&kept, || Some(down(&format!("the {time}. time"))))
        }));
        for _ in 0..2 {
            // SAFETY: the handler and the environment are live objects; this is the call that the system makes each time that the event comes.
            unsafe { handler.Invoke(&environment, None::<&IUnknown>) }.expect("the handler answers the system");
        }
        assert_eq!(told_in_words(&events), ["the 1. time", "the 2. time"]);
    }

    #[test]
    fn a_handler_with_more_than_one_thing_to_say_pushes_them_in_order_and_wakes_the_window_for_each() {
        let (events, mut woken) = stand_in::listening();
        assert!(tell_all(&events, || vec![down("first"), down("second"), down("third")]).is_ok());
        assert_eq!(told_in_words(&events), ["first", "second", "third"]);
        let mut wakes = 0;
        while woken.try_recv().is_ok() {
            wakes += 1;
        }
        assert_eq!(wakes, 3, "one wake for each event");
        assert!(tell_all(&events, Vec::new).is_ok());
        assert!(events.take().is_empty(), "nothing to say is not told");
        assert!(woken.try_recv().is_err(), "and does not wake the window");
    }

    #[test]
    fn a_handler_with_many_things_to_say_that_panics_is_told_as_one_end_of_the_web_view_and_does_not_cross_into_the_system() {
        let (events, _woken) = stand_in::listening();
        assert!(tell_all(&events, || panic!("a text of the handler")).is_ok());
        let told = told_in_words(&events);
        assert_eq!(told.len(), 1);
        assert!(told[0].contains("panicked") && told[0].contains("a text of the handler"), "{}", told[0]);
    }

    #[test]
    fn the_files_that_make_handlers_know_no_window() {
        for (name, text) in [("runtime.rs", include_str!("runtime.rs")), ("wire.rs", include_str!("wire.rs")), ("web.rs", include_str!("web.rs")), ("watch.rs", include_str!("watch.rs")), ("read.rs", include_str!("read.rs")), ("pick.rs", include_str!("pick.rs")), ("record.rs", include_str!("record.rs"))] {
            for word in [concat!("gpui", "_kit"), concat!("gpui", "::"), concat!("&mut ", "Window"), concat!("Context", "<")] {
                assert!(!text.contains(word), "{name} names the window ({word}): a handler would be able to run window code");
            }
        }
    }
}
