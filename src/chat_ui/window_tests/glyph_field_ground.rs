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
fn the_ground_of_a_plain_empty_thread_is_the_lift_the_rim_and_a_glow_that_stands_behind_the_composer(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    let k = crate::scale::factor();
    widgets::set_agent_icons(AgentIcons::Plain);
    for (width, height) in [(900.0f32, 700.0f32), (640.0, 600.0), (1440.0, 900.0)] {
        cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, width, height).is_some())).unwrap();
        // A second on, so that the arrival is over and the ground is whole.
        pass(cx, Duration::from_secs(1));
        let plan = cx.update_window(handle, |_, window, cx| redraw(&view, window, cx)).unwrap().expect("a wide pane has the ground");
        assert_eq!(plan.size, (width, height), "it is the whole pane");
        // The glow is behind the composer: its middle is within the card's box, which the window drew (a name that a script knows).
        let (x, y) = heart(&plan);
        let (field_x, field_y, field_w, field_h) = box_of("chat-field").expect("the composer is drawn");
        assert!(x * k >= field_x && x * k <= field_x + field_w, "{width}x{height}: the glow stands at {x} and the composer at {field_x}..{}", field_x + field_w);
        assert!(y * k >= field_y - 1.0 && y * k <= field_y + field_h + 1.0, "{width}x{height}: the glow stands at {y} and the composer at {field_y}..{}", field_y + field_h);
        // Four to six per cent of alpha at its middle, and nothing at 40 per cent of the pane's width from it, in every direction.
        let at_the_middle = plan.glow_at(x, y);
        assert!((0.04 - 1e-5..=0.06 + 1e-5).contains(&at_the_middle), "{width}x{height}: {at_the_middle} of alpha at the middle of the glow");
        for turn in 0..32 {
            let angle = turn as f32 * std::f32::consts::TAU / 32.0;
            let far = plan.glow_at(x + 0.40 * width * angle.cos(), y + 0.40 * width * angle.sin());
            assert!(far < 1e-4, "{width}x{height}: {far} of alpha at 40 per cent of the width, at {turn}/32 of a turn");
        }
        // The top of the card is lighter than its foot, by two to three per cent of the ink, and the rim is a point along its top edge (in a window that has no card
        // round the Thread the card is the room itself).
        let card = plan.card;
        assert!((0.02..=0.03).contains(&(plan.lift_at(card.y) - plan.lift_at(card.y + card.h))), "{width}x{height}: the lift");
        assert_eq!(plan.rim.high, 1.0);
        assert!(plan.rim_at(card.x + card.w / 2.0, card.y + 0.5) > 0.0 && plan.rim_at(card.x + card.w / 2.0, card.y + 1.5) == 0.0);
    }
}

#[gpui_kit::test]
fn the_glow_is_the_agents_own_colour_in_the_colour_look_and_the_texts_ink_in_the_plain_look(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    widgets::set_agent_icons(AgentIcons::Plain);
    let plain = cx.update_window(handle, |_, window, cx| sized(&view, window, cx, 1024.0, 700.0).map(|field| (field.inks, ground()))).unwrap().expect("drawn");
    let plan = plain.1.expect("the ground is drawn");
    assert_eq!(rgb_of(plan.glow.ink), rgb_of(plain.0.neutral), "plain: the text's own ink, a cool neutral with no hue of its own");
    assert_eq!(rgb_of(plan.lift.ink), rgb_of(plain.0.neutral), "and the lift is the pane's ink");
    widgets::set_agent_icons(AgentIcons::Colour);
    let colour = cx.update_window(handle, |_, window, cx| sized(&view, window, cx, 1024.0, 700.0).map(|field| (field.inks, ground()))).unwrap().expect("drawn");
    let plan = colour.1.expect("the ground is drawn");
    let agent = gpui_kit::Hsla::from(gpui_kit::rgb(crate::mark::auto_rgb("Claude Code")));
    assert_eq!(rgb_of(plan.glow.ink), rgb_of(agent), "colour: the agent's own");
    assert_eq!(rgb_of(plan.lift.ink), rgb_of(colour.0.neutral), "and the lift and the rim are still the pane's ink, never the agent's");
    assert_ne!(rgb_of(plan.glow.ink), rgb_of(plain.0.neutral));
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
fn a_resting_field_and_a_window_that_may_not_move_stand_on_the_same_ground_a_moving_one_does(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    widgets::set_agent_icons(AgentIcons::Plain);
    let wanted = |view: &Entity<ChatView>, cx: &mut TestAppContext| {
        let theme = cx.update(|cx| view.read(cx).theme);
        surface::plan(&Inks::of(&theme, None), (1024.0, 700.0), Stand::Middle, 1.0)
    };
    // Moving, a second after it came: the arrival is over, and the ground is whole.
    key_to_the_field(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1024.0, 700.0).is_some())).unwrap();
    pass(cx, Duration::from_secs(1));
    let moving = cx.update_window(handle, |_, window, cx| redraw(&view, window, cx)).unwrap();
    assert_eq!(moving, Some(wanted(&view, cx)), "the ground that a moving field stands on is the plan of the look");
    // Twenty-one seconds of nobody: the field rests, and the ground does not breathe or change with it.
    let (asked, _watching) = asked_for_frames(cx, &view);
    let mut at = Duration::ZERO;
    let frames = live(cx, handle, &asked, &mut at, Duration::from_secs_f32(REST_AFTER + 1.0));
    assert!(frames.len() > 100, "{} frames while it moved", frames.len());
    let rest = cx.update_window(handle, |_, window, cx| redraw(&view, window, cx)).unwrap();
    assert_eq!(rest, moving, "the ground of the rest is the ground of the motion");
}

#[gpui_kit::test]
fn where_no_motion_is_wanted_the_ground_stands_all_the_same_with_no_letters_and_no_frame_asked_for(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    widgets::set_agent_icons(AgentIcons::Plain);
    let theme = cx.update(|cx| view.read(cx).theme);
    let wanted = surface::plan(&Inks::of(&theme, None), (1024.0, 700.0), Stand::Middle, 1.0);
    without_motion(cx, |cx| {
        key_to_the_field(cx, handle, &view);
        let (letters, plan) = cx.update_window(handle, |_, window, cx| (sized(&view, window, cx, 1024.0, 700.0).is_some(), ground())).unwrap();
        assert!(!letters, "no motion: no letters, not even still ones");
        assert_eq!(plan, Some(wanted), "and the ground is the one that a window that moves has");
        let (asked, _watching) = asked_for_frames(cx, &view);
        let (mut at, before) = (Duration::ZERO, field_asks());
        let frames = live(cx, handle, &asked, &mut at, Duration::from_secs(60));
        assert_eq!(field_asks(), before, "a minute goes by and the field asks for no frame");
        assert!(frames.is_empty(), "and nothing else does either: the ground asks for none ({} frames)", frames.len());
        assert_eq!(cx.update_window(handle, |_, window, cx| redraw(&view, window, cx)).unwrap(), Some(wanted), "a frame drawn for another reason is the same ground");
    });
}

#[gpui_kit::test]
fn the_ground_goes_with_the_field_at_the_first_message_and_is_not_made_for_a_pane_under_three_hundred_points(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| {
        assert!(sized(&view, window, cx, 1440.0, 900.0).is_some() && ground().is_some());
        assert!(sized(&view, window, cx, 250.0, 900.0).is_none() && ground().is_none(), "250 wide: no letters and no ground");
        assert!(sized(&view, window, cx, 300.0, 900.0).is_some() && ground().is_some(), "300 is the narrowest pane that has them");
        assert!(sized(&view, window, cx, 1440.0, 900.0).is_some());
    })
    .unwrap();
    // A second on the screen: it has arrived.
    pass(cx, Duration::from_secs(1));
    // The first message: in the frame it comes the ground is still on its way out with the field, and a second later it is gone.
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&first_message(), cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        assert!(ground().is_some(), "in the frame that the message comes in the ground is still on its way out");
    })
    .unwrap();
    pass(cx, Duration::from_millis(200));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let half = ground().expect("the dissolve is not over at 200 ms").glow.peak;
        let whole = surface::plan(&Inks::of(&view.read(cx).theme, None), (1440.0, 900.0), Stand::Middle, 1.0).glow.peak;
        assert!(half > 0.0 && half < whole, "half way out: {half} of {whole}");
    })
    .unwrap();
    pass(cx, Duration::from_secs(1));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(ground().is_none() && box_of(MARK).is_none(), "a second later the ground is gone, and the field's name with it");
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
