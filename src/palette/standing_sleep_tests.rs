//! A tab that sleeps has the crescent at the end of its row in the one search, where the sign and the age of its agent are, and is said as asleep and not as done: the rules of it, in logic. What the row looks like is not pinned here.

use super::*;
use crate::mark::Sleep;
use crate::rail::Look;

/// An agent that finished five minutes ago, and was looked at unless `unseen`.
fn finished(unseen: bool) -> Standing {
    Standing { look: Look::Done, held: Some(300), unseen, limit: false, sleep: None }
}

#[test]
fn a_tab_that_sleeps_is_said_by_the_word_of_its_sleep_and_not_by_the_stand_its_agent_had() {
    assert_eq!(finished(false).word(), Look::Done.word(), "a tab that is up says what its agent did");
    assert_eq!(Standing { sleep: Some(Sleep::Asleep), ..finished(false) }.word(), Sleep::Asleep.word());
    assert_eq!(Standing { sleep: Some(Sleep::Waking), ..finished(false) }.word(), Sleep::Waking.word());
    assert_ne!(Sleep::Asleep.word(), Look::Done.word(), "a Thread that was let go of is not read as a Thread that is done");
}

#[test]
fn a_tab_that_sleeps_stands_even_where_its_agent_has_nothing_to_tell() {
    assert_eq!(Standing::with_sleep(None, None), None, "a tab that is up, with no agent to tell, has no standing");
    let alone = Standing::with_sleep(None, Some(Sleep::Asleep)).expect("a tab that sleeps stands");
    assert_eq!((alone.sleep, alone.look, alone.held, alone.unseen, alone.limit), (Some(Sleep::Asleep), Look::Idle, None, false, false), "the crescent alone: no sign and no age");
    assert_eq!(
        Standing::with_sleep(Some(finished(true)), Some(Sleep::Waking)),
        Some(Standing { sleep: Some(Sleep::Waking), ..finished(true) }),
        "the sign and the age of the agent stay, and the sleep is added to them"
    );
    assert_eq!(Standing::with_sleep(Some(finished(false)), None), Some(finished(false)), "a tab that is up stands as its agent does");
}

#[cfg(feature = "offscreen")]
mod window_tests {
    use super::*;
    use crate::testkit::steps::settle;
    use crate::theme::Appearance;
    use gpui_kit::TestAppContext;

    #[gpui_kit::test]
    fn the_row_of_a_tab_that_sleeps_says_so_and_keeps_it_while_the_search_stays_open_until_the_tab_is_up(cx: &mut TestAppContext) {
        let asleep = Standing { sleep: Some(Sleep::Asleep), ..finished(false) };
        let tabs = vec![Entry::tab(0, "alpha build", None).standing(asleep), Entry::tab(1, "alpha test", None).standing(finished(false))];
        let _guard = crate::probe::lock_window();
        let (handle, palette) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                let go = Go { entries: tabs, sources: Sources::default(), recent: Vec::new(), query: "alpha".to_string(), mono: "Menlo".into() };
                cx.new(|cx| Palette::new(go, Theme::new(Appearance::Dark), window, cx))
            })
            .expect("a window")
        });
        settle(cx, handle);
        cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.restored(window, cx))).expect("the window is open");
        settle(cx, handle);
        let said_now = cx.update(|cx| palette.read(cx).describe(cx));
        let age = crate::sidebar::age(300);
        assert!(said_now.contains(&format!("<{} {age}>", Sleep::Asleep.word())), "the tab that sleeps says so, and for how long it has stood so: {said_now}");
        assert!(said_now.contains(&format!("<{} {age}>", Look::Done.word())), "the tab that is done and up says that: {said_now}");
        // A minute on, the search is told how the tabs stand again: the tab that sleeps still does, and its age has moved.
        let later = Standing { held: Some(360), ..asleep };
        cx.update(|cx| palette.update(cx, |palette, cx| palette.set_standings(&[(Choice::Tab(0), later), (Choice::Tab(1), finished(false))], cx)));
        settle(cx, handle);
        let said_later = cx.update(|cx| palette.read(cx).describe(cx));
        assert!(said_later.contains(&format!("<{} {}>", Sleep::Asleep.word(), crate::sidebar::age(360))), "the tab still sleeps: {said_later}");
        // It is brought back and is up: the row says what its agent did, as the other rows of tabs do.
        cx.update(|cx| palette.update(cx, |palette, cx| palette.set_standings(&[(Choice::Tab(0), Standing { sleep: None, ..later }), (Choice::Tab(1), finished(false))], cx)));
        settle(cx, handle);
        let said_up = cx.update(|cx| palette.read(cx).describe(cx));
        assert!(!said_up.contains(Sleep::Asleep.word()), "the tab is up, and the row says no more that it sleeps: {said_up}");
        assert!(said_up.contains(&format!("<{} {}>", Look::Done.word(), crate::sidebar::age(360))), "it says what its agent did: {said_up}");
    }
}
