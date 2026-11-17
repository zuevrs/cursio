//! The rail on Windows is solid: no ground of it lets the desktop through (his A979b of 2026-11-17: «на виндоус мне не нравится что у рейла бокового какие-то полупрозрачные фоны»). The windows of the
//! rail are popups that the program gives no material, so on Windows nothing is behind them whatever look the main window wears, and `Host` draws them in the scheme's solid colours
//! (`glass::for_the_rail`). A window of the test platform draws no picture, but `Window::painted_quads` says each fill it painted, and the test makes the rail as the shell makes it (`Host::new`)
//! for a window that is a Windows one (`pretend_windows`), draws every window of it (the plate with its column, the card, the sliver, what peeks out of the sliver, the bubble) and reads them.
//!
//! A ground is a fill that is a thing of its own (a tile, a card, a plate, a panel): at least `GROUND` points on each side. What is smaller than that is a mark that is drawn on a ground, never one that
//! the desktop is seen through: a dot of a state, the gauge of a limit, the chip of a key, which keep a share of their colour as the ink of a letter does.

use super::*;
use crate::backdrop::Backdrop;
use crate::design::{self, Tone};
use crate::theme::Appearance;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

/// Every tone of the design that the rail's windows are drawn in: the plate, its tiles, the cards and the wells and quiet buttons that stand on them.
const TONES: [Tone; 6] = [Tone::Ground, Tone::Raised, Tone::Sunken, Tone::Floating, Tone::Panel, Tone::Well];

/// The least that a fill measures on each side, in points, to be a ground (a tile of the plate is 28 across): what is smaller is a mark.
const GROUND: f32 = 24.0;

/// The looks that a window of Windows can wear, as the theme that the window gives the shell in each (`Look::dress`): the Classic look with nothing behind it, the Classic look on Mica (what the plan
/// asks for it on Windows 11), and the Glass look on the acrylic that is made for it; in the dark and in the light.
fn looks_of_windows() -> Vec<(String, Theme)> {
    let mut looks = Vec::new();
    for appearance in [Appearance::Dark, Appearance::Light] {
        let classic = Theme::new(appearance);
        looks.push((format!("{appearance:?} Classic"), classic));
        looks.push((format!("{appearance:?} Classic on Mica"), classic.on(Backdrop::Mica)));
        looks.push((format!("{appearance:?} Glass on acrylic"), classic.glassy().on(Backdrop::Acrylic)));
    }
    looks
}

/// A fill of one colour that a window painted, and where: left, top, width and height in points.
struct Fill {
    at: [f32; 4],
    colour: Hsla,
}

impl Fill {
    /// Whether it is a thing of its own and not a mark on one (`GROUND`).
    fn is_ground(&self) -> bool {
        self.at[2] >= GROUND && self.at[3] >= GROUND
    }

    /// Whether the desktop shows through it: it is something (a fill with no alpha at all paints nothing) and not the whole of its colour.
    fn is_see_through(&self) -> bool {
        self.colour.a > 0.0 && self.colour.a < 1.0
    }

    fn said(&self) -> String {
        format!("a fill of {:?} at {:?} keeps {:.2} of its colour", self.colour, self.at, self.colour.a)
    }
}

/// Opens a window of the test platform with the view that `make` makes, as large as `size` points, draws it until it is settled, and gives every fill of one colour that it painted.
fn painted<V: Render + 'static>(cx: &mut TestAppContext, size: (f64, f64), make: impl FnOnce(&mut Window, &mut App) -> Entity<V>) -> Vec<Fill> {
    let handle = cx.update(|cx| {
        gpui_kit::init(cx);
        let (handle, _view) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| make(window, cx)).expect("a window");
        handle
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(size.0 as f32), px(size.1 as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        for _ in 0..3 {
            window.render_frame(cx);
        }
        let scale = window.scale_factor();
        let points = |pixels: gpui_kit::ScaledPixels| f64::from(pixels) as f32 / scale;
        window
            .painted_quads()
            .into_iter()
            .filter_map(|quad| {
                let colour = quad.background.as_solid()?;
                let (origin, size) = (quad.bounds.origin, quad.bounds.size);
                Some(Fill { at: [points(origin.x), points(origin.y), points(size.width), points(size.height)], colour })
            })
            .collect()
    })
    .expect("the window is open")
}

/// What the rail's state says now: who is there, which card is open, whether the rail is at rest, and what peeks out of it.
fn put(state: &Entity<RailState>, cx: &mut TestAppContext, agents: Vec<Agent>, card: Option<Card>, tucked: bool, peek: Option<rail::peek::Peek>) {
    state.update(cx, |state, cx| {
        (state.agents, state.card, state.tucked, state.peek) = (agents, card, tucked, peek);
        cx.notify();
    });
}

/// Every window of the rail drawn for `state`, with its name, and the fills that each painted. The agents and the cards are the ones the rail's other tests use.
fn the_windows_of_the_rail(state: &Entity<RailState>, cx: &mut TestAppContext) -> Vec<(String, Vec<Fill>)> {
    let agents = vec![agent(1, Look::Working), agent(2, Look::Waiting), agent(3, Look::Done)];
    let mut windows = Vec::new();

    // The plate with its column of tiles, and a lit tile.
    put(state, cx, agents.clone(), Some(plain_card(agents[1].clone())), false, None);
    let count = agents.len();
    windows.push(("the plate".to_string(), painted(cx, rail::rail_size(count), |_, cx| cx.new(|cx| Pill::new(state.clone(), cx)))));

    // The card of each kind that the rail's other tests draw: nothing to say, said, at work with its limits, a question, a shell, outside.
    for (name, card) in cards() {
        put(state, cx, vec![card.agent.clone()], Some(card.clone()), false, None);
        let size = (CARD_WIDTH, rail::card_height(&card));
        windows.push((format!("the card: {name}"), painted(cx, size, |window, cx| cx.new(|cx| CardView::new(state.clone(), window, cx)))));
    }

    // The sliver the rail rests as, with the dot of an agent that asks, and what peeks out of it.
    put(state, cx, agents.clone(), None, true, None);
    let (sliver, _) = looks(screen(), Side::Right, rail::MIDDLE, &agents, None, true);
    let at = Rc::new(RefCell::new(sliver));
    let size = rail::sliver_size();
    windows.push((
        "the sliver".to_string(),
        painted(cx, size, |window, cx| {
            let card = cx.new(|cx| CardView::new(state.clone(), window, cx));
            cx.new(|cx| Pill::new(state.clone(), cx).hosted(at.clone(), card))
        }),
    ));
    let peek = rail::peek::Peek { key: agents[2].key.clone(), kind: rail::peek::Kind::Done, count: 1, took: Some(90) };
    put(state, cx, agents.clone(), None, true, Some(peek));
    let look = peek_look(screen(), Side::Right, rail::MIDDLE);
    let size = (look.frame.w, look.frame.h);
    let at = Rc::new(RefCell::new(look));
    windows.push((
        "the peek".to_string(),
        painted(cx, size, |window, cx| {
            let card = cx.new(|cx| CardView::new(state.clone(), window, cx));
            cx.new(|cx| Pill::new(state.clone(), cx).hosted(at.clone(), card))
        }),
    ));

    // The bubble beside a tile.
    let line = |words: &str, tone| rail::TipLine { words: words.to_string(), tone };
    let lines = vec![line("Fix the build", rail::TipTone::Plain), line("api", rail::TipTone::Quiet), line("5 h limit 39%", rail::TipTone::Limit(rail::Level::Ok))];
    let tip = rail::Tip { key: (None, 1), lines, chip: Some("\u{2303}\u{2325}2".to_string()) };
    let size = rail::tip_size_with_chip(&tip.lines, tip.chip.as_deref());
    windows.push(("the bubble".to_string(), painted(cx, size, |_, cx| cx.new(|_| TipView::new(state.clone(), tip.clone())))));
    windows
}

/// The rail as the shell makes it for a window that wears `theme`: `Host::new`, in a program that is Windows' where the test has asked for that.
fn the_rail_of(theme: Theme, cx: &mut TestAppContext) -> (Host, Entity<RailState>) {
    let host = cx.update(|cx| Host::new(theme, "Menlo".into(), Show::Always, Side::Right, true, cx));
    let state = host.state.clone();
    (host, state)
}

#[gpui_kit::test]
fn no_ground_of_the_rail_on_windows_lets_the_desktop_through_in_any_look_of_the_window(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let _windows = crate::caption::pretend_windows();
    let (mut broken, mut grounds) = (Vec::new(), 0);
    for (look, theme) in looks_of_windows() {
        let (_host, state) = the_rail_of(theme, cx);
        let worn = state.read_with(cx, |state, _| state.theme);
        assert!(!worn.glass && worn.backdrop == Backdrop::Solid, "{look}: the rail has nothing behind it on Windows, so it wears the scheme's solid colours: glass {}, behind {:?}", worn.glass, worn.backdrop);
        // The plate is a path and not a fill that the window reads back, so what it is made of is read here: every tone that the rail is drawn in is a solid one.
        for tone in TONES {
            let fill = design::fill(&worn, tone);
            if fill.a < 1.0 {
                broken.push(format!("{look}: the tone {tone:?} that the rail is drawn in keeps {:.2} of its colour", fill.a));
            }
        }
        for (window, fills) in the_windows_of_the_rail(&state, cx) {
            assert!(!fills.is_empty(), "{look}, {window}: nothing was painted");
            for fill in fills.iter().filter(|fill| fill.is_ground()) {
                grounds += 1;
                if fill.is_see_through() {
                    broken.push(format!("{look}, {window}: {}", fill.said()));
                }
            }
        }
    }
    rail::clear_slot_controls();
    assert!(grounds > 20, "the test read {grounds} grounds: it reads the rail and not a corner of it");
    assert!(broken.is_empty(), "{} grounds of the rail let the desktop through:\n{}", broken.len(), broken.join("\n"));
}

#[gpui_kit::test]
fn the_glass_look_would_make_the_rail_see_through_if_the_rail_wore_it_and_that_is_what_the_rule_is_for(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let _windows = crate::caption::pretend_windows();
    let glass = Theme::new(Appearance::Dark).glassy().on(Backdrop::Acrylic);
    // The premise: the tones of the Glass look are not all solid, and the solid ones are the scheme's own.
    let see_through: Vec<Tone> = TONES.into_iter().filter(|tone| design::fill(&glass, *tone).a < 1.0).collect();
    assert!(!see_through.is_empty(), "the Glass look has tones that keep a share of their colour, which is the reason for the rule");
    // The rail made to wear it all the same: what its grounds are then.
    let (_host, state) = the_rail_of(glass, cx);
    state.update(cx, |state, cx| {
        state.theme = glass;
        cx.notify();
    });
    let mut seen = Vec::new();
    for (window, fills) in the_windows_of_the_rail(&state, cx) {
        seen.extend(fills.iter().filter(|fill| fill.is_ground() && fill.is_see_through()).map(|fill| format!("{window}: {}", fill.said())));
    }
    rail::clear_slot_controls();
    // The buttons and the rows of a card are the Glass look's quiet tone and its well (an alpha of 0.8): without the rule they would be what the desktop is seen through on Windows.
    assert!(!seen.is_empty(), "a rail that wore the Glass look has grounds that let the desktop through ({see_through:?}), and this one has none: the rule is not needed or the test does not read it");
}

#[gpui_kit::test]
fn the_rail_of_a_mac_is_in_the_theme_of_its_window_with_the_glass_in_it_where_the_window_has_it(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    for (look, theme) in looks_of_windows() {
        // Not asked to be a Windows one: nothing is made of the theme, and the Glass look's own fills are what the rail is given, as they were.
        let (_host, state) = the_rail_of(theme, cx);
        assert_eq!(state.read_with(cx, |state, _| state.theme), theme, "{look}: a Mac's rail is the window's own theme");
    }
}

#[gpui_kit::test]
fn the_rail_follows_the_look_of_the_window_in_the_solid_colours_of_its_scheme(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    let _windows = crate::caption::pretend_windows();
    let dark = Theme::new(Appearance::Dark);
    let light = Theme::new(Appearance::Light);
    let (mut host, state) = the_rail_of(dark.glassy().on(Backdrop::Acrylic), cx);
    assert_eq!(state.read_with(cx, |state, _| state.theme), dark, "the Glass look of the window is the plain dark look in the rail");
    // The window goes to the light look on Mica: the rail is the plain light look.
    cx.update(|cx| host.set_theme(light.on(Backdrop::Mica), cx));
    assert_eq!(state.read_with(cx, |state, _| state.theme), light, "the Classic look on Mica is the plain light look in the rail");
    // The same look said again changes nothing, and the Glass look back is the plain look of its scheme once more.
    cx.update(|cx| host.set_theme(light.on(Backdrop::Mica), cx));
    assert_eq!(state.read_with(cx, |state, _| state.theme), light);
    cx.update(|cx| host.set_theme(light.glassy().on(Backdrop::Acrylic), cx));
    assert_eq!(state.read_with(cx, |state, _| state.theme), light, "the Glass look back in the rail is solid again");
}
