//! The card of panes (`build147`, t4; Rex Beta's popover; every look's since A681): a row for each pane of the tab in the order of the stack, the pane that has the
//! keyboard first, a shell too; at the right a word of how the pane stands or else what it holds in memory, never both.

use super::*;
use crate::config::AgentIcons;
use crate::theme::Appearance;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9970;

/// The last drawn box `(x, y, width, height)` of a name, exact.
fn exact(name: &str) -> (f32, f32, f32, f32) {
    let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn: {}", crate::probe::all()));
    (x, y, w, h)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.05
}

/// A row of the card as the window would make it for a pane that says `word` (the colour of its dot is the one of work) and holds `memory`.
fn entry(pane: u32, name: &str, folder: &str, word: Option<&str>, memory: Option<&str>) -> PaneEntry {
    PaneEntry {
        row: facts::ProgramRow {
            pane,
            mark: (widgets::Tint::from(0x6b8cae), widgets::Face::Initials("cl".to_string())),
            name: name.to_string(),
            folder: Some(folder.to_string()),
            word: word.map(str::to_string),
            tone: facts::Tone::Calm,
            kid: false,
            said: None,
            held: None,
            how: None,
        },
        status: word.map(|_| mark::Status::Working),
        memory: memory.map(str::to_string),
        link: false,
    }
}

/// The card of the tab `tab` with these rows, drawn twice in a window of the test platform.
fn drawn_rows(cx: &mut TestAppContext, appearance: Appearance, tab: usize, entries: Vec<PaneEntry>) -> crate::probe::WindowGuard {
    let theme = Theme::new(appearance);
    let (guard, handle, _card) = window(cx, move |_, _| FactsCard {
        label: "three".into(),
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
fn the_card_of_a_stack_lists_every_pane_the_one_with_the_keyboard_first_and_a_shell_has_its_row(cx: &mut TestAppContext) {
    widgets::set_agent_icons(AgentIcons::Plain);
    let (_guard, _handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[FIRST, FIRST + 1, FIRST + 2], "three", window, cx);
        for (pane, program) in [(FIRST + 1, "opencode"), (FIRST + 2, "omp")] {
            ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.process = Some(program.to_string()));
        }
        // The keyboard is in the second pane: its card is in front of the stack, so its row is the first.
        ws.tabs[0].focused = FIRST + 1;
        ws
    });
    let state = cx.update(|cx| {
        let ws = view.read(cx);
        ws.card_state(ws.tabs[0].id, cx)
    });
    let state = state.expect("a tab with panes in it has a card");
    let panes: Vec<PaneId> = state.entries.iter().map(|entry| entry.row.pane).collect();
    assert_eq!(panes, vec![FIRST + 1, FIRST, FIRST + 2], "a row for each pane: the one with the keyboard, then the others as they lie, the shell too");
    assert!(state.entries[0].row.name.to_lowercase().contains("opencode"), "the row of the pane in front is called what runs in it: {}", state.entries[0].row.name);
    // A shell at its prompt is the pane's own and no program that a person started: its row says `Terminal`, as it did before b950 told the window a fresh
    // pane's program (the row said `zsh` since, and build147 took that for Rex's way; fix228 mended it, and the test after this one has the other shells).
    assert_eq!(state.entries[1].row.name, "Terminal", "a shell at its prompt is not called after itself");
    assert!(state.entries.iter().all(|entry| entry.link), "every pane of a tab is a door");
    assert!(state.entries.iter().all(|entry| entry.row.word.is_none() || entry.memory.is_none()), "a row has a word or a memory, never both");
}

/// A shell at its prompt is the pane's own and no program that a person started, so its row says `Terminal`, as every place that has no name for a pane does
/// (fix228; `golden_tab_stack_card_two` and `_six`). Since b950 the window is told a fresh pane's program as the pane is seated, so a shell at its prompt has
/// its own name in front (`zsh`, and `-zsh` for a login shell) where it had none, and the row took that for the program. A program started from the shell is
/// called by its name, and so is the shell of a pane whose program has ended: the row says how it ended and keeps the name it had.
#[gpui_kit::test]
fn a_shell_at_its_prompt_is_called_terminal_in_the_card_and_a_program_in_front_of_it_by_its_name(cx: &mut TestAppContext) {
    widgets::set_agent_icons(AgentIcons::Plain);
    // What the server says is in front of each pane, and what the row of the pane is called.
    let cases = [("zsh", "Terminal"), ("bash", "Terminal"), ("fish", "Terminal"), ("-zsh", "Terminal"), ("sleep", "sleep")];
    let ended = FIRST + 30;
    let panes: Vec<PaneId> = (0..cases.len() as PaneId).map(|at| FIRST + 20 + at).chain([ended]).collect();
    let (_guard, _handle, view) = window(cx, {
        let panes = panes.clone();
        move |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &panes, "shells", window, cx);
            for (pane, (program, _)) in panes.iter().zip(cases) {
                ws.panes[pane].terminal.update(cx, |terminal, _| terminal.process = Some(program.to_string()));
            }
            // The last pane keeps the `zsh` that a stand-in pane is made with, and its program has ended.
            ws.panes[&ended].terminal.update(cx, |terminal, _| terminal.exited = Some(0));
            ws
        }
    });
    let state = cx.update(|cx| {
        let ws = view.read(cx);
        ws.card_state(ws.tabs[0].id, cx)
    });
    let state = state.expect("a tab with panes in it has a card");
    let row = |pane: PaneId| state.entries.iter().find(|entry| entry.row.pane == pane).map(|entry| &entry.row).unwrap_or_else(|| panic!("a row for pane {pane}"));
    for (pane, (program, called)) in panes.iter().zip(cases) {
        assert_eq!(row(*pane).name, called, "the pane that has `{program}` in front");
    }
    assert_eq!((row(ended).name.as_str(), row(ended).word.as_deref()), ("zsh", Some("Done")), "a shell that has ended keeps its name and says how it ended");
}

#[gpui_kit::test]
fn a_tab_of_one_pane_has_no_rows_and_a_tab_of_several_has_a_row_for_each_in_every_look(cx: &mut TestAppContext) {
    // m2 of A681 (mended to the NEW fact: the other three looks kept the card they had, with no rows of panes; the stack, and the card that goes with it, are every look's).
    for (look, panes, rows) in [(AgentIcons::Plain, 1, 0), (AgentIcons::Colour, 1, 0), (AgentIcons::Plain, 3, 3), (AgentIcons::Colour, 3, 3), (AgentIcons::Plain, 2, 2), (AgentIcons::Colour, 2, 2)] {
        widgets::set_agent_icons(look);
        let (_guard, _handle, view) = window(cx, move |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            let ids: Vec<PaneId> = (0..panes).map(|at| FIRST + 10 + at).collect();
            tab_of(&mut ws, &ids, "tab", window, cx);
            ws
        });
        let state = cx.update(|cx| {
            let ws = view.read(cx);
            ws.card_state(ws.tabs[0].id, cx)
        });
        let found = state.map_or(0, |state| state.entries.len());
        assert_eq!(found, rows, "{look:?} with {panes} panes has {rows} rows of panes");
    }
}

#[gpui_kit::test]
fn a_row_has_its_state_word_at_the_right_never_cut_and_a_row_with_no_state_has_its_memory_there(cx: &mut TestAppContext) {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let long = "~/projects/some/very/deeply/nested/place/of/a/worktree-with-a-long-name";
        let _guard = drawn_rows(
            cx,
            appearance,
            4,
            vec![
                entry(1, "zsh", "/private/tmp", None, Some("18 MB")),
                entry(2, "OpenCode with a name that is far too long for the card to hold in one line of its width", long, Some("Needs you"), None),
                entry(3, "omp", "~/alpha", Some("Working"), Some("340 MB")),
            ],
        );
        let (card, rows) = (exact("tab-card-4"), exact("tab-card-rows-4"));
        assert!(near(rows.0, card.0 + anatomy::PAD) && rows.2 <= card.2 - 2.0 * anatomy::PAD + 0.05 && rows.2 > 200.0, "{appearance:?}: the rows are inside the padding: {rows:?} in {card:?}");
        let inner_right = card.0 + card.2 - anatomy::PAD;
        for at in 0..3 {
            let row = exact(&format!("tab-card-row-4-{at}"));
            assert!(row.3 >= anatomy::ROW - 0.05, "{appearance:?}: row {at} is at least a row high: {row:?}");
            assert!(near(row.0, rows.0) && row.2 <= rows.2 + 0.05, "{appearance:?}: row {at} is inside the list: {row:?}");
        }
        // A shell has no word, so its right column is what it holds in memory.
        let memory = exact("tab-card-row-memory-4-0");
        assert!(crate::probe::drawn_of("tab-card-row-word-4-0").is_none(), "{appearance:?}: a shell that stands at nothing has no word");
        assert!(near(memory.0 + memory.2, inner_right), "{appearance:?}: the memory is at the right edge: {memory:?} in {card:?}");
        // The word is at the right, whole, however long the name and the folder are.
        let word = exact("tab-card-row-word-4-1");
        let row = exact("tab-card-row-4-1");
        assert!(word.0 + word.2 <= inner_right + 0.05, "{appearance:?}: the word does not pass the card's edge: {word:?}");
        assert!(near(word.0 + word.2, row.0 + row.2), "{appearance:?}: the word ends at the right edge of its row: {word:?} {row:?}");
        assert!(word.0 > row.0 + row.2 / 2.0, "{appearance:?}: the word is in the right half and the long name has not pushed it: {word:?} {row:?}");
        // A row has a word or a memory, never both.
        assert!(crate::probe::drawn_of("tab-card-row-memory-4-1").is_none(), "{appearance:?}: a row with a word has no memory");
        assert!(crate::probe::drawn_of("tab-card-row-memory-4-2").is_none(), "{appearance:?}: a row with a word has no memory, even when it holds some");
        // The rows of the list of programs and of what runs are not drawn: the rows of panes say what they say.
        assert!(crate::probe::drawn_of("tab-card-programs-4").is_none() && crate::probe::drawn_of("tab-card-procs-4").is_none());
    }
}

#[gpui_kit::test]
fn the_rows_are_cut_to_twelve_and_the_others_are_counted(cx: &mut TestAppContext) {
    // Mended to the new fact: a stack is listed whole as far as a card can stand, twelve panes (it was eight, the cut of the list of programs).
    let entries: Vec<PaneEntry> = (0..15).map(|at| entry(at + 1, &format!("pane {at}"), "~/alpha", None, None)).collect();
    let _guard = drawn_rows(cx, Appearance::Dark, 2, entries);
    assert!(crate::probe::drawn_of("tab-card-row-2-11").is_some(), "{}", crate::probe::all());
    assert!(crate::probe::drawn_of("tab-card-row-2-12").is_none(), "no thirteenth row: the rest is counted in one line");
}

#[gpui_kit::test]
fn a_row_whose_agent_works_carries_what_it_said_on_a_second_line_and_a_row_of_an_agent_that_is_done_stays_one_line(cx: &mut TestAppContext) {
    // MENDED to the new fact (his A1013d, `one_line_tests`): the second line is only for an agent that works, and the folder stands on the line of the name, so the row with the
    // sentence is the 28 points of every row (it was a Done agent's three lines of 41).
    for appearance in [Appearance::Dark, Appearance::Light] {
        let sentence = "Refactored the parser so that it keeps going after an error and says where it stopped, in the words of the person";
        let mut works = entry(1, "claude", "~/alpha", Some("Working"), None);
        works.row.said = Some(sentence.to_string());
        let mut done = entry(2, "omp", "~/alpha", Some("Done"), None);
        done.row.said = Some(sentence.to_string());
        let _guard = drawn_rows(cx, appearance, 6, vec![works, done, entry(3, "zsh", "~/alpha", None, None)]);
        let (row, line, plain) = (exact("tab-card-row-6-0"), exact("tab-card-said-6-0"), exact("tab-card-row-6-2"));
        assert!(near(row.3, anatomy::ROW), "{appearance:?}: a row with a sentence is the name's line and the sentence's: {row:?}");
        assert!(near(plain.3, anatomy::ROW), "{appearance:?}: a row with none is the row it was: {plain:?}");
        assert!(near(line.3, 13.0), "{appearance:?}: the sentence is a line of 13 points: {line:?}");
        assert!(line.1 >= row.1 && line.1 + line.3 <= row.1 + row.3 + 0.05, "{appearance:?}: the sentence is inside its row: {line:?} in {row:?}");
        // A sentence is cut inside the column of the words and never pushes the word at the right out of the card.
        let word = exact("tab-card-row-word-6-0");
        assert!(line.0 + line.2 <= word.0 + 0.05, "{appearance:?}: the sentence ends before the word: {line:?} {word:?}");
        assert!(crate::probe::drawn_of("tab-card-said-6-2").is_none(), "{appearance:?}: a row that said nothing has no line for it");
        // An agent that is done said it too, and its row does not carry it: the tab's `Last` row does (`the_last_row_is_left_out...`).
        assert!(crate::probe::drawn_of("tab-card-said-6-1").is_none(), "{appearance:?}: the row of an agent that is done is one line");
    }
}

#[test]
fn the_last_row_is_left_out_of_the_card_of_panes_when_a_row_says_it_and_stays_when_none_does() {
    let last = Last { text: "Wrote the summary of the lorem notes".to_string(), who: "claude".to_string(), at: Some(100) };
    let found = Facts { branch: Some(facts::Branch { name: "fix-login".to_string(), dirty: 3, ..Default::default() }), last: Some(last), ..Facts::default() };
    let labels = |rows: &[facts::Row]| rows.iter().map(|row| row.label).collect::<Vec<_>>();
    // MENDED to the new fact (his A1013d): a row says what its agent said only while the agent works, so the sentence of an agent that is done is the `Last` row's.
    let mut saying = entry(1, "claude", "~/alpha", Some("Working"), None);
    saying.row.said = Some("Wrote the summary of the lorem notes".to_string());
    let mut finished = saying.clone();
    finished.row.word = Some("Done".to_string());
    let quiet = entry(2, "zsh", "~/alpha", None, None);
    assert_eq!(labels(&pane_card_rows(&found, &[finished, quiet.clone()], 160)), ["Last", "Branch", "Changes"], "a row of an agent that is done has no second line: the card says it in `Last`");
    assert_eq!(labels(&pane_card_rows(&found, &[saying.clone(), quiet.clone()], 160)), ["Branch", "Changes"], "the sentence is on its agent's row: the card says it once");
    assert_eq!(labels(&pane_card_rows(&found, &[quiet.clone(), entry(3, "omp", "~/alpha", None, None)], 160)), ["Last", "Branch", "Changes"], "no row says it: it stays");
    let mut elsewhere = saying;
    elsewhere.row.said = Some("Actioning the lorem request".to_string());
    assert_eq!(labels(&pane_card_rows(&found, &[elsewhere, quiet], 160)), ["Last", "Branch", "Changes"], "a row that says something else does not say it");
}

#[gpui_kit::test]
fn a_row_of_the_card_of_a_tab_has_an_age(cx: &mut TestAppContext) {
    for appearance in [Appearance::Dark, Appearance::Light] {
        // An agent that has stood at work for four minutes says so after its word, one that has stood so for forty seconds does not (a
        // minute is news), and the model it runs on, where its Thread says it, is said after the folder on the quiet line beside the name.
        let mut long = entry(1, "builder", "~/alpha", Some("Working"), None);
        long.row.held = Some(4 * 60);
        long.row.how = Some("Sonnet 5.5 \u{b7} high".to_string());
        let mut short = entry(2, "scout", "~/alpha", Some("Working"), None);
        short.row.held = Some(40);
        let _guard = drawn_rows(cx, appearance, 7, vec![long, short, entry(3, "zsh", "~/alpha", None, None)]);
        let (row, word, age) = (exact("tab-card-row-7-0"), exact("tab-card-row-word-7-0"), exact("tab-card-row-age-7-0"));
        assert!(age.0 >= word.0 + word.2, "{appearance:?}: the age is after the word: {age:?} {word:?}");
        assert!(near(age.0 + age.2, row.0 + row.2), "{appearance:?}: and ends the row at its right edge, where the word did: {age:?} {row:?}");
        assert!(near(age.1 + age.3 / 2.0, word.1 + word.3 / 2.0), "{appearance:?}: both stand on the one middle line of the row: {age:?} {word:?}");
        assert!(crate::probe::drawn_of("tab-card-row-age-7-1").is_none(), "{appearance:?}: forty seconds is no age");
        assert!(crate::probe::drawn_of("tab-card-row-age-7-2").is_none(), "{appearance:?}: a shell that stands at nothing has none");
        let place = exact("tab-card-row-place-7-0");
        // MENDED to the new fact (his A1013d): the folder and the model stand on the line of the name, after it, in the middle of the one line of the row (they were a line under the name).
        assert!(near(place.3, 13.0) && place.1 >= row.1 && place.1 + place.3 <= row.1 + row.3 + 0.05, "{appearance:?}: one quiet line on the line of the name: {place:?} in {row:?}");
        assert!((place.1 + place.3 / 2.0 - (row.1 + row.3 / 2.0)).abs() < 0.6 && near(row.3, anatomy::ROW), "{appearance:?}: in the middle of a row that is one line: {place:?} in {row:?}");
        assert!(crate::probe::drawn_of("tab-card-row-place-7-1").is_some(), "{appearance:?}: the folder is the same line where no model is known");
    }
}
