//! Where a window listens for the keys that a chord cannot say (k5 of `build83_keys_layer`): a prefix and the key after it. The keymap binds
//! chords; this reads the press before the keymap does, because the press that is the prefix must reach nobody, not the program in the pane and
//! not a command, and the key after it must run the command that has it and be heard by nobody else.
//!
//! ONE interceptor on the whole app (`install`), put on once however often the keys are bound again. It asks `chains::Machine` what each press
//! does, with the time `widgets::now()` gives (a test steps that clock by hand), and then does the one thing the machine says: lets the press
//! go on, takes it and waits, takes it and runs a command, or takes it and cancels. A window with no prefix set costs one comparison a press.
//!
//! The wait is the thread's, as everything of the keymap is (`live`): one window is one thread, and a person presses keys in one window.

use super::chains::{self, Choice, Machine, Step};
use super::chord::Chord;
use super::{edit, live};
use crate::widgets;
use gpui_kit::{AnyWindowHandle, App, Global, Keystroke, Subscription, Window};
use std::cell::RefCell;

/// The app has the interceptor.
struct Listening(#[allow(dead_code)] Subscription);

impl Global for Listening {}

/// Whether the wait is on, and in which window it was begun.
#[derive(Default)]
struct Wait {
    machine: Machine,
    window: Option<AnyWindowHandle>,
}

thread_local! {
    static WAIT: RefCell<Wait> = RefCell::new(Wait::default());
}

/// What the chip lists: the prefix that was pressed, and what each key after it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    pub prefix: Chord,
    pub choices: Vec<Choice>,
}

/// Puts the interceptor on the app, once. It is the first to see a press, as it is put on when the keys are first bound and the page that records
/// a key puts its own on later.
pub fn install(cx: &mut App) {
    if cx.has_global::<Listening>() {
        return;
    }
    let subscription = cx.intercept_keystrokes(|event, window, cx| {
        if heard(&event.keystroke, window, cx) {
            cx.stop_propagation();
        }
    });
    cx.set_global(Listening(subscription));
}

/// Whether the press was used up here, so that the keymap and the program do not get it.
fn heard(keystroke: &Keystroke, window: &mut Window, cx: &mut App) -> bool {
    let armed = live::armed();
    if armed.prefix.is_none() {
        WAIT.with(|wait| wait.borrow_mut().machine.reset());
        return false;
    }
    let handle = window.window_handle();
    let now = widgets::now();
    let press = Chord::new(edit::mods_of(keystroke), &keystroke.key);
    let terminal = window.context_stack().iter().any(|context| context.contains("Terminal"));
    let layout = live::layout();
    let step = WAIT.with(|wait| {
        let mut wait = wait.borrow_mut();
        // A press in another window ends a wait that was begun in this one: the second key is for the window of the first.
        if wait.window != Some(handle) {
            wait.machine.reset();
        }
        let step = wait.machine.press(&press, now, &armed, terminal, layout.as_deref());
        if step == Step::Wait {
            wait.window = Some(handle);
        }
        step
    });
    match step {
        Step::Pass => return false,
        Step::Wait => repaint_when_over(handle, cx),
        // The command runs as if its key had been pressed: along the focused element's path, as the keymap does.
        Step::Run(row) => window.dispatch_action((row.make)(), cx),
        Step::Cancel => {}
    }
    window.refresh();
    true
}

/// Asks the window for a frame when the wait is over, so that the chip goes without another key. Not where the clock is stepped by hand: there a
/// script takes the picture after it has said how much time went by.
fn repaint_when_over(handle: AnyWindowHandle, cx: &mut App) {
    if widgets::step_mode() {
        return;
    }
    cx.spawn(async move |cx| {
        cx.background_executor().timer(chains::HOLD).await;
        cx.update(|cx| {
            handle.update(cx, |_, window, _| window.refresh()).ok();
        });
    })
    .detach();
}

/// The chip's words while the wait is on in `window`, else nothing.
pub fn hint(window: AnyWindowHandle) -> Option<Hint> {
    let waiting = WAIT.with(|wait| {
        let wait = wait.borrow();
        wait.window == Some(window) && wait.machine.waiting(widgets::now())
    });
    waiting.then(hint_now).flatten()
}

/// The same, in whichever window the wait was begun, for a script that cannot read a picture.
pub fn hint_anywhere() -> Option<Hint> {
    let waiting = WAIT.with(|wait| wait.borrow().machine.waiting(widgets::now()));
    waiting.then(hint_now).flatten()
}

fn hint_now() -> Option<Hint> {
    let armed = live::armed();
    Some(Hint { prefix: armed.prefix.clone()?, choices: armed.choices() })
}

/// The wait is over without a key (the keys were bound again, or a test ends one).
pub fn reset() {
    WAIT.with(|wait| *wait.borrow_mut() = Wait::default());
}
