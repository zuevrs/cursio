//! What the row of a file that changed since it was viewed says at the narrow widths of the panel (fix113 p7, `build49`'s loose end: the words needed
//! a panel of about 410 points, a room that was reckoned and not measured, so that below it the row said nothing of the change in words, only its box
//! did, although the room for the one word is there from 300 points): the sentence whole where the panel has the room, fewer words with the same meaning
//! where it has less, and never a word cut in the middle. The amber box and its tip say all of it at any width; the line that folds a viewed file's
//! change is told here too, because it must fit the same panels.

use super::window_tests::{five, read_as, viewed_at};
use super::*;
use crate::workspace::popover_kit::{spots, window};
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// How wide `text` is on one line at `size` in the window's own font, in points (the way the settings tests measure a line).
fn width_of(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str, size: f32) -> f32 {
    cx.update_window(handle, |_, window, _| {
        let run = window.text_style().to_run(text.len());
        f32::from(window.text_system().shape_line(SharedString::from(text.to_string()), px(size), &[run], None).width) / crate::scale::factor()
    })
    .expect("the window is open")
}

/// The five files of `five`, one of which (`src/mod_3.rs`) was viewed and has been written in since.
fn with_one_changed_since(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, five);
    view.update(cx, |ws, _| {
        viewed_at(ws, &[("src/mod_3.rs", 0xa3)]);
        read_as(ws, &[("src/mod_3.rs", Some(0xb3))]);
    });
    (guard, handle, view)
}

/// What the row of the file that changed since looks like in a panel that is `width` points wide: the words it says where its folders would be, as the
/// words it was named with (`said_name`) and the box that it was drawn in, none when the row says nothing of it in words; and how wide the place is that
/// holds the name and the words.
struct Look {
    said: Option<(String, [f32; 4])>,
    place: f32,
}

fn look_at(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, width: f32) -> Look {
    view.update(cx, |ws, _| ws.files.width = Some(files_panel::Made::Points(width)));
    // The panel eases in and out (about 200 ms of the window's own clock): what is read before it has settled is a panel that is not yet as wide as it is.
    for _ in 0..2 {
        crate::widgets::advance_clock(std::time::Duration::from_millis(400));
        spots(cx, handle, "changes-viewed-");
    }
    let named = spots(cx, handle, "changes-viewed-");
    let place = named.get(&room_name(3)).unwrap_or_else(|| panic!("at {width} points the place of the name and the words is drawn: {named:?}"))[2];
    let said: Vec<(String, [f32; 4])> = named.into_iter().filter(|(name, _)| name.starts_with("changes-viewed-said-")).collect();
    assert!(said.len() <= 1, "one file changed since, so one row says so: {said:?}");
    Look { said: said.into_iter().next(), place }
}

/// The words of the row, from its name: the sentences that the row may say, found by the slug that they make.
fn words_of(name: &str) -> &'static str {
    CHANGED_WORDS
        .into_iter()
        .find(|words| name.ends_with(&format!("-{}", crate::probe::slug(words, String::new))))
        .unwrap_or_else(|| panic!("the row says words that are not the row's own: {name}"))
}

#[gpui_kit::test]
fn the_row_of_a_file_that_changed_since_says_so_in_the_longest_words_that_fit_it_at_324_360_410_and_480_points_and_none_are_cut(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_one_changed_since(cx);
    let name = width_of(cx, handle, "mod_3.rs", 13.0);
    let (mut table, mut said, mut wrong) = (Vec::new(), Vec::new(), Vec::new());
    // Mended to the new fact (his A1089a, rule 8): the panel is never under 324 points (`PANEL_LEAST`), so the narrowest panel that is read is that one, where it was 300.
    for width in [324.0, 360.0, 410.0, 480.0] {
        let look = look_at(cx, handle, &view, width);
        // What the name leaves of its place for the words, and the longest of the sentences that is no wider than that.
        let room = look.place - name - design::XS;
        let mut best = None;
        for words in CHANGED_WORDS {
            if best.is_none() && width_of(cx, handle, words, 11.0) <= room {
                best = Some(words);
            }
        }
        let guess = words_room(width, "mod_3.rs".len(), true, false);
        table.push(format!("{width}: the place is {:.1}, the name {name:.1}, the room {room:.1} (reckoned {guess:.1}); the longest that fits: {best:?}", look.place));
        let Some((spoken, rect)) = look.said else {
            wrong.push(format!("at {width} points the row says nothing of it in words, with room for {best:?}"));
            said.push((width, ""));
            continue;
        };
        let words = words_of(&spoken);
        // Whole: the box that the words stand in is as wide as the words are, so that nothing is cut with an ellipsis.
        let natural = width_of(cx, handle, words, 11.0);
        if natural > rect[2] + 0.5 {
            wrong.push(format!("at {width} points {words:?} is cut: it is {natural:.1} wide and its box {:.1}", rect[2]));
        }
        // The longest that fits is what it says, or the one before it where that has less than 16 points to spare (what the reckoning keeps in hand
        // for a name of wide letters and a count of many digits).
        if Some(words) != best {
            let spare = best.map_or(f32::MAX, |best| room - width_of(cx, handle, best, 11.0));
            let one_less = best.and_then(|best| CHANGED_WORDS.iter().position(|words| *words == best)).and_then(|at| CHANGED_WORDS.get(at + 1)).copied();
            if Some(words) != one_less || spare >= 16.0 {
                wrong.push(format!("at {width} points it says {words:?} and {best:?} would have fitted, with {spare:.1} points to spare"));
            }
        }
        said.push((width, words));
    }
    assert!(wrong.is_empty(), "{wrong:#?}\n{table:#?}");
    println!("{table:#?}");
    // The wider the panel, the more of the sentence, and the whole of it where there is room for it.
    let letters: Vec<usize> = said.iter().map(|(_, words)| words.chars().count()).collect();
    assert!(letters.windows(2).all(|pair| pair[0] <= pair[1]), "a wider panel never says less: {said:?}\n{table:#?}");
    assert_eq!(said[0].1, "Changed", "at 324 points the one word, which keeps the meaning\n{table:#?}");
    assert_eq!(said[3].1, "Changed since you viewed it", "at 480 points the sentence whole\n{table:#?}");
    assert!(letters[2] > letters[0], "410 points say more than 324: {said:?}\n{table:#?}");
}

#[gpui_kit::test]
fn the_box_and_its_tip_of_a_file_that_changed_since_stay_at_every_width_whatever_the_row_says(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_one_changed_since(cx);
    for width in [324.0, 360.0, 410.0, 480.0] {
        look_at(cx, handle, &view, width);
        let names = spots(cx, handle, "changes-viewed-tick-");
        assert!(names.contains_key("changes-viewed-tick-3"), "the box of the row is drawn at {width} points: {names:?}");
    }
    let face = view.read_with(cx, |ws, _| ws.viewed_face("src/mod_3.rs", Some(gitops::Scope::Unstaged)));
    assert_eq!(face, Face::Changed, "and it is the box's amber face that says it");
}

#[test]
fn the_words_of_a_row_that_changed_since_are_the_longest_that_fit_and_the_one_word_where_nothing_longer_does() {
    for (room, words) in [
        (500.0, Some("Changed since you viewed it")),
        (181.0, Some("Changed since you viewed it")),
        (180.0, Some("Changed since viewed")),
        (134.0, Some("Changed since viewed")),
        (133.0, Some("Changed")),
        (47.0, Some("Changed")),
        (46.0, None),
        (0.0, None),
        (-20.0, None),
    ] {
        assert_eq!(changed_words(room), words, "{room} points of room");
    }
    // Each is the same thing said in fewer words, so that the meaning is the same at every width: they all begin with the one word of the shortest.
    let shortest = CHANGED_WORDS[CHANGED_WORDS.len() - 1];
    assert!(CHANGED_WORDS.iter().all(|words| words.starts_with(shortest)), "{CHANGED_WORDS:?}");
    assert!(CHANGED_WORDS.windows(2).all(|pair| pair[0].chars().count() > pair[1].chars().count()), "longest first: {CHANGED_WORDS:?}");
}

#[test]
fn what_a_row_has_left_for_its_words_is_the_panel_less_what_stands_in_the_row_beside_them() {
    // A panel of 300 points, a file of eight letters with its counts: the name takes 62, its gap 4, the counts 44, and the row's own 116.
    assert!((words_room(300.0, 8, true, false) - 73.6).abs() < 0.5, "{}", words_room(300.0, 8, true, false));
    // Counts that are not there give their 44 points back, a badge of notes takes 24, and a longer name takes 7.8 for each letter more.
    assert!((words_room(300.0, 8, false, false) - words_room(300.0, 8, true, false) - 44.0).abs() < 0.01);
    assert!((words_room(300.0, 8, true, false) - words_room(300.0, 8, true, true) - 24.0).abs() < 0.01);
    assert!((words_room(300.0, 8, true, false) - words_room(300.0, 9, true, false) - 7.8).abs() < 0.01);
}

#[gpui_kit::test]
fn the_line_that_stands_where_a_viewed_files_change_was_says_its_count_and_its_press_whole_in_a_panel_of_300_360_and_410_points(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = window(cx, five);
    // The line is `fold_words` and `Show` at 12.5 points between the panel's own edges, on one line that is not cut: it fits a width if its words, the gap
    // between them and the two edges are no wider than it. `Show` is drawn in the medium weight, a little heavier than the measure, so a tenth of it is
    // kept in hand.
    let show = width_of(cx, handle, "Show", 12.5) * 1.1;
    for lines in [1_usize, 12, 99_999] {
        let words = width_of(cx, handle, &fold_words(lines), 12.5);
        let line = 2.0 * design::MD + words + design::XS + show;
        for width in [300.0, 360.0, 410.0] {
            assert!(line <= width, "the line of {lines} lines needs {line:.1} points and a panel of {width} has them");
        }
    }
}
