//! The ground under the field of an empty Thread (`glyph_field::surface`), in a window: it is the room's whenever the setting is Glyphs (the letters are motion's, the
//! ground is not), it comes and goes with the field, its glow takes the light's colour from the look of the agents' marks and stands behind the composer, and the
//! letters that rest in the middle of the room read four levels over it in every look.
//!
//! The text system of a test lays out no glyphs, so what the layers painted is read from the records that they leave (`surface::LAST`: the plan that the canvas
//! painted, `paint::LAST`: the moment and the inks of the field), and the letters' levels are worked out from the engine's own cells and the inks they are drawn in.

use super::glyph_field::{asked_for_frames, box_of, first_message, key_to_the_field, live, painted, pass, sized, without_motion, field_asks};
use super::menus_and_slash::slash_window;
use super::*;
use crate::chat_ui::glyph_field::engine::{self, CELL_H, CELL_W};
use crate::chat_ui::glyph_field::paint::{ink, luma, Inks, MARK};
use crate::chat_ui::glyph_field::rhythm::REST_AFTER;
use crate::chat_ui::glyph_field::surface::{self, Plan, Stand};
use crate::chat_ui::pane;
use crate::config::{AgentIcons, ThreadBackground};
use crate::theme::{over, schemes, Appearance, Theme};
use crate::widgets;
use std::time::Duration;

/// What the ground painted in the last frame: none where it painted nothing.
fn ground() -> Option<Plan> {
    surface::LAST.with(|last| *last.borrow())
}

/// A frame drawn for no reason of the field's own, and what the ground painted in it.
fn redraw(view: &Entity<ChatView>, window: &mut Window, cx: &mut App) -> Option<Plan> {
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
    ground()
}

/// Where the middle of the glow is, in points of the pane.
fn heart(plan: &Plan) -> (f32, f32) {
    (plan.glow.core.x + plan.glow.core.w / 2.0, plan.glow.core.y + plan.glow.core.h / 2.0)
}

fn rgb_of(ink: gpui_kit::Hsla) -> (f32, f32, f32) {
    let ink = ink.to_rgb();
    (ink.r, ink.g, ink.b)
}

/// The window at `width` by `height`, with the field come in and rested: twenty-one seconds of nobody.
fn rested(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32, height: f32) {
    key_to_the_field(cx, handle, view);
    cx.update_window(handle, |_, window, cx| assert!(sized(view, window, cx, width, height).is_some(), "the field is drawn")).unwrap();
    let (asked, _watching) = asked_for_frames(cx, view);
    let mut at = Duration::ZERO;
    live(cx, handle, &asked, &mut at, Duration::from_secs_f32(REST_AFTER + 1.0));
}

#[gpui_kit::test]
fn with_the_setting_off_there_is_no_ground_no_lift_no_rim_no_glow_and_no_letters_and_glyphs_brings_them_back(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    crate::chat_ui::set_thread_background(ThreadBackground::Off);
    cx.update_window(handle, |_, window, cx| {
        assert!(sized(&view, window, cx, 1440.0, 900.0).is_none(), "off: no letters");
        assert!(redraw(&view, window, cx).is_none(), "off: no ground");
        assert!(box_of(MARK).is_none(), "and no name of the field");
    })
    .unwrap();
    crate::chat_ui::set_thread_background(ThreadBackground::Glyphs);
    cx.update_window(handle, |_, window, cx| {
        assert!(sized(&view, window, cx, 1440.0, 900.0).is_some(), "glyphs: the letters are back");
        assert!(redraw(&view, window, cx).is_some(), "and the ground");
    })
    .unwrap();
    // Turned off while it is on, the ground is gone in that very frame, as the letters are.
    crate::chat_ui::set_thread_background(ThreadBackground::Off);
    cx.update_window(handle, |_, window, cx| {
        assert!(redraw(&view, window, cx).is_none() && painted().is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn at_rest_every_glyph_of_the_middle_third_reads_four_levels_over_the_ground_in_every_scheme_and_look_of_the_marks(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    let (width, height) = (900.0f32, 700.0f32);
    rested(cx, handle, &view, width, height);
    let mut counted = 0usize;
    for icons in [AgentIcons::Plain, AgentIcons::Colour] {
        widgets::set_agent_icons(icons);
        let all: Vec<Theme> = schemes::all().iter().map(Theme::from_scheme).chain([Theme::new(Appearance::Dark).glassy(), Theme::new(Appearance::Light).glassy()]).collect();
        for theme in all {
            let (rest, plan) = cx
                .update_window(handle, |_, window, cx| {
                    view.update(cx, |view, cx| view.set_theme(theme, cx));
                    view.update(cx, |_, cx| cx.notify());
                    window.render_frame(cx);
                    (painted(), ground())
                })
                .unwrap();
            let (rest, plan) = (rest.expect("the field rests drawn"), plan.expect("on its ground"));
            assert_eq!((rest.moment.lit, rest.lit), (0.0, 0), "it is the rest: no light, no lit cell");
            let (cols, rows) = engine::grid(width, height);
            let field = engine::Field::new(rest.seed, rest.moment, (width, height));
            let statics: Vec<engine::Static> = (0..rows).flat_map(|row| (0..cols).map(move |col| engine::static_of(rest.seed, col, row))).collect();
            for row in rows / 3..2 * rows / 3 {
                let first = (row * cols) as usize;
                field.row(row, &statics[first..first + cols as usize], |col, cell| {
                    if cell.glyph.is_none() || cell.presence < 0.999 || cell.before.is_some() || cell.fresh < 0.999 {
                        return;
                    }
                    counted += 1;
                    let ground = plan.over(pane(theme), (col as f32 + 0.5) * CELL_W, (row as f32 + 0.5) * CELL_H);
                    let read = (luma(over(ink(&rest.inks, cell.weight, cell.gain, cell.light, rest.fade), ground)) - luma(ground)).abs();
                    assert!(read >= 4.0, "{icons:?}: a glyph at col {col}, row {row} reads {read:.2} levels over the ground");
                });
            }
        }
    }
    assert!(counted > 10_000, "the window met only {counted} cells");
}
