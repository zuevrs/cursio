//! The presses that Windows calls text, through a window that has a place for text in its focus (`keymap/alt_text.rs`, rule 8 of `keymap/windows.rs`). The system says with a press whether the text is what is meant
//! (`prefer_character_input`: AltGr, the dead keys that make an accent for the letter that comes after, and a few more), and GPUI then looks in no keymap where the focus takes text. That is right for AltGr and for a
//! dead key alone, and with Shift. With Alt it hid three chords of the table on the layouts that make the key a dead one: Interface size: bigger on a German keyboard (Alt and the grave accent), Previous computer on a French
//! one (Alt and the diaeresis) and Close tab on a Greek one (Alt, Shift and the `w`), in every pane, field and Thread. The window runs those itself now, and no press that is not Alt with a dead key is changed.
//!
//! Here each press of each layout of the fixtures (and, on Windows, of each layout that the session has: `keymap/windows_session_presses_tests.rs`) is sent to a window whose focus takes text, twice: with the window as GPUI
//! gives it, and with the window that runs the chord of Alt with a dead key. What the actions of the window heard, and whether the press was stopped there (the system then types nothing of it), is held to one rule that is
//! written out here and not read from the code: a press that is bound and is not text runs; a press that is text runs only when it is Alt with a dead key and the window is the mended one; no other press is touched.
//! The replay is for Windows: GPUI looks a typed key that has a character up by the rule of its Windows build (`Keystroke::should_match`), so what the keymap finds for these presses on another system is not what a PC finds.
//! What reads a press as that chord is asked on every system (`keymap/alt_text_tests.rs`), and so is what the workspace does with it (`workspace/alt_text_window_tests.rs`).

#![cfg(windows)]

use super::field_keys_as;
use super::layout_keys::install;
use super::layout_keys_tests::keystroke_of;
use crate::keymap::alt_text;
use crate::keymap::chord::Mods;
use crate::keymap::layout::{Layout, POSITIONS};
use crate::keymap::win_layout_fixtures_tests::layouts;
use crate::keymap::win_press_fixtures_tests::{dead_mark, dead_mark_under_altgr, words};
use crate::keymap::windows::as_a_pc;
use gpui_kit::{
    Action, AnyWindowHandle, AppContext as _, Bounds, Context, ElementInputHandler, EntityInputHandler, FocusHandle, InputPreference, InteractiveElement as _, IntoElement, KeyDownEvent, Keystroke, Modifiers,
    ParentElement as _, Pixels, PlatformInput, Point, Render, Styled as _, TestAppContext, UTF16Selection, Window, canvas, div,
};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

/// The keymap of a fresh app with the component library's keys, and then the window's own as Windows binds them (the chords of `keymap/windows.rs`, and the keys of a text field); how many are the library's.
fn bound(cx: &mut TestAppContext) -> usize {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let library = cx.key_bindings().borrow().bindings().count();
        let mut bindings = as_a_pc(|| crate::keymap::bindings::assemble(&crate::config::KeysConfig::default(), crate::keymap::windows::chords_in, cx));
        bindings.extend(field_keys_as(true));
        cx.bind_keys(bindings);
        library
    })
}

/// The command that each distinct action of the keymap is: one of each, as the window that hears them has a listener for it.
fn actions_of(cx: &mut TestAppContext) -> Vec<Box<dyn Action>> {
    cx.update(|cx| {
        let mut seen = HashSet::new();
        let all: Vec<Box<dyn Action>> = cx.key_bindings().borrow().bindings().map(|binding| binding.action().boxed_clone()).collect();
        all.into_iter().filter(|action| !action.as_any().is::<gpui_kit::NoAction>() && !action.as_any().is::<gpui_kit::Unbind>() && seen.insert(action.as_any().type_id())).collect()
    })
}

/// A window with a place for text in its focus, which hears the actions that the keymap binds. A pane, a field and the line of a Thread are such a place: the window takes the press that the system calls text for
/// that text, and looks in no keymap for it. With `mended` the root of the window is the one that the workspace has (`keymap::alt_text::heard`, in the capture phase of the keys).
struct TextProbe {
    told: Rc<RefCell<Vec<String>>>,
    focus: FocusHandle,
    actions: Vec<Box<dyn Action>>,
    mended: Rc<Cell<bool>>,
}

impl Render for TextProbe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (view, focus, mended) = (cx.entity(), self.focus.clone(), self.mended.clone());
        let mut root = div().key_context("Workspace").track_focus(&self.focus).size_full();
        for action in &self.actions {
            let (told, name) = (self.told.clone(), action.name());
            root = root.on_boxed_action(&**action, move |_, _, _| told.borrow_mut().push(name.to_string()));
        }
        root.capture_key_down(move |event, window, cx| {
            if mended.get() {
                alt_text::heard(event, window, cx);
            }
        })
        .child(canvas(|_, _, _| (), move |bounds, (), window, cx| window.handle_input(&focus, ElementInputHandler::new(bounds, view), cx)).size_full())
    }
}

/// The input handler of a place for text that takes what it is given and keeps nothing: what matters is that it is there, and that it accepts text.
impl EntityInputHandler for TextProbe {
    fn text_for_range(&mut self, _: Range<usize>, _: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        None
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: 0..0, reversed: false })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        None
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    fn replace_text_in_range(&mut self, _: Option<Range<usize>>, _: &str, _: &mut Window, _: &mut Context<Self>) {}

    fn replace_and_mark_text_in_range(&mut self, _: Option<Range<usize>>, _: &str, _: Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) {}

    fn bounds_for_range(&mut self, _: Range<usize>, _: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        None
    }

    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }
}

/// What a window made of a press: the commands that its actions heard, and whether the press was stopped there (a press that goes on is the system's to type).
type Heard = (Vec<String>, bool);

/// A press as the system makes it: the keystroke that GPUI is given, and whether the system calls it text.
#[derive(Clone)]
struct Made {
    keystroke: Keystroke,
    text: bool,
}

/// What one press did in the window of GPUI and in the mended one, with what the rule needs to say what it should have done.
struct Seen {
    press: String,
    text: bool,
    /// Alt, with Shift or not, and no Control, no Windows key and no function key.
    alt_only: bool,
    /// The command that the keymap has for the press in the contexts of the window, as the bindings of the keymap say (`None` for a press that has no binding, and for one that unbinds).
    command: Option<&'static str>,
    /// What the layout types with the press, as it is written in a line that tells of the press.
    typed: String,
    /// Whether the press begins a longer chord, which the window waits for: such a press is not sent.
    pending: bool,
    plain: Heard,
    mended: Heard,
}

/// The command that the keymap binds to a press in the contexts of the window as it stands (the root of the library's, the workspace's and what the focus is in), and whether the press begins a longer chord. The keymap has
/// already left out what a `NoAction` or an unbinding takes away, so the first is the one that GPUI runs.
fn lookup(cx: &mut TestAppContext, handle: AnyWindowHandle, keystroke: &Keystroke) -> (Option<&'static str>, bool) {
    cx.update_window(handle, |_, window, cx| {
        let keymap = cx.key_bindings();
        let (found, pending) = keymap.borrow().bindings_for_input(std::slice::from_ref(keystroke), &window.context_stack());
        (found.first().map(|binding| binding.action().name()), pending)
    })
    .expect("the window is open")
}

/// What the window must do with a press, by the rule: nothing is heard and the press goes on, unless the press is bound and is not text, or is text of Alt with a dead key in the mended window; then its command is heard, once,
/// and the press stops there.
fn expected(seen: &Seen, mended: bool) -> Heard {
    if seen.pending {
        return (Vec::new(), true);
    }
    match seen.command {
        Some(command) if !seen.text || (mended && seen.alt_only) => (vec![command.to_string()], true),
        _ => (Vec::new(), false),
    }
}

/// One press sent through the window as the system sends it, and what came of it. The window is asked what it preferred: it gives the text to the place for text exactly when the system called the press text, so that a
/// press that GPUI leaves to the text is one here as it is in a window of the app.
fn hears(cx: &mut TestAppContext, handle: AnyWindowHandle, told: &Rc<RefCell<Vec<String>>>, preferences: &Rc<RefCell<Vec<InputPreference>>>, made: &Made) -> Heard {
    told.borrow_mut().clear();
    preferences.borrow_mut().clear();
    let event = KeyDownEvent { keystroke: made.keystroke.clone(), is_held: false, prefer_character_input: made.text };
    let stopped = as_a_pc(|| cx.update_window(handle, |_, window, cx| !window.dispatch_event(PlatformInput::KeyDown(event), cx).propagate)).expect("the window is open");
    cx.run_until_parked();
    let want = if made.text { InputPreference::CharacterInput } else { InputPreference::KeyBindings };
    assert_eq!(*preferences.borrow(), [want], "{}: the window gives the press to {}", words(&made.keystroke), if made.text { "the text" } else { "the keys" });
    let heard = std::mem::take(&mut *told.borrow_mut());
    (heard, stopped)
}

/// Every press of every layout given, sent through the window twice: as GPUI has it and as the mended one has it. A layout is bound beside the window's keys as the app does it (`layout_keys::install`) before its presses.
fn replay(cx: &mut TestAppContext, runs: Vec<(String, &Layout, Vec<Made>)>) -> Vec<(String, Vec<Seen>)> {
    let _guard = crate::probe::lock_window();
    let library = bound(cx);
    let actions = actions_of(cx);
    let told: Rc<RefCell<Vec<String>>> = Rc::default();
    let mended = Rc::new(Cell::new(false));
    let (handle, _probe) = cx.update(|cx| {
        let (told, mended) = (told.clone(), mended.clone());
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| {
            cx.new(|cx| {
                let focus = cx.focus_handle();
                focus.focus(window, cx);
                TextProbe { told, focus, actions, mended }
            })
        })
        .expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        let _ = window.draw(cx);
    })
    .expect("the window is open");
    let preferences: Rc<RefCell<Vec<InputPreference>>> = Rc::default();
    let _watching = cx.update(|cx| {
        let preferences = preferences.clone();
        cx.intercept_keystrokes(move |event, _, _| preferences.borrow_mut().push(event.input_preference))
    });
    let mut all = Vec::new();
    for (who, layout, presses) in runs {
        cx.update(|cx| install(cx, library, Some(layout)));
        let mut seen = Vec::new();
        for made in presses {
            let held = made.keystroke.modifiers;
            let (command, pending) = lookup(cx, handle, &made.keystroke);
            let mut one = Seen {
                press: words(&made.keystroke),
                text: made.text,
                alt_only: held.alt && !held.control && !held.platform && !held.function,
                command,
                typed: format!("{:?}", made.keystroke.key_char),
                pending,
                plain: (Vec::new(), false),
                mended: (Vec::new(), false),
            };
            if pending {
                (one.plain, one.mended) = (expected(&one, false), expected(&one, true));
            } else {
                mended.set(false);
                one.plain = hears(cx, handle, &told, &preferences, &made);
                mended.set(true);
                one.mended = hears(cx, handle, &told, &preferences, &made);
            }
            seen.push(one);
        }
        all.push((who, seen));
    }
    all
}

/// What each press of a layout is held to: the presses that went the way that the rule does not say, in a line each, and then the presses that are text and have a command, which only the mended window runs, as
/// `press -> command` (sorted, each once). With `listed` the layout is one that `shadowed_on` has the list of, and a list that is another is a line of its own among the lines that went wrong.
fn check(who: &str, seen: &[Seen], listed: bool) -> (Vec<String>, Vec<String>) {
    let mut wrong = Vec::new();
    let mut shadowed = Vec::new();
    for one in seen {
        for (mended, heard) in [(false, &one.plain), (true, &one.mended)] {
            let want = expected(one, mended);
            if *heard != want {
                let how = format!("{} (text {}, typed {}, command {:?})", one.press, one.text, one.typed, one.command);
                wrong.push(format!("{who}: {how} in the {} window heard {heard:?}, and the rule says {want:?}", if mended { "mended" } else { "plain" }));
            }
        }
        if let (true, Some(command)) = (one.text, one.command) {
            shadowed.push(format!("{} -> {command}", one.press));
        }
    }
    shadowed.sort();
    shadowed.dedup();
    if listed && shadowed != shadowed_on(who) {
        wrong.push(format!("{who}: the chords that the system hides from the keymap where the keyboard is in a place for text are {shadowed:?}, and the list says {:?}", shadowed_on(who)));
    }
    (wrong, shadowed)
}

/// The lines of a check that went wrong, all of them told at once (the first thirty in full).
fn what_went_wrong(wrong: &[String]) -> String {
    format!("{} things went the way that the rule does not say:\n{}", wrong.len(), wrong.iter().take(30).cloned().collect::<Vec<_>>().join("\n"))
}

/// The states that a key is pressed in: nothing, Shift, Control, Control and Shift, Alt, Alt and Shift, and AltGr, which is Control and Alt together.
const STATES: [Mods; 7] = [
    Mods::NONE,
    Mods { shift: true, ..Mods::NONE },
    Mods { ctrl: true, ..Mods::NONE },
    Mods { ctrl: true, shift: true, ..Mods::NONE },
    Mods { alt: true, ..Mods::NONE },
    Mods { alt: true, shift: true, ..Mods::NONE },
    Mods { ctrl: true, alt: true, ..Mods::NONE },
];

/// The press of the key at `position` of a layout in a state, as the system makes it: the keystroke that GPUI is given (`Layout::delivered`) and the word that it is text. A key that is a dead key (`win_press_fixtures_tests`) types
/// its mark and is text, with Alt as without it, and so is a press of AltGr, which types a character on the layouts that have one: the press says the character of the key itself, which is no chord.
fn make(who: &str, layout: &Layout, position: usize, state: Mods) -> Made {
    let mut keystroke = keystroke_of(layout, position, state);
    let legend = POSITIONS[position].1;
    let altgr = state.ctrl && state.alt;
    let dead = if altgr {
        dead_mark_under_altgr(who, legend).filter(|_| !state.shift)
    } else if state.ctrl {
        None
    } else {
        dead_mark(who, legend, state.shift)
    };
    let text = dead.is_some() || altgr;
    keystroke.key_char = match dead {
        Some(mark) => Some(mark.to_string()),
        None => text.then(|| keystroke.key.clone()),
    };
    Made { keystroke, text }
}

/// Every press of the layouts of the fixtures, in each of `STATES`.
fn fixture_runs<'a>(all: &'a [(&'static str, &'static str, Layout)]) -> Vec<(String, &'a Layout, Vec<Made>)> {
    all.iter()
        .map(|(who, _, layout)| {
            let made: Vec<Made> = POSITIONS.iter().enumerate().flat_map(|(position, _)| STATES.map(|state| make(who, layout, position, state))).collect();
            (who.to_string(), layout, made)
        })
        .collect()
}

/// The chords that no press makes where the keyboard is in a place for text, on each layout of the fixtures, because the system says of every press of their keys that it is text and GPUI then looks in no keymap: one row for
/// each, as `press -> command`. The list is exact: a press that is text and has a command is told here, and never left to be found.
fn shadowed_on(who: &str) -> Vec<&'static str> {
    match who {
        // Alt and the key of the grave accent (Shift and the key of the acute accent): the twin of `alt-shift-=`, the command of Interface size: bigger.
        "German" => vec!["alt-` -> cursio::IncreaseUiScale"],
        // Alt and the diaeresis (Shift and the key of the circumflex): the twin of `alt-shift-[`, the command of Previous computer.
        "French" => vec!["alt-\u{a8} -> cursio::PreviousMachine"],
        // Alt, Shift and the key that makes the diaeresis with the tonos: the chord of Close tab itself.
        "Greek" => vec!["alt-shift-w -> cursio::CloseTab"],
        _ => Vec::new(),
    }
}

#[gpui_kit::test]
fn alt_with_a_dead_key_runs_its_chord_where_the_keyboard_is_in_a_place_for_text_and_no_other_press_changes(cx: &mut TestAppContext) {
    let all = layouts();
    let replayed = replay(cx, fixture_runs(&all));
    assert_eq!(replayed.len(), all.len());
    let (mut pressed, mut waiting) = (0, 0);
    let mut wrong = Vec::new();
    for (who, seen) in &replayed {
        wrong.extend(check(who, seen, true).0);
        pressed += seen.iter().filter(|one| !one.pending).count();
        waiting += seen.iter().filter(|one| one.pending).count();
    }
    eprintln!("REPLAYED: {pressed} presses of {} layouts, each in the window of GPUI and in the mended one ({waiting} more begin a longer chord, which the window waits for and the replay does not send)", all.len());
    assert!(wrong.is_empty(), "{}", what_went_wrong(&wrong));
}

#[gpui_kit::test]
fn the_three_chords_are_run_by_the_mended_window_alone_and_stop_there(cx: &mut TestAppContext) {
    let all = layouts();
    let replayed = replay(cx, fixture_runs(&all));
    for (who, rows) in [("German", "alt-` -> cursio::IncreaseUiScale"), ("French", "alt-\u{a8} -> cursio::PreviousMachine"), ("Greek", "alt-shift-w -> cursio::CloseTab")] {
        let (_, seen) = replayed.iter().find(|(name, _)| name == who).expect("the layout was replayed");
        let (press, command) = rows.split_once(" -> ").expect("a row of the list");
        let one = seen.iter().find(|one| one.text && one.press == press).unwrap_or_else(|| panic!("{who}: no press {press} that the system calls text"));
        assert_eq!(one.command, Some(command), "{who}: the command of {press}");
        assert_eq!(one.plain, (Vec::new(), false), "{who}: the window of GPUI leaves {press} to the text, and runs nothing");
        assert_eq!(one.mended, (vec![command.to_string()], true), "{who}: the mended window runs {command} once and stops the press");
    }
}

#[gpui_kit::test]
fn the_presses_that_are_not_alt_with_a_dead_key_are_the_same_in_the_mended_window_and_in_the_window_of_gpui(cx: &mut TestAppContext) {
    let all = layouts();
    let replayed = replay(cx, fixture_runs(&all));
    let (mut same, mut told_apart) = (0, 0);
    for (who, seen) in &replayed {
        for one in seen {
            if one.text && one.alt_only && one.command.is_some() {
                told_apart += 1;
                assert_ne!(one.plain, one.mended, "{who}: {}", one.press);
            } else {
                same += 1;
                assert_eq!(one.plain, one.mended, "{who}: {} (text {}, command {:?}) is the same in both windows", one.press, one.text, one.command);
            }
        }
    }
    assert_eq!(told_apart, 3, "the three chords are the only presses that the mended window does otherwise");
    eprintln!("COMPARED: {same} presses that are the same in both windows, {told_apart} that are not");
}

/// What AltGr makes on the layouts that have it, which the window must never take for a chord: the `@` and the euro of a German keyboard, the `ł` of a Polish one, the tilde and the grave accent that are dead keys under AltGr
/// on a French one, the tonos with the diaeresis that is one on a Greek one, and the digits that carry braces and brackets; each pressed with the Control and the Alt that Windows sends for the key, as `(layout, key, what it types)`.
const ALTGR: [(&str, &str, &str); 8] = [
    ("German", "q", "@"),
    ("German", "e", "\u{20ac}"),
    ("German", "7", "{"),
    ("German", "8", "["),
    ("Polish", "l", "\u{142}"),
    ("French", "2", "~"),
    ("French", "7", "`"),
    ("Greek", ";", "\u{385}"),
];

#[gpui_kit::test]
fn altgr_is_never_taken_for_a_chord_by_the_mended_window_and_its_text_goes_on(cx: &mut TestAppContext) {
    let all = layouts();
    let runs: Vec<(String, &Layout, Vec<Made>)> = all
        .iter()
        .filter(|(who, _, _)| ALTGR.iter().any(|(on, _, _)| on == who))
        .map(|(who, _, layout)| {
            let made: Vec<Made> = ALTGR
                .iter()
                .filter(|(on, _, _)| on == who)
                .map(|(_, key, typed)| Made {
                    keystroke: Keystroke { modifiers: Modifiers { control: true, alt: true, ..Modifiers::none() }, key: key.to_string(), key_char: Some(typed.to_string()) },
                    text: true,
                })
                .collect();
            (who.to_string(), layout, made)
        })
        .collect();
    assert_eq!(runs.iter().map(|(_, _, made)| made.len()).sum::<usize>(), ALTGR.len(), "every press of the list is sent");
    for (who, seen) in replay(cx, runs) {
        for one in seen {
            assert_eq!(one.command, None, "{who}: {}: no command of the window is Control and Alt with a character", one.press);
            assert_eq!(one.plain, (Vec::new(), false), "{who}: {}: AltGr is left to the text in the window of GPUI", one.press);
            assert_eq!(one.mended, (Vec::new(), false), "{who}: {}: and in the mended window", one.press);
        }
    }
}

#[gpui_kit::test]
fn the_presses_that_the_layouts_of_the_session_make_are_run_or_left_to_the_text_as_the_rule_says(cx: &mut TestAppContext) {
    use crate::keymap::windows_session_presses_tests::{altgr_layouts, say_what_is_missing, session};
    // What the system makes of each key in each state, asked of it now for the layouts that the session has (nothing is pressed, loaded or switched): the same rule, over the presses that are the system's own.
    let runs: Vec<(String, &Layout, Vec<Made>)> = session()
        .iter()
        .map(|one| {
            let made = one.presses.iter().map(|press| Made { keystroke: press.keystroke.clone(), text: press.text }).collect();
            (one.name.map_or_else(|| one.called(), str::to_string), &one.layout, made)
        })
        .collect();
    if altgr_layouts().is_empty() {
        eprintln!("BLOCKED: no layout of this session types with AltGr: what the window does with AltGr's text is not asked of the system");
    }
    say_what_is_missing("the presses of the window are replayed over it");
    let replayed = replay(cx, runs);
    let mut pressed = 0;
    let mut wrong = Vec::new();
    for (who, seen) in &replayed {
        // The layouts that the fixtures have say the same as the fixtures do; a layout that they have not is only held to the rule.
        let listed = layouts().iter().any(|(name, _, _)| *name == who.as_str());
        let (bad, shadowed) = check(who, seen, listed);
        eprintln!("SESSION: {who}: {} presses, the text that a chord is bound to: {shadowed:?}", seen.len());
        wrong.extend(bad);
        pressed += seen.len();
    }
    eprintln!("REPLAYED: {pressed} presses that the system makes on {} layouts of this session", replayed.len());
    assert!(wrong.is_empty(), "{}", what_went_wrong(&wrong));
    assert!(pressed > 0);
}
