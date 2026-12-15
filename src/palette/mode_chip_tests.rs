//! The one search says its mode ONCE: the chip at the left of the field names it, and the character that was typed to get there (`>`, `@`, `#` ...) is not left in the field next to it.
//! What is searched for, what a script reads back and what the window keeps for the next time are still the character and the words together, and every key that meant something
//! with the character in the field still does: typed first it enters the mode, Backspace in a field with nothing in it leaves it. The list that goes with it ends on a whole row.

use super::*;

/// The rows of a list of `rows` rows with a heading over the rows at `heads_at`.
fn stops_of(rows: usize, heads_at: &[usize]) -> Vec<f32> {
    let lines: Vec<Line> = (0..rows).map(|at| heading(heads_at.contains(&at).then_some("Group"))).collect();
    row_stops(&lines)
}

/// A row with nothing but the heading it begins a group under.
fn heading(group: Option<&'static str>) -> Line {
    Line {
        group,
        title: SharedString::from("row"),
        ranges: Vec::new(),
        detail: None,
        detail_ranges: Vec::new(),
        icon: assets::ZAP,
        urgent: false,
        tint: None,
        standing: false,
        dim: false,
        label: false,
        words: false,
        mono: false,
        path: false,
        text: false,
        swatch: None,
        trailing: Trailing::None,
        state: None,
        pinned: false,
        probe: String::new(),
        tip: None,
        command: None,
    }
}

#[test]
fn a_mode_is_cut_from_its_words_for_the_chip() {
    assert_eq!(mode_of(">split"), Some(('>', "split")));
    assert_eq!(mode_of("  @agent"), Some(('@', "agent")), "a blank before the character is not kept, as `goto::split` does not count it");
    assert_eq!(mode_of("?"), Some(('?', "")));
    assert_eq!(mode_of("? "), Some(('?', " ")), "the help is a mode while only blanks follow it");
    assert_eq!(mode_of("?help"), None, "the help is a mode only while nothing follows it");
    assert_eq!(mode_of("split"), None);
    assert_eq!(mode_of("set bell"), None, "`set ` is words that a person types, not a character");
    assert_eq!(mode_of(""), None);
    // Every character that `goto::split` takes for a mode is cut off, and the rest still makes the same mode of it.
    for narrow in Narrow::PREFIXED {
        let mark = narrow.prefix().expect("a prefix");
        let typed = format!("{mark}abc");
        let (cut, words) = mode_of(&typed).expect("it is cut");
        assert_eq!(cut, mark);
        assert_eq!(goto::split(&format!("{cut}{words}")), (narrow, "abc"), "{narrow:?}");
    }
}

#[test]
fn a_list_ends_on_a_whole_row_at_every_length_and_in_every_window() {
    for rows in 0..40 {
        for heads_at in [&[][..], &[0], &[0, 3], &[0, 5, 11], &[2]] {
            let stops = stops_of(rows, heads_at);
            for height in [290.0_f32, 420.0, 500.0, 541.0, 700.0, 800.0, 1080.0] {
                for prefixes in [false, true] {
                    let list = list_shown(&stops, height, prefixes, 0.0);
                    let rests_on_a_row = stops.iter().any(|stop| (controls::SM + stop - list).abs() < 0.01);
                    let holds_all = stops.last().is_none_or(|last| (last + 2.0 * controls::SM - list).abs() < 0.01);
                    assert!(
                        rests_on_a_row || holds_all,
                        "{rows} rows with headings at {heads_at:?} in a window {height} high (prefixes {prefixes}): the list is {list} tall and its rows end at {stops:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_long_list_shows_the_same_rows_whatever_headings_are_among_them_and_a_short_one_shows_all() {
    for heads_at in [&[][..], &[0], &[0, 3], &[0, 5, 11]] {
        let stops = stops_of(60, heads_at);
        let list = list_height(&stops);
        let in_sight = stops.iter().take_while(|stop| controls::SM + **stop <= list + 0.01).count();
        assert_eq!(in_sight, IN_SIGHT, "headings at {heads_at:?}: the rows in sight are whole ones");
        // Rows and the room round them when there are few: nothing is cut and nothing is left to scroll to.
        let few = stops_of(3, heads_at);
        assert_eq!(list_height(&few), few[2] + 2.0 * controls::SM);
    }
    assert!(list_height(&stops_of(2, &[])) < list_height(&stops_of(3, &[])), "a row more is a row taller");
    assert!(list_height(&stops_of(3, &[0])) > list_height(&stops_of(3, &[])), "a heading adds to a short list");
}

#[test]
fn a_low_window_keeps_the_foot_of_the_card_inside_it_and_a_roomy_one_keeps_the_whole_list() {
    let stops = stops_of(100, &[0, 5]);
    // The heights where the foot of the card stood under the window's edge (700 x 500 by 20 points, 1200 x 420 by 89, 800 x 290 by 216), with the prefixes under the field and without.
    for height in [290.0_f32, 420.0, 500.0, 541.0, 560.0, 700.0, 800.0, 1080.0] {
        for prefixes in [false, true] {
            let list = list_shown(&stops, height, prefixes, 0.0);
            let bottom = card_top(height) + card_apart(prefixes) + list;
            assert!(bottom + controls::LG <= height + 0.01, "at {height} high (prefixes {prefixes}) the card ends at {bottom}");
            assert!(list >= controls::SM + stops[1] && list <= list_height(&stops), "at {height} high the list is {list}");
        }
    }
    // With room it is the list that `list_height` says, so a window of the usual size does not change, and a short list is as short as it was.
    assert_eq!(list_shown(&stops, 1080.0, true, 0.0), list_height(&stops));
    let two = stops_of(2, &[]);
    assert_eq!(list_shown(&two, 290.0, true, 0.0), list_height(&two));
    // A window too low for any of this still gives the list two whole rows, which say that it is a list.
    assert_eq!(list_shown(&stops, 100.0, true, 0.0), controls::SM + stops[1]);
}

#[cfg(feature = "offscreen")]
mod window_tests {
    use super::*;
    use crate::theme::Appearance;

    /// The one search with some tabs and commands to find, opened on `query`.
    fn open(cx: &mut gpui_kit::TestAppContext, query: &str) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Palette>) {
        let guard = crate::probe::lock_window();
        let (handle, palette) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                let mut entries: Vec<Entry> = Command::ALL.iter().copied().take(6).map(Entry::command).collect();
                entries.extend((0..3).map(|n| Entry::tab(n, &format!("tab {n}"), None)));
                let go = Go { entries, sources: Sources::default(), recent: Vec::new(), query: query.to_string(), mono: "Menlo".into() };
                cx.new(|cx| Palette::new(go, Theme::new(Appearance::Dark), window, cx))
            })
            .expect("a window")
        });
        (guard, handle, palette)
    }

    fn type_in(cx: &mut gpui_kit::TestAppContext, handle: gpui_kit::AnyWindowHandle, palette: &Entity<Palette>, text: &str) {
        cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.type_text(text, window, cx))).expect("the window is open");
        cx.run_until_parked();
    }

    /// What the field holds, what the mode is, and what is searched for.
    fn said(cx: &mut gpui_kit::TestAppContext, palette: &Entity<Palette>) -> (String, Option<char>, String, Narrow) {
        cx.update(|cx| {
            let palette = palette.read(cx);
            (palette.field.read(cx).text().to_string(), palette.prefix, palette.typed(cx), palette.narrowed())
        })
    }

    /// Backspace as the window gets it: through the observers of keystrokes, which have it before the field's own key.
    fn backspace(cx: &mut gpui_kit::TestAppContext, handle: gpui_kit::AnyWindowHandle, key: &str) {
        let keystroke = crate::testkit::keys::parse(key).expect("a key");
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(gpui_kit::PlatformInput::KeyDown(KeyDownEvent { keystroke, is_held: false, prefer_character_input: false }), cx);
        })
        .expect("the window is open");
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn a_prefix_typed_first_leaves_the_field_for_the_chip_and_the_search_goes_on_for_it(cx: &mut gpui_kit::TestAppContext) {
        let (_guard, handle, palette) = open(cx, "");
        type_in(cx, handle, &palette, ">");
        assert_eq!(said(cx, &palette), (String::new(), Some('>'), ">".to_string(), Narrow::Commands), "the field is empty and the chip names the mode");
        type_in(cx, handle, &palette, "new");
        assert_eq!(said(cx, &palette), ("new".to_string(), Some('>'), ">new".to_string(), Narrow::Commands), "the words are searched for in the mode");
        // A second prefix is a character of the words, as it was when it was typed after the first.
        type_in(cx, handle, &palette, "@");
        assert_eq!(said(cx, &palette).1, Some('>'));
        assert_eq!(said(cx, &palette).2, ">new@");
    }

    #[gpui_kit::test]
    fn the_one_search_opens_on_a_query_with_its_mode_on_the_chip_and_keeps_the_whole_query_for_the_next_time(cx: &mut gpui_kit::TestAppContext) {
        let (_guard, _handle, palette) = open(cx, "#tab");
        assert_eq!(said(cx, &palette), ("tab".to_string(), Some('#'), "#tab".to_string(), Narrow::Tabs));
    }

    #[gpui_kit::test]
    fn words_with_no_prefix_stay_in_the_field_when_the_search_opens(cx: &mut gpui_kit::TestAppContext) {
        let (_guard, _handle, plain) = open(cx, "tab");
        assert_eq!(said(cx, &plain), ("tab".to_string(), None, "tab".to_string(), Narrow::All));
    }

    #[gpui_kit::test]
    fn backspace_in_an_empty_field_leaves_the_mode_and_with_words_in_it_takes_a_letter(cx: &mut gpui_kit::TestAppContext) {
        let (_guard, handle, palette) = open(cx, ">ne");
        assert_eq!(said(cx, &palette).0, "ne");
        backspace(cx, handle, "backspace");
        assert_eq!(said(cx, &palette).0, "n", "with words in the field the key is the field's");
        backspace(cx, handle, "backspace");
        assert_eq!(said(cx, &palette), (String::new(), Some('>'), ">".to_string(), Narrow::Commands), "the mode stays while the letters go");
        backspace(cx, handle, "backspace");
        assert_eq!(said(cx, &palette), (String::new(), None, String::new(), Narrow::All), "an empty field has no mode left to take a letter of: the mode goes");
    }

    #[gpui_kit::test]
    fn the_key_that_takes_a_line_takes_the_words_and_the_mode(cx: &mut gpui_kit::TestAppContext) {
        let (_guard, handle, palette) = open(cx, "@claude");
        backspace(cx, handle, "cmd-backspace");
        assert_eq!(said(cx, &palette), (String::new(), None, String::new(), Narrow::All));
    }

    #[gpui_kit::test]
    fn the_clear_button_takes_the_words_and_the_mode_as_that_key_does(cx: &mut gpui_kit::TestAppContext) {
        let (_guard, handle, palette) = open(cx, "!git");
        cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.clear(window, cx))).expect("the window is open");
        cx.run_until_parked();
        assert_eq!(said(cx, &palette), (String::new(), None, String::new(), Narrow::All));
    }

    #[gpui_kit::test]
    fn the_help_is_a_mode_only_while_nothing_follows_it(cx: &mut gpui_kit::TestAppContext) {
        let (_guard, handle, palette) = open(cx, "");
        type_in(cx, handle, &palette, "?");
        assert_eq!(said(cx, &palette), (String::new(), Some('?'), "?".to_string(), Narrow::Help));
        type_in(cx, handle, &palette, "x");
        assert_eq!(said(cx, &palette), ("?x".to_string(), None, "?x".to_string(), Narrow::All), "a word after it puts the character back among the words");
    }

    #[gpui_kit::test]
    fn the_prefix_row_narrows_to_a_mode_with_the_chip_and_not_a_character(cx: &mut gpui_kit::TestAppContext) {
        let (_guard, handle, palette) = open(cx, "word");
        cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.narrow_to(Narrow::Files, window, cx))).expect("the window is open");
        cx.run_until_parked();
        assert_eq!(said(cx, &palette), (String::new(), Some('/'), "/".to_string(), Narrow::Files));
        cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.narrow_to(Narrow::All, window, cx))).expect("the window is open");
        assert_eq!(said(cx, &palette), (String::new(), None, String::new(), Narrow::All));
    }
}
