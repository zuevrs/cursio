//! What the card of the Usage foot holds and how it answers (`usage_card`): the limits first and alone, then what was used; the switch of the
//! days; the lists of the models and the folders that open to every row; the money line; the card of another computer; and that every
//! control in it is a hit of at least 24 points. Where it stands and how it is put away are `usage_place_tests`.

use super::panel_foot_tests::{Layout, Scaled, open, told};
use super::*;
use crate::workspace::popover_kit::{click, spots};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The card, left to arrive: what opens mounts in a moment (`controls::mount`), and what is measured is where it comes to rest.
pub(super) fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::widgets::advance_clock(Duration::from_millis(600));
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// A panel with the card open over its foot, in the window `layout` says, with what `prepare` put into the workspace.
pub(super) fn opened(
    cx: &mut TestAppContext,
    layout: &Layout,
    prepare: impl FnOnce(&mut Workspace),
) -> (AnyWindowHandle, Entity<super::panel_foot_tests::PanelHost>) {
    let (handle, host) = open(cx, layout, prepare);
    click(cx, handle, "card-usage", "card-usage");
    settle(cx, handle);
    (handle, host)
}

pub(super) fn is_open(cx: &mut TestAppContext, host: &Entity<super::panel_foot_tests::PanelHost>) -> bool {
    cx.update(|cx| host.read(cx).ws.read(cx).files.card.usage_open())
}

fn state<R>(cx: &mut TestAppContext, host: &Entity<super::panel_foot_tests::PanelHost>, read: impl FnOnce(&Workspace) -> R) -> R {
    cx.update(|cx| read(host.read(cx).ws.read(cx)))
}

fn y_of(boxes: &std::collections::BTreeMap<String, [f32; 4]>, name: &str) -> f32 {
    boxes.get(name).unwrap_or_else(|| panic!("{name} is not drawn; drawn: {:?}", boxes.keys().collect::<Vec<_>>()))[1]
}

#[gpui_kit::test]
fn a_press_on_the_foot_opens_the_card_and_a_second_press_on_it_puts_it_away(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let _told = usage_foot::told_in_test(vec![told("Claude", 46, 71)]);
    let _guard = crate::probe::lock_window();
    let mut layout = Layout::new((1280.0, 836.0));
    layout.sessions = 6;
    let (handle, host) = open(cx, &layout, |_| {});
    // At rest: the foot, and no card.
    assert!(!is_open(cx, &host));
    assert!(!crate::workspace::popover_kit::drawn(cx, handle, "card-usage").contains(&"card-usage-card".to_string()));
    // A press opens it, and it takes the keyboard (Esc is heard there).
    click(cx, handle, "card-usage", "card-usage");
    settle(cx, handle);
    assert!(is_open(cx, &host));
    assert!(crate::workspace::popover_kit::drawn(cx, handle, "card-usage").contains(&"card-usage-card".to_string()));
    let focused = cx.update_window(handle, |_, window, cx| host.read(cx).ws.read(cx).files.card.usage.focus.as_ref().is_some_and(|focus| focus.is_focused(window))).unwrap();
    assert!(focused, "the card has the keyboard while it is open");
    assert!(state(cx, &host, |ws| ws.usage_describe()).contains("usage foot: Usage, Claude 71%, 336k today, card open"));
    // A second press, on the foot that stands under the layer of the card, puts it away, and it stays away (it is not put away and opened again).
    click(cx, handle, "card-usage", "card-usage");
    settle(cx, handle);
    assert!(!is_open(cx, &host), "a second press on the foot puts the card away");
    assert!(!crate::workspace::popover_kit::drawn(cx, handle, "card-usage").contains(&"card-usage-card".to_string()));
    assert!(state(cx, &host, |ws| ws.usage_describe()).contains("card shut"));
}

#[gpui_kit::test]
fn the_card_has_the_limits_first_and_alone_and_then_what_was_used_in_one_order(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let _told = usage_foot::told_in_test(vec![told("Claude", 46, 71), told("Codex", 19, 38)]);
    let _guard = crate::probe::lock_window();
    let (handle, _host) = opened(cx, &Layout::new((1280.0, 1200.0)), |_| {});
    let boxes = spots(cx, handle, "card-");
    // Each agent: its two windows. The limits are above every figure of what was used.
    for name in ["card-limits-claude", "card-limits-claude-5h", "card-limits-claude-week", "card-limits-codex", "card-limits-codex-5h", "card-limits-codex-week"] {
        assert!(boxes.contains_key(name), "{name} is not in the card: {:?}", boxes.keys().collect::<Vec<_>>());
    }
    let order = [
        "card-limits-claude",
        "card-limits-claude-5h",
        "card-limits-claude-week",
        "card-limits-codex",
        "card-usage-7d",
        "card-usage-today",
        "card-usage-cost",
        "card-usage-chart",
        "card-usage-model-0",
        "card-usage-folder-0",
    ];
    for pair in order.windows(2) {
        assert!(y_of(&boxes, pair[0]) < y_of(&boxes, pair[1]), "{} is not over {} in the card", pair[0], pair[1]);
    }
}

#[gpui_kit::test]
fn with_no_limit_told_the_card_begins_with_what_was_used(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let _guard = crate::probe::lock_window();
    let (handle, _host) = opened(cx, &Layout::new((1280.0, 1000.0)), |_| {});
    let boxes = spots(cx, handle, "card-");
    assert!(!boxes.keys().any(|name| name.starts_with("card-limits")), "a limit is drawn though none was told: {:?}", boxes.keys().collect::<Vec<_>>());
    assert!(boxes.contains_key("card-usage-7d") && boxes.contains_key("card-usage-chart"));
    // The first thing in the card is the switch of the days, under its heading.
    let card = boxes["card-usage-card"];
    assert!(boxes["card-usage-7d"][1] - card[1] < 60.0, "the switch is not at the top of the card: {:?} in {card:?}", boxes["card-usage-7d"]);
}

#[gpui_kit::test]
fn the_switch_of_the_days_takes_the_card_from_7_days_to_30_and_back_and_the_choice_is_kept(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let _guard = crate::probe::lock_window();
    let (handle, host) = opened(cx, &Layout::new((1280.0, 1200.0)), |_| {});
    let days = |cx: &mut TestAppContext| -> usize { spots(cx, handle, "card-usage-day-").len() };
    assert_eq!(days(cx), 7);
    assert!(state(cx, &host, |ws| ws.usage_describe()).contains("usage period: 7 days"));
    click(cx, handle, "card-usage", "card-usage-30d");
    settle(cx, handle);
    assert_eq!(days(cx), 30, "the chart of 30 days has 30 columns");
    let said = state(cx, &host, |ws| ws.usage_describe());
    assert!(said.contains("usage period: 30 days"), "{said}");
    assert!(state(cx, &host, |ws| ws.files.card.usage_saved()), "the days that the switch is at go into the layout");
    // Today's column is the same in both: today is today.
    assert!(said.contains("usage: 336k today"), "{said}");
    click(cx, handle, "card-usage", "card-usage-7d");
    settle(cx, handle);
    assert_eq!(days(cx), 7);
    assert!(!state(cx, &host, |ws| ws.files.card.usage_saved()));
    // The card stays open through a press on its own switch.
    assert!(is_open(cx, &host));
}

#[gpui_kit::test]
fn the_models_and_the_folders_show_four_rows_and_the_rest_are_one_press_away_and_back(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let _guard = crate::probe::lock_window();
    let (handle, host) = opened(cx, &Layout::new((1280.0, 1400.0)), |ws| {
        // Eight folders, so that the folders have a list that is longer than four as well.
        let mut spent = ws.files.card.spend.take().expect("a spend");
        let used = sessions::Kinds { claude: sessions::Usage { fresh: 5_000, out: 1_000, cached: 0, ..Default::default() }, ..sessions::Kinds::default() };
        spent.week.projects = (0..8).map(|ix| (PathBuf::from(format!("/work/folder-{ix}")), used)).collect();
        ws.files.card.spend = Some(spent);
    });
    let names = |cx: &mut TestAppContext, prefix: &str| -> Vec<String> {
        spots(cx, handle, "card-usage-").into_keys().filter(|name| name.starts_with(prefix) && name.matches('-').count() == 3).collect()
    };
    // Six models: the first four are rows, then one line says what is left.
    assert_eq!(names(cx, "card-usage-model-").len(), 4, "{:?}", names(cx, "card-usage-model-"));
    assert!(spots(cx, handle, "card-usage-").contains_key("card-usage-models-more"));
    click(cx, handle, "card-usage-", "card-usage-models-more");
    settle(cx, handle);
    assert_eq!(names(cx, "card-usage-model-").len(), 6, "the six models are all rows once the line is pressed");
    assert!(state(cx, &host, |ws| ws.files.card.usage.models_all));
    assert!(!state(cx, &host, |ws| ws.files.card.usage.folders_all), "the folders are a list of their own");
    click(cx, handle, "card-usage-", "card-usage-models-more");
    settle(cx, handle);
    assert_eq!(names(cx, "card-usage-model-").len(), 4, "and the same line shuts the list again");
    // The folders: eight, four and one line, and the line has its own state.
    assert_eq!(names(cx, "card-usage-folder-").len(), 4);
    click(cx, handle, "card-usage-", "card-usage-folders-more");
    settle(cx, handle);
    assert_eq!(names(cx, "card-usage-folder-").len(), 8);
    assert!(state(cx, &host, |ws| ws.files.card.usage.folders_all));
}

#[gpui_kit::test]
fn the_money_line_is_what_it_would_cost_if_paid_per_use_and_says_how_sure_it_is(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let _guard = crate::probe::lock_window();
    let (handle, host) = opened(cx, &Layout::new((1280.0, 1000.0)), |_| {});
    assert!(spots(cx, handle, "card-usage-").contains_key("card-usage-cost"), "the money line is drawn");
    let said = state(cx, &host, |ws| ws.usage_describe());
    let line = said.lines().find(|line| line.starts_with("usage cost: ")).unwrap_or_else(|| panic!("no cost in:\n{said}"));
    // Six models, one of them with no price and one with none named: the amount is a floor, said so, and it begins the sentence.
    assert!(line.starts_with("usage cost: At least $") && line.ends_with(" if paid per use"), "{line}");
}

#[gpui_kit::test]
fn the_card_of_another_computer_has_no_limits_and_says_they_are_read_here_only(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let _told = usage_foot::told_in_test(vec![told("Claude", 90, 95)]);
    let _guard = crate::probe::lock_window();
    let far = || Far::over("devbox".to_string(), Duration::from_secs(60), std::sync::Arc::new(|| Err(std::io::Error::other("no computer in a test"))));
    let (handle, _host) = opened(cx, &Layout::new((1280.0, 1000.0)), |ws| {
        ws.machine = Some("devbox".to_string());
        ws.far = Some(far());
    });
    let boxes = spots(cx, handle, "card-");
    assert!(!boxes.keys().any(|name| name.starts_with("card-limits")), "a limit of this computer is shown for another: {:?}", boxes.keys().collect::<Vec<_>>());
    assert!(boxes.contains_key("card-usage-note"), "the card says that the limits are read here only");
    assert!(boxes.contains_key("card-usage-7d"), "what the far computer's agents used is there");
    // A computer that cannot tell says why, in the card as well as in the foot.
    let (handle, _host) = opened(cx, &Layout::new((1280.0, 1000.0)), |ws| {
        ws.machine = Some("devbox".to_string());
        ws.far = Some(far());
        let empty = sessions::Spend::default();
        ws.files.card.spend = Some(Spent {
            week: empty.clone(),
            month: empty,
            at: Instant::now() + Duration::from_secs(3600),
            trouble: Some("Cursio on me@older is older than this one".to_string()),
        });
    });
    let boxes = spots(cx, handle, "card-");
    assert!(boxes.contains_key("card-usage-trouble"), "{:?}", boxes.keys().collect::<Vec<_>>());
    assert!(!boxes.contains_key("card-usage-7d"), "no days to switch when none are told");
}

/// Every control of the open card that the pointer presses is at least 24 points in both sides (`controls::HIT`), at 100 and at 140 percent (the most
/// that the interface has, `UiScale::MOST`; the boxes of the window are in the pixels of the screen: 24 points are 33.6 of them at 140); the boxes that are named for the scripts and
/// are not pressed are listed with the reason.
#[gpui_kit::test]
fn every_control_of_the_card_and_the_foot_is_a_hit_of_24_points_at_100_and_at_140_percent_the_most_there_is(cx: &mut TestAppContext) {
    const NOT_PRESSED: &[(&str, &str)] = &[
        ("card-usage-day-", "a column of the chart is not pressed: the pointer rests on it for its day (a tooltip), and the chart is 66 high"),
        ("card-usage-note", "words: why limits are not told for another computer"),
        ("card-usage-trouble", "words: why another computer cannot tell what it used"),
        ("card-usage-edge", "the hairline over the foot"),
        ("card-usage-caption-", "words: the name of a section, a line of 26 with its words of 16 in it, which no one presses"),
    ];
    let _scaled = Scaled;
    let _told = usage_foot::told_in_test(vec![told("Claude", 46, 96)]);
    for scale in [100u32, 140] {
        let _guard = crate::probe::lock_window();
        let layout = Layout::new((1280.0, 1400.0)).scaled(scale);
        let factor = layout.factor();
        let (handle, _host) = opened(cx, &layout, |_| {});
        let boxes = spots(cx, handle, "card-");
        let mut small = Vec::new();
        for (name, [_, _, width, height]) in &boxes {
            // The words and the numbers of a row of a list (`card-usage-model-0-name`) are in the row, which takes the pointer and is 24 high.
            let in_a_row = (name.starts_with("card-usage-model-") || name.starts_with("card-usage-folder-")) && name.matches('-').count() >= 4;
            if !(name.starts_with("card-usage") || name.starts_with("card-limits")) || in_a_row || NOT_PRESSED.iter().any(|(quiet, _)| name.starts_with(quiet)) {
                continue;
            }
            if width / factor < controls::HIT - 0.05 || height / factor < controls::HIT - 0.05 {
                small.push(format!("{name}: {:.1} x {:.1}", width / factor, height / factor));
            }
        }
        assert!(small.is_empty(), "controls of the card under 24 points at {scale}%: {small:?}");
        assert!(boxes.keys().any(|name| name == "card-usage-7d") && boxes.keys().any(|name| name == "card-usage-models-more"), "the card was not opened whole");
    }
}
