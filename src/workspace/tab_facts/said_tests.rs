//! What a row of the list of programs in a tab's card says of its agent: while the agent works, the sentence it said last, in a line under the line of the name and the folder and cut
//! by the width of the row, so that two agents in one tab are told apart by their own words (a row of an agent that is done, waits or failed is one line: his A1013d); a row without one
//! is as it was. The tab's `Last` row would say one of those sentences a second time, so it is not drawn when a row has it, and it stays when none does (a tab of one program has no
//! list at all).

use super::*;
use crate::theme::Appearance;
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

/// The last drawn box `(x, y, width, height)` of a name, exact.
fn exact(name: &str) -> (f32, f32, f32, f32) {
    let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn: {}", crate::probe::all()));
    (x, y, w, h)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.05
}

/// A row of the list as the window makes one: an agent that said `said`, or a program that is no agent when it is none.
fn listed(pane: u32, said: Option<&str>) -> Listed {
    Listed {
        row: facts::ProgramRow {
            pane,
            mark: (widgets::Tint::from(0x6b8cae), widgets::Face::Initials("cl".to_string())),
            name: if said.is_some() { "Claude Code".to_string() } else { "sleep".to_string() },
            folder: Some("~/projects/alpha".to_string()),
            word: said.map(|_| "Working".to_string()),
            tone: facts::Tone::Calm,
            kid: false,
            said: said.map(str::to_string),
            held: None,
            how: None,
        },
        link: false,
    }
}

/// A card of tab `tab` with these rows of programs and no other part, drawn twice in a window of the test platform.
fn drawn(cx: &mut TestAppContext, appearance: Appearance, tab: usize, programs: Vec<Listed>) -> crate::probe::WindowGuard {
    let theme = Theme::new(appearance);
    let (guard, handle, _card) = window(cx, move |_, _| FactsCard {
        label: "claude".into(),
        hint: None,
        rows: Vec::new(),
        panes: Vec::new(),
        local: true,
        tab,
        theme,
        workspace: gpui_kit::WeakEntity::new_invalid(),
        asks: false,
        gone: false,
        _tick: None,
        programs,
        more: 0,
        procs: Vec::new(),
        answer: None,
        entries: Vec::new(),
        head_mark: None,
        head_status: None,
        author: None,
        details: false,
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
    })
    .unwrap();
    guard
}

#[gpui_kit::test]
fn a_row_of_an_agent_that_works_has_its_sentence_under_the_line_of_the_name_and_the_folder_and_is_as_high_as_a_row_without_one(cx: &mut TestAppContext) {
    // MENDED to the new fact (his A1013d, `one_line_tests`): the folder stands on the line of the name, so the name's line (15 points) and the sentence's (13) are the 28 of a row; it
    // was three lines of 41 (the name, the sentence and the folder), and the card read as a wall of text.
    for appearance in [Appearance::Dark, Appearance::Light] {
        let _guard = drawn(cx, appearance, 4, vec![listed(1, Some("Wrote the summary of the lorem notes")), listed(2, None)]);
        let (with, without, said) = (exact("tab-card-program-4-0"), exact("tab-card-program-4-1"), exact("tab-card-said-4-0"));
        assert!(near(with.3, 15.0 + 13.0), "{appearance:?}: the row with a sentence is {} high", with.3);
        assert!(near(said.3, 13.0), "{appearance:?}: the sentence is one line of 13 points, {}", said.3);
        assert!(near(said.1, with.1 + 15.0), "{appearance:?}: it begins under the line of the name: {said:?} in {with:?}");
        assert!(said.1 + said.3 <= with.1 + with.3 + 0.05, "{appearance:?}: and ends inside the row");
        assert!(near(without.3, anatomy::ROW), "{appearance:?}: the row of a program that is no agent is {} high, as it was", without.3);
        assert!(near(without.1, with.1 + with.3 + anatomy::ROW_GAP), "{appearance:?}: the rows are {} apart", without.1 - (with.1 + with.3));
        assert!(crate::probe::drawn_of("tab-card-said-4-1").is_none(), "{appearance:?}: a row with no sentence has no line for one");
    }
}

#[gpui_kit::test]
fn a_sentence_longer_than_the_row_is_cut_inside_it_and_the_word_at_the_right_keeps_its_place(cx: &mut TestAppContext) {
    let long = "I traced the failing upload to the retry loop in the uploader which never resets its backoff after a part succeeds so every \
                later part waits as long as the worst one did, and the fix is a reset in one place";
    for appearance in [Appearance::Dark, Appearance::Light] {
        let _guard = drawn(cx, appearance, 4, vec![listed(1, Some(long)), listed(2, Some("Reading the uploader"))]);
        let (card, row, said) = (exact("tab-card-4"), exact("tab-card-program-4-0"), exact("tab-card-said-4-0"));
        assert!(near(card.2, WIDTH), "{appearance:?}: the card is as wide as it was, {} of {WIDTH}", card.2);
        assert!(near(row.3, 15.0 + 13.0), "{appearance:?}: a sentence of thirty words is one line, so the row is {} high", row.3);
        assert!(near(said.3, 13.0), "{appearance:?}: and the sentence is one line of 13 points, {}", said.3);
        let room = row.0 + row.2 - (said.0 + said.2);
        assert!(room > 30.0, "{appearance:?}: the sentence ends {room} points before the row's right edge, where the word (Working) is: {said:?} in {row:?}");
        // The box of a sentence is the width of the words' column whatever the sentence is: the long one is cut inside it and does not
        // widen it, so the two rows keep the same column and the word at the right stays where the other row's is.
        let short = exact("tab-card-said-4-1");
        assert!(near(short.2, said.2), "{appearance:?}: a short sentence has a box of {} and the cut one {}: one column", short.2, said.2);
    }
}

fn last_said(text: &str) -> Last {
    Last { text: text.to_string(), who: "claude".to_string(), at: Some(100) }
}

fn found_saying(last: Option<Last>) -> Facts {
    Facts { branch: Some(facts::Branch { name: "fix-login".to_string(), dirty: 3, ..Default::default() }), last, ..Facts::default() }
}

fn labels(rows: &[facts::Row]) -> Vec<&'static str> {
    rows.iter().map(|row| row.label).collect()
}

#[test]
fn a_tab_with_a_list_whose_rows_say_what_the_last_row_says_has_no_last_row_and_one_without_a_list_keeps_it() {
    let found = found_saying(Some(last_said("Wrote the summary of the lorem notes")));
    let two = [listed(1, Some("Wrote the summary of the lorem notes")), listed(2, Some("Actioning the lorem request"))];
    // The sentence is on its agent's row: the card says it once, and the other facts are where they were.
    assert_eq!(labels(&tab_card_rows(&found, &two, 160)), ["Branch", "Changes"]);
    // The sentence of the other pane is as well said by its row.
    let other = found_saying(Some(last_said("Actioning the lorem request")));
    assert_eq!(labels(&tab_card_rows(&other, &two, 160)), ["Branch", "Changes"]);
    // One program has no list, so nothing else says it: the row is as it was, and so is the card with no list drawn.
    assert_eq!(labels(&tab_card_rows(&found, &[], 160)), ["Last", "Branch", "Changes"]);
    assert_eq!(tab_card_rows(&found, &[], 160), crate::testkit::facts::card(&found, 160));
    // A tab that has said nothing has no row to leave out.
    assert_eq!(labels(&tab_card_rows(&found_saying(None), &two, 160)), ["Branch", "Changes"]);
}

#[test]
fn the_last_row_stays_when_the_list_does_not_carry_its_words() {
    let found = found_saying(Some(last_said("Wrote the summary of the lorem notes")));
    // A program that is no agent beside an agent that said something else (the pane that said it is past the cut of the list).
    let elsewhere = [listed(1, Some("Actioning the lorem request")), listed(2, None)];
    assert_eq!(labels(&tab_card_rows(&found, &elsewhere, 160)), ["Last", "Branch", "Changes"]);
    // Rows with no sentence on any of them: the words would be lost, so the row stays.
    let none = [listed(1, None), listed(2, None)];
    assert_eq!(labels(&tab_card_rows(&found, &none, 160)), ["Last", "Branch", "Changes"]);
}

#[test]
fn what_the_line_of_how_the_tab_stands_says_is_still_judged_against_the_last_row_the_tab_had() {
    // `hint_of` reads the tab's own `Last`, which `tab_card_rows` takes out of the card only: a hint that says it is left out as before.
    let found = found_saying(Some(last_said("Done: all green.")));
    assert_eq!(hint_of(Some("Done: all green.".to_string()), &found), None);
    assert_eq!(hint_of(Some("alpha".to_string()), &found).as_deref(), Some("alpha"));
    let two = [listed(1, Some("Done: all green.")), listed(2, Some("Reading the tests"))];
    assert!(!labels(&tab_card_rows(&found, &two, 160)).contains(&"Last"));
    assert_eq!(found.last.as_ref().map(|last| last.text.as_str()), Some("Done: all green."), "the tab's facts are not changed by the card's rows");
}
