//! The five lines of the session-start note while the note itself is off (`fix405`). Their switches were drawn live and turned, though the note
//! they choose the lines of was not said at all. Now each is the library's switch as it is drawn where it cannot be turned (the login item's is
//! one), a press on it or on the words of its row writes nothing, it still shows the key as the file has it, and the words of the note's own
//! row say once why. With the note on every press writes as it did.

use super::agents_told::{page_down_to, rows_of_more};
use super::*;
use crate::hint::Line;
use crate::settings_ui::teach_page::{tell_line_words, TELL_AGENTS_ABOUT};

/// The title of the row of the note, which the five lines are lines of.
const NOTE: &str = "Note at the start of a session";
/// The one line that says why the five are shut.
const WHY: &str = "Turn this on to choose which lines the note says.";

/// The colour of the TRACK of the switch `name`: the fill of the largest solid shape inside its box (the thumb is a smaller one, and the library
/// draws it whole even when the switch cannot be turned, so the track is what says that it is quiet).
fn track_fill(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Hsla {
    let boxes = page_down_to(cx, handle, view, name);
    let spot = boxes.at(name);
    cx.update_window(handle, |_, window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .iter()
            .filter_map(|quad| {
                let fill = quad.background.as_solid()?;
                let (x, y) = (quad.bounds.origin.x.0 / scale, quad.bounds.origin.y.0 / scale);
                let (w, h) = (quad.bounds.size.width.0 / scale, quad.bounds.size.height.0 / scale);
                let inside = x >= spot.x - 1.0 && y >= spot.y - 1.0 && x + w <= spot.right() + 1.0 && y + h <= spot.bottom() + 1.0;
                (inside && fill.a > 0.0).then_some((w * h, fill))
            })
            .fold(None, |best: Option<(f32, Hsla)>, now| if best.is_none_or(|best| now.0 > best.0) { Some(now) } else { best })
            .map(|(_, fill)| fill)
    })
    .expect("the window is open")
    .unwrap_or_else(|| panic!("no solid shape is drawn inside {name}"))
}

/// What a walk down the five rows did: the picks that its presses made, the track of each switch, and the words under the note's own row.
struct Walk {
    picked: Vec<Pick>,
    fills: Vec<Hsla>,
    note_words: Option<String>,
}

/// Opens the Agents page for this config and, for each of the five lines, looks at its switch and presses it and then the words of its row.
fn walk(cx: &mut TestAppContext, config: &Config) -> Walk {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, config);
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    let mut fills = Vec::new();
    for line in Line::SWITCHED {
        let words = tell_line_words(line);
        fills.push(track_fill(cx, handle, &view, words.probe));
        click(cx, handle, words.probe);
        click(cx, handle, &format!("settings-row-{}", crate::probe::slug(words.title, || "row".to_string())));
    }
    let note_words = rows_of_more(cx, handle, &view, NOTE).1;
    let picked = picked.borrow().clone();
    Walk { picked, fills, note_words }
}

#[gpui_kit::test]
fn with_the_note_off_its_five_switches_are_quiet_and_refuse_a_press_and_with_it_on_the_same_press_writes(cx: &mut TestAppContext) {
    let off = walk(cx, &Config::default());
    let on = walk(cx, &Config { tell_agents: true, ..Config::default() });
    let one_off = walk(cx, &Config { tell_pictures: false, ..Config::default() });
    let mut faults = Vec::new();

    // The note is on: nothing is new. A press on a switch and one on the words of its row each pick that line's key (all five start on, so they
    // turn it off), the tracks are drawn whole, and the note's row says what it always said.
    let mut every = Vec::new();
    for line in Line::SWITCHED {
        every.push(Pick::TellLine(line, false));
        every.push(Pick::TellLine(line, false));
    }
    if on.picked != every {
        faults.push(format!("with the note on, the presses pick {:?}, not {every:?}", on.picked));
    }
    let whole = on.fills.iter().map(|fill| fill.a).fold(f32::MAX, f32::min);
    if whole < 0.9 {
        faults.push(format!("with the note on, a track is drawn at {whole}: it is whole"));
    }
    if on.note_words.as_deref() != Some(TELL_AGENTS_ABOUT) {
        faults.push(format!("with the note on, its row says {:?}, not what it always said", on.note_words));
    }

    // The note is off: a press on a switch or on the words of its row writes nothing, each track is drawn quiet, and the note's own row says
    // why, once, after what it says of itself.
    if !off.picked.is_empty() {
        faults.push(format!("with the note off, a press writes {:?}", off.picked));
    }
    for (line, fill) in Line::SWITCHED.iter().zip(&off.fills) {
        if !(fill.a > 0.0 && fill.a < whole * 0.75) {
            faults.push(format!("with the note off, the track of {} is drawn at {}: not quiet (whole is {whole})", tell_line_words(*line).probe, fill.a));
        }
    }
    let said_why = off.note_words.as_deref().is_some_and(|words| words.starts_with(TELL_AGENTS_ABOUT) && words.ends_with(WHY));
    if !said_why {
        faults.push(format!("with the note off, its row says {:?}: it ends with {WHY:?}", off.note_words));
    }

    // A shut switch still shows its key as the file has it: the line that the file turned off is not drawn as the ones that are on.
    let pictures = Line::SWITCHED.iter().position(|line| *line == Line::Pictures).expect("Pictures is one of the five");
    if one_off.fills[pictures] == one_off.fills[0] {
        faults.push(format!("a shut switch of a line that is off is drawn as one that is on: {:?}", one_off.fills));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
