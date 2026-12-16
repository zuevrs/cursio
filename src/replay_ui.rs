//! How the screen of a time that has gone is drawn over a pane (`replay`): a layer that stands exactly where the live grid is, with the same font, cell and faces, so that the
//! picture has the shape of the screen it covers and nothing seems to move when the pane goes back. It paints what `Screen` holds and nothing else: no cursor, no selection and no link.

use crate::element::Faces;
use crate::replay::Screen;
use crate::termfont::{self, Look};
use crate::theme::to_hsla;
use crate::view::TerminalView;
use gpui_kit::{
    App, Bounds, ContentMask, Entity, IntoElement, Pixels, SharedString, Size, StrikethroughStyle, Styled, TextAlign, TextRun, UnderlineStyle, Window, fill, point, px, size,
};
use std::rc::Rc;

/// What the painter reads of the live view in the frame it draws in: where the grid is and how the text of the pane is made.
struct Seen {
    grid: Bounds<Pixels>,
    cell: Size<Pixels>,
    shift: f32,
    font_size: Pixels,
    family: SharedString,
    look: Look,
}

/// The layer that draws `screen` where the grid of `view` was drawn in this frame, on no ground of its own: the live rows below it are not drawn while the pane stands back, so the pane's own colour is what
/// the picture lies on, as it is for the live ones.
pub fn picture(view: Entity<TerminalView>, screen: Rc<Screen>) -> impl IntoElement {
    gpui_kit::canvas(
        move |_, _, cx| {
            let view = view.read(cx);
            Seen {
                grid: view.geometry.bounds,
                cell: view.geometry.cell,
                shift: view.geometry.shift,
                font_size: view.font_size,
                family: view.font_family.clone(),
                look: view.look.clone(),
            }
        },
        move |_, seen, window, cx| paint(&screen, &seen, window, cx),
    )
    .absolute()
    .size_full()
}

/// Whether a row has anything to put letters or lines on: a row of plain blanks has none, and most of a screen is that.
fn has_ink(row: &crate::replay::Row) -> bool {
    row.text.chars().any(|letter| letter != ' ') || row.runs.iter().any(|(_, look)| look.underline || look.strike)
}

fn paint(screen: &Screen, seen: &Seen, window: &mut Window, cx: &mut App) {
    let (cell_w, cell_h) = (f32::from(seen.cell.width), f32::from(seen.cell.height));
    if cell_w < 1.0 || cell_h < 1.0 {
        return;
    }
    // The cells are the grid's, one letter for each, so the text is shaped the way the live rows are: no ligature, and every letter held to the width of a cell.
    let text_system = window.text_system().clone();
    let faces = Faces::new(&seen.family, &seen.look, &termfont::LIGATURES_OFF, &text_system);
    let origin = seen.grid.origin;
    window.with_content_mask(Some(ContentMask { bounds: seen.grid }), |window| {
        for (index, row) in screen.rows.iter().enumerate() {
            let top = origin.y + px(index as f32 * cell_h + seen.shift);
            let at = |col: usize| point(origin.x + px(col as f32 * cell_w), top);
            for behind in &row.fills {
                let area = Bounds::new(at(behind.col), size(px(behind.cells as f32 * cell_w), px(cell_h)));
                window.paint_quad(fill(area, to_hsla(behind.colour)));
            }
            if has_ink(row) {
                let runs: Vec<TextRun> = row
                    .runs
                    .iter()
                    .map(|(len, look)| {
                        let ink = to_hsla(look.ink);
                        TextRun {
                            len: *len,
                            font: faces.get(Faces::kind(look.bold, look.italic)).clone(),
                            color: ink,
                            background_color: None,
                            underline: look.underline.then(|| UnderlineStyle { thickness: px(1.0), color: Some(ink), wavy: false }),
                            strikethrough: look.strike.then(|| StrikethroughStyle { thickness: px(1.0), color: Some(ink) }),
                        }
                    })
                    .collect();
                let line = text_system.shape_line(SharedString::from(row.text.clone()), seen.font_size, &runs, Some(px(cell_w)));
                let _ = line.paint(at(0), px(cell_h), TextAlign::Left, None, window, cx);
            }
            for shape in &row.shapes {
                let cell = Bounds::new(at(shape.col), size(px(cell_w), px(cell_h)));
                crate::blocks::paint(window, cell, shape.letter, to_hsla(shape.ink));
            }
        }
    });
}
