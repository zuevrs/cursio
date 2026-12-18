//! The facts under the name of a row of the tab's card are never cut in the middle (design62_blocks_cards_look, his A949e, the third rule of a block): his picture of the card (`a949_03`) had
//! `~/Documents/Qoder · GLM-5.3-Flash Unconso… · …`, cut by the box in the middle of the model. A window of GPUI's test platform draws the card of panes with paths and models that are wider
//! than a row's words, and the line that each row was given is measured against the box that drew it. The rule itself, in letters, is `fit_unit_tests`.

use super::*;
use crate::theme::Appearance;
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

const TAB: usize = 7;
// Numbers that no other test gives a pane.
const FIRST: PaneId = 9985;

/// The last drawn box `(x, y, width, height)` of a name, exact.
fn exact(name: &str) -> (f32, f32, f32, f32) {
    let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn: {}", crate::probe::all()));
    (x, y, w, h)
}

/// A row of the card of panes for a pane that runs `name` in `folder` on `how`; `word` is how it stands and `held` for how many seconds.
fn entry(pane: PaneId, name: &str, folder: &str, how: &str, word: Option<(&str, u64)>) -> PaneEntry {
    PaneEntry {
        row: facts::ProgramRow {
            pane,
            mark: (widgets::Tint::from(0x6b8cae), widgets::Face::Initials("cl".to_string())),
            name: name.to_string(),
            folder: Some(folder.to_string()),
            word: word.map(|(word, _)| word.to_string()),
            tone: facts::Tone::Calm,
            kid: false,
            said: None,
            held: word.map(|(_, held)| held),
            how: Some(how.to_string()),
        },
        status: word.map(|_| mark::Status::Working),
        memory: None,
        link: false,
    }
}

#[gpui_kit::test]
fn the_facts_under_a_name_are_fitted_to_their_box_the_path_gives_way_and_the_model_is_whole(cx: &mut TestAppContext) {
    let entries = vec![
        entry(FIRST, "omp", "~/Documents/Projects/alpha/beta/Qoder", "GLM-5.3-Flash \u{b7} medium", None),
        // MENDED to the new fact (his A1013d): the folder stands on the line of the name, which takes its room, so the row whose whole line is to fit has a short name.
        entry(FIRST + 1, "omp", "~", "deepseek-official \u{b7} medium", None),
        // A row with a word and an age at its right has the narrower box.
        entry(FIRST + 2, "opencode", "~/Documents/Projects/alpha/beta/Qoder", "GLM-5.3-Flash \u{b7} medium", Some(("Working", 240))),
    ];
    FITTED.with(|fitted| fitted.borrow_mut().clear());
    let theme = Theme::new(Appearance::Dark);
    let (_guard, handle, _card) = window(cx, move |_, _| FactsCard {
        label: "three".into(),
        hint: None,
        rows: Vec::new(),
        panes: Vec::new(),
        local: true,
        tab: TAB,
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
    // One line for each row, as the last frame that made the card fitted them and in the order of the rows (a frame that finds the card as it was does not make it again).
    let all: Vec<String> = FITTED.with(|fitted| fitted.borrow().clone());
    assert!(all.len() >= 3 && all.len().is_multiple_of(3), "three rows, each fitted once for each frame that made the card: {all:?}");
    let said = &all[all.len() - 3..];
    for (at, line) in said.iter().enumerate() {
        let (_, _, wide, _) = exact(&format!("tab-card-row-place-{TAB}-{at}"));
        let width = cx.update_window(handle, |_, window, _| fit::measure(window, line, agent_row::PLACE_SIZE, false)).unwrap();
        assert!(width <= wide + 0.01, "row {at}: `{line}` is {width} points wide in a box of {wide}: the box would cut it by its end");
    }
    // The long path of the first row gave way from its left, and the model with its level is whole; so is the second row's, which fits as it is.
    assert!(said[0].starts_with('\u{2026}'), "the path gave way from its left: {}", said[0]);
    assert!(said[0].contains("GLM-5.3-Flash"), "and the model is whole: {}", said[0]);
    assert_eq!(said[1], "~ \u{b7} deepseek-official \u{b7} medium", "a line that fits is not touched");
    assert!(said[2].contains("GLM-5.3-Flash"), "the model of a row with a word is whole too: {}", said[2]);
}
