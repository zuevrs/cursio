//! A title that did not change costs the window nothing (the idle guard of the walks' pack, build257 item 4). A program that says the same title again (a shell at every prompt, an agent at every
//! turn) made the window read the pane's name, save its layout and draw the whole window again each time, for a name that was the one on the screen already.

use super::*;

/// What a window would hear and draw for the pane: how many times it was told its title, and how many times it was asked to draw it again.
#[derive(Default)]
struct Heard {
    titles: usize,
    redraws: usize,
}

fn listening(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Entity<Heard> {
    cx.update(|cx| {
        cx.new(|cx: &mut Context<Heard>| {
            cx.subscribe(terminal, |heard: &mut Heard, _, event: &TerminalEvent, _| {
                if matches!(event, TerminalEvent::Title) {
                    heard.titles += 1;
                }
            })
            .detach();
            cx.observe(terminal, |heard: &mut Heard, _, _| heard.redraws += 1).detach();
            Heard::default()
        })
    })
}

fn told(cx: &mut TestAppContext, heard: &Entity<Heard>) -> (usize, usize) {
    cx.update(|cx| {
        let heard = heard.read(cx);
        (heard.titles, heard.redraws)
    })
}

#[gpui_kit::test]
fn a_title_that_the_pane_has_already_is_no_news_for_the_window(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7701, cx);
    let heard = listening(cx, &terminal);
    titled(cx, &terminal, "make test");
    assert_eq!(told(cx, &heard), (1, 1), "a new title is told once and the pane is drawn again");
    for _ in 0..5 {
        titled(cx, &terminal, "make test");
    }
    assert_eq!(told(cx, &heard), (1, 1), "the same title said again is not told, and nothing is drawn for it");
    assert_eq!(title_of(cx, &terminal).as_deref(), Some("make test"), "the pane has the title it had");
    titled(cx, &terminal, "make check");
    assert_eq!(told(cx, &heard), (2, 2), "another title is news");
    handle(cx, &terminal, Incoming::Pty(PtyEvent::ResetTitle));
    assert_eq!(told(cx, &heard), (3, 3), "a title taken away is news");
    assert_eq!(title_of(cx, &terminal), None);
    handle(cx, &terminal, Incoming::Pty(PtyEvent::ResetTitle));
    assert_eq!(told(cx, &heard), (3, 3), "and taking away a title that is not there is not");
}

#[gpui_kit::test]
fn the_same_title_in_a_batch_with_something_else_still_draws_the_pane(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7702, cx);
    titled(cx, &terminal, "make test");
    let heard = listening(cx, &terminal);
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.handle_events(vec![Incoming::Pty(PtyEvent::Title("make test".to_string())), Incoming::Pty(PtyEvent::Bell)], cx)));
    cx.run_until_parked();
    assert_eq!(told(cx, &heard).0, 0, "the title is not told again");
    assert_eq!(told(cx, &heard).1, 1, "but the bell in the same batch changed the pane, and it is drawn");
}
