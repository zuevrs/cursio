//! The first way of the card of a Thread that did not open is the one bright pill, and it is that AT REST (his A1103, the answer on the pictures of A1061e: the button is bright
//! at rest too). `Try again` was a grey pill with dark words on it in a dark look and a light grey one with white words on it in a light one, and was bright only under the
//! pointer. The cause is the kit's: it lays the colour of a custom button on what is under it at a fifth of its alpha, and the card gave the button the variant's colour and no
//! fill of its own, so what the window painted at rest was a fifth of the primary fill that the card asked for (`widgets::pill`, `widgets::on_picked` and `cards::error_button_as`
//! meet the same fault the same way: the button's own `bg`). Read here from what the window PAINTED (`Window::painted_quads`: what a person sees, since the test platform draws
//! no picture), in the pill of the button with the pointer far from it, in the looks of the window. Only a colour is read, never a size. No agent runs: what the program
//! would tell is told by hand.

use super::window_tests::{Room, room_of, spots};
use super::*;
use crate::chat::Event;
use crate::glass_style::{Platform, Strength};
use crate::theme::{Appearance, schemes};
use gpui_kit::{AppContext as _, Hsla, TestAppContext};
use gpui_kit::test::TestWindowExt as _;

/// What omp's failed resume told in the pictures of A1061e: the error of `session/load`, and the two lines that it printed with it, each with a path of its own folder.
fn the_pictures_failure() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: Some("11111111-aaaa-4bbb-8ccc-000000000001".into()) },
        Event::Note { text: "no session: Resource not found: session not found".into(), bad: true },
        Event::Note {
            text: "omp does not have the session\nSession ~/.omp/agent/sessions/-/2026-11-21T09-18-33-493Z_01a1fd66-7815-7175-9c4d-5b3c1c1c3085.jsonl went on in \
                   ~/.omp/agent/sessions/-/2026-11-22T15-25-26-757Z_01a203dc-b965-74b5-8d9d-d41ed72805fb.jsonl"
                .into(),
            bad: false,
        },
        Event::Over,
    ]
}

/// The Thread of an agent whose program was never there: the pane was started to run it, said nothing, and the shell says 127.
fn not_installed(cx: &mut TestAppContext, who: &str) -> Room {
    let room = room_of(cx, true, Vec::new());
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, cx| {
            terminal.started_as(&format!("\"$CURSIO_BIN\" acp --name \"{who}\" -- /nonexistent/agent-acp"));
            terminal.command_over(Some(127), cx);
        })
    });
    room
}

/// The looks that the card is drawn in: Cursio's two, each in the Glass of a Mac and of macOS 26, and every named scheme (one that has a colour has the accent for its primary
/// button and not the text's own colour).
fn looks() -> Vec<(String, Theme)> {
    let looks = [("Cursio Dark", Theme::new(Appearance::Dark)), ("Cursio Light", Theme::new(Appearance::Light))];
    let mut all: Vec<(String, Theme)> = looks.iter().map(|(name, theme)| (name.to_string(), *theme)).collect();
    for (name, theme) in looks {
        for (on, platform) in [("a Mac", Platform::Mac), ("macOS 26", Platform::MacTinted)] {
            all.push((format!("{name}, glass of {on}"), theme.glassy_on(platform, Strength::Calm)));
        }
    }
    all.extend(schemes::all().iter().map(|scheme| (scheme.name.to_string(), Theme::from_scheme(scheme))));
    all
}

/// The room is made of this look, the pointer goes to the top left corner of the window (far from the card), and the window is drawn twice: the card is at rest.
fn at_rest_in(cx: &mut TestAppContext, room: &Room, theme: Theme) {
    cx.update(|cx| {
        room.states.update(cx, |states, cx| {
            let look = Look { theme, ..states.look };
            states.set_look(look, cx);
        })
    });
    cx.update_window(room.handle, |_, window, cx| {
        let position = gpui_kit::point(px(2.0), px(2.0));
        window.dispatch_event(gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }), cx);
        for _ in 0..2 {
            window.render_frame(cx);
        }
    })
    .expect("the window is open");
}

/// The solid fills that the last frame painted as the pill of the control `name`, as the screen has them. Its probe reads the box of the label inside the pill, so the pill is the quad
/// that is as high as that box (to a point), holds it, and reaches out of it by no more than the room of the button's padding to each side.
fn painted_in_box(cx: &mut TestAppContext, room: &Room, name: &str) -> Vec<Hsla> {
    let at = *spots(cx, room.handle).get(name).unwrap_or_else(|| panic!("{name} is not drawn"));
    cx.update_window(room.handle, |_, window, _| {
        let scale = window.scale_factor();
        let points = |pixels: gpui_kit::ScaledPixels| f64::from(pixels) as f32 / scale;
        window
            .painted_quads()
            .into_iter()
            .filter(|quad| {
                let (left, top) = (points(quad.bounds.origin.x), points(quad.bounds.origin.y));
                let (width, height) = (points(quad.bounds.size.width), points(quad.bounds.size.height));
                const PADDING: f32 = 20.0;
                (top - at[1]).abs() <= 1.0
                    && (height - at[3]).abs() <= 1.0
                    && left <= at[0] + 1.0
                    && left + width >= at[0] + at[2] - 1.0
                    && left >= at[0] - PADDING
                    && left + width <= at[0] + at[2] + PADDING
            })
            .filter_map(|quad| quad.background.as_solid())
            .collect()
    })
    .expect("the window is open")
}

/// Whether two colours are one colour as the screen has them: each part within half a level of eight bits, the alpha too.
fn same(a: Hsla, b: Hsla) -> bool {
    let (a, b) = (a.to_rgb(), b.to_rgb());
    [(a.r, b.r), (a.g, b.g), (a.b, b.b), (a.a, b.a)].iter().all(|(one, other)| (one - other).abs() <= 0.5 / 255.0)
}

/// The control of the card that stands first: of the buttons that a card has, the one at the top left (a row first, then the left). `Install in a terminal` is one of them where the agent's card has a line
/// to type, and it is named by the agent (`agent-install-terminal-ID`); a program that is not there is put there first, so for the card of one it is the first (mended to that fact: the list below did not name it).
fn first_button(cx: &mut TestAppContext, room: &Room) -> String {
    const BUTTONS: [&str; 8] = [
        "chat-state-retry",
        "chat-state-fork",
        "chat-ended-resume",
        "chat-ended-install",
        "chat-state-terminal",
        "chat-state-new-thread",
        "chat-state-open-agents",
        "chat-state-carry",
    ];
    let seen = spots(cx, room.handle);
    seen.keys()
        .filter(|name| BUTTONS.contains(&name.as_str()) || name.starts_with("agent-install-terminal-"))
        .min_by(|a, b| (seen[*a][1].round(), seen[*a][0]).partial_cmp(&(seen[*b][1].round(), seen[*b][0])).unwrap())
        .cloned()
        .unwrap_or_else(|| panic!("the card has no button: {seen:?}"))
}

/// What is asked of the first button of `room` in every look: that what is painted at rest in its box is the primary fill (`design::primary`), the colour that was asked for.
fn faults_of_the_first_button(cx: &mut TestAppContext, room: &Room) -> (String, Vec<String>) {
    let name = first_button(cx, room);
    let mut faults = Vec::new();
    for (look, theme) in looks() {
        at_rest_in(cx, room, theme);
        let (wanted, painted) = (design::primary(&theme).fill, painted_in_box(cx, room, &name));
        if !painted.iter().any(|fill| same(*fill, wanted)) {
            let said: Vec<_> = painted.iter().map(|fill| fill.to_rgb()).collect();
            faults.push(format!("{look}: painted {said:?} at rest, and the primary fill is {:?}", wanted.to_rgb()));
        }
    }
    (name, faults)
}

#[gpui_kit::test]
fn try_again_on_the_card_that_did_not_open_is_painted_as_the_primary_fill_at_rest_in_every_look(cx: &mut TestAppContext) {
    let _files = files_hold_in_test(false);
    let _summary = summary_in_test(None);
    let room = room_of(cx, true, the_pictures_failure());
    let (name, faults) = faults_of_the_first_button(cx, &room);
    assert_eq!(name, "chat-state-retry", "Try again is the first way of the card");
    assert!(faults.is_empty(), "the button is a fifth of its fill at rest (the kit's rest state of a custom button) in {} of the looks:\n{}", faults.len(), faults.join("\n"));
}

#[gpui_kit::test]
fn the_first_button_of_the_card_of_an_agent_that_is_not_installed_is_painted_as_the_primary_fill_at_rest_in_every_look(cx: &mut TestAppContext) {
    let _files = files_hold_in_test(false);
    let _summary = summary_in_test(None);
    let room = not_installed(cx, "Codex");
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-ended-install"), "the card has the button that shows how to install: {seen:?}");
    let (name, faults) = faults_of_the_first_button(cx, &room);
    assert!(faults.is_empty(), "the first button of the card ({name}) is a fifth of its fill at rest in {} of the looks:\n{}", faults.len(), faults.join("\n"));
}
