//! The AltGr key of a PC keyboard in a list of the palette. Windows says it as Control and Alt held together, with the character that the key types on the layout (`ñ` under N and `ö`
//! under P of the United States-International layout, `ń` under N of the Polish one). That press is text, and the list does not take it for Control-N or Control-P, which move the
//! highlight and keep the press from the field: the character was left out of the words that were typed. Control with the key and no character is still the key of the list.
//! In GPUI's test context, with a picker of schemes: what the window hears of it is a scheme to try on for each step of the highlight.

use super::*;
use crate::keymap::windows::as_a_pc;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, Keystroke, Modifiers, TestAppContext};
use std::cell::Cell;
use std::rc::Rc;

/// A picker of schemes that opens on the first scheme, and how many times it told the window to try one on.
fn open(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Palette>, Rc<Cell<usize>>) {
    let current = schemes::all()[0].id;
    let (handle, palette) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let entries = schemes::all().iter().map(Entry::scheme).collect();
            cx.new(|cx| Palette::themes(entries, current, Theme::new(Appearance::Dark), window, cx))
        })
        .expect("a window")
    });
    let steps = Rc::new(Cell::new(0));
    let counted = steps.clone();
    cx.update(|cx| {
        cx.subscribe(&palette, move |_, event: &PaletteEvent, _| {
            if matches!(event, PaletteEvent::Preview(_)) {
                counted.set(counted.get() + 1);
            }
        })
        .detach();
    });
    (handle, palette, steps)
}

/// The list of `Insert recent path...` with three folders in it, where Control-R and Control-Shift-R are the next row and the one before it.
fn open_recent(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Palette>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let entries = ["alpha", "beta", "gamma"].iter().map(|name| Entry::recent_path(Path::new(&format!("/work/{name}")), "~/work", true)).collect();
            cx.new(|cx| Palette::recent_paths(entries, "nothing".to_string(), Theme::new(Appearance::Dark), window, cx))
        })
        .expect("a window")
    })
}

/// A press as the window of a PC gives it to the list.
fn press_on_a_pc(cx: &mut TestAppContext, handle: AnyWindowHandle, palette: &Entity<Palette>, keystroke: Keystroke, prefer_character_input: bool) {
    let event = KeyDownEvent { keystroke, is_held: false, prefer_character_input };
    cx.update_window(handle, |_, window, cx| as_a_pc(|| palette.update(cx, |palette, cx| palette.key_down(&event, window, cx)))).expect("the window is open");
}

/// The press that the AltGr key makes with a key: `key` is the key as the layout names it, `typed` what it types with AltGr.
fn altgr(key: &str, typed: &str) -> Keystroke {
    Keystroke { modifiers: Modifiers { control: true, alt: true, ..Modifiers::none() }, key: key.to_string(), key_char: Some(typed.to_string()) }
}

#[gpui_kit::test]
fn the_character_that_altgr_types_under_n_and_under_p_is_no_step_of_the_list_on_a_pc(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (handle, palette, steps) = open(cx);
    for (key, typed) in [("n", "\u{f1}"), ("n", "\u{144}"), ("p", "\u{f6}")] {
        press_on_a_pc(cx, handle, &palette, altgr(key, typed), true);
        assert_eq!(steps.get(), 0, "AltGr and {key} types {typed:?}: the highlight stays where it is, and the press is the field's");
    }
}

#[gpui_kit::test]
fn control_with_n_or_p_and_no_character_typed_is_still_a_step_of_the_list_on_a_pc(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (handle, palette, steps) = open(cx);
    for (key, steps_by_then) in [("n", 1), ("p", 2)] {
        let control = Keystroke { modifiers: Modifiers { control: true, ..Modifiers::none() }, key: key.to_string(), key_char: None };
        press_on_a_pc(cx, handle, &palette, control, false);
        assert_eq!(steps.get(), steps_by_then, "Control and {key} is a step of the list");
    }
}

#[gpui_kit::test]
fn the_character_that_altgr_types_under_r_is_no_step_of_the_list_of_recent_paths_on_a_pc_and_control_r_still_is(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (handle, palette) = open_recent(cx);
    let lit = |cx: &mut TestAppContext| cx.update(|cx| palette.read(cx).selected);
    let first = lit(cx);
    // What AltGr types under R (the registered sign on the United States-International layout), and the same key with Shift held as well: neither moves the highlight.
    for (shift, typed) in [(false, "\u{ae}"), (true, "\u{ae}")] {
        let keystroke = Keystroke { modifiers: Modifiers { control: true, alt: true, shift, ..Modifiers::none() }, key: "r".to_string(), key_char: Some(typed.to_string()) };
        press_on_a_pc(cx, handle, &palette, keystroke, true);
        assert_eq!(lit(cx), first, "AltGr (with Shift: {shift}) and r types {typed:?}: the highlight stays where it is");
    }
    let control_r = Keystroke { modifiers: Modifiers { control: true, ..Modifiers::none() }, key: "r".to_string(), key_char: None };
    press_on_a_pc(cx, handle, &palette, control_r, false);
    assert_eq!(lit(cx), (first + 1) % 3, "Control and R is the next row");
    let control_shift_r = Keystroke { modifiers: Modifiers { control: true, shift: true, ..Modifiers::none() }, key: "r".to_string(), key_char: None };
    press_on_a_pc(cx, handle, &palette, control_shift_r, false);
    assert_eq!(lit(cx), first, "Control, Shift and R is the row before it");
}
