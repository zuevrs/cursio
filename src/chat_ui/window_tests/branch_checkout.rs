//! `Checkout {branch}` on the line over the field that says the folder is on another branch than the Thread (b3288): the button takes the folder back to the Thread's branch where nothing
//! stands in the way, and where changes do the line asks what to do with them (`Stash`, `Commit`, `Discard`, which is asked twice, or `Cancel`), as Cursor's tray does. The window does the
//! git (`workspace/git_bar/checkout.rs`, tested there with a door of its own); these read what the line draws, what each press asks of the window, and what the Thread says of the answer.

use super::composer_row_window::{click, on_branch, step, thread_on};
use super::*;
use crate::chat_ui::{CheckoutAnswer, CheckoutWay};
use std::cell::RefCell;
use std::rc::Rc;

/// What the Thread asked of its window, in order: the branch and the way.
type Asked = Rc<RefCell<Vec<(String, CheckoutWay)>>>;

/// A Thread that was on `main` and whose folder somebody switched to `feature/other`, with the line drawn and what it asks of the window kept.
struct Drift {
    handle: AnyWindowHandle,
    terminal: Entity<Terminal>,
    view: Entity<ChatView>,
    now: Rc<RefCell<WhereNow>>,
    asked: Asked,
    _listening: gpui_kit::Subscription,
    // Last, so that it is let go of last: the next window of a test starts when the lock is free, and this one is taken down by then.
    _guard: WindowGuard,
}

impl Drift {
    fn new(cx: &mut TestAppContext) -> Drift {
        let (guard, handle, terminal, view, now) = thread_on(cx, "main", None);
        let asked: Asked = Rc::new(RefCell::new(Vec::new()));
        let kept = asked.clone();
        let listening = cx.update(|cx| {
            cx.subscribe(&view, move |_, event: &ChatEvent, _| {
                if let ChatEvent::Checkout { branch, way } = event {
                    kept.borrow_mut().push((branch.clone(), *way));
                }
            })
        });
        let drift = Drift { _guard: guard, handle, terminal, view, now, asked, _listening: listening };
        drift.drawn(cx);
        on_branch(&drift.now, "feature/other");
        let boxes = drift.drawn(cx);
        assert!(boxes.contains_key("chat-where-notice"), "the line is there: {:?}", names_with(&boxes, "chat-"));
        drift
    }

    fn drawn(&self, cx: &mut TestAppContext) -> Boxes {
        step(cx, self.handle, |window, cx| drawn_at(window, cx, 860.0))
    }

    fn click(&self, cx: &mut TestAppContext, name: &str) {
        click(cx, self.handle, name);
    }

    /// What the window answers.
    fn answer(&self, cx: &mut TestAppContext, what: CheckoutAnswer) {
        self.view.update(cx, |view, cx| view.checkout_answer(what, cx));
    }

    /// The notes of the window's own in the Thread, with whether each is red.
    fn notes(&self, cx: &mut TestAppContext) -> Vec<(String, bool)> {
        cx.update(|cx| {
            let log = self.terminal.read(cx).chat().expect("a conversation");
            log.items.iter().filter_map(|item| if let Item::Note { text, bad } = item { Some((text.clone(), *bad)) } else { None }).collect()
        })
    }
}

#[gpui_kit::test]
fn the_line_has_checkout_for_the_branch_the_thread_is_on_and_a_press_asks_the_window_once(cx: &mut TestAppContext) {
    let drift = Drift::new(cx);
    let boxes = drift.drawn(cx);
    assert!(boxes.contains_key("chat-where-checkout"), "the way back is a button of the line: {:?}", names_with(&boxes, "chat-where"));
    assert!(boxes.contains_key("chat-where-notice-code"), "and the two names are still there: {:?}", names_with(&boxes, "chat-where"));
    assert!(!boxes.contains_key("chat-where-stash") && !boxes.contains_key("chat-where-discard"), "no question while nothing stands in the way: {:?}", names_with(&boxes, "chat-where"));
    // A double press, before the window has answered: one ask, for the Thread's branch.
    drift.click(cx, "chat-where-checkout");
    drift.click(cx, "chat-where-checkout");
    assert_eq!(*drift.asked.borrow(), [("main".to_string(), CheckoutWay::Plain)], "the first press goes plain, and once");
    // The folder is on the Thread's branch again, as the window's next look says, and the line has nothing to say.
    on_branch(&drift.now, "main");
    drift.answer(cx, CheckoutAnswer::Went(String::new()));
    let gone = drift.drawn(cx);
    assert!(!gone.contains_key("chat-where-notice") && !gone.contains_key("chat-where-checkout"), "{:?}", names_with(&gone, "chat-where"));
}

#[gpui_kit::test]
fn changes_in_the_way_make_the_line_ask_and_each_answer_goes_with_its_way(cx: &mut TestAppContext) {
    let drift = Drift::new(cx);
    drift.click(cx, "chat-where-checkout");
    drift.answer(cx, CheckoutAnswer::InTheWay(2));
    let asking = drift.drawn(cx);
    for name in ["chat-where-stash", "chat-where-commit", "chat-where-discard", "chat-where-cancel"] {
        assert!(asking.contains_key(name), "{name}: {:?}", names_with(&asking, "chat-where"));
    }
    assert!(!asking.contains_key("chat-where-checkout"), "the line asks and has no Checkout beside it: {:?}", names_with(&asking, "chat-where"));
    // Cancel gives the line back as it was, and asks nothing of the window.
    drift.click(cx, "chat-where-cancel");
    let back = drift.drawn(cx);
    assert!(back.contains_key("chat-where-checkout") && !back.contains_key("chat-where-stash"), "{:?}", names_with(&back, "chat-where"));
    assert_eq!(drift.asked.borrow().len(), 1, "only the first press asked: {:?}", drift.asked.borrow());
    // Stash and Commit go with their way; a refusal gives the button back.
    for (name, way) in [("chat-where-stash", CheckoutWay::Stash), ("chat-where-commit", CheckoutWay::Commit)] {
        drift.click(cx, "chat-where-checkout");
        drift.answer(cx, CheckoutAnswer::InTheWay(2));
        drift.drawn(cx);
        drift.click(cx, name);
        assert_eq!(drift.asked.borrow().last(), Some(&("main".to_string(), way)), "{name}");
        drift.answer(cx, CheckoutAnswer::Failed("Git does not know who you are.".to_string()));
        assert!(drift.drawn(cx).contains_key("chat-where-checkout"), "{name}: the button is back after a refusal");
    }
}

#[gpui_kit::test]
fn discard_is_asked_twice_before_the_changes_are_thrown_away(cx: &mut TestAppContext) {
    let drift = Drift::new(cx);
    drift.click(cx, "chat-where-checkout");
    drift.answer(cx, CheckoutAnswer::InTheWay(3));
    drift.drawn(cx);
    let before = drift.asked.borrow().len();
    drift.click(cx, "chat-where-discard");
    assert_eq!(drift.asked.borrow().len(), before, "the first press throws nothing away and asks nothing of the window");
    let sure = drift.drawn(cx);
    assert!(
        sure.contains_key("chat-where-discard") && sure.contains_key("chat-where-cancel") && !sure.contains_key("chat-where-stash"),
        "the second question has two buttons: {:?}",
        names_with(&sure, "chat-where")
    );
    drift.click(cx, "chat-where-discard");
    assert_eq!(drift.asked.borrow().last(), Some(&("main".to_string(), CheckoutWay::Discard)), "the second press goes");
}

#[gpui_kit::test]
fn what_was_done_with_the_changes_and_what_went_wrong_are_notes_of_the_thread(cx: &mut TestAppContext) {
    let drift = Drift::new(cx);
    drift.answer(cx, CheckoutAnswer::Went("Put the changes aside and switched to main".to_string()));
    drift.answer(cx, CheckoutAnswer::Failed("Git does not know who you are.".to_string()));
    drift.answer(cx, CheckoutAnswer::Went(String::new()));
    drift.drawn(cx);
    assert_eq!(
        drift.notes(cx),
        [("Put the changes aside and switched to main".to_string(), false), ("Git does not know who you are.".to_string(), true)],
        "a quiet note for what was done, a red one for a refusal, and none for a plain switch"
    );
}
