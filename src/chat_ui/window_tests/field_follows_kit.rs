//! The card's shape against the rows that the kit's text area really laid out: words typed a letter at a time at six widths, in Russian and in English and with one word that is wider than any
//! row, in the Thread of an agent whose chip of the model is long (it is cut for the words) and of one whose chip is short. At every step the card is the one row only while the kit has the words in
//! one row, the words are never taller than the card they stand in, the card is as high as its shape and the rows say, and the kit's own scroll bar is not drawn while the field has room to grow.
//! The same with a file attached, with the pane dragged narrower and wider while the words are typed, a paste of any length, and the way back by Backspace, which is the same rule as the way there.

use super::composer_and_bar::setting;
use super::field_glide::{box_of, frames, settle};
use super::menus_and_slash::slash_window;
use super::*;
use crate::chat_ui::field::{self, Shape};
use crate::chat_ui::field_row::width_of;
use crate::chat_ui::slots;
use crate::testkit::chat_options::fixtures;
use gpui_kit::base::ScrollbarHandle as _;
use std::cell::Cell;
use std::rc::Rc;

/// His words, as far as the second line of his picture, and what he went on to say.
const RUSSIAN: &str = "удали с текущей машины полностью кодекс мне со всеми чатами и настрой всё остальное тоже";
const ENGLISH: &str = "remove the codex agent from this machine completely along with all of its chats and then set it up";
/// A name as long as a gateway's names are: the chip that says it is cut where the words need the room.
const LONG_NAME: &str = "DeepSeek V4.1 Flash 1M Context Preview";

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// One word, after two short ones, that is wider than any room of the row.
fn one_long_word() -> String {
    format!("so {}", "w".repeat(120))
}

/// Which of the frames of a letter a look is of.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Frame {
    /// The frame that the letter came in.
    First,
    /// The frame after it.
    Next,
    /// The frame after the card has done its move.
    Settled,
}

/// What a frame of the window says of the card and of the kit's text area.
#[derive(Clone, Copy, Debug)]
struct Look {
    shape: Shape,
    /// How many rows the kit's text area has laid out (`DisplayMap::wrap_row_count`).
    kit_rows: usize,
    /// The most rows that the field may grow to in this pane.
    most: usize,
    /// How many rows of controls the card has.
    control_rows: usize,
    /// The card and the text area, as drawn: x, y, width, height.
    card: (f32, f32, f32, f32),
    input: (f32, f32, f32, f32),
    /// Whether the kit drew its scroll bar in this frame (none where it drew none).
    scrolls: Option<bool>,
}

/// One letter typed, and what the window drew of it.
#[derive(Clone, Debug)]
struct Step {
    /// What there is in the field now.
    typed: String,
    /// How wide it is on one line (`width_of`).
    measure: f32,
    /// What the card asks of the row for it (`Kept::wanted`).
    wanted: f32,
    /// What the row gives the words of it, and how many rows the kit makes of them in that room, asked of a text area of its own that was never drawn.
    room: Option<f32>,
    in_row: Option<usize>,
    /// Whether the pane was dragged just before this letter.
    dragged: bool,
    first: Look,
    second: Look,
    settled: Look,
}

/// What a walk does besides typing.
#[derive(Clone, Debug, Default)]
struct Way {
    /// A file is attached before the first letter.
    attached: bool,
    /// The pane is dragged to a width before the letter that stands at the place, the first letter being place 0.
    drags: Vec<(usize, f32)>,
}

impl Way {
    /// Whether the walk goes on typing after the card is the stacked one: where a file stands over the words, or the pane is dragged, the rows of the stacked card are what is read.
    fn goes_on(&self) -> bool {
        self.attached || !self.drags.is_empty()
    }
}

/// A window of a Thread of `who` that says `settings` of itself, the field with the keyboard and the kit's scroll bar counted, not drawn.
fn thread(cx: &mut TestAppContext, who: &str, settings: Vec<chat::Setting>) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>, Rc<Cell<Option<bool>>>) {
    let (guard, handle, _terminal, view) = slash_window(cx, vec![hello(who), Event::Settings { items: settings }]);
    cx.update(crate::app::bind_keys);
    let drawn = Rc::new(Cell::new(None));
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        let composer = view.read(cx).composer.clone();
        let record = drawn.clone();
        composer.update(cx, |state, _| {
            state.set_scrollbar_renderer(Some(Rc::new(move |context: gpui_kit::base::input::EditorScrollbarContext, _: &mut Window, _: &mut App| {
                record.set(Some(context.content_size().height > context.viewport_bounds().size.height + px(0.5)));
                gpui_kit::Empty.into_any_element()
            })));
        });
    })
    .unwrap();
    (guard, handle, view, drawn)
}

/// The window at `width`, drawn until it settles with the clock gone past anything that was moving.
fn resized(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, width: f32) {
    window.resize(gpui_kit::size(px(width), px(900.0)));
    window.bounds_changed(cx);
    frames(view, window, cx, 4);
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    frames(view, window, cx, 2);
}

/// The pane dragged to `width` while a hand goes on typing: the next frame only, with no wait for what moves.
fn dragged_to(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, width: f32) {
    window.resize(gpui_kit::size(px(width), px(900.0)));
    window.bounds_changed(cx);
    frames(view, window, cx, 1);
}

/// The field emptied, as what is sent leaves it.
fn emptied(view: &Entity<ChatView>, window: &mut Window, cx: &mut App) {
    view.update(cx, |view, cx| {
        view.composer.update(cx, |input, cx| input.set_value("", window, cx));
        view.empty = true;
    });
    settle(window, cx);
}

/// What the next frame draws, read: the boxes are forgotten first, so that a name that is not drawn is not read from an older frame.
fn frame_look(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, drawn: &Rc<Cell<Option<bool>>>) -> Look {
    crate::probe::forget();
    drawn.set(None);
    frames(view, window, cx, 1);
    look(view, cx, drawn)
}

/// What the frame that was drawn last says.
fn look(view: &Entity<ChatView>, cx: &App, drawn: &Rc<Cell<Option<bool>>>) -> Look {
    let view = view.read(cx);
    Look {
        shape: view.row.shape,
        kit_rows: view.composer.read(cx).display_map().wrap_row_count(),
        most: view.row.most_rows.get().unwrap_or(field::MAX_ROWS),
        control_rows: view.row.seen.borrow().as_ref().map_or(1, |seen| slots::card_rows(seen.width, true)),
        card: box_of("chat-field"),
        input: box_of("chat-input"),
        scrolls: drawn.get(),
    }
}

/// How many rows the kit makes of `text` where the text area is `room` points wide with its own padding: a text area that is never drawn, wrapped as the kit wraps before its first
/// layout (`TextareaState::prewrap`), in the window's own font.
fn kit_rows_in(window: &mut Window, cx: &mut App, text: &str, room: f32) -> usize {
    let font = window.text_style().font();
    let words = SharedString::from(text.to_string());
    let state = cx.new(|cx| {
        let mut state = TextareaState::new(window, cx).default_value(words);
        state.prewrap(font, px(PROSE), px(room - 2.0 * field::KIT_SIDE), cx);
        state
    });
    state.read(cx).display_map().wrap_row_count()
}

/// The file that goes along with a message in the walks that have one.
fn attach_one(view: &Entity<ChatView>, window: &mut Window, cx: &mut App) {
    let path = a_file("notes.txt");
    view.update(cx, |view, cx| view.attach(&[path], cx));
    settle(window, cx);
}

/// `text` typed a letter at a time into the field at `width`, through the window's own keys, until it is all typed or (where the walk does not go on) the card has been stacked for three letters.
/// Each letter is read in the frame that it came in, in the next one, and (where the card changed, where the pane was dragged, and at the last letter) when the card has done its move.
fn typed_through(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, drawn: &Rc<Cell<Option<bool>>>, text: &str, width: f32, way: &Way) -> Vec<Step> {
    cx.update_window(handle, |_, window, cx| {
        resized(view, window, cx, width);
        emptied(view, window, cx);
        if way.attached {
            attach_one(view, window, cx);
        }
        let letters = text.chars().count();
        let mut steps: Vec<Step> = Vec::new();
        let mut stacked_for = 0;
        let mut typed = String::new();
        for (at, letter) in text.chars().enumerate() {
            let drag = way.drags.iter().find(|(place, _)| *place == at).map(|(_, to)| *to);
            if let Some(to) = drag {
                dragged_to(view, window, cx, to);
            }
            typed.push(letter);
            crate::probe::forget();
            drawn.set(None);
            window.input(&letter.to_string(), cx);
            let first = look(view, cx, drawn);
            let second = frame_look(view, window, cx, drawn);
            let changed = steps.last().is_none_or(|step| step.settled.shape != second.shape);
            let settled = if changed || drag.is_some() || at + 1 == letters {
                settle(window, cx);
                frame_look(view, window, cx, drawn)
            } else {
                second
            };
            let (wanted, room) = {
                let view = view.read(cx);
                (view.row.wanted, view.row_room_for(view.row.wanted))
            };
            let in_row = room.map(|room| kit_rows_in(window, cx, &typed, room));
            steps.push(Step { measure: width_of(window, &typed), typed: typed.clone(), wanted, room, in_row, dragged: drag.is_some(), first, second, settled });
            if settled.shape == Shape::Stacked {
                stacked_for += 1;
                if stacked_for > 2 && !way.goes_on() {
                    break;
                }
            }
        }
        steps
    })
    .unwrap()
}

/// What is wrong with the card in a frame, in words (none where it is right): the card is the one row only where the kit has the words in one row, the words are inside the card they are in, the
/// kit's scroll bar is not drawn while the field may still grow, and (where the card has done its move) it is as high as its shape and its rows say, at least as high where a file stands over the
/// words. The kit lays the words out in the frame that the letter came in and says its rows after that, so the first two things are asked of the frames after the letter's own.
fn faults_of(look: &Look, frame: Frame, attached: bool) -> Vec<String> {
    let mut faults = Vec::new();
    if frame != Frame::First && look.shape == Shape::OneRow && look.kit_rows > field::REST_ROWS {
        faults.push(format!("the card is one row and the kit has the words in {} rows", look.kit_rows));
    }
    if frame != Frame::First && look.kit_rows < look.most && look.scrolls == Some(true) {
        faults.push(format!("the kit draws its scroll bar with {} rows of the {} that it may grow to", look.kit_rows, look.most));
    }
    // In the one row the words are inside the card in the frame that a letter came in too: the kit counts the rows of its area at the width it had before the frame, so where the letter makes the chip say
    // less the area is wider than its rows were counted for and was a row too high for that one frame, with the line standing over the card's top edge.
    if frame == Frame::First && look.shape == Shape::OneRow {
        let (card, input) = (look.card, look.input);
        if input.1 < card.1 - 0.5 || input.1 + input.3 > card.1 + card.3 + 0.5 {
            faults.push(format!("the card is one row and the words, {input:?}, are not inside it, {card:?}, in the frame that the letter came in"));
        }
    }
    if frame == Frame::Settled {
        let (card, input) = (look.card, look.input);
        if input.1 < card.1 - 0.5 || input.1 + input.3 > card.1 + card.3 + 0.5 {
            faults.push(format!("the words, {input:?}, are not inside the card, {card:?}"));
        }
        let expected = field::card_height(look.shape, look.kit_rows.min(look.most), look.control_rows, field::LINE);
        let wrong = if attached { card.3 < expected - 0.5 } else { (card.3 - expected).abs() > 0.5 };
        if wrong {
            faults.push(format!("the card is {} high and {:?} with {} rows is {expected}", card.3, look.shape, look.kit_rows));
        }
    }
    faults
}

/// What is wrong along a walk of letters, in words.
fn faults_along(case: &str, steps: &[Step], attached: bool) -> Vec<String> {
    let mut faults = Vec::new();
    let mut was = Shape::OneRow;
    for (at, step) in steps.iter().enumerate() {
        // The frame that a pane dragged is drawn in has the bar of the frame before it: the card is the stacked one in the next, which is where the walk begins to read.
        let mut looks = vec![(Frame::Next, &step.second), (Frame::Settled, &step.settled)];
        if !step.dragged {
            looks.insert(0, (Frame::First, &step.first));
        }
        for (frame, look) in looks {
            for fault in faults_of(look, frame, attached) {
                faults.push(format!("{case}: letter {} ({:?}), {frame:?}: {fault}", at + 1, step.typed.chars().last().unwrap_or(' ')));
            }
        }
        if was == Shape::Stacked && step.settled.shape == Shape::OneRow && !step.dragged {
            faults.push(format!("{case}: letter {}: the card was stacked and is one row again while the words only grew", at + 1));
        }
        was = step.settled.shape;
        if let (Shape::OneRow, Some(rows)) = (step.settled.shape, step.in_row)
            && rows > field::REST_ROWS
        {
            faults.push(format!(
                "{case}: letter {}: the card is one row, and the kit wraps these words in the room that the row gives them ({:?}; they are {} wide and ask for {})",
                at + 1,
                step.room,
                step.measure,
                step.wanted
            ));
        }
    }
    // How often the estimate was short of the kit, so that the card had to take what the kit said in the frame after the letter: told, not held against the walk (the card was the stacked one in that frame).
    let late = steps.iter().filter(|step| !step.dragged && step.first.shape == Shape::OneRow && step.first.kit_rows > field::REST_ROWS).count();
    if late > 0 {
        eprintln!("{case}: {late} letters were drawn as the row with the words in more rows of the kit, and the frame after them was the stacked card");
    }
    faults
}

/// The steps round the first one that is stacked, for a message that says what the walk did there.
fn round_the_turn(steps: &[Step]) -> String {
    let turn = steps.iter().position(|step| step.settled.shape == Shape::Stacked).unwrap_or(steps.len().saturating_sub(1));
    let from = turn.saturating_sub(3);
    steps[from..(turn + 2).min(steps.len())]
        .iter()
        .enumerate()
        .map(|(at, step)| {
            format!(
                "  {:>3} {:?} measure {:.1} wanted {:.1} room {:?} in-row {:?} | first {:?}/{} second {:?}/{} settled {:?}/{} card {:?} input {:?} scroll {:?}",
                from + at + 1,
                step.typed.chars().last().unwrap_or(' '),
                step.measure,
                step.wanted,
                step.room,
                step.in_row,
                step.first.shape,
                step.first.kit_rows,
                step.second.shape,
                step.second.kit_rows,
                step.settled.shape,
                step.settled.kit_rows,
                step.settled.card.3,
                step.settled.input,
                (step.first.scrolls, step.second.scrolls, step.settled.scrolls)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Each of `texts` typed through at each of `widths` for the Thread of `who`, and what is wrong along each walk.
fn sweep(cx: &mut TestAppContext, who: &str, settings: Vec<chat::Setting>, texts: &[(&str, &str)], widths: &[f32], way: &Way) -> Vec<String> {
    let (_guard, handle, view, drawn) = thread(cx, who, settings);
    let mut faults = Vec::new();
    for (language, text) in texts {
        for width in widths {
            let steps = typed_through(cx, handle, &view, &drawn, text, *width, way);
            let case = format!("{who}, {language}, {width}");
            let found = faults_along(&case, &steps, way.attached);
            if !found.is_empty() {
                faults.push(format!("{case}:\n{}", round_the_turn(&steps)));
                faults.extend(found.into_iter().take(4));
            }
        }
    }
    faults
}

#[gpui_kit::test]
fn the_card_is_stacked_in_the_frame_in_which_the_kit_wraps_the_words_for_a_long_chip_and_a_short_one(cx: &mut TestAppContext) {
    let long = one_long_word();
    let all = [("russian", RUSSIAN), ("english", ENGLISH), ("long word", long.as_str())];
    let way = Way::default();
    let mut faults = sweep(cx, "omp", fixtures::learned(&fixtures::omp_reasoning()), &all[..2], &[360.0, 480.0, 640.0, 800.0, 1020.0, 1280.0], &way);
    faults.extend(sweep(cx, "omp", fixtures::learned(&fixtures::omp_reasoning()), &all[2..], &[360.0, 800.0, 1280.0], &way));
    faults.extend(sweep(cx, "Claude", fixtures::learned(&fixtures::claude_code()), &all[..2], &[360.0, 640.0, 1280.0], &way));
    faults.extend(sweep(cx, "Claude", fixtures::learned(&fixtures::claude_code()), &all[2..], &[480.0], &way));
    faults.extend(sweep(cx, "Claude", vec![setting("model", "Model", "model", "sonnet", LONG_NAME)], &all[..1], &[480.0, 800.0], &way));
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

#[gpui_kit::test]
fn with_a_file_over_the_words_the_card_is_stacked_all_the_way_and_as_high_as_the_rows_of_the_kit_say(cx: &mut TestAppContext) {
    let way = Way { attached: true, ..Way::default() };
    let faults = sweep(cx, "omp", fixtures::learned(&fixtures::omp_reasoning()), &[("russian", RUSSIAN)], &[360.0, 640.0, 1280.0], &way);
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
    let (_guard, handle, view, drawn) = thread(cx, "omp", fixtures::learned(&fixtures::omp_reasoning()));
    let steps = typed_through(cx, handle, &view, &drawn, RUSSIAN, 1280.0, &way);
    assert!(steps.iter().all(|step| step.settled.shape == Shape::Stacked && step.first.shape == Shape::Stacked), "a file stands over the words: the card is the stacked one from the first letter");
}

#[gpui_kit::test]
fn the_pane_dragged_narrower_and_wider_while_the_words_are_typed_leaves_the_card_as_the_kit_has_the_words(cx: &mut TestAppContext) {
    let (_guard, handle, view, drawn) = thread(cx, "omp", fixtures::learned(&fixtures::omp_reasoning()));
    let mut faults = Vec::new();
    let walks: [(f32, Vec<(usize, f32)>); 3] = [
        (1280.0, vec![(20, 480.0), (50, 1020.0)]),
        (480.0, vec![(15, 1280.0), (40, 360.0), (60, 800.0)]),
        (800.0, vec![(10, 360.0), (11, 420.0), (12, 480.0), (30, 640.0), (31, 800.0)]),
    ];
    for (from, drags) in walks {
        let way = Way { drags: drags.clone(), ..Way::default() };
        let steps = typed_through(cx, handle, &view, &drawn, ENGLISH, from, &way);
        let case = format!("from {from} dragged {drags:?}");
        let found = faults_along(&case, &steps, false);
        if !found.is_empty() {
            faults.push(format!("{case}:\n{}", round_the_turn(&steps)));
            faults.extend(found.into_iter().take(4));
        }
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

/// The field with `text` typed into it letter by letter at `width`, and then taken back by Backspace to nothing: what the card was with each number of letters on the way there, and with each
/// number of letters on the way back (the empty field first).
fn there_and_back(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, drawn: &Rc<Cell<Option<bool>>>, text: &str, width: f32) -> (Vec<Shape>, Vec<Shape>) {
    let steps = typed_through(cx, handle, view, drawn, text, width, &Way::default());
    let there: Vec<Shape> = steps.iter().map(|step| step.settled.shape).collect();
    let mut back = Vec::new();
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..there.len() {
            window.press("backspace", cx);
            frames(view, window, cx, 1);
            settle(window, cx);
            back.push(view.read(cx).row.shape);
        }
    })
    .unwrap();
    back.reverse();
    (there, back)
}

#[gpui_kit::test]
fn the_way_back_by_backspace_turns_the_card_to_the_row_once_and_does_not_go_back_and_forth(cx: &mut TestAppContext) {
    // The card may stay the stacked one a few letters longer on the way back than it was on the way there; it is not asked to be the very card of the same letters, only to turn once each way.
    let (_guard, handle, view, drawn) = thread(cx, "omp", fixtures::learned(&fixtures::omp_reasoning()));
    let mut faults = Vec::new();
    for (language, text) in [("russian", RUSSIAN), ("english", ENGLISH)] {
        for width in [480.0, 800.0, 1280.0] {
            let (there, back) = there_and_back(cx, handle, &view, &drawn, text, width);
            if there.last() != Some(&Shape::Stacked) {
                faults.push(format!("{language}, {width}: the words never took the card past the row: {there:?}"));
            }
            if back.first() != Some(&Shape::OneRow) {
                faults.push(format!("{language}, {width}: the field is empty again and the card is {:?}", back.first()));
            }
            for (way, shapes) in [("there", &there), ("back", &back)] {
                let turns = shapes.windows(2).filter(|pair| pair[0] != pair[1]).count();
                if turns > 1 {
                    faults.push(format!("{language}, {width}: the card turned {turns} times on the way {way}: {shapes:?}"));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

#[gpui_kit::test]
fn words_that_the_estimate_cannot_measure_are_still_the_stacked_card_once_the_kit_has_them_in_more_rows(cx: &mut TestAppContext) {
    // Tabs stand at the stops of the kit and are no width that the shaped line says, so the estimate may keep such words in the row where the kit wraps them: the next frame is the stacked card then, and it stays.
    let (_guard, handle, view, drawn) = thread(cx, "omp", fixtures::learned(&fixtures::omp_reasoning()));
    let mut faults = Vec::new();
    cx.update_window(handle, |_, window, cx| {
        resized(&view, window, cx, 800.0);
        for tabs in [4usize, 10, 20, 40, 80, 120] {
            let text = format!("a{}b", "\t".repeat(tabs));
            view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value(&text, window, cx)));
            let first = frame_look(&view, window, cx, &drawn);
            let second = frame_look(&view, window, cx, &drawn);
            settle(window, cx);
            let settled = frame_look(&view, window, cx, &drawn);
            let again = frame_look(&view, window, cx, &drawn);
            if second.shape == Shape::OneRow && second.kit_rows > field::REST_ROWS {
                faults.push(format!("{tabs} tabs: the card is one row in the second frame and the kit has the words in {} rows", second.kit_rows));
            }
            if settled.shape != again.shape || (settled.shape == Shape::OneRow && settled.kit_rows > field::REST_ROWS) {
                faults.push(format!("{tabs} tabs: settled {:?}/{} and {:?}/{} in the frame after it", settled.shape, settled.kit_rows, again.shape, again.kit_rows));
            }
            eprintln!("{tabs} tabs: first {:?}/{} second {:?}/{} settled {:?}/{}", first.shape, first.kit_rows, second.shape, second.kit_rows, settled.shape, settled.kit_rows);
        }
    })
    .unwrap();
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

#[gpui_kit::test]
fn a_paste_of_any_length_is_the_stacked_card_once_it_is_wider_than_the_row_and_as_high_as_the_kit_says(cx: &mut TestAppContext) {
    let (_guard, handle, view, drawn) = thread(cx, "omp", fixtures::learned(&fixtures::omp_reasoning()));
    let mut faults = Vec::new();
    cx.update_window(handle, |_, window, cx| {
        for width in [480.0, 1280.0] {
            resized(&view, window, cx, width);
            for letters in [20usize, 90, 299, 300, 301, 1500, 20000] {
                let text: String = "слово ".chars().cycle().take(letters).collect();
                view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value(&text, window, cx)));
                frame_look(&view, window, cx, &drawn);
                let second = frame_look(&view, window, cx, &drawn);
                settle(window, cx);
                let settled = frame_look(&view, window, cx, &drawn);
                for (frame, look) in [(Frame::Next, second), (Frame::Settled, settled)] {
                    for fault in faults_of(&look, frame, false) {
                        faults.push(format!("{letters} letters at {width}, {frame:?}: {fault}"));
                    }
                }
            }
        }
    })
    .unwrap();
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

/// How much room beyond the width of `text` set on one line the kit needs to keep it in one row, in points: the least that its own wrap is content with, found by asking a text area of its own that
/// was never drawn. The room has the kit's padding at both sides in it, as `field::room_for_line` has.
fn kit_needs_beyond(window: &mut Window, cx: &mut App, text: &str) -> f32 {
    let measure = width_of(window, text);
    let (mut wraps, mut fits) = (0.0f32, 80.0f32);
    while fits - wraps > 0.25 {
        let middle = (wraps + fits) / 2.0;
        if kit_rows_in(window, cx, text, measure + middle) <= field::REST_ROWS {
            fits = middle;
        } else {
            wraps = middle;
        }
    }
    fits
}

#[gpui_kit::test]
fn the_room_that_the_estimate_asks_for_a_line_is_never_less_than_the_kit_needs_to_keep_it_in_one_row(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _drawn) = thread(cx, "omp", fixtures::learned(&fixtures::omp_reasoning()));
    let long = one_long_word();
    let mixed = "WWWW iiii 12345 ,.;: ШШШ ммм llll MMMM Ёё Ыы ____ ---- (скобки) \"кавычки\" end";
    let asked = field::room_for_line("x", |_| 0.0).expect("a line is a line");
    let mut report = Vec::new();
    cx.update_window(handle, |_, window, cx| {
        for (language, text) in [("russian", RUSSIAN), ("english", ENGLISH), ("long word", long.as_str()), ("mixed", mixed)] {
            let (mut low, mut high, mut widest) = (f32::MAX, f32::MIN, 0usize);
            for (at, (end, _)) in text.char_indices().enumerate().skip(1) {
                let beyond = kit_needs_beyond(window, cx, &text[..end]);
                low = low.min(beyond);
                if beyond > high {
                    (high, widest) = (beyond, at);
                }
            }
            report.push((language, high, format!("{language}: the kit needs {low}..{high} beyond the width of the line (widest at letter {widest}); the estimate asks {asked}")));
        }
    })
    .unwrap();
    eprintln!("{}", report.iter().map(|(.., said)| said.as_str()).collect::<Vec<_>>().join("\n"));
    for (language, high, _) in &report {
        assert!(*high <= asked + 0.01, "{language}: the kit needs {high} beyond the width of a line and the estimate asks {asked}");
    }
}
