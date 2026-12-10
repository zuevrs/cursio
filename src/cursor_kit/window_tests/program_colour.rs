//! The block of a pane's cursor is the colour that the program set for it (`OSC 12`, which Neovim's `guicursor` and zsh's vi mode send), and the look's accent again once the program takes the colour
//! back (`OSC 112`). The test platform draws no picture, so what is read is what the window was given to draw: the quad that is a whole cell and lies on the cell of the cursor.

use super::*;
use alacritty_terminal::vte::ansi::Rgb;

/// The fills of the whole-cell quads that lie on the cell of the cursor in the last frame.
fn block_fills(pane: &Pane, cx: &mut TestAppContext) -> Vec<Hsla> {
    pane.draw(cx);
    let (x0, y0, w, h) = pane.cell(cx);
    cx.update_window(pane.handle, |_, window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .iter()
            .filter_map(|quad| {
                let fill = quad.background.as_solid()?;
                let (x, y) = (quad.bounds.origin.x.0 / scale, quad.bounds.origin.y.0 / scale);
                let (quad_w, quad_h) = (quad.bounds.size.width.0 / scale, quad.bounds.size.height.0 / scale);
                let on_the_cell = x >= x0 - 0.5 && y >= y0 - 0.5 && x + quad_w <= x0 + w + 0.5 && y + quad_h <= y0 + h + 0.5;
                (on_the_cell && near(quad_w, w) && near(quad_h, h)).then_some(fill)
            })
            .collect()
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn a_cursor_colour_that_a_program_set_is_the_colour_of_the_block_until_it_takes_it_back(cx: &mut TestAppContext) {
    let pane = Pane::open(cx);
    pane.feed(cx, ASKS_BLOCK);
    assert_eq!(block_fills(&pane, cx), [pane.accent()], "no colour was set: the look's accent");
    pane.feed(cx, "\x1b]12;#ff0000\x07");
    assert_eq!(block_fills(&pane, cx), [to_hsla(Rgb { r: 0xff, g: 0, b: 0 })], "the block is the colour that the program set");
    pane.feed(cx, "\x1b]112\x07");
    assert_eq!(block_fills(&pane, cx), [pane.accent()], "and the look's accent again once the program takes the colour back");
}
