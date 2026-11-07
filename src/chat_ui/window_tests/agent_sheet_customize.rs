//! Customize from a Thread (`build172_customize_one_place`, C6): the button in the head of an agent's sheet, which opens Customize narrowed to
//! that agent and puts the sheet away, and `Manage skills...` at the foot of the `/` menu, which opens it on the Skills pill for the Thread's agent.
//! The files of the sheet are a throwaway home's (`agent_sheet::test_home`): no test reads the home of the person who runs it, and no agent runs.

use super::agent_sheet::{boxed, is_open, names, open, resize, thread_of};
use super::menus_and_slash::{claude_settings, slash_window};
use super::omp_sheet_kit::click;
use super::*;
use crate::agent_sheet::test_home::TestHome;
use crate::vendors::customize::Kind;
use std::cell::RefCell;
use std::rc::Rc;

type Asked = Rc<RefCell<Vec<(Option<Kind>, Option<crate::vendors::VendorId>)>>>;

/// What the Thread asks of the window for Customize: the pill and the agent, in the order they were asked.
fn asked_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Asked, gpui_kit::Subscription) {
    let asked: Asked = Rc::new(RefCell::new(Vec::new()));
    let kept = asked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::Customize(sort, agent) = event {
                kept.borrow_mut().push((*sort, *agent));
            }
        })
    });
    (asked, listening)
}

#[gpui_kit::test]
fn the_head_of_the_sheet_has_a_button_that_puts_it_away_and_asks_for_customize_narrowed_to_that_agent(cx: &mut TestAppContext) {
    let home = TestHome::new("sheet-customize");
    home.write(".codex/config.toml", "model = \"gpt-5\"\n");
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    let (asked, _listening) = asked_of(cx, &view);
    resize(cx, handle, 990.0, 700.0);
    open(cx, handle, &view);
    assert!(names(cx, handle).iter().any(|name| name == "agent-customize"), "the head has the button: {:?}", names(cx, handle));
    // It sits in the head, after the title and before the cross.
    let (x, y, width, _) = boxed(cx, handle, "agent-customize");
    let (title_x, title_y, ..) = boxed(cx, handle, "agent-title");
    let (close_x, close_y, ..) = boxed(cx, handle, "agent-close");
    assert!(x > title_x && x + width <= close_x + 0.5, "{x} {width}: between the title at {title_x} and the cross at {close_x}");
    assert!((y - title_y).abs() < 40.0 && (y - close_y).abs() < 8.0, "in the head's row: {y} {title_y} {close_y}");
    click(cx, handle, "agent-customize");
    assert!(!is_open(cx, handle, &view), "the sheet is put away");
    assert_eq!(*asked.borrow(), [(None, Some(crate::vendors::VendorId::Codex))], "no pill, and the agent whose sheet it was");
}

/// With the button beside it the head of every sheet is still the name over ONE line: `What it starts with, read from its own files.` has the room beside
/// `Customize...` on the narrowest card that has the button (`CUSTOMIZE_FROM`), whichever of the seven it is. The head was a line of 54 at 520 points when
/// the button, with the agent's name in it, was drawn on a card of 488, and for Claude Code on a card of 600.
#[gpui_kit::test]
fn the_head_with_the_button_is_still_a_name_over_one_line_for_each_of_the_seven(cx: &mut TestAppContext) {
    let home = TestHome::new("sheet-customize-seven");
    for who in ["Claude Code", "Codex", "Cursor Agent", "OpenCode", "pi", "Gemini CLI", "dsh"] {
        let (_guard, handle, _terminal, view) = thread_of(cx, who, &home);
        // The pane is 32 wider than the card (a margin of 16 each side): the card is 568 here, which is the narrowest that has the button.
        resize(cx, handle, 600.0, 700.0);
        open(cx, handle, &view);
        assert!(names(cx, handle).iter().any(|name| name == "agent-customize"), "{who}: the head has the button at 600");
        let (_, _, _, title_h) = boxed(cx, handle, "agent-title");
        let one_line = crate::design::card::HEAD_LINE + 2.0 + crate::design::card::SUB_LINE;
        assert!((title_h - one_line).abs() < 1.0, "{who}: the name is over one line, {one_line}: {title_h}");
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.close_settings(window, cx))).unwrap();
    }
}

#[gpui_kit::test]
fn a_pane_too_narrow_for_the_button_has_none_and_the_palette_has_the_row(cx: &mut TestAppContext) {
    let home = TestHome::new("sheet-customize-narrow");
    home.write(".codex/config.toml", "model = \"gpt-5\"\n");
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    resize(cx, handle, 420.0, 700.0);
    open(cx, handle, &view);
    let drawn = names(cx, handle);
    assert!(drawn.iter().any(|name| name == "agent-title") && !drawn.iter().any(|name| name == "agent-customize"), "{drawn:?}");
    // The command that it stands for is in the palette's table, under its own words (`Command::OpenCustomize`).
    assert!(crate::palette::Command::ALL.iter().any(|command| command.title() == "Customize agents..."));
}

#[gpui_kit::test]
fn the_slash_menu_has_manage_skills_at_its_foot_and_it_opens_customize_on_skills_for_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    let (asked, _listening) = asked_of(cx, &view);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/mod", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    assert!(crate::probe::all().contains("chat-offers:") && crate::probe::all().contains("chat-offers-manage:"), "the foot of the list has the link");
    // The link is in the list's foot line, on the right, and the keys' hint is still there on the left.
    let (list_x, list_y, list_w, list_h) = boxed(cx, handle, "chat-offers");
    let (x, y, width, _) = boxed(cx, handle, "chat-offers-manage");
    assert!(x >= list_x && x + width <= list_x + list_w + 0.5 && y > list_y + list_h * 0.5 && y < list_y + list_h, "{x} {y} {width} in {list_x} {list_y} {list_w} {list_h}");
    click(cx, handle, "chat-offers-manage");
    let who = cx.update(|cx| terminal.read(cx).chat().map(|chat| chat.who.clone()).unwrap_or_default());
    let agent = crate::vendors::by_name(&who);
    assert!(agent.is_some(), "the Thread's agent is one that the cards know: {who}");
    assert_eq!(*asked.borrow(), [(Some(Kind::Skills), agent)]);
    assert!(cx.update(|cx| view.read(cx).offers().is_none()), "the menu is done with");
}

#[gpui_kit::test]
fn the_menu_of_files_has_no_such_link(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("look at @", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    assert!(cx.update(|cx| view.read(cx).offers().is_some()), "the list of what can be mentioned is open");
    assert!(crate::probe::all().contains("chat-offers:") && !crate::probe::all().contains("chat-offers-manage:"), "only the `/` menu names skills");
}
