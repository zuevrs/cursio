//! The cursor kit without a window: the table of shapes, the corner of the soft block, what a form covers, and the keys of the config that name
//! them. The cursor as it is painted in a pane is `window_tests.rs`.

use super::*;
use crate::config::Config;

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
    let config = Config::parse("[terminal]\ncursor_shape = \"rounded\"").unwrap();
    assert_eq!(Keys::of(&config.terminal).shape, CursorShapeSetting::Rounded);
}
