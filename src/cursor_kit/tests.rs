//! The cursor kit without a window: the table of shapes, the corner of the soft block, what a form covers, and the keys of the config that name
//! them. The cursor as it is painted in a pane is `window_tests.rs`.

use super::*;
use crate::config::Config;
use std::time::Duration;

/// Every shape a program may ask for (`Hidden` is what it asks when it hides the cursor).
const ASKED: [CursorShape; 5] = [CursorShape::Block, CursorShape::Underline, CursorShape::Beam, CursorShape::HollowBlock, CursorShape::Hidden];

fn solid(form: Form) -> Option<Paint> {
    Some(Paint { form, hollow: false })
}

fn outlined(form: Form) -> Option<Paint> {
    Some(Paint { form, hollow: true })
}

/// What a shape that is set draws whatever the program asks, as (pane with the keyboard, pane without) for each of `ASKED`: the form, filled and
/// then as an outline, and nothing for a program that hides the cursor.
fn fixed(form: Form) -> [(Option<Paint>, Option<Paint>); 5] {
    [(solid(form), outlined(form)), (solid(form), outlined(form)), (solid(form), outlined(form)), (solid(form), outlined(form)), (None, None)]
}

#[test]
fn the_table_of_shapes_has_every_row() {
    // `auto` is the old rule, row by row: the program's own shape, and the block of a pane without the keyboard as an outline.
    let auto = [
        (solid(Form::Block), outlined(Form::Block)),
        (solid(Form::Underline), solid(Form::Underline)),
        (solid(Form::Bar), solid(Form::Bar)),
        (outlined(Form::Block), outlined(Form::Block)),
        (None, None),
    ];
    let table = [
        (CursorShapeSetting::Auto, auto),
        (CursorShapeSetting::Block, fixed(Form::Block)),
        (CursorShapeSetting::Rounded, fixed(Form::Rounded)),
        (CursorShapeSetting::Bar, fixed(Form::Bar)),
        (CursorShapeSetting::Underline, fixed(Form::Underline)),
    ];
    for (setting, rows) in table {
        for (asked, (with_keys, without)) in ASKED.into_iter().zip(rows) {
            assert_eq!(shape_to_paint(asked, setting, true), with_keys, "{setting:?}, the program asks {asked:?}, the pane has the keyboard");
            assert_eq!(shape_to_paint(asked, setting, false), without, "{setting:?}, the program asks {asked:?}, the pane has not the keyboard");
        }
    }
}

#[test]
fn auto_is_what_the_panes_always_drew() {
    // The code before the kit, as it was in `element.rs`: the shape the program asked for, the block of a pane that is not in front as an outline.
    let before = |asked: CursorShape, focused: bool| match if !focused && asked == CursorShape::Block { CursorShape::HollowBlock } else { asked } {
        CursorShape::Block => solid(Form::Block),
        CursorShape::HollowBlock => outlined(Form::Block),
        CursorShape::Underline => solid(Form::Underline),
        CursorShape::Beam => solid(Form::Bar),
        CursorShape::Hidden => None,
    };
    for asked in ASKED {
        for focused in [true, false] {
            assert_eq!(shape_to_paint(asked, CursorShapeSetting::default(), focused), before(asked, focused), "{asked:?}, focused {focused}");
        }
    }
    assert_eq!(CursorShapeSetting::default(), CursorShapeSetting::Auto);
}

#[test]
fn a_program_that_hides_the_cursor_is_believed_in_every_setting() {
    for setting in [CursorShapeSetting::Auto, CursorShapeSetting::Block, CursorShapeSetting::Rounded, CursorShapeSetting::Bar, CursorShapeSetting::Underline] {
        for focused in [true, false] {
            assert_eq!(shape_to_paint(CursorShape::Hidden, setting, focused), None, "{setting:?}, focused {focused}");
        }
    }
}

#[test]
fn only_a_filled_block_or_a_filled_rounded_one_takes_the_glyph_into_its_ink() {
    assert!(solid(Form::Block).unwrap().fills_cell());
    assert!(solid(Form::Rounded).unwrap().fills_cell());
    for paint in [outlined(Form::Block), outlined(Form::Rounded), solid(Form::Bar), outlined(Form::Bar), solid(Form::Underline), outlined(Form::Underline)] {
        assert!(!paint.unwrap().fills_cell(), "{paint:?}");
    }
}

#[test]
fn the_soft_corner_is_the_mean_of_terns_two_radii_and_never_more_than_half_the_cell() {
    // Tern: a corner 40% of the width across and 25% of the height down. For a cell of 8 by 17: 3.2 across, 4.25 down.
    let radius = soft_radius(8.0, 17.0);
    assert!((radius - 3.688).abs() < 0.001, "{radius}");
    assert!(radius > 3.2 && radius < 4.25, "between the two radii of Tern: {radius}");
    assert_eq!(soft_radius(4.0, 100.0), 2.0, "half the width at most");
    assert_eq!(soft_radius(0.0, 17.0), 0.0);
    assert!(soft_radius(10.0, 20.0) > radius, "a bigger cell has a bigger corner");
}

#[test]
fn a_form_covers_its_part_of_the_cell() {
    let cell = Bounds::new(point(px(10.0), px(20.0)), size(px(8.0), px(17.0)));
    assert_eq!(covers(Form::Block, cell), cell);
    assert_eq!(covers(Form::Rounded, cell), cell);
    assert_eq!(covers(Form::Bar, cell), Bounds::new(point(px(10.0), px(20.0)), size(px(2.0), px(17.0))));
    assert_eq!(covers(Form::Underline, cell), Bounds::new(point(px(10.0), px(35.0)), size(px(8.0), px(2.0))));
    // A wide character's cell is two wide: the bar stays at its left, the underline runs under both.
    let wide = Bounds::new(point(px(10.0), px(20.0)), size(px(16.0), px(17.0)));
    assert_eq!(covers(Form::Bar, wide).size.width, px(2.0));
    assert_eq!(covers(Form::Underline, wide).size.width, px(16.0));
}

fn shape_of(terminal: &str) -> CursorShapeSetting {
    Config::parse(&format!("[terminal]\n{terminal}")).unwrap().terminal.cursor_shape
}

#[test]
fn the_cursor_shape_is_auto_unless_the_file_names_one() {
    assert_eq!(Config::default().terminal.cursor_shape, CursorShapeSetting::Auto);
    assert_eq!(Config::parse("").unwrap().terminal.cursor_shape, CursorShapeSetting::Auto);
    for shape in [CursorShapeSetting::Auto, CursorShapeSetting::Block, CursorShapeSetting::Rounded, CursorShapeSetting::Bar, CursorShapeSetting::Underline] {
        assert_eq!(CursorShapeSetting::from_word(shape.word()), Some(shape), "{shape:?} is said as its word");
        assert_eq!(shape_of(&format!("cursor_shape = \"{}\"", shape.word())), shape);
    }
    assert_eq!(shape_of("cursor_shape = \" Bar \""), CursorShapeSetting::Bar, "in any case, with spaces round it");
}

#[test]
fn a_cursor_shape_that_is_no_shape_is_auto_and_does_not_stop_the_file() {
    for odd in ["\"beam\"", "\"\"", "3", "true", "[\"bar\"]", "{ shape = \"bar\" }"] {
        let config = Config::parse(&format!("[terminal]\ncursor_shape = {odd}\nscrollback = 4321")).unwrap();
        assert_eq!(config.terminal.cursor_shape, CursorShapeSetting::Auto, "cursor_shape = {odd}");
        assert_eq!(config.terminal.scrollback, 4321, "the key after it is read: cursor_shape = {odd}");
    }
}

#[test]
fn the_reference_and_the_template_name_the_shape() {
    let reference = include_str!("../../docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `[terminal]` |")).expect("the [terminal] row of docs/REFERENCE.md");
    assert!(row.contains("`cursor_shape`"), "{row}");
    assert!(crate::config::TEMPLATE.contains("# cursor_shape = \"auto\""));
}

#[test]
fn the_keys_of_the_kit_are_what_the_config_says() {
    assert_eq!(Keys::of(&Config::default().terminal), Keys::default());
    let config = Config::parse("[terminal]\ncursor_shape = \"rounded\"\ncursor_blink = \"auto\"").unwrap();
    assert_eq!(Keys::of(&config.terminal), Keys { shape: CursorShapeSetting::Rounded, blink: CursorBlink::Auto });
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

#[test]
fn the_period_is_tern_s_and_half_of_it_is_each_way() {
    assert_eq!(PERIOD, ms(1060), "the caret of Tern's editor blinks in 1.06 s");
    assert_eq!(HALF * 2, PERIOD, "dark for half and lit for half");
}

#[test]
fn only_a_setting_that_says_so_or_a_program_that_asks_makes_the_cursor_blink() {
    for asked in [true, false] {
        assert!(!blinks(CursorBlink::Off, asked), "off never blinks, whatever the program asks: asked {asked}");
        assert!(blinks(CursorBlink::On, asked), "on always blinks, whatever the program asks: asked {asked}");
    }
    assert!(blinks(CursorBlink::Auto, true), "auto blinks when the program asks for a blinking cursor");
    assert!(!blinks(CursorBlink::Auto, false), "and does not when it asks for a steady one");
    assert_eq!(CursorBlink::default(), CursorBlink::Off, "the panes have never blinked by themselves");
}

#[test]
fn the_cursor_is_lit_for_a_whole_period_after_it_was_made_solid_and_then_goes_dark_and_lit_by_halves() {
    // (time since the cursor was made solid in ms, lit?): the edges are at 1060, 1590, 2120, 2650 ...
    let table = [
        (0, true),
        (1, true),
        (530, true),
        (1059, true),
        (1060, false),
        (1061, false),
        (1589, false),
        (1590, true),
        (2119, true),
        (2120, false),
        (2649, false),
        (2650, true),
        (60_000, (60_000 - 1060) / 530 % 2 == 1),
    ];
    for (at, lit) in table {
        assert_eq!(is_lit(ms(at)), lit, "{at} ms after the cursor was made solid");
    }
}

#[test]
fn the_next_edge_is_how_long_it_is_to_the_next_change_and_is_never_nothing() {
    // (time since, time to the next change) in ms.
    let table = [(0, 1060), (1, 1059), (1000, 60), (1059, 1), (1060, 530), (1100, 490), (1589, 1), (1590, 530), (2119, 1), (2120, 530), (2650, 530)];
    for (since, wait) in table {
        assert_eq!(next_edge(ms(since)), ms(wait), "{since} ms after the cursor was made solid");
    }
    // Over a minute at every millisecond: the wait is more than nothing and no more than a period, and the cursor changes exactly when it says
    // it will, never before and never later.
    for since in 0..65_000 {
        let at = ms(since);
        let wait = next_edge(at);
        assert!(wait > Duration::ZERO && wait <= PERIOD, "{since} ms: {wait:?}");
        assert_eq!(is_lit(at + wait - Duration::from_nanos(1)), is_lit(at), "{since} ms: it is as it was a hair before the edge");
        assert_ne!(is_lit(at + wait), is_lit(at), "{since} ms: and it has changed at the edge");
    }
}

#[test]
fn a_cursor_that_does_not_blink_is_whole_and_asks_for_nothing_at_any_time() {
    for since in [0, 1059, 1060, 1590, 5_000, 86_400_000] {
        assert_eq!(beat(false, ms(since)), Beat { alpha: 1.0, next: Next::Nothing }, "{since} ms");
    }
}

#[test]
fn a_blink_draws_all_of_the_cursor_or_none_and_asks_for_a_frame_at_its_next_change_only() {
    assert_eq!(beat(true, ms(0)), Beat { alpha: 1.0, next: Next::After(ms(1060)) });
    assert_eq!(beat(true, ms(1060)), Beat { alpha: 0.0, next: Next::After(ms(530)) });
    assert_eq!(beat(true, ms(1100)), Beat { alpha: 0.0, next: Next::After(ms(490)) });
    assert_eq!(beat(true, ms(1590)), Beat { alpha: 1.0, next: Next::After(ms(530)) });
    // A frame that comes between two edges is the beat of its half: the same picture and the same edge to wait for, so it sets no task again.
    for since in 1060..1590 {
        assert_eq!(beat(true, ms(since)).alpha, 0.0, "{since} ms");
        assert_eq!(ms(since) + next_edge(ms(since)), ms(1590), "{since} ms: the edge is at the same time from anywhere in the half");
    }
}

fn blink_of(terminal: &str) -> CursorBlink {
    Config::parse(&format!("[terminal]\n{terminal}")).unwrap().terminal.cursor_blink
}

#[test]
fn the_cursor_does_not_blink_unless_the_file_says_so() {
    assert_eq!(Config::default().terminal.cursor_blink, CursorBlink::Off);
    assert_eq!(Config::parse("").unwrap().terminal.cursor_blink, CursorBlink::Off);
    for setting in [CursorBlink::Off, CursorBlink::On, CursorBlink::Auto] {
        assert_eq!(CursorBlink::from_word(setting.word()), Some(setting), "{setting:?} is said as its word");
        assert_eq!(blink_of(&format!("cursor_blink = \"{}\"", setting.word())), setting);
    }
    assert_eq!(blink_of("cursor_blink = \" Auto \""), CursorBlink::Auto, "in any case, with spaces round it");
    assert_eq!(blink_of("cursor_blink = true"), CursorBlink::On, "true is on, as a person may write it");
    assert_eq!(blink_of("cursor_blink = false"), CursorBlink::Off);
}

#[test]
fn a_blink_that_is_no_setting_is_off_and_does_not_stop_the_file() {
    for odd in ["\"sometimes\"", "\"\"", "3", "[\"on\"]", "{ on = true }"] {
        let config = Config::parse(&format!("[terminal]\ncursor_blink = {odd}\nscrollback = 4321")).unwrap();
        assert_eq!(config.terminal.cursor_blink, CursorBlink::Off, "cursor_blink = {odd}");
        assert_eq!(config.terminal.scrollback, 4321, "the key after it is read: cursor_blink = {odd}");
    }
}

#[test]
fn the_reference_and_the_template_name_the_blink() {
    let reference = include_str!("../../docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `[terminal]` |")).expect("the [terminal] row of docs/REFERENCE.md");
    assert!(row.contains("`cursor_blink`"), "{row}");
    assert!(crate::config::TEMPLATE.contains("# cursor_blink = \"off\""));
}
