//! The card of a tooltip: the rows of a control that has more than one thing to do, the numbers the card is made of, and the run of
//! tooltips that a pointer reads one after the other (`TIP_WARM`).
use super::*;

/// Every case of "does the next tooltip show at once": one of a run is up, or the last one went less than `TIP_WARM` ago.
#[test]
fn a_tooltip_that_follows_another_within_the_warm_window_shows_at_once_and_one_after_a_pause_waits() {
    let ago = |ms: u64| Some(Duration::from_millis(ms));
    let table: [(&str, bool, Option<Duration>, bool); 9] = [
        ("none has been up", false, None, false),
        ("one is up", true, None, true),
        ("one is up that has been for a minute", true, ago(60_000), true),
        ("the last went this instant", false, ago(0), true),
        ("the last went a hair inside the window", false, ago(199), true),
        ("the last went exactly at the end of it", false, ago(200), false),
        ("the last went a hair after it", false, ago(201), false),
        ("the last went a second ago", false, ago(1000), false),
        ("the last went a minute ago", false, ago(60_000), false),
    ];
    for (what, up, since, warm) in table {
        assert_eq!(tip_is_warm(up, since), warm, "{what}");
    }
    // The window is the one named number, and it is Cursor's (200 ms, measured), not the kit's 300.
    assert_eq!(TIP_WARM, ms(200));
}

/// How long a tooltip is kept out of sight for each of the ways a pointer comes to a control.
#[test]
fn what_a_tooltip_waits_is_the_delay_of_its_kind_and_nothing_where_it_follows_another_or_nothing_moves() {
    // (cut short, motion wanted, follows another) and what it waits.
    let table: [(bool, bool, bool, Duration); 8] = [
        (false, true, false, TIP_DELAY),
        (true, true, false, TIP_DELAY_CUT),
        (false, true, true, Duration::ZERO),
        (true, true, true, Duration::ZERO),
        (false, false, false, Duration::ZERO),
        (true, false, false, Duration::ZERO),
        (false, false, true, Duration::ZERO),
        (true, false, true, Duration::ZERO),
    ];
    for (cut, moves, warm, waits) in table {
        assert_eq!(tip_delay(cut, moves, warm), waits, "cut {cut}, motion {moves}, follows another {warm}");
    }
}

/// The run is kept by the tooltips that come into sight and go out of it: a card that was never drawn is not part of it.
#[test]
fn the_run_of_tooltips_is_warm_while_one_is_up_and_for_the_warm_window_after_the_last_goes() {
    assert!(!tip_warm_now(), "nothing has been up");
    let mut shown = Tip::new("Split right".into(), None, None, Theme::new(crate::theme::Appearance::Dark), false);
    drop(Tip::new("Never drawn".into(), None, None, Theme::new(crate::theme::Appearance::Dark), false));
    assert!(!tip_warm_now(), "a tooltip that was never drawn did not make a run");
    shown.comes_into_sight();
    shown.comes_into_sight();
    assert!(tip_warm_now(), "one is up (and drawn twice is one)");
    drop(shown);
    assert!(tip_warm_now(), "the last went this instant");
    advance_clock(TIP_WARM - ms(50));
    assert!(tip_warm_now(), "and 150 ms later it is still the same run");
    advance_clock(ms(100));
    assert!(!tip_warm_now(), "250 ms later the pointer has stopped, and the next waits as the first did");
}

/// What the card is made of, as the findings of the pictures of 2026-10-19 said: the smaller of what it was and what Cursor's is.
#[test]
fn the_card_is_made_of_the_smaller_of_cursios_numbers_and_cursors() {
    // Corner: Cursor 4 (hover card), Cursio 10 -> the nearest rung of the ladder under Cursio's, which is 6.
    assert_eq!(TIP_STEP.radius, design::R_SMALL);
    const { assert!(TIP_STEP.radius < design::R_CONTROL, "smaller than the 10 it was") };
    // The gap to its element: Cursor 8, Cursio 12 -> 8, and a card that is set from the pointer keeps the 12 that clears the element.
    assert_eq!((TIP_BESIDE, TIP_GAP), (8.0, 12.0));
    // It fades in over Cursor's 100 ms, which is `Dur::FAST`, and is there at once where nothing moves (`render`).
    assert_eq!(crate::design::motion::TIP_IN.time, Dur::FAST);
    assert_eq!((crate::design::motion::TIP_IN.curve.at(0.0), crate::design::motion::TIP_IN.curve.at(1.0)), (0.0, 1.0));
    // Its rows: the label's line is 17, a row takes no more, and the padding is the room of step 1 (`design::POP`), which a card of text has: 12 across and `HALF` above and below.
    // build168 s8: it was 10 and 7, Cursio's own numbers and the two rungs that are none of the ladder; the rows stay 3 apart.
    assert_eq!((TIP_PAD_X, TIP_PAD_Y, TIP_ROW_GAP), (12.0, 6.0, 3.0));
    assert_eq!((TIP_PAD_X, TIP_PAD_Y), (design::MD, design::HALF), "and those are rungs");
}

/// build168 s8: the line under the rows is set in one of the four sizes of a floating thing, 11 on a line of 14 (it was 11.5 on 16), under the label's 12 on 17.
#[test]
fn the_line_under_the_rows_is_in_a_size_of_the_four() {
    use crate::design::frame_check::SIZES;
    assert!(SIZES.contains(&TIP_HINT_SIZE), "{TIP_HINT_SIZE} is none of {SIZES:?}");
    assert_eq!((TIP_HINT_SIZE, TIP_HINT_LINE), (11.0, 14.0));
    const { assert!(TIP_HINT_SIZE < 12.0 && TIP_HINT_LINE < 17.0, "the line under the label is the smaller words") };
}

/// build168 s8: the card is a frame of step 1 (`design::POP`) with the corner of what is small, as the study of surfaces says a tip is: 12 across and `HALF` above and below,
/// the one ring and the tight shadow, whether it has a line under its label or not, in every scheme.
#[test]
fn the_card_of_a_tooltip_is_the_step_one_frame_with_the_small_corner_in_every_scheme() {
    use crate::design::frame_check::{assert_frame, assert_room, themes, told};
    for (name, theme) in themes() {
        for hint in [None, Some(SharedString::from("A line under the label"))] {
            let mut card = tip_box_rows(theme, &[("Split right".into(), Some("\u{2318}D".into()))], hint, false, 280.0);
            let style = told(&mut card);
            assert_frame(&style, &theme, design::POP.small(), name);
            assert_room(&style, (12.0, 12.0, 6.0, 6.0), name);
        }
    }
}

/// A card that stands on the pane or on the sidebar is told apart from it in every scheme, light and dark: the fill is solid and is not
/// the colour of what is under it by a ratio the eye takes (the shadow under a card does the rest), and the words are read on it.
#[test]
fn a_tooltip_card_is_told_apart_from_the_pane_and_the_sidebar_it_stands_on_in_every_scheme() {
    use crate::theme::{Theme, contrast, over, schemes};
    let mut least = (f32::MAX, String::new());
    let mut least_cap = (f32::MAX, String::new());
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let fill = tip_fill(theme);
        assert_eq!(fill.a, 1.0, "{}: a tooltip is solid", scheme.name);
        for (what, ground) in [("pane", design::fill(&theme, Tone::Ground)), ("sidebar", theme.sidebar)] {
            let seen = contrast(fill, over(ground, gpui_kit::black()));
            if seen < least.0 {
                least = (seen, format!("{} on the {what}", scheme.name));
            }
        }
        assert!(contrast(theme.text, fill) >= 4.5, "{}: the label is read on the card", scheme.name);
        assert!(contrast(tip_hint(theme), fill) >= 4.5, "{}: the line under it is read on the card", scheme.name);
        // A key cap is a step lit on the card, with the faintest words on it: the keys are a hint, and are still read.
        let cap = over(design::hover(&theme, Tone::Floating), fill);
        let seen = contrast(over(theme.text_faint, cap), cap);
        if seen < least_cap.0 {
            least_cap = (seen, scheme.name.to_string());
        }
    }
    assert!(least_cap.0 >= 4.5, "the ink of a key cap is {:.3} to 1 on its cap ({}), and the least was 5.0", least_cap.0, least_cap.1);
    // The least there is today is 1.05 (Cursio Dark's card on its sidebar), where Cursor's card is about 1.07 on its editor: a card that is
    // the colour of what is under it fails here, and a shadow (`Tone::Floating`) is under every card besides.
    assert!(least.0 >= 1.04, "the card is {:.3} to 1 against what it stands on ({}), where it was 1.05", least.0, least.1);
}

#[cfg(feature = "offscreen")]
mod drawn {
    use super::*;
    use gpui_kit::{AvailableSpace, Context, Entity, Render, TestAppContext, point};
    use std::collections::BTreeMap;

    /// What the window holds while a tooltip is drawn on its own: its own root is drawn again and again, at the size of the window.
    struct Blank;
    impl Render for Blank {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    /// A measure that is what was counted: the table has whole points.
    fn is(got: f32, want: f32) -> bool {
        (got - want).abs() <= 1.5
    }

    /// The tooltip with these rows, built as `tip_rows` builds one (or as `tip_of` builds the card of a title that was cut short), with
    /// nothing to wait for.
    fn tip_of_rows(rows: &[(&str, Option<&str>)], hint: Option<&str>, cut: bool) -> Tip {
        let key = |key: &Option<&str>| key.map(|key| SharedString::from(key.to_string()));
        let mut tip = Tip::new(
            rows[0].0.to_string().into(),
            hint.map(|hint| hint.to_string().into()),
            key(&rows[0].1),
            Theme::new(crate::theme::Appearance::Dark),
            cut,
        );
        tip.more = rows[1..].iter().map(|(words, k)| (SharedString::from(words.to_string()), key(k))).collect();
        tip.held = Duration::ZERO;
        tip
    }

    /// The boxes (left, top, width, height) of the card, its rows and their keys, drawn as the window draws a tooltip: a root that is
    /// asked what the least it needs is.
    fn drawn_boxes(cx: &mut TestAppContext, tip: Tip) -> BTreeMap<String, [f32; 4]> {
        let _guard = crate::probe::lock_window();
        cx.update(gpui_kit::init);
        let (_, cx) = cx.add_window_view(|_, _| Blank);
        let view = cx.new(|_| tip);
        for _ in 0..8 {
            crate::probe::forget_named("tooltip");
            cx.draw(point(px(0.0), px(0.0)), AvailableSpace::min_size(), |_, _| view.clone().into_any_element());
            let boxes: BTreeMap<String, [f32; 4]> = crate::probe::all()
                .lines()
                .filter(|line| line.starts_with("tooltip"))
                .filter_map(|line| {
                    let (name, rest) = line.split_once(": ")?;
                    let at: Vec<f32> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
                    Some((name.to_string(), [at[0], at[1], at[2], at[3]]))
                })
                .collect();
            if boxes.contains_key("tooltip") {
                return boxes;
            }
        }
        panic!("the tooltip was not drawn");
    }

    #[gpui_kit::test]
    fn a_control_with_two_actions_has_a_tooltip_with_two_rows_and_the_keys_line_up(cx: &mut TestAppContext) {
        let boxes = drawn_boxes(cx, tip_of_rows(&[("Send", Some("\u{21a9}")), ("New line", Some("\u{21e7}\u{21a9}"))], None, false));
        let (card, first, second) = (boxes["tooltip"], boxes["tooltip-row-0"], boxes["tooltip-row-1"]);
        let (keys_first, keys_second) = (boxes["tooltip-keys-0"], boxes["tooltip-keys-1"]);
        assert!(!boxes.contains_key("tooltip-row-2"), "two rows and no more");
        // One under the other, a line high each.
        assert!(is(first[3], 17.0) && is(second[3], 17.0), "the rows are {} and {} high", first[3], second[3]);
        assert!(second[1] >= first[1] + first[3] - 0.5, "the second row is under the first");
        // The keys of both stand at the card's right edge, less its padding: they line up.
        let (right_first, right_second) = (keys_first[0] + keys_first[2], keys_second[0] + keys_second[2]);
        assert!(is(right_first, right_second), "the caps end at {right_first} and at {right_second}");
        assert!(is(right_first, card[0] + card[2] - TIP_PAD_X), "and that is the card's right edge ({}) less its padding", card[0] + card[2]);
        assert!(keys_second[2] > keys_first[2], "the second row has two caps, and the first has one");
        assert!(keys_first[0] > first[0] && keys_second[0] > second[0], "the caps stand after the words, in their own row");
        // The card is as high as its rows.
        assert!(is(card[3], 2.0 * TIP_PAD_Y + 2.0 * 17.0 + TIP_ROW_GAP), "{}", card[3]);
    }

    /// The layouts of a card, one case to a line: its rows (words, keys), the line under them, whether it is the card of a title that was
    /// cut short (which wraps, and is cut at its sixth line), how high it is, and whether it is as wide as the widest there is (a row
    /// that wraps; `None` where either is right).
    #[gpui_kit::test]
    fn a_card_has_one_row_as_it_always_had_and_as_many_as_its_control_has_things_to_do(cx: &mut TestAppContext) {
        // 120 words are more than six lines of the widest card, and more than the 420 characters that are laid out at all.
        let long = "word ".repeat(120);
        // The same words with a line break for each space: a tooltip has no line of its own for a `\n` (`tip_words` makes every blank one space), so it is the same card (fix159 t2).
        let broken = "word\n".repeat(120);
        fn row<'a>(words: &'a str, key: Option<&'a str>) -> (&'a str, Option<&'a str>) {
            (words, key)
        }
        // A case: its name, its rows (words and key), the line under them, whether the title was cut, the height the card has, and whether it is as wide as the widest card (none: not asked).
        type Case<'a> = (&'a str, Vec<(&'a str, Option<&'a str>)>, Option<&'a str>, bool, f32, Option<bool>);
        // The room above and below the rows is `TIP_PAD_Y`, 6 (build168 s8: it was 7), and a line under them is 14 high (it was 16, in 11.5).
        let (one, two, three) = (29.0, 49.0, 6.0 + 3.0 * 17.0 + 2.0 * 3.0 + 6.0);
        let six_lines = 6.0 * 17.0;
        let cases: Vec<Case> = vec![
            ("one row, no key", vec![row("Close the tab", None)], None, false, one, Some(false)),
            ("one row with a key", vec![row("Split right", Some("\u{2318}D"))], None, false, one, Some(false)),
            ("one row, a key and a line under it", vec![row("New tab", Some("\u{2318}T"))], Some("Right click: closed tabs"), false, one + 3.0 + 14.0, Some(false)),
            ("two rows", vec![row("Send", Some("\u{21a9}")), row("New line", Some("\u{21e7}\u{21a9}"))], None, false, two, Some(false)),
            ("two rows, the second with no key", vec![row("Send", Some("\u{21a9}")), row("New line", None)], None, false, two, Some(false)),
            ("three rows", vec![row("One", Some("A")), row("Two", Some("B")), row("Three", Some("C"))], None, false, three, Some(false)),
            ("three rows and a line under them", vec![row("One", Some("A")), row("Two", Some("B")), row("Three", Some("C"))], Some("A line"), false, three + 3.0 + 14.0, Some(false)),
            // What names a control is cut to a line of its own (`TIP_LINE_CHARS`), also in a row after the first.
            ("a long second row is cut to a line", vec![row("Send", Some("\u{21a9}")), row(&long, Some("\u{21a9}"))], None, false, two, None),
            // build168 s8: a card has 4 points less inside its padding (296, it was 300), and the cut line of 40 characters with TWO caps beside it no longer fits in it: it takes a second line.
            ("a long second row with two caps wraps once", vec![row("Send", Some("\u{21a9}")), row(&long, Some("\u{21e7}\u{21a9}"))], None, false, two + 17.0, None),
            // A title that was cut short says all of what it has, wraps at the widest card and is cut at the last of its lines; its keys stay.
            ("a cut title", vec![row(&long, None)], None, true, 6.0 + six_lines + 6.0, Some(true)),
            ("a cut title with a key", vec![row(&long, Some("\u{2318}D"))], None, true, 6.0 + six_lines + 6.0, Some(true)),
            ("a cut title that is a line for each word", vec![row(&broken, None)], None, true, 6.0 + six_lines + 6.0, Some(true)),
            ("a cut title and a row after it", vec![row(&long, Some("\u{2318}D")), row("New line", Some("\u{21e7}\u{21a9}"))], None, true, 6.0 + six_lines + 3.0 + 17.0 + 6.0, Some(true)),
        ];
        for (what, rows, hint, cut, high, wide) in cases {
            let boxes = drawn_boxes(cx, tip_of_rows(&rows, hint, cut));
            let card = boxes["tooltip"];
            assert!(is(card[3], high), "{what}: the card is {} high, not {high}: {boxes:?}", card[3]);
            if let Some(wide) = wide {
                assert_eq!(is(card[2], 320.0), wide, "{what}: the card is {} wide", card[2]);
            }
            for (n, (_, key)) in rows.iter().enumerate() {
                assert!(boxes.contains_key(&format!("tooltip-row-{n}")), "{what}: row {n} is drawn");
                if key.is_some() {
                    let keys = boxes[&format!("tooltip-keys-{n}")];
                    assert!(is(keys[0] + keys[2], card[0] + card[2] - TIP_PAD_X), "{what}: the keys of row {n} are at the right edge");
                }
            }
        }
    }

    /// A tooltip is built when GPUI says so, drawn once it has waited, and let go when the pointer leaves: this is a run of three, the
    /// second built just after the first went, the third after a pause.
    #[gpui_kit::test]
    fn a_second_tooltip_within_the_warm_window_has_no_delay_and_one_after_a_pause_has_it(cx: &mut TestAppContext) {
        // The window lock first: a window test that holds it may have motion turned off for a while (`tip_travel_lock_tests.rs`).
        let _guard = crate::probe::lock_window();
        assert!(moves(), "a tooltip waits only where motion is wanted, and the test binary wants it");
        cx.update(gpui_kit::init);
        let (_, cx) = cx.add_window_view(|_, _| Blank);
        let theme = Theme::new(crate::theme::Appearance::Dark);
        // What an element that hangs its tooltip on itself does when GPUI builds it (`Anchor::hang`).
        let arrive = |cx: &mut gpui_kit::VisualTestContext, label: &'static str| {
            let tip = cx.new(|_| Tip::new(label.into(), None, None, theme, false));
            tip.update(cx, |tip, _| tip_arrives(tip));
            tip
        };
        let draw = |cx: &mut gpui_kit::VisualTestContext, tip: &Entity<Tip>| {
            let view = tip.clone();
            cx.draw(point(px(0.0), px(0.0)), AvailableSpace::min_size(), move |_, _| view.into_any_element());
        };
        // The pointer leaves: what the window drew last is something else, and the last handle of the tooltip is let go.
        let leave = |cx: &mut gpui_kit::VisualTestContext, tip: Entity<Tip>| {
            drop(tip);
            cx.draw(point(px(0.0), px(0.0)), AvailableSpace::min_size(), |_, _| div().into_any_element());
            cx.run_until_parked();
        };

        let first = arrive(cx, "Split right");
        assert_eq!(first.read_with(cx, |tip, _| tip.held), TIP_DELAY, "the first of a run waits for its delay");
        advance_clock(TIP_DELAY + ms(50));
        draw(cx, &first);
        assert!(first.read_with(cx, |tip, _| tip.in_sight), "after its delay it is drawn");
        // One is up: the pointer is on the next control, and the next shows at once.
        let neighbour = arrive(cx, "Split down");
        assert_eq!(neighbour.read_with(cx, |tip, _| tip.held), Duration::ZERO, "while one is up the next does not wait");
        leave(cx, neighbour);
        leave(cx, first);

        // The first went this instant, and the second comes a moment after.
        advance_clock(TIP_WARM - ms(50));
        let second = arrive(cx, "Search");
        assert_eq!(second.read_with(cx, |tip, _| tip.held), Duration::ZERO, "within the warm window a tooltip has no delay");
        draw(cx, &second);
        assert!(second.read_with(cx, |tip, _| tip.in_sight), "and it is drawn at once");
        leave(cx, second);

        // The pointer rests on the next for a while: the run is over.
        advance_clock(TIP_WARM + ms(50));
        let third = arrive(cx, "Files and changes");
        assert_eq!(third.read_with(cx, |tip, _| tip.held), TIP_DELAY, "after a pause a tooltip waits as the first did");
        // And a title that was cut short waits its own, sooner delay.
        let cut = cx.new(|_| Tip::new("A long title".into(), None, None, theme, true));
        cut.update(cx, |tip, _| tip_arrives(tip));
        assert_eq!(cut.read_with(cx, |tip, _| tip.held), TIP_DELAY_CUT);
    }
}
