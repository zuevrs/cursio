//! The chip of the update mark (build285, his A836 and A837: «сделано прикольнее иконками, а не просто 3 апдейтс»): the marks of the things that have a newer version,
//! up to three, one size and one step apart, and after them the words `Update (3)` (the count alone where the window is under `WORD_FROM`, the first mark alone under 480 points). Windows
//! of GPUI's test platform with the rows given by hand (`update_rows_tests::open`), so no program is started and nothing is asked of a network: no agent with an update, one, three and
//! five, and the width rules of the bar.
//!
//! His A1085e (rule 8): the marks lost their plate and their hairline rim, so the pins of the rim (a mark's box was the 18 within its rim) and of the overlap of the cards (a third, 5 to
//! 8 of 20) are mended to the new fact or deleted: they fixed the look, not a behaviour. What stays is the order, the line, the step and the widths the bar was told. The step itself is
//! `MARK_STEP`, read from the code and not written in a test: the marks are bare pictures that must not touch (b4570), and what it is is a look. The `+N` after the third mark and the arrow
//! after it are gone (the words say how many, and the marks of the fourth thing on are not drawn): the pins of their places went with them.

use super::popover_kit::click;
use super::update_notice::{self, CHIP_PAD, MARK_SIZE, MARK_STEP, Shown};
use super::update_rows_tests::{boxes, drawn, look, open, record, three};
use crate::design::rhythm::CONTROL;
use crate::update_check::agents::AgentLook;
use gpui_kit::TestAppContext;

const NEWEST: &str = "0.1.0-alpha.2";

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.51
}

/// The five agents of a Mac that is behind with all of them, in the order of the Agents page (Cursor Agent is told by the day of its build).
fn five() -> Vec<AgentLook> {
    vec![
        look("claude", "2.1.2", "2.1.9"),
        look("codex", "0.162.0", "0.164.0"),
        look("gemini", "0.63.1", "0.65.0"),
        look("cursor", "2026.11.05-86047df", "2026.11.13-eacade1"),
        look("pi", "1.0.0", "1.1.0"),
    ]
}

/// The names of the parts of the chip that are drawn, left to right.
fn parts(all: &std::collections::BTreeMap<String, [f32; 4]>) -> Vec<String> {
    let mut named: Vec<(&String, &[f32; 4])> = all.iter().filter(|(name, _)| name.starts_with("update-mark-")).collect();
    named.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    named.into_iter().map(|(name, _)| name.trim_start_matches("update-mark-").to_string()).collect()
}

#[gpui_kit::test]
fn no_agent_with_an_update_has_no_chip_and_no_part_of_one(cx: &mut TestAppContext) {
    let (_guard, handle, _, _) = open(cx, 1000.0, "chip-none", record("", Vec::new()), true);
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-mark"), "nothing is newer: no mark");
    assert!(parts(&all).is_empty(), "{:?}", all.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn one_agent_is_its_mark_and_the_words_and_the_chip_is_as_wide_as_they_are_and_no_wider(cx: &mut TestAppContext) {
    let (_guard, handle, _, _) = open(cx, 1000.0, "chip-one", record("", vec![look("claude", "2.1.2", "2.1.9")]), true);
    let all = boxes(cx, handle);
    let (chip, claude, word) = (all["update-mark"], all["update-mark-claude"], all["update-mark-word"]);
    assert_eq!(parts(&all), ["claude", "word"], "the mark and the words, and no `+N`, no arrow: {:?}", all.keys().collect::<Vec<_>>());
    // The chip is as wide as its padding, the mark, the step to the words and the room of the words. The line that said it is a control's 28 high is DELETED (his A1336, rule 8: a pin of a size that a
    // deliberate change breaks): in the bar it is a pill of the row's one thickness now, as the capsules and the chips of the tabs beside it are (`capsule_height`).
    assert!(near(chip[2], update_notice::chip_width(1, Shown::Word)), "{chip:?} against {}", update_notice::chip_width(1, Shown::Word));
    assert!(near(claude[2], MARK_SIZE) && near(claude[3], MARK_SIZE), "a mark's box is 20 across: {claude:?}");
    assert!(near(claude[0], chip[0] + CHIP_PAD), "the mark stands after the padding: {claude:?} {chip:?}");
    assert!(near(claude[1] + claude[3] / 2.0, chip[1] + chip[3] / 2.0), "and in the middle of the chip's height: {claude:?} {chip:?}");
    assert!(word[0] >= claude[0] + claude[2] && near(word[0] + word[2], chip[0] + chip[2] - CHIP_PAD), "the words are the last thing, before the padding: {word:?} {chip:?}");
    assert!(near(word[1] + word[3] / 2.0, chip[1] + chip[3] / 2.0), "{word:?}");
    // A press opens what it opens today: the list.
    click(cx, handle, "", "update-mark");
    let all = boxes(cx, handle);
    assert!(drawn(&all, "update-list") && drawn(&all, "update-list-row-claude"), "{:?}", all.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn three_agents_are_three_marks_that_stand_a_step_apart_on_one_line_in_the_order_of_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, _, _) = open(cx, 1000.0, "chip-three", record("", three()), true);
    let all = boxes(cx, handle);
    let (chip, claude, codex, gemini) = (all["update-mark"], all["update-mark-claude"], all["update-mark-codex"], all["update-mark-gemini"]);
    assert_eq!(parts(&all), ["claude", "codex", "gemini", "word"], "the order of the list, the words after the marks: {:?}", all.keys().collect::<Vec<_>>());
    for mark in [claude, codex, gemini] {
        assert!(near(mark[2], MARK_SIZE) && near(mark[3], MARK_SIZE), "{mark:?}");
        assert!(near(mark[1], claude[1]), "on one line: {mark:?} {claude:?}");
    }
    // Each begins one step on from the one before (the layout lands on whole points, so a half point is lost).
    assert!(near(codex[0] - claude[0], MARK_STEP) && near(gemini[0] - codex[0], MARK_STEP), "{claude:?} {codex:?} {gemini:?}");
    assert!(near(chip[2], update_notice::chip_width(3, Shown::Word)), "{chip:?}");
    // A sum of boxes that were each put on a whole point is told to the whole point.
    let word = all["update-mark-word"];
    let end = gemini[0] + gemini[2] + crate::controls::SM + word[2] + CHIP_PAD;
    assert!((end - (chip[0] + chip[2])).abs() <= 1.0, "the last mark, a step, the words and the padding end the chip: {gemini:?} {chip:?}");
}

#[gpui_kit::test]
fn five_agents_are_three_marks_and_the_words_and_the_marks_after_the_third_are_not_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, _, _) = open(cx, 1000.0, "chip-five", record("", five()), true);
    let all = boxes(cx, handle);
    assert_eq!(parts(&all), ["claude", "codex", "gemini", "word"], "{:?}", all.keys().collect::<Vec<_>>());
    assert!(!drawn(&all, "update-mark-cursor") && !drawn(&all, "update-mark-pi"), "the fourth and the fifth are told by the count of the words, not drawn");
    assert!(!drawn(&all, "update-mark-more") && !drawn(&all, "update-mark-arrow"), "no `+2` and no arrow: the words say how many");
    let (chip, gemini, word) = (all["update-mark"], all["update-mark-gemini"], all["update-mark-word"]);
    assert!(word[0] >= gemini[0] + gemini[2], "the words stand after the third mark: {gemini:?} {word:?}");
    assert!(near(chip[2], update_notice::chip_width(5, Shown::Word)), "{chip:?}");
    // The list that it opens has the five rows, which the chip does not draw.
    click(cx, handle, "", "update-mark");
    let all = boxes(cx, handle);
    for key in ["claude", "codex", "gemini", "cursor", "pi"] {
        assert!(drawn(&all, &format!("update-list-row-{key}")), "{key}");
    }
}

#[gpui_kit::test]
fn cursios_own_mark_is_the_first_of_the_chip_when_the_app_is_newer_too(cx: &mut TestAppContext) {
    let (_guard, handle, _, _) = open(cx, 1000.0, "chip-app", record(NEWEST, three()), true);
    let all = boxes(cx, handle);
    assert_eq!(parts(&all), ["app", "claude", "codex", "word"], "Cursio first, then the agents, and the words count Gemini CLI too: {:?}", all.keys().collect::<Vec<_>>());
    assert!(near(all["update-mark"][2], update_notice::chip_width(4, Shown::Word)));
}

#[gpui_kit::test]
fn the_chip_has_the_width_that_the_bar_was_told(cx: &mut TestAppContext) {
    for (count, looks) in [(1, five()[..1].to_vec()), (2, five()[..2].to_vec()), (3, three()), (5, five())] {
        let (_guard, handle, _, _) = open(cx, 1000.0, &format!("chip-width-{count}"), record("", looks), true);
        let all = boxes(cx, handle);
        assert!(near(all["update-mark"][2], update_notice::mark_room_of(count, Shown::Word) - crate::controls::SM), "{count}: the room the bar keeps is the chip and the step after it");
    }
}

#[gpui_kit::test]
fn the_geometry_of_the_chip_does_not_depend_on_the_look_of_the_agents_icons(cx: &mut TestAppContext) {
    let plain = {
        let (_guard, handle, _, _) = open(cx, 1000.0, "chip-plain", record("", five()), true);
        boxes(cx, handle)
    };
    crate::widgets::set_agent_icons(crate::config::AgentIcons::Colour);
    let colour = {
        let (_guard, handle, _, _) = open(cx, 1000.0, "chip-colour", record("", five()), true);
        boxes(cx, handle)
    };
    crate::widgets::set_agent_icons(crate::config::AgentIcons::Plain);
    for name in ["update-mark", "update-mark-claude", "update-mark-codex", "update-mark-gemini", "update-mark-word"] {
        assert!(plain[name].iter().zip(colour[name]).all(|(a, b)| near(*a, b)), "{name}: {:?} against {:?}", plain[name], colour[name]);
    }
}

/// Under 480 points the chip is the first thing's mark alone, in a button of the bar's size, with no words. MENDED to the new fact (his A1650, the icons of the agents' updates were gone): the pin held
/// that the button had no mark in it, a bare green dot; now it has the first thing's own mark, which is Cursio's where the app is newer too and the first agent's where only agents are, and a press on it
/// opens the list as the chip's does.
#[gpui_kit::test]
fn under_480_points_the_chip_is_the_first_mark_alone_and_has_no_words(cx: &mut TestAppContext) {
    {
        let (_guard, handle, _, _) = open(cx, 479.0, "chip-narrow", record(NEWEST, five()), true);
        let all = boxes(cx, handle);
        let chip = all["update-mark"];
        assert!(near(chip[2], CONTROL) && near(chip[3], CONTROL), "a button of the bar and nothing more: {chip:?}");
        assert_eq!(parts(&all), ["app"], "the first thing's own mark and no words in the button: {:?}", all.keys().collect::<Vec<_>>());
        assert!(near(update_notice::mark_room_of(6, Shown::Dot), CONTROL + crate::controls::SM), "and it takes the room it always took");
    }
    {
        let (_guard, handle, _, _) = open(cx, 479.0, "chip-narrow-agents", record("", five()), true);
        let all = boxes(cx, handle);
        assert_eq!(parts(&all), ["claude"], "with only agents newer the first of them is the one mark: {:?}", all.keys().collect::<Vec<_>>());
        click(cx, handle, "", "update-mark");
        let all = boxes(cx, handle);
        assert!(drawn(&all, "update-list") && drawn(&all, "update-list-row-claude"), "a press on it opens the list: {:?}", all.keys().collect::<Vec<_>>());
    }
    // A window of 480 points has the chip with the count, in the room that the bar gives it. (The room is there because the strip's chip, at the left of the tabs, is the folder and its dot alone
    // under 576 points, `strip_scope::COMPACT_UNDER`, which was 540 before the clock stood at the left of the strip again: with its words the chip took 85 points more and `bar-more` stood 25 points
    // over the edge of a window of 480.)
    let (_guard, handle, _, _) = open(cx, 480.0, "chip-480", record(NEWEST, five()), true);
    let all = boxes(cx, handle);
    assert!(near(all["update-mark"][2], update_notice::chip_width(6, Shown::Count)) && drawn(&all, "update-mark-app"), "{:?}", all.keys().collect::<Vec<_>>());
    let (chip, search, more) = (all["update-mark"], all["palette"], all["bar-more"]);
    assert!(chip[0] + chip[2] <= search[0] && search[0] + search[2] <= more[0] && more[0] + more[2] <= 480.0, "{chip:?} {search:?} {more:?}");
}

/// The chip with the count alone has the sign of an update before the count, and two marks at the most, the sign standing in the room of the third: three marks and a bare number said nothing of what they
/// were for. The sign stands in the box of the count's words, so what the pointer does to the chip moves nothing, and the chip with the word has none.
#[gpui_kit::test]
fn the_count_alone_has_the_sign_of_an_update_before_it_and_the_word_has_none(cx: &mut TestAppContext) {
    let wide = update_notice::WORD_FROM;
    {
        let (_guard, handle, _, _) = open(cx, wide - 1.0, "chip-sign", record("", five()), true);
        let all = boxes(cx, handle);
        assert!(drawn(&all, "update-mark-claude") && drawn(&all, "update-mark-codex") && !drawn(&all, "update-mark-gemini"), "two marks at the most: {:?}", all.keys().collect::<Vec<_>>());
        let (chip, codex, sign, word) = (all["update-mark"], all["update-mark-codex"], all["update-mark-sign"], all["update-mark-word"]);
        // The box of the count is a little over its digits and the sign and the digits are centred in it, so the sign can stand a point or two out of its left end where the digits are the wider.
        assert!(sign[0] >= word[0] - 2.0 && sign[0] + sign[2] <= word[0] + word[2], "the sign stands in the box of the count: {sign:?} {word:?}");
        assert!(word[0] >= codex[0] + codex[2] && sign[0] + sign[2] <= chip[0] + chip[2], "after the marks and inside the chip: {codex:?} {sign:?} {chip:?}");
        assert!(near(sign[1] + sign[3] / 2.0, chip[1] + chip[3] / 2.0), "in the middle of the chip's height: {sign:?} {chip:?}");
        assert!(near(chip[2], update_notice::chip_width(5, Shown::Count)), "{chip:?}");
    }
    let (_guard, handle, _, _) = open(cx, wide, "chip-no-sign", record("", five()), true);
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-mark-sign"), "the word says what the marks are for: {:?}", all.keys().collect::<Vec<_>>());
}

/// The words of the chip (`Update (3)`) come with a window of `WORD_FROM` points: under it the marks have the count alone, which is the room the bar has to spare beside the clock, the strip's
/// chip, the search and the menu.
#[gpui_kit::test]
fn the_chip_has_the_words_from_the_width_that_has_the_room_for_them_and_the_count_alone_under_it(cx: &mut TestAppContext) {
    let wide = update_notice::WORD_FROM;
    for (width, shown) in [(wide - 1.0, Shown::Count), (wide, Shown::Word), (wide + 1.0, Shown::Word)] {
        let (_guard, handle, _, _) = open(cx, width, &format!("chip-form-{width}"), record(NEWEST, five()), true);
        let all = boxes(cx, handle);
        assert!(near(all["update-mark"][2], update_notice::chip_width(6, shown)), "{width}: the chip is the {shown:?} form: {:?}", all["update-mark"]);
    }
    assert_eq!((update_notice::form_by_width(479.0), update_notice::form_by_width(480.0), update_notice::form_by_width(wide - 1.0), update_notice::form_by_width(wide)), (Shown::Dot, Shown::Count, Shown::Count, Shown::Word));
}

/// The chip of Cursio and five agents stands inside every window from 480 points up, beside the clock, the strip's chip, the search and the menu, and no part of the bar's row lies over
/// another (`build_horizontal_sessions_door`, his A983c: the clock takes 36 points at the left of the strip again, and `strip_scope::COMPACT_UNDER` was set when it was not there: at 540
/// the right group stood a point past the edge, so the width is 576 now). The widths are where the room of the row runs out: the edge of the compact chip (575 and 576, 539 and 540
/// where it was before the clock), the edge of the chip's words (799 and 800) and the rest.
#[gpui_kit::test]
fn the_chip_of_five_agents_stands_inside_a_window_from_480_points_with_the_clock_and_the_strips_chip(cx: &mut TestAppContext) {
    let mut over = Vec::new();
    for width in [480.0_f32, 500.0, 520.0, 539.0, 540.0, 541.0, 560.0, 575.0, 576.0, 577.0, 600.0, 700.0, 799.0, 800.0, 801.0, 1000.0] {
        let (_guard, handle, _, _) = open(cx, width, &format!("chip-at-{width}"), record(NEWEST, five()), true);
        let all = boxes(cx, handle);
        let row: Vec<(&str, [f32; 4])> = ["sessions", "strip-scope-chip", "update-mark", "palette", "bar-more"]
            .into_iter()
            .map(|name| (name, all.get(name).copied().unwrap_or_else(|| panic!("{width}: the bar draws {name}: {:?}", all.keys().collect::<Vec<_>>()))))
            .collect();
        let end = row.iter().map(|(_, spot)| spot[0] + spot[2]).fold(0.0_f32, f32::max);
        let lies_over: Vec<String> = row.windows(2).filter(|pair| pair[0].1[0] + pair[0].1[2] > pair[1].1[0] + 0.5).map(|pair| format!("{} over {}", pair[0].0, pair[1].0)).collect();
        if end > width + 0.5 || !lies_over.is_empty() {
            over.push(format!("{width}: the row ends at {end:.1}, {lies_over:?}, {row:?}"));
        }
    }
    assert!(over.is_empty(), "{over:#?}");
}

/// The preview can change with the sidebar, but the same press must still open every offer.
#[gpui_kit::test]
fn the_sidebar_preview_keeps_the_total_clear_and_opens_the_full_list(cx: &mut TestAppContext) {
    use gpui_kit::AppContext as _;
    let (_guard, handle, workspace, _) = open(cx, 1000.0, "side-preview", record(NEWEST, five()), true);
    for width in [220.0, 230.0, 280.0] {
        workspace.update(cx, |ws, cx| {
            ws.config.tabs = crate::config::TabsLayout::Vertical;
            ws.sidebar.width = Some(width);
            cx.notify();
        });
        let seen = boxes(cx, handle);
        let chip = seen["side-update-list"];
        let mut edge = chip[0];
        let mut keys = vec!["update-mark-claude", "update-mark-codex"];
        assert_eq!(drawn(&seen, "update-mark-gemini"), width >= 230.0);
        if width >= 230.0 {
            keys.push("update-mark-gemini");
        }
        keys.push("update-mark-count");
        for name in keys {
            let item = seen[name];
            assert!(item[0] >= edge - 0.5, "{name} overlaps its neighbour at {width}");
            edge = item[0] + item[2];
        }
        assert!(edge <= chip[0] + chip[2] + 0.5, "the total stays in the chip");
    }
    click(cx, handle, "", "side-update-list");
    let list = boxes(cx, handle);
    assert!(drawn(&list, "update-list-row-app") && drawn(&list, "update-list-row-cursor"));
}

// The preview grows from two vendors to three as room allows. The total always covers every offer.
#[test]
fn the_footer_adds_vendors_as_the_column_grows_without_losing_the_total() {
    for board_count in [false, true] {
        for count in 1..=12 {
            let mut previous = 0;
            for column in (200..=800).step_by(5).map(|column| column as f32) {
                let shown = update_notice::foot_shown(count, column, board_count);
                let drawn = update_notice::marks_drawn(count, shown);
                assert!(drawn >= previous && drawn <= count);
                assert_eq!(update_notice::tail_text(count, shown), count.to_string());
                if (220.0..230.0).contains(&column) {
                    assert_eq!(drawn, count.min(2));
                }
                previous = drawn;
            }
            assert_eq!(previous, count.min(3));
        }
    }
}
