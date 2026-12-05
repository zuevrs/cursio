//! An open ask card in the least window (`fix23_ask_card_short`). The least window of the app is 560 x 360 (`window_min_size`), and in it the
//! pane of a Thread is 256 points high: 360 less the bar of the tabs and the head of the pane over it, and the padding of the pane and the inset of
//! the window under it. A card that asks with a diff is 230 points or so by itself, and the field under it is 75 and its gaps 16, so that the
//! card has to give way where the window has no room for the three: its words and its buttons stay, and what is between them scrolls.
//!
//! The Thread of these tests stands in a stand-in of the app's pane (`InApp`): the bars over it and the padding under it are the app's own
//! numbers, so that the window the card is told of (`room_of`) is the window of the app and not the window of a chat alone.

use super::*;
use gpui_kit::{Context, IntoElement, Render};

/// What the window of the app puts over a Thread: the bar of the tabs (`BAR_HEIGHT`, 44), the border of the pane's card (1) and its head (36).
const OVER: f32 = 81.0;
/// And what it puts under it: the padding of the pane's body (10), the border of the card (1) and the inset of the window (12).
const UNDER: f32 = 23.0;
/// The side padding of the pane's body.
const SIDE: f32 = 12.0;

/// A Thread as the pane of the app holds it: the body of the pane is a box with 12 at the sides that the Thread fills.
struct InApp {
    chat: Entity<ChatView>,
}

impl Render for InApp {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(div().h(px(OVER)).flex_none())
            .child(div().flex_1().min_h_0().relative().px(px(SIDE)).child(self.chat.clone()))
            .child(div().h(px(UNDER)).flex_none())
    }
}

/// A window of this size with the Thread of a pane in it, the agent at work and having said `said`, and the card that asks open.
fn in_the_app(cx: &mut TestAppContext, (width, height): (f32, f32), said: Vec<Event>) -> (WindowGuard, AnyWindowHandle) {
    let (guard, first, _terminal, view) = chat_window(cx, true, said);
    let theme = Theme::new(Appearance::Dark);
    let terminal = view.read_with(cx, |view, _| view.terminal.clone());
    // The window of the chat alone only lent its conversation: it is not the window that is looked at.
    cx.update_window(first, |_, window, _| window.remove_window()).unwrap();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(gpui_kit::point(px(0.0), px(0.0)), gpui_kit::size(px(width), px(height))))),
        ..Default::default()
    };
    let (handle, chat) = cx.update(|cx| {
        let (handle, app) = gpui_kit::open_window(options, cx, |window, cx| {
            let chat = cx.new(|cx| {
                let mut view = ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx);
                view.draft_task = None;
                view.mentions = Default::default();
                view
            });
            cx.new(|_| InApp { chat })
        })
        .expect("a window");
        let chat = app.read(cx).chat.clone();
        (handle, chat)
    });
    cx.update_window(handle, |_, window, cx| chat.update(cx, |view, cx| view.ask_sync(window, cx))).unwrap();
    (guard, handle)
}

/// What the agent has said when it is at work and asks leave to edit a file: a change of seven lines, the head of the file over them.
fn asking_to_edit() -> Vec<Event> {
    let mut said = vec![Event::User { text: "edit the parser".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }];
    said.extend(permission(
        1,
        "Edit src/lib.rs",
        "edit",
        vec![
            Detail::File("src/lib.rs".into()),
            Detail::Same("pub fn parse(input: &str) -> Vec<&str> {".into()),
            Detail::Removed("    let parts = input.split(',');".into()),
            Detail::Removed("    parts.collect()".into()),
            Detail::Added("    let parts = input.split(',').map(str::trim);".into()),
            Detail::Added("    parts.filter(|word| !word.is_empty()).collect()".into()),
            Detail::Same("}".into()),
        ],
    ));
    said
}

/// The window drawn at this size until it settles, and the boxes of what is named in it.
fn drawn_in(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// The three buttons of the permission of the diff, from the left: `Always allow` (the window's own, for the session), `Reject` and `Allow once`.
const BUTTONS: [&str; 3] = ["chat-ask-session-1", "chat-ask-1-2", "chat-ask-1-0"];
/// The three buttons of the permission with a picture, whose three offers are all the agent's own, named by their number.
const OFFERED: [&str; 3] = ["chat-ask-1-0", "chat-ask-1-1", "chat-ask-1-2"];

/// Where the foot of the card begins: the top of the first of its buttons. What the middle of the card shows ends a gap over it, and a part of
/// the middle whose box runs on under it is a part that scrolls (the middle has no name of its own: the layout lint of the scripts takes the
/// `chat-ask-N-*` boxes of a card for one family whose members must not overlap).
fn foot_top(boxes: &Boxes, buttons: &[&str]) -> f32 {
    buttons.iter().map(|name| boxes[*name].1).fold(f32::MAX, f32::min)
}

/// What must hold in a window of any height: the field and its two controls are inside the window and inside the pane of the Thread, and
/// the three buttons of the card are whole and inside the card.
fn the_field_and_the_buttons_are_in_their_places(boxes: &Boxes, height: f32, when: &str, buttons: &[&str]) {
    let pane = boxes["chat"];
    let pane_bottom = pane.1 + pane.3;
    assert!((pane_bottom - (height - UNDER)).abs() < 0.5, "the pane of the stand-in app ends {UNDER} over the window's foot {when}: {pane:?}");
    for name in ["chat-field", "chat-model-picker", "chat-stop"] {
        let at = *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn {when}: {:?}", boxes.keys().collect::<Vec<_>>()));
        assert!(at.1 + at.3 <= height + 0.5, "{name} is inside the window {when}: {at:?} in a window {height} high");
    }
    let field = boxes["chat-field"];
    assert!(
        field.1 + field.3 + S2 <= pane_bottom + 0.5,
        "the field and the gap under it end inside the pane {when}: the field is {field:?} and the pane ends at {pane_bottom}"
    );
    let card = boxes["chat-ask-1"];
    assert!(card.1 + card.3 <= field.1 + 0.5, "the card ends over the field {when}: {card:?} over {field:?}");
    for name in buttons {
        let at = *boxes.get(*name).unwrap_or_else(|| panic!("{name} is drawn {when}: {:?}", boxes.keys().collect::<Vec<_>>()));
        // A button is the pill, `PILL` high (it was 28 until the three answers were one kind with the other foots): whole is as high as that.
        assert!(at.3 >= crate::chat_ui::PILL - 0.5, "{name} is whole {when}: {at:?}");
        assert!(at.1 >= card.1 - 0.5 && at.1 + at.3 <= card.1 + card.3 + 0.5, "{name} is inside the card {when}: {at:?} in {card:?}");
        assert!(at.1 + at.3 <= height + 0.5, "{name} is inside the window {when}: {at:?} in a window {height} high");
    }
}

#[gpui_kit::test]
fn an_open_card_with_a_diff_keeps_its_buttons_and_the_field_whole_in_the_least_window_and_its_middle_scrolls(cx: &mut TestAppContext) {
    let (_guard, handle) = in_the_app(cx, (560.0, 360.0), asking_to_edit());
    let boxes = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 560.0, 360.0)).unwrap();
    the_field_and_the_buttons_are_in_their_places(&boxes, 360.0, "in the least window", &BUTTONS);
    // The middle of the card is what gave way: it scrolls, so that the change it holds runs on under the buttons, and what shows of it is
    // still more than a line.
    let (card, code) = (boxes["chat-ask-1"], boxes["chat-ask-1-code"]);
    let foot = foot_top(&boxes, &BUTTONS);
    assert!(code.1 + code.3 > foot + 0.5, "the change runs on under the buttons: {code:?}, and they begin at {foot}");
    let view = foot - crate::design::card::GAP - code.1;
    assert!(view >= 36.0, "what shows of the change is more than a line or two: {view} from {code:?}");
    assert!(card.3 <= ask_card::cap_of(360.0, boxes["chat-field"].3) + 0.5, "the card is no taller than the window leaves it: {card:?}");
    // And the head is not cut off: the card begins inside the pane, under the bars over it. (It was also held to begin within a point of the pane's top; that pin of a gap is gone: the card
    // docks 6 points from the field since the gap of the place is `foot_card::GAP`, and the cap still counts the 8 it had, so a card as tall as the cap begins two points lower.)
    assert!(boxes["chat-ask-1"].1 >= OVER - 0.5, "the card begins inside the pane: {card:?}");
}

#[gpui_kit::test]
fn the_card_is_as_tall_as_it_was_where_it_fitted_and_gives_way_only_where_the_window_has_no_room_for_it(cx: &mut TestAppContext) {
    for (width, height) in [(400.0f32, 360.0f32), (560.0, 360.0), (640.0, 360.0), (560.0, 480.0), (560.0, 700.0)] {
        let (_guard, handle) = in_the_app(cx, (width, height), asking_to_edit());
        let when = format!("in a window of {width} x {height}");
        // What the card is by itself, in a window that is tall enough for any card, is what it was before it could give way.
        let natural = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, width, 1400.0)).unwrap()["chat-ask-1"];
        let boxes = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, width, height)).unwrap();
        the_field_and_the_buttons_are_in_their_places(&boxes, height, &when, &BUTTONS);
        let (card, code) = (boxes["chat-ask-1"], boxes["chat-ask-1-code"]);
        let (cap, foot) = (ask_card::cap_of(height, boxes["chat-field"].3), foot_top(&boxes, &BUTTONS));
        if natural.3 <= cap {
            assert!((card.3 - natural.3).abs() < 0.5, "the card is as tall as it is by itself, {} points, {when}: {card:?}", natural.3);
            assert!(code.1 + code.3 <= foot + 0.5, "and nothing of its middle scrolls {when}: {code:?}, the buttons begin at {foot}");
        } else {
            assert!(card.3 <= cap + 0.5, "the card is no taller than the pane has room for, {cap}, {when}: {card:?}");
            assert!(code.1 + code.3 > foot + 0.5, "and its middle scrolls {when}: {code:?}, the buttons begin at {foot}");
        }
    }
}

#[gpui_kit::test]
fn a_card_with_a_picture_keeps_its_buttons_and_the_field_whole_in_the_least_window_too(cx: &mut TestAppContext) {
    // A picture whose file is gone is the box of a line of words: the card is what its rows and its picture's words make it.
    let gone = chat::AskPicture { alt: "The page as it is now".into(), uri: "file:///no/such/place/gone.png".into(), data_uri: None };
    let said = vec![
        Event::User { text: "pick".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
        Event::Ask {
            id: 1,
            what: AskKind::Permission,
            title: "Run the tests?".into(),
            details: vec![Detail::Output("$ cargo test --release".into())],
            offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
            shape: chat::Shape { pictures: vec![gone], ..chat::Shape::default() },
        },
    ];
    let (_guard, handle) = in_the_app(cx, (560.0, 360.0), said);
    let boxes = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 560.0, 360.0)).unwrap();
    the_field_and_the_buttons_are_in_their_places(&boxes, 360.0, "of a card with a picture in the least window", &OFFERED);
}

#[gpui_kit::test]
fn a_question_of_many_rows_keeps_its_foot_and_the_field_whole_in_the_least_window_and_its_rows_scroll(cx: &mut TestAppContext) {
    // Nine rows and the row for words of one's own: a list that is taller than the pane has room for in the least window.
    let said = vec![
        Event::User { text: "pick".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
        Event::Ask {
            id: 1,
            what: AskKind::Question,
            title: "Which of the nine should we ship?".into(),
            details: vec![],
            offers: (1..=9).map(|n| format!("Option {n}")).collect(),
            shape: chat::Shape { head: Some("Need input".into()), free: Some("Other\u{2026}".into()), kept: true, ..Default::default() },
        },
    ];
    let (_guard, handle) = in_the_app(cx, (560.0, 360.0), said);
    let boxes = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 560.0, 360.0)).unwrap();
    // A question that is asked alone is answered by the press on a row, so its foot is the one door to leave it by.
    the_field_and_the_buttons_are_in_their_places(&boxes, 360.0, "of a question of nine rows in the least window", &["chat-ask-1-skip"]);
    let (first, last) = (boxes["chat-ask-1-0"], boxes["chat-ask-1-other"]);
    let foot = foot_top(&boxes, &["chat-ask-1-skip"]);
    assert!(first.1 + first.3 <= foot - crate::design::card::GAP + 0.5, "the first row is in view: {first:?}, and the view ends a gap over {foot}");
    assert!(last.1 + last.3 > foot + 0.5, "the last row runs on under the foot, so the rows scroll: {last:?}, and the foot begins at {foot}");
}
