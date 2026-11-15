//! The card of a computer that cannot be reached, read as the window draws it: how much of the line of why the card's three lines hold, and that the
//! exit that ends the line (` (exit 255)`, the one thing a person looks for in it) is on the card whatever the length of the line.
//!
//! The text system of a window test lays a letter out 0.6 of the size wide, as a monospaced face does, which is wider than the face on screen (the
//! card counts 46 letters for a line, `rail::lines_of`). What it holds here is therefore the least that the card holds, and a line whose exit is
//! on the card here is on it on screen. `--nocapture` shows the table that the test builds.

use super::*;

/// The line that `shell::watching::why_of` makes of `letters` letters in all: plain words, then ` (exit 255)`.
fn why_of_letters(letters: usize) -> String {
    let exit = " (exit 255)";
    let said = "the session server there did not answer within fifteen seconds so nothing could be asked of it ";
    let mut words: Vec<char> = said.chars().cycle().take(letters - exit.chars().count()).collect();
    if let Some(last) = words.last_mut().filter(|last| **last == ' ') {
        *last = 'x';
    }
    format!("{}{exit}", words.into_iter().collect::<String>())
}

/// The entry that the rail has for a computer whose two last asks failed with `said`, made as the watch makes it.
fn entry_of(said: &str) -> Agent {
    let now = std::time::Instant::now();
    let mut watch = crate::farwatch::Watch::new("devbox", now);
    for _ in 0..crate::farwatch::UNREACHABLE_AFTER {
        watch.answered(Err(said.to_string()), now);
    }
    watch.gone(now).expect("two asks that failed are a computer that cannot be reached")
}

/// What the card draws of `text` in `lines` lines of `width` points at 12.5 points: the cut that the element makes of a wrapped and clamped text,
/// by the same call of the text system.
fn drawn_of(cx: &mut App, window: &Window, text: &str, lines: usize, width: f32) -> String {
    let style = window.text_style();
    let text = SharedString::from(text.to_string());
    let runs = vec![style.to_run(text.len())];
    let mut wrapper = cx.text_system().line_wrapper(style.font(), px(12.5));
    let (shown, _) = wrapper.truncate_wrapped_line(text, px(width), lines, "\u{2026}", &runs, gpui_kit::TruncateFrom::End);
    shown.to_string()
}

#[gpui_kit::test]
fn the_exit_that_ends_the_why_of_a_computer_is_on_its_card_as_drawn_for_a_line_of_any_length(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::test::TestWindowExt as _;
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let state = cx.new(|_| RailState {
        theme: Theme::new(crate::theme::Appearance::Dark),
        mono: "Menlo".into(),
        agents: Vec::new(),
        card: None,
        side: Side::Right,
        tucked: false,
        peek: None,
    });
    let handle = cx.update(|cx| {
        gpui_kit::init(cx);
        let (handle, _view) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| CardView::new(state.clone(), window, cx))
        })
        .expect("a window");
        handle
    });
    // Plain words, many more than three lines hold: what is left of them is what the three lines hold.
    let plain = "the session server there did not answer within fifteen seconds so nothing could be asked of it ".repeat(4);
    let (mut table, mut lost, mut over) = (Vec::new(), Vec::new(), Vec::new());
    for letters in [100, 115, 130, 140] {
        let why = why_of_letters(letters);
        let card = plain_card(entry_of(&why));
        let height = rail::card_height(&card);
        state.update(cx, |state, cx| {
            state.agents = vec![card.agent.clone()];
            state.card = Some(card.clone());
            cx.notify();
        });
        let (said, shown, held, at) = cx
            .update_window(handle, |_, window, cx| {
                window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(height as f32)));
                window.bounds_changed(cx);
                crate::probe::forget_named("rail-");
                window.render_frame(cx);
                let seen = drawn(window, cx, &["rail-card-said"]);
                let at = seen.of("rail-card-said");
                let said = rail::said_of(&card).expect("the card says why");
                // The bar and the gap beside the words take 12 points of the row.
                let width = at[2] - 12.0;
                let shown = drawn_of(cx, window, &said, rail::lines_of(&said, rail::SAID_LINES), width);
                let held = drawn_of(cx, window, &plain, rail::SAID_LINES, width).chars().count() - 1;
                (said, shown, held, at)
            })
            .unwrap();
        // The card is as many lines tall as it counted.
        assert!(is(at[3], LINE * rail::lines_of(&said, rail::SAID_LINES) as f64), "{letters}: {at:?}");
        let end: String = shown.chars().rev().take(24).collect::<Vec<_>>().into_iter().rev().collect();
        table.push(format!("a why of {letters} letters: {} said, the three lines hold {held}, and the drawn text ends in {end:?}", said.chars().count()));
        if !shown.contains(" (exit 255)") {
            lost.push(letters);
        }
        if said.chars().count() > rail::SAID_ROOM {
            over.push(letters);
        }
    }
    eprintln!("{table:#?}");
    assert!(lost.is_empty(), "the exit is not on the card for a why of {lost:?} letters: {table:#?}");
    assert!(over.is_empty(), "the card says more than its {} letters of room for a why of {over:?} letters: {table:#?}", rail::SAID_ROOM);
    rail::clear_slot_controls();
}
