//! `Undo off` has no chip (fix227; the owner's A612 of 2026-11-07, on the row over the field: "I do not see why there is a button `Undo off`; I have not seen one in the
//! others"). It was the last chip of the row (fix186 t4, b770: said once there, and nothing under the field), a state that is off and calls for nothing, on every Thread that
//! runs in a folder where undo keeps nothing (his home folder, a folder over the limits, an agent whose hooks keep none). A Thread with no way back has no `Undo All`, and that
//! is all it says: the engine still tells the word (`quiet undo: Undo off` in `describe`, `ChatLog::quiet_of`), and the reason is said where a person asks for it (Settings, the
//! page of checkpoints). The six tests of the chip, of its card and of its place at the end of the row went with it, and this one pins what is left: nothing is drawn for the word.

use super::edit_and_revert::Boxes;
use super::*;
use crate::chat::{How, Quiet, QuietKey};

/// What the engine says when the folder is too big for undo to keep: one of the reasons of the table (`engine::keep::undo_state`).
fn undo_off() -> Quiet {
    Quiet {
        word: "Undo off".into(),
        reason: "This folder has more than 50000 files, which is too many for undo to keep.".into(),
        what_to_do: "Open the Thread in a smaller folder.".into(),
        details: "To keep more, raise checkpoints_max_files in the config file.".into(),
    }
}

/// One turn that is over, with nothing at all to say over the field: the word of undo was the only chip that such a Thread could have.
fn a_turn_that_is_over() -> Vec<Event> {
    vec![
        Event::User { text: "tidy the notes".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done, nothing was left over.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

/// Whether two boxes (x, y, width, height) are one box, to half a point.
fn same_box(one: (f32, f32, f32, f32), other: (f32, f32, f32, f32)) -> bool {
    (one.0 - other.0).abs() <= 0.5 && (one.1 - other.1).abs() <= 0.5 && (one.2 - other.2).abs() <= 0.5 && (one.3 - other.3).abs() <= 0.5
}

/// The names that a window draws in the places where the word of undo stood: the chip of the row over the field and the parts of its card, and the word under the field.
fn where_it_stood(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().filter(|name| ["chat-foot-chip-undo", "chat-foot-card-undo", "chat-footer-undo"].iter().any(|place| name.starts_with(place))).collect()
}

/// What is drawn of the foot of a Thread: the row, the chips and the cards of them, the working line, the card of the field and the box of the Thread over it.
fn is_of_the_foot(name: &str) -> bool {
    ["chat-foot", "chat-edge", "chat-field", "chat-transcript"].iter().any(|part| name.starts_with(part))
}

/// A Thread told `events`, with `Undo off` said before them where `off` is, drawn at each of `widths` one after the other in one window.
fn drawn_at_each(cx: &mut TestAppContext, events: Vec<Event>, off: bool, widths: &[f32]) -> Vec<Boxes> {
    let mut said = Vec::new();
    if off {
        said.push(Event::Quiet { key: QuietKey::Undo, quiet: Some(undo_off()) });
    }
    said.extend(events);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    handle.update(cx, |_, window, cx| widths.iter().map(|width| drawn_at(window, cx, *width)).collect()).unwrap()
}

/// Fix227, one test for the six that the chip had: a Thread that says `Undo off` has no chip for it, in the row or behind `+N`, no card of it and no word under the field, and
/// what stands where the word stood is what stands in a Thread whose undo works: at rest, where it was the only chip, there is no row and no strip at all; at work, with the
/// busiest foot (the plan, the helpers, two lines that wait, the working line), every chip, the `+N` of what is folded, the working line, the card of the field and the box
/// of the Thread are where they are without the word.
#[gpui_kit::test]
fn a_thread_whose_undo_is_off_has_no_chip_for_it_and_its_row_is_what_it_was_without_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let widths = [340.0, 410.0, 700.0, 1100.0];
    for (case, events) in [("at rest", a_turn_that_is_over()), ("at work", super::foot_height::busiest_at_work())] {
        let (working, said_off) = (drawn_at_each(cx, events.clone(), false, &widths), drawn_at_each(cx, events, true, &widths));
        for ((width, on), off) in widths.iter().zip(&working).zip(&said_off) {
            let when = format!("{case}, {width} wide");
            assert!(where_it_stood(off).is_empty(), "{when}: nothing is drawn for the word, in the row, behind `+N`, in a card or under the field: {:?}", where_it_stood(off));
            // The foot (the chips of what the Thread was given, and the strip under the row where it is left, are part of it: `chat-footer-*`) has the same names, so the same chips, the same `+N` and the same line.
            let (names_on, names_off): (Vec<&String>, Vec<&String>) = (on.keys().filter(|name| is_of_the_foot(name)).collect(), off.keys().filter(|name| is_of_the_foot(name)).collect());
            assert_eq!(names_off, names_on, "{when}: the foot has the same chips, the same `+N` and the same line as without the word");
            if case == "at rest" {
                // The word was the only chip that such a Thread could have: a row with no chip is not drawn, and nothing stands under the field either.
                assert!(!off.contains_key("chat-foot-row") && !off.contains_key("chat-footer-bar"), "{when}: no row and no strip: {:?}", names_with(off, "chat-foot"));
            }
            for name in names_on {
                assert!(same_box(on[name], off[name]), "{when}: {name} is where it is without the word: {:?} against {:?}", on[name], off[name]);
            }
        }
    }
}
