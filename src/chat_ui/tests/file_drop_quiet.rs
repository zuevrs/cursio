//! A file that is dragged over the field of a Thread, or over the card of a question that takes files, is met with one quiet thing: the ground lifts by
//! the design's one wash (`ask_card::drop_ground`). The field used to put a line of the accent colour two points thick all round for it, the loudest thing
//! the window did for a hand. The window side (that the drop still lands and that no box moves) is in `window_tests/file_drop_quiet.rs`.

use super::*;
use crate::theme::{HOVER_STEP, contrast, mix};

#[test]
fn the_drop_lifts_the_ground_by_one_wash_in_every_scheme_and_sets_nothing_else() {
    for scheme in crate::theme::schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let (ground, lifted) = (ask_card::ground(theme), ask_card::drop_ground(theme));
        assert_eq!(ground, field_ground(theme), "{}: the card's ground is the field's, so one colour serves both", scheme.id);
        assert_eq!(lifted, mix(ground, theme.text, HOVER_STEP), "{}: the lift is the wash a hover has, 6 per cent of the text", scheme.id);
        let step = contrast(lifted, ground);
        assert!(step > 1.005 && step < 1.5, "{}: a step that is seen and is no flash: {step:.3} to 1", scheme.id);
        // Only the fill: no edge of another colour, no thicker line, which is what the accent outline was.
        let style = ask_card::dropping(StyleRefinement::default(), theme);
        assert!(style.background.is_some(), "{}: the ground is what is lifted", scheme.id);
        let edges = &style.border_widths;
        assert!(
            style.border_color.is_none() && edges.top.is_none() && edges.right.is_none() && edges.bottom.is_none() && edges.left.is_none(),
            "{}: the edge stays what it is",
            scheme.id
        );
    }
}

#[test]
fn the_chip_of_a_file_that_comes_rises_on_the_pop_spring_a_little_past_its_place_and_is_clear_before_it_gets_there() {
    // Nothing of it at the start: it is not seen and it stands the whole rise below its place.
    let (clear, below) = motion::chip_step(0.0);
    assert!(clear.abs() < 1e-3 && (below - motion::RISE).abs() < 1e-3, "at the start: {clear} clear, {below} below");
    // At the end it is whole and where it belongs.
    let (clear, below) = motion::chip_step(1.0);
    assert!((clear - 1.0).abs() < 1e-3 && below.abs() < 1e-3, "at the end: {clear} clear, {below} below");
    // Pop goes past its place by about a tenth of the way (11 per cent): the chip is above its place for a moment, by less than a point.
    let (mut highest, mut clearest) = (0.0f32, 0.0f32);
    for at in 0..=200 {
        let (clear, below) = motion::chip_step(at as f32 / 200.0);
        highest = highest.max(-below);
        clearest = clearest.max(clear);
        assert!((0.0..=1.0).contains(&clear), "how clear it is never leaves 0 to 1: {clear} at {at}");
    }
    assert!(highest > 0.3 && highest < motion::RISE * 0.2, "past its place by a little: {highest} points of the {}", motion::RISE);
    assert!((clearest - 1.0).abs() < 1e-3, "it is whole in the end: {clearest}");
    // It is clear before it has risen: how clear it is leads the rise, as a tray's does.
    let (clear, below) = motion::chip_step(0.15);
    assert!(clear > 0.5 && below > 0.0, "a seventh in it is mostly seen and not yet there: {clear} clear, {below} below");
}

#[test]
fn a_file_that_is_put_in_arrives_for_as_long_as_the_spring_runs_and_one_that_was_there_from_the_start_does_not() {
    let time = crate::design::springs::POP.ease_run();
    let start = Instant::now();
    let mut known = Vec::new();
    // The first frame only learns what there is: a draft that is restored with its files does not bring them in.
    assert_eq!(motion::arriving_files(&mut known, true, &["/a/one.txt"], start, time), [false]);
    assert_eq!(motion::arriving_files(&mut known, false, &["/a/one.txt"], start + time / 4, time), [false], "and it stays as it was");
    // A second file that is dropped later comes, and the first is not moved by it.
    let later = start + Duration::from_secs(5);
    assert_eq!(motion::arriving_files(&mut known, false, &["/a/one.txt", "/a/two.txt"], later, time), [false, true]);
    assert_eq!(motion::arriving_files(&mut known, false, &["/a/one.txt", "/a/two.txt"], later + time / 2, time), [false, true], "half way it is still coming");
    assert_eq!(motion::arriving_files(&mut known, false, &["/a/one.txt", "/a/two.txt"], later + time, time), [false, false], "and when the spring is done it has come");
    // The first one is taken away and put in again: it comes again, as a new one does.
    assert_eq!(motion::arriving_files(&mut known, false, &["/a/two.txt"], later + time * 2, time), [false]);
    assert_eq!(motion::arriving_files(&mut known, false, &["/a/two.txt", "/a/one.txt"], later + time * 3, time), [false, true]);
    // Nothing in the field, nothing known.
    assert!(motion::arriving_files(&mut known, false, &[], later + time * 4, time).is_empty());
    assert!(known.is_empty(), "a file that has gone is forgotten: {known:?}");
}
