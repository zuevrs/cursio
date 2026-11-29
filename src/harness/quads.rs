//! The quads a frame painted, written as a table beside each picture (`CURSIO_QUADS=1`, `render` and `settingsshot`).
//!
//! The census of the window's shapes counts what was DRAWN. A call site's `rounded(..)` and the alias behind it say what a person asked for; the quad says the corner that came out, so two frames that
//! stand next to each other can be told apart by the table where reading the code would send a person to two different files. One line for each quad, in the order it was painted, in points:
//! `x y w h`, the four corners (top left, top right, bottom right, bottom left), the four border widths (top, right, bottom, left), the fill and the colour of the border as `#rrggbbaa`
//! (`grad` for a fill that is not one colour), and the order. The edge that `design::Surface::edge` draws is a shadow that lies inside the box, which the window does not hand over as a quad, so
//! a table shows the border a frame lays for itself and not that edge.

use gpui_kit::{Hsla, Quad, Rgba};
use std::fmt::Write as _;

/// Whether a picture comes with its table: `CURSIO_QUADS` is set to anything but nothing or `0`.
pub fn wanted() -> bool {
    std::env::var_os("CURSIO_QUADS").is_some_and(|value| !value.is_empty() && value != "0")
}

/// The file of the table that belongs to a picture: `a/b.png` has `a/b.quads.tsv`.
pub fn table_path(picture: &str) -> String {
    let name_from = picture.rfind(['/', '\\']).map_or(0, |at| at + 1);
    match picture[name_from..].rfind('.') {
        Some(at) if at > 0 => format!("{}.quads.tsv", &picture[..name_from + at]),
        _ => format!("{picture}.quads.tsv"),
    }
}

/// The file of the controls that belong to a picture (`probe::all`: a name and a box for each control drawn so far): `a/b.png` has `a/b.controls.tsv`. A quad of the table that has the box of
/// one of them is that control, which is how the census tells a button from a field by the name its builder gave it and not by its look.
pub fn controls_path(picture: &str) -> String {
    table_path(picture).replace(".quads.tsv", ".controls.tsv")
}

/// The table of what `window` has just painted, when a table is wanted (`wanted`): for the steps that take a picture of a window of their own (the rail's cards, the quick entry).
pub fn of(window: &gpui_kit::Window) -> Option<String> {
    wanted().then(|| {
        let size = window.viewport_size();
        table(&window.painted_quads(), window.scale_factor(), (f32::from(size.width), f32::from(size.height)))
    })
}

/// Writes the table of `of` beside the picture at `path`. No list of controls goes with it: the names `probe::all` holds are the main window's and mean nothing in another one.
pub fn write_beside(path: &str, table: Option<String>) {
    if let Some(table) = table {
        let beside = table_path(path);
        if let Err(error) = std::fs::write(&beside, table) {
            eprintln!("cursio: cannot write {beside}: {}", crate::io_words::why(&error));
        }
    }
}

/// `#rrggbbaa` of a colour.
fn hex(colour: Hsla) -> String {
    let Rgba { r, g, b, a } = colour.to_rgb();
    let byte = |channel: f32| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b), byte(a))
}

/// The table of a frame: a comment line with the scale and the window's size in points, then a line for each quad. `scale` turns the quads' pixels back to points.
pub fn table(quads: &[Quad], scale: f32, window: (f32, f32)) -> String {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let mut text = format!("# scale={scale} window={:.0}x{:.0}\n", window.0, window.1);
    for quad in quads {
        let at = |pixels: f32| format!("{:.2}", pixels / scale);
        let fill = quad.background.as_solid().map_or_else(|| "grad".to_string(), hex);
        let (bounds, corners, widths) = (&quad.bounds, &quad.corner_radii, &quad.border_widths);
        let columns = [
            at(bounds.origin.x.0),
            at(bounds.origin.y.0),
            at(bounds.size.width.0),
            at(bounds.size.height.0),
            at(corners.top_left.0),
            at(corners.top_right.0),
            at(corners.bottom_right.0),
            at(corners.bottom_left.0),
            at(widths.top.0),
            at(widths.right.0),
            at(widths.bottom.0),
            at(widths.left.0),
            fill,
            hex(quad.border_color),
            quad.order.to_string(),
        ];
        let _ = writeln!(text, "{}", columns.join("\t"));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{Bounds, Corners, Edges, ScaledPixels, point, size};

    fn quad(at: (f32, f32), by: (f32, f32), corner: f32, border: f32, fill: Hsla, order: u32) -> Quad {
        Quad {
            order,
            bounds: Bounds { origin: point(ScaledPixels(at.0), ScaledPixels(at.1)), size: size(ScaledPixels(by.0), ScaledPixels(by.1)) },
            corner_radii: Corners::all(ScaledPixels(corner)),
            border_widths: Edges::all(ScaledPixels(border)),
            background: fill.into(),
            border_color: Hsla { h: 0.0, s: 0.0, l: 1.0, a: 0.5 },
            ..Quad::default()
        }
    }

    #[test]
    fn a_table_says_where_a_quad_is_and_which_corner_it_was_drawn_with_in_points() {
        let red = Hsla { h: 0.0, s: 1.0, l: 0.5, a: 1.0 };
        // A window at the scale of 2: 56 pixels of corner are 28 points, and the origin is halved too.
        let lines = table(&[quad((40.0, 20.0), (400.0, 56.0), 28.0, 2.0, red, 7)], 2.0, (660.0, 418.0));
        let mut lines = lines.lines();
        assert_eq!(lines.next(), Some("# scale=2 window=660x418"));
        let columns: Vec<&str> = lines.next().expect("one line for the quad").split('\t').collect();
        assert_eq!(columns[..4], ["20.00", "10.00", "200.00", "28.00"], "x y w h in points");
        assert_eq!(columns[4..8], ["14.00"; 4], "the four corners");
        assert_eq!(columns[8..12], ["1.00"; 4], "the four border widths");
        assert_eq!(columns[12], "#ff0000ff", "the fill");
        assert_eq!(columns[13], "#ffffff80", "the colour of the border");
        assert_eq!(columns[14], "7", "the order of painting");
        assert_eq!(lines.next(), None);
    }

    #[test]
    fn the_table_of_a_picture_sits_beside_it_and_a_name_without_an_extension_gets_one() {
        assert_eq!(table_path("/tmp/out/golden_x-dark.png"), "/tmp/out/golden_x-dark.quads.tsv");
        assert_eq!(table_path("shot"), "shot.quads.tsv");
        assert_eq!(table_path("/tmp/a.b/shot"), "/tmp/a.b/shot.quads.tsv", "a dot in a folder is not an extension");
        assert_eq!(table_path("C:\\out\\s@1.25x.png"), "C:\\out\\s@1.25x.quads.tsv");
        assert_eq!(controls_path("/tmp/out/a.png"), "/tmp/out/a.controls.tsv");
    }
}
