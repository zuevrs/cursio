//! What is turned away before the renderer sees a picture, and what comes of the renderer's own panics and slowness: a picture that makes it panic, or work for hours, is not drawn, and the window goes on.
//! The pictures here are written out as they were found, by drawing the kinds of picture that nobody draws; the renderer is the one of the lock, and a test that says it still panics on one is the canary
//! of its guard (when a new renderer does not, the guard stays and the test is mended to say so).

use super::super::{normalise_svg, safe_svg};
use super::*;
use crate::testkit::slack_for;

/// A picture of one path.
fn of_path(path: &str) -> String {
    of_parts(&format!(r#"<path d="{path}"/>"#))
}

/// A picture of these parts.
fn of_parts(parts: &str) -> String {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="78">{parts}</svg>"#)
}

/// A picture of a circle that a filter is set on, with the filter as it is written.
fn of_filter(filter: &str) -> String {
    of_parts(&format!(r##"<defs>{filter}</defs><circle cx="50" cy="50" r="40" filter="url(#h)"/>"##))
}

fn turned_away(svg: &str) -> bool {
    normalise_svg(svg) == Err(tr!("It has a number that is too large to draw").to_string())
}

#[test]
fn a_path_with_a_number_of_ten_million_or_more_is_not_drawn() {
    for (what, path) in [
        ("an arc to a far point", "M27,25 A68,2 111 1 0 118 3.4e38"),
        ("an exponent with a plus sign and a capital", "M0 0 L1E+9 5"),
        ("the first number that is too large", "M0 0 L10000000 5"),
        ("a long run of digits", "M0 0 L12345678 5"),
        ("a number below one with a large exponent", "M0 0 L.5e8 5"),
        ("a small number with a larger exponent", "M0 0 L0.00001e12 5"),
        ("a negative number", "M0 0 l-1e7 5"),
        ("an exponent that is not a number of this size", "M0 0 L1e1000000000000000000000000 5"),
        ("a relative arc", "m1 1 a1 1 0 0 1 1e30 1"),
        ("a number that follows another with no blank between", "M0 0L10-5e20"),
    ] {
        assert!(turned_away(&of_path(path)), "{what}");
    }
}

#[test]
fn the_path_is_found_however_the_attribute_is_written() {
    for tag in [
        r#"<path d="M0 0 L1e9 1"/>"#,
        r#"<path d = "M0 0 L1e9 1"/>"#,
        r#"<path fill="red"   d='M0 0 L1e9 1'/>"#,
        "<path\nd=\"M0 0 L1e9 1\"\n/>",
        r#"<g><path stroke="red" d="M0 0 L1e9 1"></path></g>"#,
    ] {
        assert!(turned_away(&of_parts(tag)), "{tag}");
    }
}

#[test]
fn a_number_of_ten_million_or_more_in_a_part_that_is_not_a_path_is_not_drawn_either() {
    for (what, parts) in [
        ("an image of a height that nobody draws", r#"<image width="37" height="1e20" href="data:image/png;base64,AAAA"/>"#),
        ("a font size", r#"<text font-size="2147483648">a</text>"#),
        ("a width of a stroke in a style", r#"<rect width="9" height="9" style="stroke-width:2147483647"/>"#),
        ("a width of a stroke in a sheet", "<style>rect{stroke-width:2147483647}</style><rect width=\"9\" height=\"9\"/>"),
        ("a scale", r#"<g transform="scale(1e30)"><rect width="9" height="9"/></g>"#),
        ("the height of a marker", r#"<marker id="d" markerHeight="3.4e38" viewBox="0 0 9 9"/>"#),
        ("the offset of a shadow", r#"<filter id="h"><feDropShadow dx="1e30"/></filter>"#),
        ("a space between words", r#"<text word-spacing="-2147483649">a</text>"#),
        ("a number after a property", r#"<rect width="9" height="9" style="fill:red;stroke-width:1e9"/>"#),
        ("a list of points", r#"<polygon points="0,0 1e9,1e9 5,5"/>"#),
    ] {
        assert!(turned_away(&of_parts(parts)), "{what}");
    }
}

#[test]
fn what_pictures_are_drawn_with_is_not_turned_away() {
    for path in [
        "M27,25 C70 118 73 40 9 24",
        "M0 0 L9999999 5",
        "M0 0 l-5.5e6 2",
        "M10 10 A5 5 0 1 0 10.5 10",
        "M0 0 L1e-30 2.5e-9",
        "M0 0 L0 0 l0.0000000000000001 0e30",
        "M1e3,2E2 L1.5e+3 .5e1",
        "M0 0L10-5.5.5",
        "M0 0 L1e 5 3em 2",
    ] {
        assert!(normalise_svg(&of_path(path)).is_ok(), "{path}");
    }
    // A number that is a part of a name, a colour or a word is not a number.
    for (what, parts) in [
        ("names that have digits", r##"<g id="a1000000000" class="c2000000000"><rect width="9" height="9" fill="url(#grad-1700000000)" clip-path="url(#clip1700000000)"/></g>"##),
        ("a colour", r##"<rect width="9" height="9" fill="#1e90ff"/>"##),
        ("a link to a part", r##"<use xlink:href="#node1000000000"/>"##),
        ("a family of fonts", r#"<text font-family="Font 2000000000, sans-serif">a</text>"#),
        ("a picture that is held inside", r#"<image width="4" height="4" href="data:image/png;base64,iVBORw0KGgo1e9AAAA5e12"/>"#),
        ("words", "<title>8100000000</title><text>population 8100000000</text>"),
        ("sizes that pictures have", r#"<rect width="9" height="9" stroke-width="2" style="stroke-width:3;opacity:.5"/><style>rect{fill:red;stroke-width:2}</style>"#),
        ("a name in a style", r##"<rect width="9" height="9" style="filter:url(#f-1000000000);fill:url(#g1000000000)"/>"##),
        ("a tag in the value of an attribute", r#"<rect width="9" height="9" data-x="<filter width='9'>"/>"#),
    ] {
        assert!(normalise_svg(&of_parts(parts)).is_ok(), "{what}");
    }
}

#[test]
fn a_filter_with_a_region_many_times_the_shape_it_filters_is_not_drawn() {
    for (what, filter) in [
        ("a region of a hundred thousand times", r#"<filter id="h" width="1e5"><feFlood flood-color="red"/></filter>"#),
        ("a region of a million", r#"<filter id="h" width="1000000"><feConvolveMatrix/></filter>"#),
        ("a place that is far", r#"<filter id="h" x="-1e9" y="0" width="1" height="1"><feOffset/></filter>"#),
        ("a percent that is large", r#"<filter id="h" width="1e6%" height="100%"><feOffset/></filter>"#),
        ("points of a picture that are many", r#"<filter id="h" filterUnits="userSpaceOnUse" x="0" y="0" width="100000" height="100"><feOffset/></filter>"#),
        ("a unit that no region is set in", r#"<filter id="h" height="3mm"><feOffset/></filter>"#),
        ("a number that is not finite", r#"<filter id="h" width="inf"><feOffset/></filter>"#),
        ("not a number", r#"<filter id="h" width="NaN"><feOffset/></filter>"#),
        ("a region of five times the shape", r#"<filter id="h" height="5"><feOffset/></filter>"#),
        ("a tag that has a bracket in a quote", r#"<filter id="a>b" width="50"><feOffset/></filter>"#),
    ] {
        assert!(turned_away(&of_filter(filter)), "{what}");
    }
}

#[test]
fn a_noise_of_hundreds_of_octaves_is_not_drawn() {
    assert!(turned_away(&of_filter(r#"<filter id="h"><feTurbulence baseFrequency="0.05" numOctaves="100000"/></filter>"#)));
    assert!(turned_away(&of_filter(r#"<filter id="h"><feTurbulence baseFrequency="0.05" numOctaves="33"/></filter>"#)));
}

#[test]
fn the_filters_that_pictures_are_drawn_with_are_not_turned_away() {
    for (what, filter) in [
        ("a shadow", r#"<filter id="h" x="-20%" y="-20%" width="140%" height="140%"><feDropShadow dx="2" dy="2" stdDeviation="3"/></filter>"#),
        ("a blur", r#"<filter id="h"><feGaussianBlur stdDeviation="4"/></filter>"#),
        ("a region in points", r#"<filter id="h" filterUnits="userSpaceOnUse" x="0" y="0" width="800" height="600"><feOffset dx="1"/></filter>"#),
        ("a region that is the shape", r#"<filter id="h" x="0" y="0" width="1" height="1"><feOffset dx="1"/></filter>"#),
        ("a glow", r#"<filter id="h" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="6"/></filter>"#),
        ("a noise of a few octaves", r#"<filter id="h"><feTurbulence baseFrequency="0.05" numOctaves="4"/></filter>"#),
        ("a region in px", r#"<filter id="h" filterUnits="userSpaceOnUse" width="300px" height="300px"><feOffset/></filter>"#),
    ] {
        assert!(normalise_svg(&of_filter(filter)).is_ok(), "{what}");
    }
}

#[test]
fn a_picture_that_is_stretched_a_hundred_thousand_times_is_not_drawn() {
    // The first is a picture that the renderer was found to work on for sixteen seconds: a letter that is stroked at that size is thousands of arcs of a radius of millions.
    for (what, svg) in [
        (
            "a text that is stretched by two transforms",
            r#"<svg viewBox="184 96 63.8 53"><text transform="matrix(216 62 1e4 225 148 123456) scale(117 5e5) "><tspan stroke="currentColor">ab</tspan></text></svg>"#.to_string(),
        ),
        ("two groups, one in the other", of_parts(r#"<g transform="scale(1000)"><g transform="scale(1000)"><rect width="1" height="1"/></g></g>"#)),
        ("a list of functions", of_parts(r#"<rect width="1" height="1" transform="scale(1000) scale(1000)"/>"#)),
        ("one axis", of_parts(r#"<rect width="1" height="1" transform="matrix(1e6 0 0 1 0 0)"/>"#)),
        ("a style on the element", of_parts(r#"<rect width="1" height="1" style="fill:red;transform:scale(1e6)"/>"#)),
        ("a style sheet", of_parts(r#"<style>rect{transform:matrix(1e6,0,0,1e6,0,0)}</style><rect width="1" height="1"/>"#)),
        ("the transform of a pattern", of_parts(r#"<defs><pattern id="p" width="4" height="4" patternTransform="scale(1e5 1e5) scale(2)"><rect width="1" height="1"/></pattern></defs>"#)),
        ("a skew to a right angle", of_parts(r#"<rect width="1" height="1" transform="skewX(90)"/>"#)),
        ("a transform that is not closed", of_parts(r#"<rect width="1" height="1" transform="scale(1e9"/>"#)),
    ] {
        assert!(turned_away(&svg), "{what}");
    }
}

#[test]
fn the_transforms_that_pictures_are_drawn_with_are_not_turned_away() {
    for (what, svg) in [
        ("a move, a turn and a scale", of_parts(r#"<rect width="1" height="1" transform="translate(100 50) rotate(30) scale(2)"/>"#)),
        ("three groups of ten", of_parts(r#"<g transform="scale(10)"><g transform="scale(10)"><g transform="scale(10)"><rect width="1" height="1"/></g></g></g>"#)),
        ("a move that is far", of_parts(r#"<rect width="1" height="1" transform="matrix(1 0 0 1 5000 4000)"/>"#)),
        ("the most", of_parts(r#"<rect width="1" height="1" transform="scale(100000)"/>"#)),
        ("a scale that is taken back", of_parts(r#"<rect width="1" height="1" transform="scale(1e5) scale(1e-5)"/>"#)),
        ("a skew that is not a right angle", of_parts(r#"<rect width="1" height="1" transform="skewX(89.99)"/>"#)),
        ("a style sheet that turns", of_parts(r#"<style>rect{transform:rotate(10deg)}</style><rect width="1" height="1"/>"#)),
        ("two groups side by side", of_parts(r#"<g transform="scale(1000)"><rect width="1" height="1"/></g><g transform="scale(1000)"><rect width="1" height="1"/></g>"#)),
        ("an empty group and then a group", of_parts(r#"<g transform="scale(1000)"/><g transform="scale(1000)"><rect width="1" height="1"/></g>"#)),
    ] {
        assert!(normalise_svg(&svg).is_ok(), "{what}");
    }
}

#[test]
fn letters_and_strokes_of_hundreds_of_thousands_of_points_are_not_drawn() {
    // The first is a picture that the renderer was found not to end on in a minute: a letter of nine million points, stroked.
    for (what, svg) in [
        ("a stroked text", of_parts(r#"<text x="17" y="16" style="stroke:currentColor;stroke-width:9e6;font-size:9e6">Wörld</text>"#)),
        ("a stroke", of_parts(r#"<text stroke="black" stroke-width="9e5">a</text>"#)),
        ("letters", of_parts(r#"<text font-size="2e5">a</text>"#)),
        ("a size that a group holds for its text", of_parts(r#"<g font-size="1e6"><text>a</text></g>"#)),
        ("a size that a transform makes large", of_parts(r#"<g font-size="1000"><text transform="scale(1000)">a</text></g>"#)),
        ("a size in a style sheet", of_parts(r#"<style>text{font-size:9e6}</style><text>a</text>"#)),
        ("a size in inches", of_parts(r#"<text font-size="2000in">a</text>"#)),
    ] {
        assert!(turned_away(&svg), "{what}");
    }
}

#[test]
fn the_sizes_that_pictures_are_drawn_with_are_not_turned_away() {
    for (what, svg) in [
        ("plain sizes", of_parts(r#"<text font-size="14" stroke="black" stroke-width="2">a</text>"#)),
        ("sizes with units", of_parts(r#"<text font-size="1.2em" stroke-width="2px">a</text>"#)),
        ("sizes in a style", of_parts(r#"<text style="font-size:16px;stroke-width:0.5">a</text>"#)),
        ("a size in a sheet", of_parts(r#"<style>text{font-size:200%}</style><text>a</text>"#)),
        ("a size that is a word", of_parts(r#"<text font-size="large">a</text>"#)),
        ("a poster", of_parts(r#"<text font-size="1000" stroke-width="100">a</text>"#)),
        ("a size and a scale that are not large", of_parts(r#"<g font-size="20"><text transform="scale(50)">a</text></g>"#)),
    ] {
        assert!(normalise_svg(&svg).is_ok(), "{what}");
    }
}

#[test]
fn a_transform_stretches_as_much_as_the_largest_number_that_scales_in_it() {
    assert_eq!(stretch_of("matrix(2 0 0 3 5 5) scale(4)"), 12.0);
    assert_eq!(stretch_of("scale(2)"), 2.0);
    assert_eq!(stretch_of("scale(2 -5)"), 5.0);
    assert_eq!(stretch_of("translate(1e9 1e9) rotate(90 5 5)"), 1.0);
    assert_eq!(stretch_of(""), 1.0);
    assert_eq!(stretch_of("scale("), 1.0);
    // A number with a unit is not one that a transform has, and the renderer leaves such a transform out.
    assert_eq!(stretch_of("scale(10000%)"), 1.0);
}

#[test]
fn what_a_style_says_of_a_property_is_found_in_a_style_attribute_and_in_a_sheet() {
    let said: Vec<_> = values_of("fill:red; transform : scale(2);stroke:blue", "transform").map(str::trim).collect();
    assert_eq!(said, ["scale(2)"]);
    let said: Vec<_> = values_of("a{transform:scale(2)}b{transform:scale(3)}", "transform").map(str::trim).collect();
    assert_eq!(said, ["scale(2)", "scale(3)"]);
    assert_eq!(values_of("fill:red", "transform").count(), 0);
    // A property that has the name as the start of its own is not it.
    assert_eq!(values_of("font-size-adjust:0.5", "font-size").count(), 0);
}

#[test]
fn a_length_is_read_in_points_with_its_unit() {
    assert_eq!(points_of("12"), Some(12.0));
    assert_eq!(points_of(" 3.5px "), Some(3.5));
    assert_eq!(points_of("1e3"), Some(1000.0));
    assert_eq!(points_of("1in"), Some(96.0));
    assert_eq!(points_of("2em"), Some(32.0));
    assert_eq!(points_of("-5 !important"), Some(5.0));
    assert_eq!(points_of("large"), None);
    assert_eq!(points_of(""), None);
    // The head of a long value is read, and not each of its letters.
    assert_eq!(points_of(&format!("7{}", "x".repeat(300_000))), Some(7.0));
}

#[test]
fn the_tags_are_the_ones_that_begin_and_end_an_element() {
    let found: Vec<_> = tags(r#"<a x=">" y='1'/><!-- note --></b><c/><?x?><d>text</d>"#).map(|tag| (tag.name, tag.closes, tag.is_empty())).collect();
    assert_eq!(found, [("a", false, true), ("b", true, false), ("c", false, true), ("d", false, false), ("d", true, false)]);
    let rect = tags(r#"<rect x="1" y='2'/>"#).next().expect("a tag");
    assert_eq!((rect.name, rect.attrs), ("rect", r#" x="1" y='2'/"#));
}

/// A pattern that a picture is drawn with.
const PATTERN: &str = r#"<pattern id="h" width="10" height="10" patternUnits="userSpaceOnUse"><ellipse cx="5" cy="5" rx="4" ry="4"/></pattern>"#;

fn loops(svg: &str) -> bool {
    normalise_svg(svg) == Err(tr!("It strokes a pattern with a paint, which is not drawn").to_string())
}

#[test]
fn a_pattern_that_is_stroked_with_a_paint_is_not_drawn() {
    // The first is the picture that was found: the renderer follows the stroke of the ellipse, which it has from the picture, to the pattern that the ellipse is in, and again, until the stack is gone.
    for (what, svg) in [
        ("a picture that strokes with a pattern", format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" stroke="url(#h)"><defs>{PATTERN}</defs><rect width="50" height="50" fill="none"/></svg>"##)),
        ("a paint with a colour after it", format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" stroke="url(#h) none"><defs>{PATTERN}</defs></svg>"##)),
        ("a group that holds the pattern", format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><g stroke="url(#h)"><defs>{PATTERN}</defs></g></svg>"##)),
        ("a style on the picture", format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" style="fill:red;stroke:url(#h)"><defs>{PATTERN}</defs></svg>"##)),
        ("a shape in the pattern", r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><defs><pattern id="h" width="10" height="10"><rect stroke="url(#h)" width="5" height="5"/></pattern></defs></svg>"##.to_string()),
        ("the pattern itself", r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><defs><pattern id="h" width="10" height="10" stroke="url(#h)"><rect width="5" height="5"/></pattern></defs></svg>"##.to_string()),
        ("a style sheet", format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><style>svg{{stroke:url(#h)}}</style><defs>{PATTERN}</defs></svg>"##)),
    ] {
        assert!(loops(&svg), "{what}");
    }
}

#[test]
fn a_pattern_that_pictures_are_filled_with_is_not_turned_away() {
    for (what, svg) in [
        ("a shape that is filled with it and stroked with a gradient", format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><defs>{PATTERN}</defs><rect width="50" height="50" fill="url(#h)" stroke="url(#g)"/></svg>"##)),
        ("a picture that is filled with it", format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" fill="url(#h)"><defs>{PATTERN}</defs></svg>"##)),
        ("a group that strokes with a gradient and does not hold it", format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><g stroke="url(#g)"><rect width="9" height="9"/></g><defs>{PATTERN}</defs></svg>"##)),
        ("a group that strokes with a gradient where there is no pattern", r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><g stroke="url(#g)"><rect width="9" height="9"/></g></svg>"##.to_string()),
        ("a pattern drawn in colours", r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><defs><pattern id="h" width="10" height="10"><circle cx="5" cy="5" r="3" stroke="red" fill="none"/></pattern></defs><rect fill="url(#h)" width="50" height="50"/></svg>"##.to_string()),
        ("a sheet that fills with it", format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><style>rect{{fill:url(#h);stroke:red}}</style><defs>{PATTERN}</defs><rect width="9" height="9"/></svg>"##)),
    ] {
        assert!(normalise_svg(&svg).is_ok(), "{what}");
    }
}

#[test]
fn a_picture_that_the_renderer_panics_on_is_not_drawn_and_the_window_goes_on() {
    // Each was found by drawing what nobody draws, and is made as small as it goes. The renderer panics on every one; in the window it is a thread of its own that panics, and the picture is not shown.
    for (what, svg) in [
        (
            "an image that is a hundred quintillion points high",
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100"><defs><filter></filter></defs><image href="data:image/jpeg;base64,/9j/4AAQSkZJRgABAQEASABIAAD/2wBDAP//////////////////////////////////////////////////////////////////////////////////////wgALCAABAAEBAREA/8QAFBABAAAAAAAAAAAAAAAAAAAAAP/aAAgBAQABPxA=" width="37" height="1e20"/></svg>"#,
        ),
        (
            "an image of a header that is not one under a filter",
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="69" height="110" viewBox="101 150 69 110"><defs><clipPath><defs><pattern><defs><filter id="b" x="61"><feColorMatrix/></filter></defs><text><textPath></textPath></text></pattern></defs></clipPath><filter></filter></defs><g></g><image href="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAWAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNdYPhfDwAChaGA60e6kgAAAABJRU5ErkJggg==" height="103" style="filter:url(#e);filter:url(#b);"/></svg>"#,
        ),
        (
            "a marker that is wider than a number is",
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100"><path d="m80 22 a55 11 99 0 1 102 40 Zq11 157,7 110,s96 45 25 73 Q32 26 51 34 V74 A" stroke-width="37" marker-start="url(#d)"/><defs><marker id="d" markerHeight="3.4e38" viewBox="105.00 -20.20 93 87"></marker></defs><svg></svg><defs><pattern><svg></svg></pattern></defs></svg>"#,
        ),
        (
            "a lighting that is set on the whole picture",
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="108" height="50" filter="url(#e)" viewBox="0 0 108 50"><defs><pattern></pattern></defs><g><defs><filter id="e" y="127" filterUnits="userSpaceOnUse"><feDiffuseLighting><fePointLight/></feDiffuseLighting></filter></defs></g></svg>"#,
        ),
        (
            "a shadow that is a nonillion points away",
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><g filter="url(#h)"></g><defs><clipPath><defs><filter></filter></defs></clipPath></defs><switch><defs><filter></filter></defs><switch><defs><filter id="h" filterUnits="userSpaceOnUse"><feComponentTransfer></feComponentTransfer><feDropShadow dx="1e30"/></filter></defs></switch></switch></svg>"#,
        ),
    ] {
        assert_eq!(draw_once(svg), Drawn::Broke, "{what}");
    }
}

#[test]
fn a_picture_that_the_renderer_panics_on_is_given_a_reason_by_the_card() {
    // The last of the pictures above has no number of ten million, so it gets as far as the renderer; the others have one, and the card says so before the renderer is asked.
    let lighting = r#"<svg xmlns="http://www.w3.org/2000/svg" width="108" height="50" filter="url(#e)" viewBox="0 0 108 50"><defs><pattern></pattern></defs><g><defs><filter id="e" y="127" filterUnits="userSpaceOnUse"><feDiffuseLighting><fePointLight/></feDiffuseLighting></filter></defs></g></svg>"#;
    assert_eq!(safe_svg(lighting), Err(tr!("The picture could not be drawn").to_string()));
    let shadow = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><defs><filter id="h" filterUnits="userSpaceOnUse"><feDropShadow dx="1e30"/></filter></defs><g filter="url(#h)"><rect width="9" height="9"/></g></svg>"#;
    assert_eq!(safe_svg(shadow), Err(tr!("It has a number that is too large to draw").to_string()));
}

#[test]
fn a_picture_that_is_drawn_as_pictures_are_is_drawn_once_and_shown() {
    let picture = r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="80"><defs><filter id="shadow" x="-20%" y="-20%" width="140%" height="140%"><feDropShadow dx="2" dy="2" stdDeviation="3"/></filter></defs><rect x="10" y="10" width="100" height="60" rx="8" fill="#1e90ff" filter="url(#shadow)"/><text x="20" y="45" font-size="16">Hello</text></svg>"##;
    assert_eq!(draw_once(picture), Drawn::Fine);
    assert!(matches!(safe_svg(picture), Ok((_, width, height)) if (width, height) == (120.0, 80.0)));
}

#[test]
fn a_text_that_is_not_a_picture_is_said_to_be_unread() {
    assert!(matches!(draw_once("this is not a picture"), Drawn::Unread(_)));
}

#[test]
fn a_picture_that_takes_too_long_is_not_waited_for() {
    let (release, hold) = mpsc::channel::<()>();
    let verdict = within(slack_for(Duration::from_millis(50)), move || {
        let _ = hold.recv();
        Drawn::Fine
    });
    assert_eq!(verdict, Drawn::Slow);
    // The thread is let go of, and ends when it is told to.
    release.send(()).expect("the thread is still there");
}

#[test]
fn work_that_ends_in_time_is_what_it_says_and_work_that_panics_is_broken() {
    assert_eq!(within(slack_for(Duration::from_secs(30)), || Drawn::Unread("no".into())), Drawn::Unread("no".into()));
    assert_eq!(within(slack_for(Duration::from_secs(30)), || panic!("the renderer has nothing to say to this")), Drawn::Broke);
}
