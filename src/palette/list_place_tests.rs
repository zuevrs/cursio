//! The one search is a list that keeps its place and says what each row is doing: the rules of its lists, in logic. What the rows look like is not pinned here.

use super::*;

#[test]
fn the_chips_have_a_number_each_in_the_order_they_are_drawn_and_the_numbers_are_distinct() {
    let chips: Vec<Narrow> = Narrow::chips().collect();
    assert_eq!(chips.first(), Some(&Narrow::Commands), "the first chip is the first prefix");
    assert_eq!(chips.last(), Some(&Narrow::Help), "the help is the last chip");
    assert!(chips.iter().all(|narrow| *narrow == Narrow::Help || narrow.has_chip()), "every chip but the help is a prefix that has one: {chips:?}");
    // Where a window has Control and a number for the chips (a PC's is Go to tab's), each chip has its own keys and the tooltip and the key are one rule.
    assert_eq!(command_key::chips_by_number(), command_key::chip(0).is_some(), "the key is taken only where the tooltip says it");
    if command_key::chips_by_number() {
        let keys: Vec<&str> = (0..chips.len()).map(|place| command_key::chip(place).expect("a key for each chip")).collect();
        let mut once = keys.clone();
        once.sort_unstable();
        once.dedup();
        assert_eq!(once.len(), keys.len(), "no two chips share a key: {keys:?}");
    }
    assert_eq!(command_key::chip(chips.len() + 9), None, "a number past the chips picks none");
}

#[test]
fn a_heading_of_things_that_can_be_made_has_the_command_that_makes_one() {
    assert_eq!(heading_adds(goto::Kind::Tab.heading()), Some(Command::NewTab));
    assert_eq!(heading_adds(goto::Kind::Session.heading()), Some(Command::NewChat));
    assert_eq!(heading_adds(goto::Kind::Computer.heading()), Some(Command::AddComputer));
    for kind in [goto::Kind::Command, goto::Kind::File, goto::Kind::History, goto::Kind::Project, goto::Kind::Words, goto::Kind::Setup] {
        assert_eq!(heading_adds(kind.heading()), None, "{kind:?} has nothing to add");
    }
}

#[test]
fn only_the_pages_of_the_tabs_and_the_agents_pin_a_row() {
    assert_eq!(pinned_command(Narrow::Tabs), Some(Command::NewTab));
    assert_eq!(pinned_command(Narrow::Agents), Some(Command::NewChat));
    for narrow in [Narrow::All, Narrow::Commands, Narrow::Files, Narrow::History, Narrow::Help, Narrow::Words, Narrow::Settings, Narrow::Text] {
        assert_eq!(pinned_command(narrow), None, "{narrow:?}");
    }
}

#[cfg(feature = "offscreen")]
mod window_tests {
    use super::*;
    use crate::testkit::steps::press_keys as press;
    use crate::testkit::steps::settle;
    use crate::theme::Appearance;
    use gpui_kit::{AnyWindowHandle, TestAppContext};

    type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Palette>);

    /// The one search over three tabs and the two commands that make one, opened on `query`, with the keyboard in it.
    fn open_over(cx: &mut TestAppContext, tabs: Vec<Entry>, query: &str) -> Scene {
        let guard = crate::probe::lock_window();
        let (handle, palette) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                let mut entries = vec![Entry::command(Command::NewTab), Entry::command(Command::NewChat)];
                entries.extend(tabs);
                let go = Go { entries, sources: Sources::default(), recent: Vec::new(), query: query.to_string(), mono: "Menlo".into() };
                cx.new(|cx| Palette::new(go, Theme::new(Appearance::Dark), window, cx))
            })
            .expect("a window")
        });
        settle(cx, handle);
        cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.restored(window, cx))).expect("the window is open");
        settle(cx, handle);
        (guard, handle, palette)
    }

    fn three_tabs() -> Vec<Entry> {
        ["alpha build", "alpha test", "beta"].iter().enumerate().map(|(at, name)| Entry::tab(at, name, None)).collect()
    }

    fn open(cx: &mut TestAppContext, query: &str) -> Scene {
        open_over(cx, three_tabs(), query)
    }

    /// What is typed is these words, in place of what was.
    fn query(cx: &mut TestAppContext, handle: AnyWindowHandle, palette: &Entity<Palette>, text: &str) {
        cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.set_query(text, window, cx))).expect("the window is open");
        settle(cx, handle);
    }

    fn type_in(cx: &mut TestAppContext, handle: AnyWindowHandle, palette: &Entity<Palette>, text: &str) {
        cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.type_text(text, window, cx))).expect("the window is open");
        settle(cx, handle);
    }

    /// The row that is lit, and what the rows are.
    fn lit(cx: &mut TestAppContext, palette: &Entity<Palette>) -> usize {
        cx.update(|cx| palette.read(cx).lit_of().0)
    }

    fn rows(cx: &mut TestAppContext, palette: &Entity<Palette>) -> Vec<String> {
        cx.update(|cx| palette.read(cx).rows.iter().map(|row| row.entry.title.clone()).collect())
    }

    /// The same, with whether each row is pinned at the foot.
    fn pinned_rows(cx: &mut TestAppContext, palette: &Entity<Palette>) -> Vec<(String, bool)> {
        cx.update(|cx| palette.read(cx).rows.iter().map(|row| (row.entry.title.clone(), row.pinned)).collect())
    }

    /// What the field holds, what the mode is, what is searched for and what it is narrowed to.
    fn said(cx: &mut TestAppContext, palette: &Entity<Palette>) -> (String, Option<char>, String, Narrow) {
        cx.update(|cx| {
            let palette = palette.read(cx);
            (palette.field.read(cx).text().to_string(), palette.prefix, palette.typed(cx), palette.narrowed())
        })
    }

    #[gpui_kit::test]
    fn the_page_of_the_tabs_ends_on_the_row_that_makes_one_and_it_stays_there_whatever_is_typed(cx: &mut TestAppContext) {
        let (_guard, handle, palette) = open(cx, "#");
        let listed = pinned_rows(cx, &palette);
        assert_eq!(listed.len(), 4, "the three tabs and the row that makes one: {listed:?}");
        assert!(listed[..3].iter().all(|(_, pinned)| !pinned), "the tabs scroll: {listed:?}");
        assert_eq!(listed[3], (Command::NewTab.label().to_string(), true), "the way to make one is pinned at the foot: {listed:?}");
        type_in(cx, handle, &palette, "alpha");
        let listed = pinned_rows(cx, &palette);
        assert_eq!(listed.len(), 3, "the two tabs that have the word, and the pinned row: {listed:?}");
        assert!(listed[2].1 && !listed[0].1 && !listed[1].1, "{listed:?}");
        type_in(cx, handle, &palette, "zzzz");
        let listed = pinned_rows(cx, &palette);
        assert_eq!(listed, vec![(Command::NewTab.label().to_string(), true)], "no tab has the word: the way to make one is still there");
        assert_eq!(lit(cx, &palette), 0, "and it is lit, to be taken");
    }

    #[gpui_kit::test]
    fn the_page_of_the_agents_pins_a_thread_and_the_other_pages_pin_nothing(cx: &mut TestAppContext) {
        let (_guard, handle, palette) = open(cx, "@");
        let listed = pinned_rows(cx, &palette);
        assert_eq!(listed, vec![(Command::NewChat.label().to_string(), true)], "nothing to list, and a Thread to make: {listed:?}");
        for other in ["", "/", ">", "!"] {
            query(cx, handle, &palette, other);
            assert!(pinned_rows(cx, &palette).iter().all(|(_, pinned)| !pinned), "the page {other:?} pins nothing");
        }
    }

    #[gpui_kit::test]
    fn a_pinned_row_is_a_row_to_the_keys_down_goes_on_to_it_and_end_stops_at_the_last_that_scrolls(cx: &mut TestAppContext) {
        let (_guard, handle, palette) = open(cx, "#");
        press(cx, handle, "end");
        assert_eq!(lit(cx, &palette), 2, "End lights the last tab, not the row pinned under the list");
        press(cx, handle, "down");
        assert_eq!(lit(cx, &palette), 3, "Down goes on to the pinned row");
        press(cx, handle, "home");
        assert_eq!(lit(cx, &palette), 0, "Home lights the first row");
        type_in(cx, handle, &palette, "zzzz");
        press(cx, handle, "end");
        assert_eq!(lit(cx, &palette), 0, "with only the pinned row there is none else to end on");
    }

    #[gpui_kit::test]
    fn home_and_end_go_to_the_ends_of_the_list_with_words_typed_as_with_none(cx: &mut TestAppContext) {
        let (_guard, handle, palette) = open(cx, "");
        type_in(cx, handle, &palette, "alpha");
        let count = rows(cx, &palette).len();
        assert!(count >= 2, "the two tabs that have the word are listed: {count}");
        press(cx, handle, "end");
        assert_eq!(lit(cx, &palette), count - 1, "End lights the last row with words in the field");
        assert_eq!(said(cx, &palette).0, "alpha", "and the words are as they were");
        press(cx, handle, "home");
        assert_eq!(lit(cx, &palette), 0, "Home lights the first");
    }

    #[gpui_kit::test]
    fn control_and_a_number_puts_on_the_chip_that_has_it_and_the_same_number_again_lists_everything(cx: &mut TestAppContext) {
        // A PC's Control and a number is Go to tab, which the window binds: its chips have no number key, so there is nothing to press.
        if !command_key::chips_by_number() {
            return;
        }
        let (_guard, handle, palette) = open(cx, "alpha");
        for (place, narrow) in Narrow::chips().take(3).enumerate() {
            press(cx, handle, &format!("ctrl-{}", place + 1));
            let (field, prefix, typed, now) = said(cx, &palette);
            assert_eq!((now, prefix), (narrow, narrow.prefix()), "the chip number {} is on", place + 1);
            assert_eq!(field, "alpha", "the words that were typed stay");
            assert!(typed.ends_with("alpha"), "{typed:?}");
            press(cx, handle, &format!("ctrl-{}", place + 1));
            let (field, prefix, _, now) = said(cx, &palette);
            assert_eq!((now, prefix, field.as_str()), (Narrow::All, None, "alpha"), "the number again takes the chip off and lists everything");
        }
        let before = said(cx, &palette);
        press(cx, handle, "ctrl-9");
        assert_eq!(said(cx, &palette), before, "a number that no chip has does nothing");
    }

    #[gpui_kit::test]
    fn the_rest_of_the_word_follows_the_row_that_is_lit_and_goes_with_a_row_that_has_none(cx: &mut TestAppContext) {
        let tabs = vec![Entry::tab(0, "alpha", None), Entry::tab(1, "alto saxophone", None)];
        let (_guard, handle, palette) = open_over(cx, tabs, "");
        type_in(cx, handle, &palette, "al");
        let listed = rows(cx, &palette);
        let ghost = |cx: &mut TestAppContext| cx.update(|cx| palette.read(cx).ghost_tail(cx));
        let first = ghost(cx);
        assert_eq!(first, complete::tail("al", &listed[0]), "the first row is lit as the words are typed, and it finishes them: {listed:?}");
        assert!(first.is_some(), "the first row has a word that begins with what was typed: {listed:?}");
        let mut seen = vec![first];
        for at in 1..listed.len() {
            press(cx, handle, "down");
            assert_eq!(lit(cx, &palette), at);
            let now = ghost(cx);
            assert_eq!(now, complete::tail("al", &listed[at]), "the rest of the word is the lit row's: row {at} of {listed:?}");
            seen.push(now);
        }
        assert!(seen.iter().flatten().count() >= 2 && seen.windows(2).any(|pair| pair[0] != pair[1]), "two rows finish the word in two ways, and the light moved between them: {seen:?}");
    }

    #[gpui_kit::test]
    fn the_rest_of_the_word_that_the_first_row_has_is_offered_and_right_takes_it(cx: &mut TestAppContext) {
        let (_guard, handle, palette) = open(cx, "");
        type_in(cx, handle, &palette, "alp");
        assert_eq!(cx.update(|cx| palette.read(cx).ghost_tail(cx)), Some("ha".to_string()), "the first row says the word to its end");
        press(cx, handle, "right");
        assert_eq!(said(cx, &palette).0, "alpha", "Right typed the rest of the word");
        assert_eq!(cx.update(|cx| palette.read(cx).ghost_tail(cx)), None, "a word that is whole offers nothing more");
        type_in(cx, handle, &palette, " xyz");
        assert_eq!(cx.update(|cx| palette.read(cx).ghost_tail(cx)), None, "a word that no row has offers nothing");
    }

    #[gpui_kit::test]
    fn nothing_is_offered_where_the_only_row_is_the_one_pinned(cx: &mut TestAppContext) {
        let (_guard, handle, palette) = open(cx, "#");
        type_in(cx, handle, &palette, "zzzz");
        assert_eq!(cx.update(|cx| palette.read(cx).ghost_tail(cx)), None, "the row pinned is not what was being typed");
    }

    #[gpui_kit::test]
    fn a_tab_that_works_says_so_and_for_how_long_and_the_ages_that_tick_move_no_row(cx: &mut TestAppContext) {
        let working = Standing { look: crate::rail::Look::Working, held: Some(125), unseen: false, limit: false, sleep: None };
        let done = Standing { look: crate::rail::Look::Done, held: None, unseen: true, limit: false, sleep: None };
        let tabs = vec![Entry::tab(0, "alpha build", None).standing(working), Entry::tab(1, "alpha test", None).standing(done), Entry::tab(2, "beta", None)];
        let (_guard, handle, palette) = open_over(cx, tabs, "alpha");
        let said_now = cx.update(|cx| palette.read(cx).describe(cx));
        let working_says = format!("<{} {}>", crate::rail::Look::Working.word(), crate::sidebar::age(125));
        assert!(said_now.contains(&working_says), "the tab that works says it and how long: {said_now}");
        assert!(said_now.contains(&format!("<{}>", crate::rail::Look::Done.word())), "the tab that is done says it, with no age: {said_now}");
        let order = |cx: &mut TestAppContext| rows(cx, &palette);
        let before = order(cx);
        // A minute on: the same tab, the same row, one age older; and the tab that finished is told that it is not seen any more.
        let later = Standing { held: Some(185), ..working };
        cx.update(|cx| palette.update(cx, |palette, cx| palette.set_standings(&[(Choice::Tab(0), later), (Choice::Tab(1), Standing { unseen: false, ..done })], cx)));
        settle(cx, handle);
        let said_later = cx.update(|cx| palette.read(cx).describe(cx));
        assert!(said_later.contains(&format!("<{} {}>", crate::rail::Look::Working.word(), crate::sidebar::age(185))), "{said_later}");
        assert_eq!(order(cx), before, "the rows stand where they stood: nothing moves under a person who reads");
        // A tab that is not told of stands no more: no sign, no age.
        cx.update(|cx| palette.update(cx, |palette, cx| palette.set_standings(&[], cx)));
        let said_none = cx.update(|cx| palette.read(cx).describe(cx));
        assert!(!said_none.contains('<'), "no tab is said to work or to be done: {said_none}");
    }
    /// The tabs and the commands that make one, as the window gives them to the search after they were read.
    fn tabs_and_commands(tabs: Vec<Entry>) -> Vec<Entry> {
        let mut entries = vec![Entry::command(Command::NewTab), Entry::command(Command::NewChat)];
        entries.extend(tabs);
        entries
    }

    fn come(cx: &mut TestAppContext, handle: AnyWindowHandle, palette: &Entity<Palette>, entries: Vec<Entry>) {
        cx.update_window(handle, |_, _, cx| palette.update(cx, |palette, cx| palette.set_entries(entries, cx))).expect("the window is open");
        settle(cx, handle);
    }

    /// The search is open on a page whose rows are still being read (here the tabs page with no tab yet and its one pinned row) and the rows come while nobody has touched the light: the
    /// light is on the first row of what is there now, and Return takes it, not the row that happened to be lit when the first one was all there was.
    #[gpui_kit::test]
    fn rows_that_come_late_take_the_light_when_no_hand_has_moved_it(cx: &mut TestAppContext) {
        let (_guard, handle, palette) = open_over(cx, Vec::new(), "#");
        assert_eq!(rows(cx, &palette), [Command::NewTab.label().to_string()], "only the pinned way to make a tab is there at first");
        assert_eq!(lit(cx, &palette), 0);
        come(cx, handle, &palette, tabs_and_commands(three_tabs()));
        assert_eq!(rows(cx, &palette).len(), 4, "the three tabs and the pinned row: {:?}", rows(cx, &palette));
        assert_eq!(lit(cx, &palette), 0, "the light is on the first tab, not on the row that was lit when it was the only one");
    }

    /// A hand that moved the light keeps it: the rows that come are drawn around the row it is on, and no row moves under a person who reads.
    #[gpui_kit::test]
    fn rows_that_come_late_leave_the_light_on_the_row_a_hand_put_it_on(cx: &mut TestAppContext) {
        let (_guard, handle, palette) = open(cx, "#");
        cx.update_window(handle, |_, _, cx| palette.update(cx, |palette, cx| palette.step(1, cx))).expect("the window is open");
        settle(cx, handle);
        assert_eq!(lit(cx, &palette), 1, "a key moved the light to the second tab");
        let before = rows(cx, &palette)[1].clone();
        let mut more = three_tabs();
        more.push(Entry::tab(3, "gamma", None));
        come(cx, handle, &palette, tabs_and_commands(more));
        let after = rows(cx, &palette);
        assert_eq!(after[lit(cx, &palette)], before, "the light is still on the tab it was moved to: {after:?}");
    }

    /// What is typed after that is a new list, and the light starts on its first row again, as it always did.
    #[gpui_kit::test]
    fn a_new_word_puts_the_light_on_the_first_row_again_after_a_hand_moved_it(cx: &mut TestAppContext) {
        let (_guard, handle, palette) = open(cx, "#");
        cx.update_window(handle, |_, _, cx| palette.update(cx, |palette, cx| palette.step(1, cx))).expect("the window is open");
        type_in(cx, handle, &palette, "alpha");
        assert_eq!(lit(cx, &palette), 0, "the words found two tabs and the light is on the first");
        come(cx, handle, &palette, tabs_and_commands(three_tabs()));
        assert_eq!(lit(cx, &palette), 0, "and rows that come after that find no hand's choice to keep");
    }
}
