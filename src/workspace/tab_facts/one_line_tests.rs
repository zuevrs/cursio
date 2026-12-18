//! The card of a tab is not a wall of text (his A1013d, which reopens A949e: the picture `8a_tab_card` said `omp` and `Done` in its head and again in its first row, gave the rows two
//! or three lines each so that they were jagged, and set a caption `Changes` over `3 files changed`). A pane is ONE line: its mark, its name, its folder in the quietest ink and how it
//! stands at the right; a second line is only for an agent that works, which says what it does there. The head is not drawn over rows that say the same, but for a question to
//! answer or a failure; and `3 files changed` has no caption over it. Everything here is read from the drawn boxes.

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
    (a - b).abs() < 0.6
}

/// The row of a pane that says `word`, and that said `said` last (an agent: the row has no word for a shell, and nothing said).
fn entry(pane: u32, name: &str, word: Option<&str>, said: Option<&str>) -> PaneEntry {
    PaneEntry {
        row: facts::ProgramRow {
            pane,
            mark: (widgets::Tint::from(0x6b8cae), widgets::Face::Initials("cl".to_string())),
            name: name.to_string(),
            folder: Some("~/projects/alpha".to_string()),
            word: word.map(str::to_string),
            tone: facts::Tone::Calm,
            kid: false,
            said: said.map(str::to_string),
            held: None,
            how: None,
        },
        status: word.map(|_| mark::Status::Working),
        memory: None,
        link: false,
    }
}

fn fact(label: &'static str, value: &str, tone: facts::Tone) -> facts::Row {
    facts::Row { label, value: value.to_string(), tone, links: Vec::new(), by: Vec::new() }
}

/// The card of the tab `tab` with these facts and rows of panes, drawn twice in a window of the test platform.
fn drawn(cx: &mut TestAppContext, appearance: Appearance, tab: usize, rows: Vec<facts::Row>, entries: Vec<PaneEntry>) -> crate::probe::WindowGuard {
    let theme = Theme::new(appearance);
    let (guard, handle, _card) = window(cx, move |_, _| FactsCard {
        label: "omp".into(),
        hint: None,
        rows,
        panes: Vec::new(),
        local: true,
        tab,
        theme,
        workspace: gpui_kit::WeakEntity::new_invalid(),
        asks: false,
        gone: false,
        _tick: None,
        programs: Vec::new(),
        more: 0,
        procs: Vec::new(),
        answer: None,
        entries,
        head_mark: None,
        head_status: None,
        author: None,
        // These tests are about the details of a stack (the place beside the name, what a shell holds, the facts under the list), which a press shows: the card is drawn as that press leaves it.
        details: true,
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
fn a_pane_is_one_line_with_a_second_only_for_an_agent_that_works_and_the_card_says_nothing_twice(cx: &mut TestAppContext) {
    for appearance in [Appearance::Dark, Appearance::Light] {
        // `8a_tab_card`: three panes, the agent in front done (with a sentence it said), a shell, and an agent that works (with what it does), and a tab with changes.
        let _guard = drawn(
            cx,
            appearance,
            8,
            vec![fact(facts::STATE, "Done", facts::Tone::Calm), fact(facts::CHANGES, "3 files changed", facts::Tone::Dirty)],
            vec![
                entry(1, "omp", Some("Done"), Some("Wrote the summary of the lorem notes")),
                entry(2, "Terminal", None, None),
                entry(3, "OpenCode", Some("Working"), Some("Refactoring the parser")),
            ],
        );
        let (card, rows) = (exact("tab-card-8"), exact("tab-card-rows-8"));
        // The head said `omp` and `Done`, and the rows say both: it is not drawn, and the rows begin at the padding.
        assert!(crate::probe::drawn_of("tab-card-head-8").is_none() && crate::probe::drawn_of("tab-card-state-8").is_none(), "{appearance:?}: no head over rows that say the same");
        assert!(near(rows.1, card.1 + anatomy::PAD), "{appearance:?}: the first row is the first thing in the card: {rows:?} in {card:?}");
        // Every row is one height: the 28 points of a row, whatever it says (they were 28, 28 and 41, or two lines and three).
        let boxes: Vec<(f32, f32, f32, f32)> = (0..3).map(|at| exact(&format!("tab-card-row-8-{at}"))).collect();
        for (at, row) in boxes.iter().enumerate() {
            assert!(near(row.3, anatomy::ROW), "{appearance:?}: row {at} is {} high, the height of a row: {row:?}", row.3);
        }
        let (least, most) = boxes.iter().fold((f32::MAX, 0.0_f32), |(least, most), row| (least.min(row.3), most.max(row.3)));
        assert!(most <= 1.6 * least, "{appearance:?}: the rows are of one height, within 1.6 times: {least} to {most}");
        // The folder is on the line of the name, after it and before the word, and in the middle of the row when the row is that one line.
        for at in [0, 1] {
            let (row, place) = (boxes[at], exact(&format!("tab-card-row-place-8-{at}")));
            assert!(near(place.1 + place.3 / 2.0, row.1 + row.3 / 2.0), "{appearance:?}: the folder of row {at} is on the one line, in the middle of the row: {place:?} in {row:?}");
            assert!(place.0 > row.0 + 2.0 * crate::agent_row::MARK, "{appearance:?}: it is after the mark and the name: {place:?} in {row:?}");
        }
        let word = exact("tab-card-row-word-8-0");
        assert!(exact("tab-card-row-place-8-0").0 + exact("tab-card-row-place-8-0").2 <= word.0 + 0.05, "{appearance:?}: the folder ends before the word at the right");
        // Only the agent that works has a second line, under the line of the name and the folder: one quiet line, and not two.
        let (row, place, said) = (boxes[2], exact("tab-card-row-place-8-2"), exact("tab-card-said-8-2"));
        assert!(near(said.3, 13.0) && said.1 >= place.1 + place.3 - 0.05, "{appearance:?}: the sentence of the agent that works is one line under its folder: {said:?} {place:?}");
        assert!(said.1 + said.3 <= row.1 + row.3 + 0.05, "{appearance:?}: and inside its row: {said:?} in {row:?}");
        for at in [0, 1] {
            assert!(crate::probe::drawn_of(&format!("tab-card-said-8-{at}")).is_none(), "{appearance:?}: row {at} (done, and a shell) has no second line");
        }
        // `3 files changed` is the one line of the foot, and has no caption over it.
        assert!(crate::probe::drawn_of("tab-card-label-8-0").is_none(), "{appearance:?}: no `Changes` over the changes");
        let changes = exact("tab-card-fact-8-0");
        assert!(near(changes.3, anatomy::SUB_LINE), "{appearance:?}: the foot is one line of the second size: {changes:?}");
    }
}

#[gpui_kit::test]
fn the_head_stays_over_rows_for_a_question_to_answer_and_the_facts_with_a_label_keep_it(cx: &mut TestAppContext) {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let _guard = drawn(
            cx,
            appearance,
            9,
            vec![
                fact(facts::STATE, "Needs you: Allow Bash(git push)?", facts::Tone::Waiting),
                fact("Branch", "fix-login", facts::Tone::Calm),
                fact(facts::CHANGES, "3 files changed", facts::Tone::Calm),
            ],
            vec![entry(1, "claude", Some("Needs you"), Some("Allow Bash(git push)?")), entry(2, "Terminal", None, None)],
        );
        // What the rows cannot say, a question, keeps its head: that is where it is read.
        let (head, state, rows) = (exact("tab-card-head-9"), exact("tab-card-state-9"), exact("tab-card-rows-9"));
        assert!(state.1 >= head.1 && state.1 + state.3 <= head.1 + head.3 + 0.05 && head.1 + head.3 <= rows.1, "{appearance:?}: the question is in the head above the rows: {state:?} {head:?} {rows:?}");
        // A waiting agent does not work: its row is one line, and the question is not said under it as well.
        assert!(near(exact("tab-card-row-9-0").3, anatomy::ROW), "{appearance:?}: the row of an agent that waits is one line");
        assert!(crate::probe::drawn_of("tab-card-said-9-0").is_none(), "{appearance:?}: the question is said once, in the head");
        // A fact that does not say what it is keeps its label; the changes do not have one.
        assert!(crate::probe::drawn_of("tab-card-label-9-0").is_some() && crate::probe::drawn_of("tab-card-label-9-1").is_none(), "{appearance:?}: `Branch` has its label and the changes have none");
    }
}
