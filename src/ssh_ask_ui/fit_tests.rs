//! The card of an ssh question stays whole in the windows that a person can have: each way to answer it is inside the card, and the card, with the way to put it away, is inside the window, whatever
//! language its words are in and however much ssh said. What is read is only where each control stands (never how big it is or how far from the next), in the window of the test platform, with
//! the card as the one view of it.

use super::*;
use crate::i18n::Lang;
use crate::testkit::steps::settle;
use crate::theme::Appearance;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Bounds, TestAppContext, WindowBounds, WindowOptions, point, size};
use std::collections::BTreeMap;

/// Where each control stands: its left and top edge, its width and its height.
type Spots = BTreeMap<String, [f32; 4]>;

/// The only view of the window: the card, which is a sheet over the whole of it.
struct Alone {
    card: Entity<AskView>,
}

impl Render for Alone {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.card.clone())
    }
}

/// What ssh says when it meets a host for the first time, with a host and a computer that have long names.
const HOST_KEY: &str = "The authenticity of host 'build-farm-eu-west-1.internal.example.net (10.20.30.40)' can't be established.\n\
    ED25519 key fingerprint is SHA256:abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGH.\n\
    This key is not known by any other names.\n\
    Are you sure you want to continue connecting (yes/no/[fingerprint])? ";

const COMPUTER: &str = "build-farm-eu-west-1-internal-example-net-01";

/// A frame is drawn twice (a scrolled body knows its length one frame late), and the controls it drew are read.
fn spots(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Spots {
    for _ in 0..4 {
        let map = cx
            .update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                crate::probe::forget();
                window.render_frame(cx);
                crate::probe::all()
                    .lines()
                    .filter_map(|line| {
                        let (name, rest) = line.split_once(": ")?;
                        let at: Vec<f32> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
                        Some((name.to_string(), <[f32; 4]>::try_from(at).ok()?))
                    })
                    .collect::<Spots>()
            })
            .expect("the window is open");
        if !map.is_empty() {
            return map;
        }
    }
    Spots::new()
}

/// A window `across` points wide and high, with the card of `question` up in it, and where each control of the card stands.
fn card_in(cx: &mut TestAppContext, question: Question, across: (f32, f32)) -> (crate::probe::WindowGuard, Spots) {
    let guard = crate::probe::lock_window();
    // The window is made this size, as the test platform gives one 1536 by 1080 when it is not asked.
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.0), px(0.0)), size(px(across.0), px(across.1))))),
        ..Default::default()
    };
    let (handle, _) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            let card = cx.new(|cx| AskView::new(question, Theme::new(Appearance::Dark), "Menlo".into(), window, cx));
            cx.new(|_| Alone { card })
        })
        .expect("a window")
    });
    let seen = cx.update_window(handle, |_, window, _| crate::scale::viewport(window)).expect("the window is open");
    assert!(
        (f32::from(seen.width) - across.0).abs() < 1.0 && (f32::from(seen.height) - across.1).abs() < 1.0,
        "the window is {seen:?} and was asked to be {across:?}"
    );
    settle(cx, handle);
    settle(cx, handle);
    let spots = spots(cx, handle);
    (guard, spots)
}

/// The three ways on of a host's key are all between the edges of what the card holds (the fingerprint's box is as wide as that), in `lang`, in a window `width` points across.
fn the_ways_on_are_in_the_card(cx: &mut TestAppContext, lang: Lang, width: f32) {
    let _speaking = crate::testkit::i18n::forced::speak(lang);
    let question = Question { id: 1, machine: COMPUTER.into(), text: HOST_KEY.into(), kind: Kind::Confirm };
    let (_guard, seen) = card_in(cx, question, (width, 500.0));
    let held = seen["ssh-ask-fingerprint"];
    for name in ["ssh-ask-copy", "ssh-ask-no", "ssh-ask-yes"] {
        let at = *seen.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", seen.keys()));
        assert!(
            at[0] >= held[0] - 0.5 && at[0] + at[2] <= held[0] + held[2] + 0.5,
            "{lang:?} in {width} points: {name} {at:?} is cut off by the edges of what the card holds {held:?}"
        );
    }
}

#[gpui_kit::test]
fn the_ways_on_of_a_host_key_are_in_the_card_in_russian_in_the_narrowest_window(cx: &mut TestAppContext) {
    the_ways_on_are_in_the_card(cx, Lang::Ru, 560.0);
}

#[gpui_kit::test]
fn the_ways_on_of_a_host_key_are_in_the_card_when_the_window_is_narrower_than_the_card(cx: &mut TestAppContext) {
    the_ways_on_are_in_the_card(cx, Lang::En, 360.0);
}

#[gpui_kit::test]
fn a_question_with_a_long_text_gives_way_to_the_window_at_the_least_height_that_a_window_has(cx: &mut TestAppContext) {
    let notice: Vec<String> = (1..=30).map(|n| format!("line {n}: a notice of ssh about /Users/someone/.ssh/keys/some/very/long/directory/name/id_ed25519_{n}")).collect();
    let text = format!("{}\nEnter passphrase for key '/Users/someone/.ssh/id_ed25519': ", notice.join("\n"));
    let (_guard, seen) = card_in(cx, Question { id: 1, machine: COMPUTER.into(), text, kind: Kind::Secret }, (560.0, 360.0));
    let at = |name: &str| *seen.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", seen.keys()));
    let (close, away) = (at("ssh-ask-x"), at("ssh-ask-away"));
    assert!(close[1] >= 0.0, "the way to put the card away is not above the window: {close:?}");
    assert!(away[1] + away[3] <= 360.5, "what Escape does is told inside the window: {away:?}");
    for name in ["ssh-ask-refuse", "ssh-ask-answer"] {
        let button = at(name);
        assert!(button[1] + button[3] <= 360.5, "{name} is inside the window: {button:?}");
    }
    let field = at("ssh-ask-field");
    assert!(field[3] >= crate::controls::CONTROL - 0.5, "the field for the answer keeps its height, the text above it gives way: {field:?}");
}
