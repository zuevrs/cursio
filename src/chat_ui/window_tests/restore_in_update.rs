//! A Thread that the window puts back (`Workspace::replace_chat_in_pane`: a Worktree made for the first message, a switch of the agent, `Try again`, a fork) is given what the old one held while the
//! window is being updated, and what the field says of whom the Thread is with is read from that same window: that read has to wait until the update is over, or the program stops.

use super::*;
use crate::chat_ui::Addressee;
use std::cell::Cell;
use std::rc::Rc;

#[gpui_kit::test]
fn a_thread_that_an_update_puts_back_asks_that_update_nothing_until_it_is_over_and_then_says_whom_it_is_with(cx: &mut TestAppContext) {
    let hello = vec![Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, hello);
    // The window, as far as the Thread is concerned: the entity whose update puts the Thread back, and which the answer to whom the Thread is with is read from.
    let window_is = cx.update(|cx| cx.new(|_| Addressee { name: "ada".into(), role: None, project: Some("cursio".into()), avatar: crate::mark::GLYPHS[0].1 }));
    let asked = Rc::new(Cell::new(0u32));
    cx.update(|cx| {
        let (from, asked) = (window_is.clone(), asked.clone());
        view.update(cx, |chat, _| {
            chat.set_addressee_source(Rc::new(move |cx: &gpui_kit::App| {
                asked.set(asked.get() + 1);
                Some(from.read(cx).clone())
            }))
        });
    });
    let before = cx
        .update_window(handle, |_, window, cx| {
            let before = asked.get();
            window_is.update(cx, |_, cx| {
                view.update(cx, |chat, cx| {
                    let carry = chat.carry_over(cx);
                    chat.restore_after_restart(carry, None, window, cx);
                });
                assert_eq!(asked.get(), before, "nothing is asked of the window while it is being updated");
            });
            before
        })
        .unwrap();
    cx.run_until_parked();
    assert!(asked.get() > before, "the field asks once that update is over");
    let says = cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        view.read(cx).says.clone()
    });
    assert!(says.is_ok_and(|says| says.contains("ada")), "and the empty field names whom the Thread is with");
}
