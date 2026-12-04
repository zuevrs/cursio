//! Balanced wrapping for the card's title and its sentences: a paragraph that takes more than one line is set as narrow as keeps its number of lines, so that its lines are about as
//! long as each other and the last is not one short word under a full line. It is what a browser calls `text-wrap: balance` (Cursor sets its step titles and sentences so) and what
//! the first run of Rex Beta does with its own balanced text. GPUI wraps greedily and has no such property, so the card works the width out itself: it asks the window's own text
//! system how many lines the words take at a width, which is the question the layout asks when it draws them, and takes the narrowest width that gives the same number.

use gpui_kit::{FontWeight, SharedString, Window, px};

/// The most lines that are balanced. A paragraph that goes on longer than this is a text to read and not a few words to look at, and is wrapped as it always was (a browser stops
/// at six too).
const MOST_LINES: usize = 6;

/// How often the width is halved on the way to the narrowest one: twelve halvings leave less than a twentieth of a point of a card that is 560 wide.
const HALVINGS: usize = 12;

/// The narrowest width, no wider than `room`, at which the text takes no more lines than it takes at `room`, to the whole point (a layout that was given a fraction less could
/// break its last word). `lines_at` says how many lines the text takes at a width, and never says fewer for a narrower one. A text of one line, a text of more than `MOST_LINES`
/// and a room that is nothing are given back as they are: `room`.
pub(super) fn narrowest(room: f32, lines_at: impl Fn(f32) -> usize) -> f32 {
    if !room.is_finite() || room < 1.0 {
        return room;
    }
    let want = lines_at(room);
    if !(2..=MOST_LINES).contains(&want) {
        return room;
    }
    // `none` is a width that is too narrow to hold the lines and `holds` one that does; the room itself is the one that holds them.
    let (mut none, mut holds) = (0.0_f32, room);
    for _ in 0..HALVINGS {
        let middle = (none + holds) / 2.0;
        if lines_at(middle) <= want {
            holds = middle;
        } else {
            none = middle;
        }
    }
    holds.ceil().min(room)
}

/// How wide `text` is when it stands in one line, drawn `size` points high in `weight`, in design points: what a word on a button takes of the foot that it stands in, and so what is left of the
/// foot for the line beside it. Measured in the window's own type, as `width` is.
pub(super) fn line_width(window: &Window, text: &str, size: f32, weight: FontWeight) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let mut style = window.text_style();
    style.font_weight = weight;
    let run = style.to_run(text.len());
    let real = window
        .text_system()
        .shape_text(SharedString::from(text.to_string()), px(crate::scale::lens(size)), std::slice::from_ref(&run), None, None)
        .map_or(0.0, |lines| lines.iter().map(|one| f32::from(one.width())).fold(0.0, f32::max));
    crate::scale::design(real)
}

/// How many lines `text` takes where the room for it is `room` points wide, drawn `size` points high in `weight`: the question `width` asks of the text system, for the room itself, in the same
/// design points. It tells a foot whose line goes on to a fourth line, which three lines' height does not hold.
pub(super) fn lines(window: &Window, text: &str, size: f32, weight: FontWeight, room: f32) -> usize {
    if text.is_empty() {
        return 1;
    }
    let mut style = window.text_style();
    style.font_weight = weight;
    let run = style.to_run(text.len());
    window
        .text_system()
        .shape_text(SharedString::from(text.to_string()), px(crate::scale::lens(size)), std::slice::from_ref(&run), Some(px(crate::scale::lens(room))), None)
        .map_or(1, |lines| lines.iter().map(|one| one.wrap_boundaries().len() + 1).sum())
        .max(1)
}

/// The width to set `text` in, drawn `size` points high in `weight`, where the room for it is `room` points wide: `room` for a text that takes one line there, and the narrowest
/// width that keeps its lines, and a point over, for a text that takes more (`narrowest`). It is measured in the window's own type, as the paragraph is drawn in it (`Window::text_style`). The
/// three numbers are design points, as the card is written in them (`scale`): the text system is asked in the real points that they make at the scale that is set, and the
/// answer is given back in design points, which `scale::px` turns into that very width again (a whole number of real points: `narrowest` rounds up to one).
pub(super) fn width(window: &Window, text: &str, size: f32, weight: FontWeight, room: f32) -> f32 {
    if text.is_empty() {
        return room;
    }
    let mut style = window.text_style();
    style.font_weight = weight;
    let run = style.to_run(text.len());
    let text = SharedString::from(text.to_string());
    let (size, real_room) = (crate::scale::lens(size), crate::scale::lens(room));
    let real = narrowest(real_room, |width| {
        window
            .text_system()
            .shape_text(text.clone(), px(size), std::slice::from_ref(&run), Some(px(width)), None)
            .map_or(1, |lines| lines.iter().map(|one| one.wrap_boundaries().len() + 1).sum())
            .max(1)
    });
    // A point more than the narrowest, so that a line that the shaping fitted to the hair is not broken by a layout that rounds a width differently; the lines are none the less alike.
    let real = real + 1.0;
    if real >= real_room { room } else { crate::scale::design(real) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many lines a greedy wrap makes of words of these widths with `gap` between two words in a line `width` wide: a word goes on the line while it fits, and one that is wider
    /// than the line stands on a line of its own.
    fn greedy(words: &[f32], gap: f32, width: f32) -> usize {
        let (mut lines, mut used) = (1, 0.0);
        for (at, word) in words.iter().enumerate() {
            if at == 0 {
                used = *word;
            } else if used + gap + word <= width {
                used += gap + word;
            } else {
                lines += 1;
                used = *word;
            }
        }
        lines
    }

    /// How many words stand on each line, as the greedy wrap sets them in `width`.
    fn split(words: &[f32], gap: f32, width: f32) -> Vec<usize> {
        let mut lines = vec![0];
        let mut used = 0.0;
        for word in words {
            let line = lines.last_mut().expect("a line");
            if *line == 0 {
                used = *word;
                *line = 1;
            } else if used + gap + word <= width {
                used += gap + word;
                *line += 1;
            } else {
                used = *word;
                lines.push(1);
            }
        }
        lines
    }

    #[test]
    fn a_paragraph_that_would_end_on_two_short_words_is_set_narrower_so_that_its_lines_are_alike() {
        // Fourteen words of 6 with 2 between them: 110 wide, and in a room of 100 the first line takes twelve and the second the last two.
        let words = [6.0; 14];
        assert_eq!(split(&words, 2.0, 100.0), [12, 2]);
        let width = narrowest(100.0, |width| greedy(&words, 2.0, width));
        // Seven and seven is the narrowest that is two lines: 7 * 6 + 6 * 2 = 54.
        assert!((54.0..=55.0).contains(&width), "{width}");
        assert_eq!(split(&words, 2.0, width), [7, 7]);
    }

    #[test]
    fn a_paragraph_of_one_line_is_left_alone_and_so_is_one_that_is_nothing_to_set() {
        let words = [6.0; 5];
        assert_eq!(narrowest(100.0, |width| greedy(&words, 2.0, width)), 100.0);
        for room in [0.0, 0.5, -3.0, f32::NAN, f32::INFINITY] {
            let said = narrowest(room, |_| 3);
            assert!(said == room || (said.is_nan() && room.is_nan()), "{room} came back as {said}");
        }
    }

    #[test]
    fn a_long_text_is_wrapped_as_it_always_was() {
        // Fifty words in a room of 40 are far more than six lines.
        let words = [6.0; 50];
        assert!(greedy(&words, 2.0, 40.0) > MOST_LINES);
        assert_eq!(narrowest(40.0, |width| greedy(&words, 2.0, width)), 40.0);
        // And six lines are still balanced.
        let six = [6.0; 30];
        let room = 8.0 * 5.0 - 2.0;
        assert_eq!(greedy(&six, 2.0, room), 6);
        assert!(narrowest(room, |width| greedy(&six, 2.0, width)) <= room);
    }

    #[test]
    fn whatever_the_words_and_the_room_the_width_keeps_the_lines_and_is_the_narrowest_that_does() {
        let sets: [&[f32]; 4] = [
            &[30.0, 42.0, 18.0, 51.0, 26.0, 33.0, 12.0, 47.0, 39.0, 21.0, 44.0, 16.0, 35.0],
            &[8.0, 8.0, 8.0, 80.0, 8.0, 8.0, 8.0, 8.0, 8.0, 8.0, 8.0],
            &[55.0, 5.0, 5.0, 5.0, 55.0, 5.0, 5.0, 5.0, 55.0, 5.0, 5.0, 5.0, 55.0],
            &[20.0, 20.0, 20.0, 20.0, 20.0, 20.0, 20.0, 20.0],
        ];
        for words in sets {
            for room in (60..400).step_by(7).map(|room| room as f32) {
                let lines_at = |width: f32| greedy(words, 4.0, width);
                let want = lines_at(room);
                let width = narrowest(room, lines_at);
                assert!(width <= room, "{words:?} in {room}: {width} is wider");
                assert!(lines_at(width) <= want, "{words:?} in {room}: the lines at {width} are more than the {want} at the room");
                if (2..=MOST_LINES).contains(&want) && width < room {
                    assert!(lines_at(width - 1.5) > want, "{words:?} in {room}: {width} is not the narrowest, {} holds the lines too", width - 1.5);
                }
            }
        }
    }
}
