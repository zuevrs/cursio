//! Where a window listens for the keys that a chord cannot say (k5 and k6 of `build83_keys_layer`, k1 of `build184`): a prefix and the key after it, two
//! or three chords one after another, and a modifier tapped twice. The keymap binds chords; this reads the press before the keymap does, because the
//! press that is the prefix must reach nobody, not the program in the pane and not a command, and the key after it must run the command that has it and
//! be heard by nobody else.
//!
//! ONE interceptor on the whole app (`install`), put on once however often the keys are bound again. It asks `taps::Taps` and `chains::Machine`
//! what each press does, with the time `widgets::now()` gives (a test steps that clock by hand), and then does the one thing they say: lets the
//! press go on, takes it and waits, takes it and runs a command, or takes it and cancels. A window with no prefix, no sequence and no double tap set
//! costs one comparison a press.
//!
//! A sequence never swallows a key. The chords of a wait are taken, so the program in the pane does not hear a chord that may be the start of a
//! sequence, and are kept as they were pressed (`Wait::held`); when the wait ends with no command (the next key is none of the sequence's, or the
//! time is over) they are given back to the window, oldest first and then the press that ended it, each through `Window::dispatch_keystroke` with
//! this interceptor standing aside (`GIVING_BACK`), so that the first chord alone does what it did. That is done after the press that ended the wait
//! has been handled (`cx.defer`), in the window the wait was begun in. The prefix's wait is tmux's and gives nothing back. A sequence that begins with a letter is
//! heard in a pane and not in a field: a letter that is typed into one (`modes::types_into_text`) is the field's, never held back and never taken for a command.
//!
//! The wait is the thread's, as everything of the keymap is (`live`): one window is one thread, and a person presses keys in one window.
//! A double tap is heard in any window of Cursio, a terminal pane or not; a press that is in no window of Cursio is nobody's (see `taps`).

use super::chains::{self, Broken, Choice, Machine, Step};
use super::chord::Chord;
use super::modes::{self, Pressed, Switch};
use super::table::Row;
use super::taps::Taps;
use super::{edit, live};
use crate::actions::{EnterKeyMode, KeyModeLeave};
use crate::widgets;
use gpui_kit::{AnyWindowHandle, App, Global, KeyContext, Keystroke, Modifiers, Subscription, Window};
use std::cell::{Cell, RefCell};
use std::time::Instant;

/// The app has the interceptor.
struct Listening { _subscription: Subscription }

impl Global for Listening {}

/// Whether the wait is on, in which window it was begun and with which presses; and the last tap, and in which window it was.
#[derive(Default)]
struct Wait {
    machine: Machine,
    /// The presses of the chords that `machine` holds, in the order they came and as the window gave them: what is given back when a sequence is
    /// not finished. Always as many as `machine.typed()`.
    held: Vec<Keystroke>,
    window: Option<AnyWindowHandle>,
    taps: Taps,
    tapped_in: Option<AnyWindowHandle>,
}

/// The key that `Explain a shortcut` explained, as it came, and the window it was pressed in (`take_repeats_of`).
struct Explained {
    window: AnyWindowHandle,
    key: String,
    modifiers: Modifiers,
}

/// The key mode that is on (`modes.rs`) and the window it was turned on in: a mode belongs to that window, so a press in another is not its business.
#[derive(Default)]
struct On {
    switch: Switch,
    window: Option<AnyWindowHandle>,
}

thread_local! {
    static WAIT: RefCell<Wait> = RefCell::new(Wait::default());
    static MODE: RefCell<On> = RefCell::new(On::default());
    /// The windows that are recording a key: what is pressed in them is the page's, and the keys that run a command here do not run it.
    static HELD: RefCell<Vec<AnyWindowHandle>> = const { RefCell::new(Vec::new()) };
    /// Whether a press is being given back to its window: this listener has heard it already, so it goes on as it was pressed.
    static GIVING_BACK: Cell<bool> = const { Cell::new(false) };
    /// The window that heard the last press: where a key mode is turned on by a key when the platform cannot say which window has the keyboard (a test).
    static LAST: Cell<Option<AnyWindowHandle>> = const { Cell::new(None) };
    /// The key that was explained last, for as long as the hand may still be on it: its repeats are taken (`take_repeats_of`).
    static EXPLAINED: RefCell<Option<Explained>> = const { RefCell::new(None) };
}

/// A window that is recording a key is not listened to for as long as this is held: the page that records hears a double tap of the modifier
/// whose command it is recording over, and the press must not run that command. Let go of on drop, so a window that is closed in the middle of a
/// recording takes it away with it.
pub struct Hold(AnyWindowHandle);

/// Holds `window`: see `Hold`.
pub fn hold(window: AnyWindowHandle) -> Hold {
    HELD.with(|held| held.borrow_mut().push(window));
    Hold(window)
}

impl Drop for Hold {
    fn drop(&mut self) {
        HELD.with(|held| {
            let mut held = held.borrow_mut();
            if let Some(at) = held.iter().position(|window| *window == self.0) {
                held.remove(at);
            }
        });
    }
}

/// The press `press` in `window` was explained and is run by nobody. The hand is on the key still, and a key that stays down is sent again and again by the system: those repeats are the
/// explanation's too, and are taken here (`heard`), before a key mode, a sequence or a command of the keymap can hear them and before the pane does. It is the repeats only: `key_repeat` tells
/// them from a press of a hand, which goes where it goes, and so does the first press of another key, which ends this.
pub fn take_repeats_of(window: AnyWindowHandle, press: &Keystroke) {
    EXPLAINED.with(|explained| *explained.borrow_mut() = Some(Explained { window, key: press.key.clone(), modifiers: press.modifiers }));
}

/// Whether `keystroke` is a repeat of the key that was explained last (`take_repeats_of`). Anything else that is not a modifier by itself ends it.
fn explained_repeat(keystroke: &Keystroke, window: &Window) -> bool {
    EXPLAINED.with(|explained| {
        let mut explained = explained.borrow_mut();
        let Some(was) = explained.as_ref() else { return false };
        if chains::is_modifier(&keystroke.key) {
            return false;
        }
        if was.window == window.window_handle()
            && was.key == keystroke.key
            && was.modifiers == keystroke.modifiers
            && crate::key_repeat::repeats(window, keystroke)
        {
            return true;
        }
        *explained = None;
        false
    })
}

/// What the chip lists: the chords that were pressed (the prefix, or the first chord of a sequence, and the ones after it), and what each key that
/// goes on from them does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    /// The first chord of the wait: the prefix, or the chord that began a sequence.
    pub prefix: Chord,
    /// Every chord pressed in the wait so far, `prefix` first.
    pub typed: Vec<Chord>,
    pub choices: Vec<Choice>,
}

/// What is done after a wait that ended, in order, in the window it was begun in.
enum Todo {
    /// A press that is given back to the window as it was pressed.
    Press(Keystroke),
    /// A command that runs, as if its key had been pressed: along the focused element's path, as the keymap does.
    Run(&'static Row),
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
    cx.set_global(Listening { _subscription: subscription });
    // The two entries that turn a key mode on and off (`modes.rs`) name no command of a pane or of the window, so the app answers them, once, for
    // whichever window has the keyboard (a key, the palette's line and the chip all reach it with `dispatch_action`).
    cx.on_action(|action: &EnterKeyMode, cx| {
        if let Some(window) = cx.active_window().or_else(|| LAST.with(Cell::get)) {
            enter_mode(window, &action.0, cx);
        }
    });
    cx.on_action(|_: &KeyModeLeave, cx| {
        leave_mode(cx);
    });
}

/// The key mode that is on in `window`, by the name the file gives it, as long as the file still defines it: what the bar's chip says.
pub fn active_mode(window: AnyWindowHandle) -> Option<String> {
    let here = MODE.with(|on| on.borrow().window == Some(window));
    here.then(mode_anywhere).flatten()
}

/// The same, in whichever window it was turned on, for a script that cannot read a picture.
pub fn mode_anywhere() -> Option<String> {
    let name = MODE.with(|on| on.borrow().switch.active().map(str::to_string))?;
    live::modes().named(&name).map(|mode| mode.name.clone())
}

/// What the key mode that is on in `window` would do with `press`, where the keyboard is (`stack`: the contexts of the element that has it), asked as a dry run for `Explain a shortcut`, which holds the
/// window's own hearing back while it waits (`hold`): the mode is not changed and nothing runs. The name of the mode and what the key does, in the window's words; none where no mode is on in the
/// window or the press is none of the mode's (it goes on as if no mode were on), which is what `mode_heard` decides with the same question.
pub fn mode_would(window: AnyWindowHandle, press: &Keystroke, stack: &[KeyContext]) -> Option<(String, String)> {
    let name = MODE.with(|on| {
        let on = on.borrow();
        if on.window == Some(window) { on.switch.active().map(str::to_string) } else { None }
    })?;
    let modes = live::modes();
    let mode = modes.named(&name)?;
    let chord = Chord::new(edit::mods_of(press), &press.key);
    let place = modes::place(|word| stack.iter().any(|context| context.contains(word)));
    let does = match mode.hear(&chord, place, live::layout().as_deref()) {
        modes::Heard::Pass => return None,
        modes::Heard::Do(does) => does,
        modes::Heard::Leave => modes::Does::Leave,
    };
    Some((mode.name.clone(), modes::words_of(&does)))
}

/// Turns the key mode `name` on in `window`, in place of any that is on. False, and nothing changed, when the file defines no mode of that name.
pub fn enter_mode(window: AnyWindowHandle, name: &str, cx: &mut App) -> bool {
    let modes = live::modes();
    let on = MODE.with(|on| {
        let mut on = on.borrow_mut();
        let entered = on.switch.enter(&modes, name);
        if entered {
            on.window = Some(window);
        }
        entered
    });
    if on {
        refresh_later(window, cx);
    }
    on
}

/// Turns the key mode that is on off, wherever it is. False when none was on.
pub fn leave_mode(cx: &mut App) -> bool {
    let (was, window) = MODE.with(|on| {
        let mut on = on.borrow_mut();
        (on.switch.leave(), on.window.take())
    });
    if let Some(window) = window.filter(|_| was) {
        refresh_later(window, cx);
    }
    was
}

/// Asks `window` to draw again once what is being done is done: the chip of a mode that came or went is drawn from what `MODE` says.
fn refresh_later(window: AnyWindowHandle, cx: &mut App) {
    cx.defer(move |cx| {
        window.update(cx, |_, window, _| window.refresh()).ok();
    });
}

/// A press that the key mode that is on takes: a key of the mode (its command runs) or Escape where that ends the mode. Anything else goes on as
/// if no mode were on. A mode is heard in the window it was turned on in, and not in one that is recording a key.
fn mode_heard(keystroke: &Keystroke, window: &mut Window, cx: &mut App) -> bool {
    let handle = window.window_handle();
    if MODE.with(|on| {
        let on = on.borrow();
        on.window != Some(handle) || on.switch.active().is_none()
    }) || HELD.with(|held| held.borrow().contains(&handle))
    {
        return false;
    }
    let (modes, layout) = (live::modes(), live::layout());
    let press = Chord::new(edit::mods_of(keystroke), &keystroke.key);
    let place = modes::place(|word| window.context_stack().iter().any(|context| context.contains(word)));
    match MODE.with(|on| on.borrow_mut().switch.press(&modes, &press, place, layout.as_deref())) {
        Pressed::Pass => return false,
        // The command runs as if its key had been pressed: along the focused element's path, as the keymap does.
        Pressed::Run(row) => window.dispatch_action(row.action(), cx),
        Pressed::Taken => {}
    }
    window.refresh();
    true
}

/// What a wait that ended without a command at its last chord leaves to be done: the commands to run and the presses to give back.
fn todos_of(broken: Option<Broken>, held: Vec<Keystroke>) -> Vec<Todo> {
    match broken {
        Some(Broken::Replay(_)) => held.into_iter().map(Todo::Press).collect(),
        Some(Broken::Run(row)) => vec![Todo::Run(row)],
        None => Vec::new(),
    }
}

/// Whether the press was used up here, so that the keymap and the program do not get it.
fn heard(keystroke: &Keystroke, window: &mut Window, cx: &mut App) -> bool {
    LAST.with(|last| last.set(Some(window.window_handle())));
    // A press that is being given back goes on as it was pressed: this listener has had it.
    if GIVING_BACK.with(Cell::get) {
        return false;
    }
    // The system's repeat of a key that was just explained is no press of anybody.
    if explained_repeat(keystroke, window) {
        return true;
    }
    // A key mode that is on hears the press before the prefix, the sequences and the keymap do, except the key that goes on a wait: a prefix or
    // the first chord of a sequence has been pressed and its time is not over, so what comes next is theirs.
    if !waiting_in(window.window_handle()) && mode_heard(keystroke, window, cx) {
        return true;
    }
    let armed = live::armed();
    if armed.is_idle() {
        WAIT.with(|wait| {
            let mut wait = wait.borrow_mut();
            wait.machine.reset();
            wait.held.clear();
            wait.taps.reset();
        });
        return false;
    }
    let handle = window.window_handle();
    if HELD.with(|held| held.borrow().contains(&handle)) {
        return false;
    }
    let now = widgets::now();
    if doubled(keystroke, handle, now, &armed, window, cx) {
        return true;
    }
    if armed.prefix.is_none() && armed.sequences.is_empty() {
        WAIT.with(|wait| {
            let mut wait = wait.borrow_mut();
            wait.machine.reset();
            wait.held.clear();
        });
        return false;
    }
    let press = Chord::new(edit::mods_of(keystroke), &keystroke.key);
    let terminal = window.context_stack().iter().any(|context| context.contains("Terminal"));
    let layout = live::layout();
    // A letter typed into a field is the field's, as it is to a key mode (`modes::types_into_text`): it begins no wait, and a wait that is on goes on with it as with any key.
    let typing = modes::types_into_text(&press, |word| window.context_stack().iter().any(|context| context.contains(word)));
    let (elsewhere, mut todos, step) = WAIT.with(|wait| {
        let mut wait = wait.borrow_mut();
        // A press in another window ends a wait that was begun in this one: what the first window typed goes back to the first window.
        let mut elsewhere = None;
        if wait.window != Some(handle) && !wait.machine.typed().is_empty() {
            let broken = wait.machine.give_up(&armed, layout.as_deref());
            let held = std::mem::take(&mut wait.held);
            elsewhere = wait.window.map(|old| (old, todos_of(broken, held)));
        }
        let (broken, step) = if typing && !wait.machine.waiting(now) {
            // No wait is on, or the one that was is over: it ends as `advance` would end it, and this letter is not the start of another.
            (wait.machine.give_up(&armed, layout.as_deref()), Step::Pass)
        } else {
            wait.machine.advance(&press, now, &armed, terminal, layout.as_deref())
        };
        let mut held = std::mem::take(&mut wait.held);
        let todos = match broken {
            Some(Broken::Replay(_)) => todos_of(broken, std::mem::take(&mut held)),
            Some(Broken::Run(_)) => todos_of(broken, Vec::new()),
            None => Vec::new(),
        };
        if step == Step::Wait {
            held.truncate(wait.machine.typed().len().saturating_sub(1));
            held.push(keystroke.clone());
            wait.window = Some(handle);
        } else {
            held.clear();
        }
        wait.held = held;
        (elsewhere, todos, step)
    });
    if let Some((old, todos)) = elsewhere.filter(|(_, todos)| !todos.is_empty()) {
        give_back(old, todos, cx);
    }
    if todos.is_empty() {
        match step {
            Step::Pass => return false,
            Step::Wait => settle_when_over(handle, cx),
            // The command runs as if its key had been pressed: along the focused element's path, as the keymap does.
            Step::Run(row) => window.dispatch_action(row.action(), cx),
            Step::Cancel => {}
        }
        window.refresh();
        return true;
    }
    // The wait ended with something to give back or to run, and it comes first: this press is handled after it, in the same order.
    match step {
        Step::Pass => todos.push(Todo::Press(keystroke.clone())),
        Step::Wait => settle_when_over(handle, cx),
        Step::Run(row) => todos.push(Todo::Run(row)),
        Step::Cancel => {}
    }
    give_back(handle, todos, cx);
    window.refresh();
    true
}

/// Does `todos` in `handle`'s window once the press that is being heard has been handled: the presses go to the window as they were pressed, in
/// order, and the commands run between them.
fn give_back(handle: AnyWindowHandle, todos: Vec<Todo>, cx: &mut App) {
    cx.defer(move |cx| {
        handle
            .update(cx, |_, window, cx| {
                for todo in todos {
                    match todo {
                        Todo::Press(keystroke) => {
                            let _giving = GivingBack::begin();
                            // The chord was pressed once, and let go of once: its being given back is no second press of a key that is held (`key_repeat.rs`).
                            crate::key_repeat::synthetic(|| window.dispatch_keystroke(keystroke, cx));
                        }
                        Todo::Run(row) => window.dispatch_action(row.action(), cx),
                    }
                }
                window.refresh();
            })
            .ok();
    });
}

/// `GIVING_BACK` while a press is given back, and put back when this goes, also when what the press does panics.
struct GivingBack(bool);

impl GivingBack {
    fn begin() -> GivingBack {
        GivingBack(GIVING_BACK.with(|giving| giving.replace(true)))
    }
}

impl Drop for GivingBack {
    fn drop(&mut self) {
        GIVING_BACK.with(|giving| giving.set(self.0));
    }
}

/// Whether this press is the second tap of a modifier that a command has a double tap of: the command runs as if its key had been pressed, and the
/// press is used up. Every press goes through the count, because a key between two taps ends it.
fn doubled(keystroke: &Keystroke, handle: AnyWindowHandle, now: Instant, armed: &chains::Armed, window: &mut Window, cx: &mut App) -> bool {
    if armed.taps.is_empty() {
        return false;
    }
    let tap = WAIT.with(|wait| {
        let mut wait = wait.borrow_mut();
        // A tap in another window is the first of a new count.
        if wait.tapped_in != Some(handle) {
            wait.taps.reset();
            wait.tapped_in = Some(handle);
        }
        wait.taps.press(&keystroke.key, now)
    });
    let Some(row) = tap.and_then(|tap| armed.double_of(tap)) else { return false };
    // Another command ran: a wait for the key after the prefix is over.
    WAIT.with(|wait| {
        let mut wait = wait.borrow_mut();
        wait.machine.reset();
        wait.held.clear();
    });
    window.dispatch_action(row.action(), cx);
    window.refresh();
    true
}

/// Asks the window to settle the wait when it is over, so that the chip goes, and the chords of a sequence that was not finished go back to the
/// window, without another key. Not where the clock is stepped by hand: there a script takes the picture after it has said how much time went by
/// (and `settle` is what it calls then).
fn settle_when_over(handle: AnyWindowHandle, cx: &mut App) {
    if widgets::step_mode() {
        return;
    }
    cx.spawn(async move |cx| {
        cx.background_executor().timer(chains::HOLD).await;
        cx.update(|cx| settle_in(handle, cx));
    })
    .detach();
}

/// The wait that was begun in `handle` is over if its time is: what it leaves to be done is done now, once. A newer chord has made a later end,
/// and a wait that is still on is left alone.
fn settle_in(handle: AnyWindowHandle, cx: &mut App) {
    let (armed, layout) = (live::armed(), live::layout());
    let todos = WAIT.with(|wait| {
        let mut wait = wait.borrow_mut();
        if wait.window != Some(handle) {
            return Vec::new();
        }
        let broken = wait.machine.settle(widgets::now(), &armed, layout.as_deref());
        if wait.machine.typed().is_empty() {
            let held = std::mem::take(&mut wait.held);
            return todos_of(broken, held);
        }
        Vec::new()
    });
    if todos.is_empty() {
        handle.update(cx, |_, window, _| window.refresh()).ok();
    } else {
        give_back(handle, todos, cx);
    }
}

/// Settles the wait of whichever window began it, if its time is over. What a script that steps the clock by hand calls after it has (the `tick`
/// step), and a test: a real run is settled by the timer that the press that began the wait set.
pub fn settle(cx: &mut App) {
    let begun = WAIT.with(|wait| wait.borrow().window);
    if let Some(handle) = begun {
        settle_in(handle, cx);
    }
}

/// Whether a prefix or the first chord of a sequence was pressed in `window` and the time for the next is not over.
fn waiting_in(window: AnyWindowHandle) -> bool {
    WAIT.with(|wait| {
        let wait = wait.borrow();
        wait.window == Some(window) && wait.machine.waiting(widgets::now())
    })
}

/// The chip's words while the wait is on in `window`, else nothing.
pub fn hint(window: AnyWindowHandle) -> Option<Hint> {
    waiting_in(window).then(hint_now).flatten()
}

/// The same, in whichever window the wait was begun, for a script that cannot read a picture.
pub fn hint_anywhere() -> Option<Hint> {
    let waiting = WAIT.with(|wait| wait.borrow().machine.waiting(widgets::now()));
    waiting.then(hint_now).flatten()
}

fn hint_now() -> Option<Hint> {
    let (armed, layout) = (live::armed(), live::layout());
    let typed = WAIT.with(|wait| wait.borrow().machine.typed().to_vec());
    let prefix = typed.first()?.clone();
    let choices = armed.choices_after(&typed, layout.as_deref());
    Some(Hint { prefix, typed, choices })
}

/// The wait is over without a key: a test ends one.
#[cfg(test)]
pub fn reset() {
    WAIT.with(|wait| *wait.borrow_mut() = Wait::default());
    MODE.with(|on| *on.borrow_mut() = On::default());
    LAST.with(|last| last.set(None));
    EXPLAINED.with(|explained| *explained.borrow_mut() = None);
}
