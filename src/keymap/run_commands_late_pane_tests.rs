//! A key that runs several commands waits, for each command after the first, until the pane that has the keyboard is ready for it (b3790). A command that makes a pane (a split, a new tab) leaves the keyboard in a pane
//! that is not laid out yet and has not been told its size, so that nothing is running in it, and a command that is sent to it then is lost. How many frames that takes is not known (the first frame of a pane is not a
//! frame of the clock): the next command goes when the pane says that it is ready, and not after a count of frames. Here the pane is a stand-in that is ready only when the test says so.

use crate::keymap::run_commands::{Ready, WAIT_FRAMES, send};
use gpui_kit::{AnyWindowHandle, AppContext as _, Context, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, actions, div, px};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

actions!(run_commands_late_pane_tests, [Make, Say]);

/// What the stand-in pane that `Make` makes did with what it was sent.
#[derive(Default)]
struct Pane {
    /// Whether it is ready to hear: said by the test, as the first frame of a real pane is some time after it was made.
    ready: Cell<bool>,
    /// What it heard once it was ready.
    heard: RefCell<usize>,
    /// What was sent to it before it was ready, and so lost.
    lost: Cell<usize>,
}

/// Two places that can hold the keyboard. The first makes the second when it hears `Make`, and gives it the keyboard, as a split makes a pane; the second hears `Say` only when it is ready.
struct Place {
    first: FocusHandle,
    second: FocusHandle,
    shown: bool,
    pane: Rc<Pane>,
}

impl Render for Place {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let second = self.shown.then(|| {
            div().id("second").track_focus(&self.second).size(px(40.0)).on_action(cx.listener(|this: &mut Place, _: &Say, _, _| {
                if this.pane.ready.get() {
                    *this.pane.heard.borrow_mut() += 1;
                } else {
                    this.pane.lost.set(this.pane.lost.get() + 1);
                }
            }))
        });
        div().size_full().child(div().id("first").track_focus(&self.first).size(px(40.0)).on_action(cx.listener(|this: &mut Place, _: &Make, window, cx| {
            this.shown = true;
            this.second.focus(window, cx);
            cx.notify();
        }))).children(second)
    }
}

/// A window with the two places in it, drawn once, the keyboard in the first; the second is not drawn until the first makes it.
fn open(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Rc<Pane>) {
    let guard = crate::probe::lock_window();
    cx.update(gpui_kit::init);
    let pane: Rc<Pane> = Default::default();
    let own = pane.clone();
    let (handle, _place) = cx.update(|cx| {
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| {
            cx.new(|cx| {
                let (first, second) = (cx.focus_handle(), cx.focus_handle());
                first.focus(window, cx);
                Place { first, second, shown: false, pane: own }
            })
        })
        .expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        let _ = window.draw(cx);
    })
    .expect("the window is open");
    (guard, handle, pane)
}

/// One frame of the window, as the platform's loop makes it: what was asked for the next frame is done first, and then the window is drawn.
fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.simulate_next_frame(cx);
    })
    .expect("the window is open");
    cx.update_window(handle, |_, window, cx| {
        let _ = window.draw(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_next_command_waits_for_the_pane_that_the_first_made_to_be_ready_and_not_for_a_count_of_frames(cx: &mut TestAppContext) {
    let (_guard, handle, pane) = open(cx);
    let own = pane.clone();
    let ready: Ready = Rc::new(move |_, _| own.ready.get());
    cx.update_window(handle, |_, window, cx| send(vec![Box::new(Make), Box::new(Say)], ready, window, cx)).expect("the window is open");
    cx.run_until_parked();
    // Many more frames than a count of them could have been written for: the pane is not ready yet, and nothing has been sent to it.
    for _ in 0..40 {
        frame(cx, handle);
    }
    assert_eq!(pane.lost.get(), 0, "the second command was sent to a pane that was not ready, and lost");
    assert_eq!(*pane.heard.borrow(), 0, "and nothing was heard before the pane was ready");
    // The pane is ready: the next frame sends the command, and the pane hears it, once.
    pane.ready.set(true);
    frame(cx, handle);
    frame(cx, handle);
    assert_eq!((*pane.heard.borrow(), pane.lost.get()), (1, 0), "the second command was sent when the pane was ready, and heard once");
}

#[gpui_kit::test]
fn a_pane_that_never_says_it_is_ready_holds_the_next_command_for_the_most_frames_and_no_longer(cx: &mut TestAppContext) {
    let (_guard, handle, pane) = open(cx);
    // The stand-in hears whatever it is sent: it is the word of the window about it that never comes.
    pane.ready.set(true);
    let never: Ready = Rc::new(|_, _| false);
    cx.update_window(handle, |_, window, cx| send(vec![Box::new(Make), Box::new(Say)], never, window, cx)).expect("the window is open");
    cx.run_until_parked();
    for _ in 0..WAIT_FRAMES {
        frame(cx, handle);
    }
    assert_eq!(*pane.heard.borrow(), 0, "within the frames that it may wait the command is held back");
    for _ in 0..3 {
        frame(cx, handle);
    }
    assert_eq!(*pane.heard.borrow(), 1, "and when they are used up it goes, once: the rest of the keys are not held for ever");
}
