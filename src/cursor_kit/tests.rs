//! The cursor kit without a window: the table of shapes, the corner of the soft block, what a form covers, and the keys of the config that name
//! them. The cursor as it is painted in a pane is `window_tests.rs`.

use super::*;
use crate::config::Config;
use std::time::Duration;
use crate::testkit::small::ms;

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
fn the_soft_corner_is_the_mean_of_terns_two_radii_and_never_more_than_a_fifth_of_the_cell() {
    // Tern: a corner 40% of the width across and 25% of the height down. For a cell of 8 by 17: 3.2 across, 4.25 down, a mean of 3.688, which
    // is nearly half the cell's width and was a capsule (b331): the corner is held to a fifth of the width, 1.6 points on that cell.
    let radius = soft_radius(8.0, 17.0);
    assert!((radius - 1.6).abs() < 0.001, "{radius}");
    assert_eq!(soft_radius(4.0, 100.0), 0.8, "a fifth of the width at most, however tall the cell is");
    assert_eq!(soft_radius(0.0, 17.0), 0.0);
    assert!(soft_radius(10.0, 20.0) > radius, "a bigger cell has a bigger corner");
    // A cell that is wide for its height keeps Tern's mean while that is under a fifth of the width.
    let wide = soft_radius(20.0, 4.0);
    assert!((wide - (0.4f32 * 20.0 * 0.25 * 4.0).sqrt()).abs() < 0.001 && wide < 20.0 * CORNER_MOST, "{wide}");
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
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `[terminal]` |")).expect("the [terminal] row of docs/REFERENCE.md");
    assert!(row.contains("`cursor_shape`"), "{row}");
    assert!(crate::config::TEMPLATE.contains("# cursor_shape = \"auto\""));
}

#[test]
fn the_keys_of_the_kit_are_what_the_config_says() {
    assert_eq!(Keys::of(&Config::default().terminal), Keys::default());
    let config = Config::parse("[terminal]\ncursor_shape = \"rounded\"\ncursor_blink = \"auto\"\ncursor_fade = false").unwrap();
    // Mended to the new fact (`build116`, t5): the keys carry the half of the blink too, which is the usual 530 ms when the file says no speed.
    // Mended again (`build186`, l3): and whether the cursor leaves a trail, which is off when the file says nothing; one that says `cursor_trail = true` is on.
    // Mended a third time (b2511): and whether it has a glow, which is off when the file says nothing; one that says `cursor_glow = true` is on.
    // Mended a fourth time: and whether it glides from cell to cell, which is off when the file says nothing; one that says `cursor_glide = true` is on.
    assert_eq!(
        Keys::of(&config.terminal),
        Keys { shape: CursorShapeSetting::Rounded, blink: CursorBlink::Auto, fade: false, half: HALF, trail: false, style: crate::config::TrailStyle::Cells, glow: false, glide: false }
    );
    let trailing = Config::parse("[terminal]\ncursor_trail = true").unwrap();
    assert!(Keys::of(&trailing.terminal).trail && !Keys::default().trail);
    let glowing = Config::parse("[terminal]\ncursor_glow = true").unwrap();
    assert!(Keys::of(&glowing.terminal).glow && !Keys::default().glow);
    let gliding = Config::parse("[terminal]\ncursor_glide = true").unwrap();
    assert!(Keys::of(&gliding.terminal).glide && !Keys::default().glide);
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
        for fade in [false, true] {
            assert_eq!(beat(false, fade, ms(since)), Beat { alpha: 1.0, next: Next::Nothing }, "{since} ms, fade {fade}");
        }
    }
}

#[test]
fn a_blink_draws_all_of_the_cursor_or_none_and_asks_for_a_frame_at_its_next_change_only() {
    assert_eq!(beat(true, false, ms(0)), Beat { alpha: 1.0, next: Next::After(ms(1060)) });
    assert_eq!(beat(true, false, ms(1060)), Beat { alpha: 0.0, next: Next::After(ms(530)) });
    assert_eq!(beat(true, false, ms(1100)), Beat { alpha: 0.0, next: Next::After(ms(490)) });
    assert_eq!(beat(true, false, ms(1590)), Beat { alpha: 1.0, next: Next::After(ms(530)) });
    // A frame that comes between two edges is the beat of its half: the same picture and the same edge to wait for, so it sets no task again.
    for since in 1060..1590 {
        assert_eq!(beat(true, false, ms(since)).alpha, 0.0, "{since} ms");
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
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `[terminal]` |")).expect("the [terminal] row of docs/REFERENCE.md");
    assert!(row.contains("`cursor_blink`"), "{row}");
    assert!(crate::config::TEMPLATE.contains("# cursor_blink = \"off\""));
}

fn fade_of(terminal: &str) -> bool {
    Config::parse(&format!("[terminal]\n{terminal}")).unwrap().terminal.cursor_fade
}

#[test]
fn the_cursor_fades_unless_the_file_says_it_does_not() {
    assert!(Config::default().terminal.cursor_fade);
    assert!(Config::parse("").unwrap().terminal.cursor_fade);
    assert!(fade_of("cursor_fade = true"));
    assert!(!fade_of("cursor_fade = false"));
    assert!(Keys::default().fade, "a pane that is given nothing fades, once a blink is asked for");
    assert!(!Keys::of(&Config::parse("[terminal]\ncursor_fade = false").unwrap().terminal).fade);
}

#[test]
fn the_reference_and_the_template_name_the_fade() {
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `[terminal]` |")).expect("the [terminal] row of docs/REFERENCE.md");
    assert!(row.contains("`cursor_fade`"), "{row}");
    assert!(crate::config::TEMPLATE.contains("# cursor_fade = true"));
}

#[test]
fn the_two_eases_are_terns_times_on_the_windows_own_numbers() {
    assert_eq!(FADE_IN.time, ms(100));
    assert_eq!(FADE_OUT.time, ms(250));
    assert_eq!(FADE_IN, motion::Move::COME, "the way back is the window's own ease for what arrives");
    assert_eq!((FADE_IN.curve, FADE_OUT.curve), (Curve::OUT_CUBIC, Curve::OUT_CUBIC), "no curve of the kit's own");
    assert!(FADE_OUT.time < HALF, "an ease is over before the next edge, or the cursor would never rest");
    assert!(FRAME >= ms(16) && FRAME < ms(17), "one frame of a 60 Hz screen");
}

#[derive(Clone, Copy, Debug)]
enum Is {
    One,
    Zero,
    Between,
}

#[test]
fn a_fading_cursor_is_solid_eases_out_over_250_ms_is_dark_eases_in_over_100_ms_and_is_lit() {
    use Is::*;
    // (milliseconds since the cursor was made solid, what is drawn). The edges are at 1060, 1590, 2120, 2650 ...
    let table = [
        (0, One),
        (500, One),
        (1059, One),
        (1060, One),
        (1061, Between),
        (1085, Between),
        (1185, Between),
        (1309, Between),
        (1310, Zero),
        (1311, Zero),
        (1589, Zero),
        (1590, Zero),
        (1591, Between),
        (1640, Between),
        (1689, Between),
        (1690, One),
        (1691, One),
        (2119, One),
        (2120, One),
        (2121, Between),
        (2370, Zero),
        (2649, Zero),
        (2650, Zero),
        (2700, Between),
        (2750, One),
        (59_660, Zero),
    ];
    for (since, is) in table {
        let alpha = alpha_at(ms(since));
        let right = match is {
            Is::One => alpha == 1.0,
            Is::Zero => alpha == 0.0,
            Is::Between => alpha > 0.0 && alpha < 1.0,
        };
        assert!(right, "{since} ms: {alpha} is not {is:?}");
    }
}

#[test]
fn an_ease_is_the_windows_curve_and_it_goes_quickly_and_settles() {
    let out_half = alpha_at(PERIOD + FADE_OUT.time / 2);
    assert!((out_half - (1.0 - FADE_OUT.curve.at(0.5))).abs() < 1e-6, "the ease out is the curve: {out_half}");
    assert!(out_half < 0.5, "it leaves quickly: {out_half}");
    let in_half = alpha_at(PERIOD + HALF + FADE_IN.time / 2);
    assert!((in_half - FADE_IN.curve.at(0.5)).abs() < 1e-6, "the ease in is the curve: {in_half}");
    assert!(in_half > 0.5, "it comes back quickly: {in_half}");
}

#[test]
fn the_alpha_never_leaves_0_to_1_and_only_falls_in_an_ease_out_and_only_rises_in_an_ease_in() {
    let mut last = alpha_at(Duration::ZERO);
    for since in 1..=20_000u64 {
        let alpha = alpha_at(ms(since));
        assert!((0.0..=1.0).contains(&alpha), "{since} ms: {alpha}");
        match last_edge(ms(since)) {
            Some((_, true)) => assert!(alpha >= last - 1e-4, "{since} ms: it rises after an edge that brings the cursor back: {last} then {alpha}"),
            Some((_, false)) => assert!(alpha <= last + 1e-4, "{since} ms: it falls after an edge that takes the cursor: {last} then {alpha}"),
            None => assert_eq!(alpha, 1.0),
        }
        last = alpha;
    }
}

#[test]
fn the_next_frame_of_a_fading_cursor_is_a_frame_away_in_an_ease_and_the_edge_away_between_two() {
    let table = [
        (0, 1076),
        (1, 1075),
        (1059, 17),
        (1060, 16),
        (1070, 6),
        (1075, 1),
        (1076, 16),
        (1077, 15),
        (1300, 10),
        (1305, 5),
        (1309, 1),
        (1310, 296),
        (1400, 206),
        (1589, 17),
        (1590, 16),
        (1680, 6),
        (1686, 4),
        (1690, 446),
        (2000, 136),
        (2119, 17),
        (2120, 16),
    ];
    for (since, wait) in table {
        assert_eq!(next_frame(ms(since)), ms(wait), "{since} ms");
    }
}

/// The times, counted from the moment that the cursor was made solid, of the frames that a blink asks for one after the other, up to `until`: each
/// is asked for by the one before it, as the pane's own task does.
pub(super) fn frames_asked(next: impl Fn(Duration) -> Duration, until: Duration) -> Vec<Duration> {
    let mut at = Duration::ZERO;
    let mut times = Vec::new();
    loop {
        at += next(at);
        if at > until {
            return times;
        }
        times.push(at);
    }
}

#[test]
fn a_fading_blink_asks_for_frames_only_in_its_two_eases_and_the_last_of_each_is_whole() {
    let times = frames_asked(next_frame, ms(30_000));
    for at in &times {
        let (into, back) = last_edge(*at).unwrap_or_else(|| panic!("{at:?}: a frame in the solid period, which asks for none"));
        let ease = if back { FADE_IN.time } else { FADE_OUT.time };
        assert!(into >= ms(1) && into <= ease, "{at:?}: a frame {into:?} after an edge, when the ease takes {ease:?}");
        if into == ease {
            assert_eq!(alpha_at(*at), if back { 1.0 } else { 0.0 }, "{at:?}: the last frame of an ease is whole");
        }
    }
    let cycle = |from: u64| times.iter().filter(|at| **at >= ms(from) && **at < ms(from + 1060)).count();
    for from in [1060 + 1060, 1060 + 2 * 1060, 1060 + 20 * 1060] {
        // Sixteen in the ease out (one each 16 ms from the first, and the last at 250 ms) and seven in the ease in (six, and the last at 100 ms).
        assert_eq!(cycle(from), 23, "frames asked in a whole blink from {from} ms");
    }
}

#[test]
fn a_frame_drawn_for_another_reason_asks_for_the_same_next_frame_so_it_moves_no_timer() {
    // Between one frame that the blink asked for and the next, a frame may be drawn at any time (output, a mouse, an animation elsewhere): the
    // frame that it asks for after itself is the same one, for the fade and for the switch.
    for next in [next_frame as fn(Duration) -> Duration, next_edge] {
        let times = frames_asked(next, ms(4_000));
        let mut from = Duration::ZERO;
        for to in times {
            for since in (from.as_millis() as u64..to.as_millis() as u64).filter(|since| ms(*since) < to) {
                assert_eq!(ms(since) + next(ms(since)), to, "a frame at {since} ms asks for the one at {to:?}");
            }
            from = to;
        }
    }
}

#[test]
fn a_blink_that_switches_asks_for_two_frames_in_a_whole_blink() {
    let times = frames_asked(next_edge, ms(30_000));
    let cycle = |from: u64| times.iter().filter(|at| **at >= ms(from) && **at < ms(from + 1060)).count();
    for from in [1060 + 1060, 1060 + 2 * 1060, 1060 + 20 * 1060] {
        assert_eq!(cycle(from), 2, "frames asked in a whole blink from {from} ms");
    }
}

#[test]
fn a_fading_blink_draws_some_of_the_cursor_and_asks_for_the_next_frame_of_the_ease() {
    assert_eq!(beat(true, true, ms(0)), Beat { alpha: 1.0, next: Next::After(ms(1076)) });
    let part = beat(true, true, ms(1060 + 100));
    assert!(part.alpha > 0.0 && part.alpha < 1.0, "{part:?}");
    assert_eq!(part.next, Next::After(ms(12)), "the next step of the ease, 112 ms after its edge, is 12 ms away from 100");
    assert_eq!(beat(true, true, ms(1060 + 300)), Beat { alpha: 0.0, next: Next::After(ms(246)) });
    assert_eq!(beat(true, true, ms(1590 + 200)), Beat { alpha: 1.0, next: Next::After(ms(346)) });
}

#[test]
fn with_the_fade_off_a_blink_is_what_it_was_and_with_the_blink_off_the_fade_does_nothing() {
    for since in (0..5_000).step_by(7) {
        assert_eq!(beat(true, false, ms(since)).alpha, if is_lit(ms(since)) { 1.0 } else { 0.0 }, "{since} ms: it switches");
        assert_eq!(beat(true, false, ms(since)).next, Next::After(next_edge(ms(since))), "{since} ms: and asks at the edge");
        assert_eq!(beat(false, true, ms(since)), beat(false, false, ms(since)), "{since} ms: no blink, no fade");
    }
}
