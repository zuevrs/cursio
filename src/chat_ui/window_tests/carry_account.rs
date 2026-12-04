//! `Switch account` after a rate limit (b219, `build55_carry_on_summary`). An account is a folder that an agent is given in its environment when it
//! is STARTED (`accounts::active_env`, read in `acp::cli::start_agent_mode`): a process that runs keeps the one it began with, so the press used to
//! change the store and say the failed turn again to the very process that had hit the limit, which ran as the old account all the same. Now
//! the press changes the store and asks the window to start the agent again, with the summary of the Thread in the field: the window's side of
//! it is `workspace::carry_summary_tests`, the process's side is `acp::cli`'s `a_running_agent_...` and the stand-in script `carry_on_gui.sh`.

use super::*;
use crate::chat::{Event, How};
use crate::sessions::Product;

#[gpui_kit::test]
fn switch_account_asks_for_a_new_agent_with_the_summary_and_says_nothing_to_the_one_that_hit_the_limit(cx: &mut TestAppContext) {
    // The window's own store is the person's real one: this test names its own for its thread, so it never reads or writes the real one.
    let store = crate::testkit::scratch::fresh("carry-account");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&store);
    let now = crate::limits::now();
    crate::accounts::add_in(&store, Product::Claude, "alpha", now).unwrap();
    crate::accounts::add_in(&store, Product::Claude, "beta", now).unwrap();
    crate::accounts::use_profile_in(&store, Product::Claude, "alpha", now).unwrap();

    let said = vec![
        Event::User { text: "Fix the build".into(), queued: false, files: Vec::new() },
        Event::Said { text: "I changed `src/lib.rs`.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
        Event::User { text: "Now the tests".into(), queued: false, files: Vec::new() },
        Event::Done { how: How::Failed, words: "rate_limit_error: 5-hour limit reached \u{b7} resets in 2h".into(), secs: 1 },
    ];
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, said);
    let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let listening = asked.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::CarryOn(text) = event {
                listening.borrow_mut().push(text.clone());
            }
        })
        .detach()
    });
    forget_told();

    cx.update(|cx| view.update(cx, |view, cx| view.switch_account_and_carry_on("beta".into(), cx)));

    let in_use = crate::testkit::accounts::active_profile_in(&store, Product::Claude, now).map(|info| info.profile);
    assert_eq!(in_use.as_deref(), Some("beta"), "the press changes the account that the NEXT agent is started with");
    let asked = asked.borrow();
    assert_eq!(asked.len(), 1, "the window is asked once to start the agent again: {asked:?}");
    let summary = &asked[0];
    assert!(summary.starts_with("This is a summary of an earlier session with Claude"), "{summary}");
    assert!(summary.contains("> Fix the build"), "what was asked first: {summary}");
    assert!(summary.contains("> Now the tests"), "what was asked when the limit came: {summary}");
    assert!(summary.contains("I changed `src/lib.rs`."), "what the agent said: {summary}");
    assert!(!summary.contains("5-hour limit") && !summary.contains("The last error"), "the limit that made the switch is not carried: {summary}");
    assert!(said_so().is_empty(), "nothing is said to the agent that runs as the old account, neither the failed turn nor the summary: {:?}", said_so());
}
