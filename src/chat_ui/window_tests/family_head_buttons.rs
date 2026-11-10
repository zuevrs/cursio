//! The head of the roster over a Manager's field (`build214` t1): while its list is shut it names the question that was asked last, and while it is open it says the counts.
//! A real window of GPUI's test context; the window is told the roster by hand and no agent runs.

use super::composer_and_bar::frames_of;
use super::foot_height::frames_with_card;
use super::mentions_and_drafts::click_on;
use super::*;
use crate::family::{Bar, Kin};
use crate::rail::Look;
use std::rc::Rc;

fn kin(pane: u32, name: &str, look: Look, said: Option<&str>) -> Kin {
    Kin { pane, name: name.into(), look, said: said.map(str::to_string), offers: None, how: None, mark: None, held: None }
}

fn tell(view: &Entity<ChatView>, kids: Vec<Kin>, cx: &mut App) {
    let bar = Bar::new(kids, None);
    view.update(cx, |view, cx| {
        view.set_family_source(Rc::new(move |_| bar.clone()));
        cx.notify();
    });
}

fn size_to(window: &mut Window, cx: &mut App, width: f32) {
    window.resize(gpui_kit::size(px(width), px(900.0)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
}

fn words_of_the_head(view: &Entity<ChatView>, cx: &mut App) -> String {
    let lines = view.read(cx).family_describe(cx);
    lines.iter().find_map(|line| line.strip_prefix("family bar: ")).unwrap_or_default().to_string()
}

#[gpui_kit::test]
fn a_shut_list_names_who_asked_last_and_what_and_the_open_list_says_the_counts(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        let mut reviewer = kin(4, "reviewer", Look::Waiting, Some("Run the tests before I merge?"));
        reviewer.held = Some(20);
        tell(&view, vec![reviewer, kin(5, "fixer", Look::Error, Some("Build failed")), kin(6, "builder", Look::Working, None)], cx);
        frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        assert_eq!(words_of_the_head(&view, cx), "3 agents started \u{b7} 1 working, 1 needs you, 1 failed");
        // The head is pressed: the list is shut and the head says whose question waits.
        click_on(window, cx, "chat-family-pill");
        frames_of(window, cx);
        assert_eq!(words_of_the_head(&view, cx), "3 agents started \u{b7} reviewer asks: Run the tests before I merge?");
        // The same press opens the list again, and the head is the counts.
        click_on(window, cx, "chat-family-pill");
        frames_of(window, cx);
        assert_eq!(words_of_the_head(&view, cx), "3 agents started \u{b7} 1 working, 1 needs you, 1 failed");
    })
    .unwrap();
}
