//! The calm Tools page (the owner's choice A of `design6_settings_calm`, built by `build6_settings_pages2`), the parts that need a window:
//! what is drawn at rest and what is not (the three levels, the Threads and each agent, one line for `More`), how a row opens and shuts,
//! the Tab key, Enter, Space and Esc on a row, what a search finds behind `More`, the narrowest window and the size of every control.
//! Nothing is started and nothing is written: a press is only heard from the window, and Give and Take away are never pressed here (they
//! change an agent's own list), only reached.

use super::rows_keyboard::{keyboard_is, tab_to, tap};
use super::welcome_settings::narrow;
use super::*;
use crate::welcome::Agent;
use mcp_setup::Standing;
use std::collections::BTreeSet;

/// The agents that the page lists, as their rows are named: the slug of what the row says.
const SLUGS: [&str; 6] = ["claude-code", "codex", "cursor-agent", "omp", "pi", "opencode"];

/// The names that belong to the page itself and not to the window's chrome (the pages, the search, the head).
const OURS: [&str; 9] = [
    "tools-",
    "chat-tools",
    "settings-advanced-tools",
    "region-now",
    "link-point-at-the-screen",
    "claude-limits",
    "client-prompt",
    "settings-browser-",
    "settings-row-",
];

/// How the agents stand, by hand (the page reads the real lists of the Mac when it opens, and a test must not depend on them): one with
/// no tools, one that has the chosen level, one that has another, one that starts a Cursio that is gone, one that is not installed and
/// one whose list cannot be read. That is every word the page has for an agent, and every one of its steps. The agent that is not installed is LISTED here, as every
/// test of a row wants it: where some agent is here the page folds the ones that are not behind one line, and `the_agents_that_are_not_installed_...` is the test of that.
pub(super) fn agents_stand(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) {
    let (wanted, look) = (config::ToolsSet::Panes.options().words(), config::ToolsSet::Look.options().words());
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.tools = vec![
                ToolEntry { agent: Agent::Claude, here: true, standing: Standing::Absent },
                ToolEntry { agent: Agent::Codex, here: true, standing: Standing::Current(wanted.clone()) },
                ToolEntry { agent: Agent::Cursor, here: true, standing: Standing::Current(look.clone()) },
                ToolEntry { agent: Agent::Omp, here: true, standing: Standing::Elsewhere { command: "/old/cursio".into(), gone: true } },
                ToolEntry { agent: Agent::Pi, here: false, standing: Standing::Absent },
                ToolEntry { agent: Agent::OpenCode, here: true, standing: Standing::Broken("its list is not valid JSON".into()) },
            ];
            view.tools_missing_shown = true;
            cx.notify();
        })
    })
    .expect("the window is open");
}

pub(super) fn tools_window(cx: &mut TestAppContext, config: &Config) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let (guard, handle, view) = settings_window(cx, Page::Tools, config);
    agents_stand(cx, handle, &view);
    (guard, handle, view)
}

/// The page taken down to a control that is under the fold, as a script would scroll, and drawn again: what is below the window of the
/// body is drawn (and named), but a press there lands on nothing.
fn into_view(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
    let first = drawn_to(cx, handle, view, name);
    let (body, at) = (first.at("settings-body"), first.at(name));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            let now = f32::from(view.scroll.offset().y);
            let longest = f32::from(view.scroll.max_offset().y);
            let to = (now - (at.y - body.y - 150.0)).clamp(-longest, 0.0);
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(to)));
            cx.notify();
        });
    })
    .expect("the window is open");
    drawn(cx, handle)
}

/// A press on a control that may be under the fold: the page is taken down to it first.
pub(super) fn press_on(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &'static str) -> Drawn {
    into_view(cx, handle, view, name);
    click(cx, handle, name);
    drawn(cx, handle)
}

/// What kind of control a name is: the name without the agent it is for (`tools-give-codex` is a `tools-give`), and the three levels
/// together.
fn kind_of(name: &str) -> String {
    if name.starts_with("tools-set-") {
        return "tools-set".to_string();
    }
    for slug in SLUGS.iter().chain(["threads"].iter()) {
        if let Some(kind) = name.strip_suffix(&format!("-{slug}")) {
            return kind.to_string();
        }
    }
    name.to_string()
}

/// The words of a row that `name_and_rest` names for the tests since g5 (`tools-agent-name-3` and `tools-agent-rest-3`, `tools-threads-name-0`
/// and `-rest-0`): a name and where it stands, drawn in ONE size. They are text and not controls, and the row round them takes the press
/// (`tools-row-*`), as `catalogue-name-*` is for the Agents page; so they are not counted among the controls of the page (the pins that count
/// the controls, their kinds and their hit sizes keep their numbers: this was mended to the new fact and nothing was loosened).
const WORDS: [&str; 2] = ["tools-agent-", "tools-threads-"];

/// What the page names, wherever it is drawn: the controls, and the other boxes the tests read (not the words of the rows, `WORDS`).
pub(super) fn page_names(boxes: &Drawn) -> Vec<String> {
    boxes
        .0
        .keys()
        .filter(|name| OURS.iter().any(|start| name.starts_with(start)) && !WORDS.iter().any(|start| name.starts_with(start)))
        .cloned()
        .collect()
}

/// What the page names, less the browser's card (b3783): it is on the page at rest as the three levels are, and the counts of what the calm page draws are of the rest of it.
pub(super) fn without_the_browsers_card(names: Vec<String>) -> Vec<String> {
    names.into_iter().filter(|name| !name.starts_with("settings-browser-") && !name.starts_with("settings-row-")).collect()
}

/// What the search lists for `typed`: page, title and the group of advanced settings the row is in.
fn found(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, typed: &str) -> Vec<(Page, &'static str, Option<&'static str>)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search(typed, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    cx.update(|cx| view.read(cx).results_shown.clone())
}

/// How many times the window was asked to close.
fn count_closes(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Rc<RefCell<usize>>, gpui_kit::Subscription) {
    let closes = Rc::new(RefCell::new(0usize));
    let heard = closes.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::Close) {
                *heard.borrow_mut() += 1;
            }
        })
    });
    (closes, listening)
}

#[gpui_kit::test]
fn the_page_at_rest_is_the_levels_the_list_and_one_line_for_more_with_nothing_of_more_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    let boxes = drawn(cx, handle);
    let names = without_the_browsers_card(page_names(&boxes));

    // the calm Tools page (build6_settings_pages2): at rest the page is the three levels (one kind of control), the switch of the Threads
    // and one row for each agent with its step and its chevron, the note, and the line that opens `More`: seven kinds, as the design counted
    // them (thirteen before). The pointing at the screen and Claude Code's limits are not drawn until `More` is open; the browser's card is, since b3783 (it is counted apart, below).
    let kinds: BTreeSet<String> = names.iter().map(|name| kind_of(name)).collect();
    let wanted: BTreeSet<String> =
        ["tools-set", "chat-tools", "tools-row", "tools-give", "tools-more", "tools-restart-note", "settings-advanced-tools", "tools-missing-toggle"].map(String::from).into();
    assert_eq!(kinds, wanted, "the kinds of control at rest: {names:?}");
    // Three levels, the Threads' switch and its row, six rows with six chevrons, three steps, the note, the line of `More` and the button of the line of the agents that are not installed (here
    // it says `Hide`: the helper lists them; MENDED to the new fact, one control more).
    assert_eq!(names.len(), 3 + 2 + 6 + 6 + 3 + 1 + 1 + 1, "{names:?}");
    for gone in ["region-now", "link-point-at-the-screen", "claude-limits"] {
        assert!(!boxes.has(gone), "{gone} is drawn while More is shut: {names:?}");
    }
    // Mended to the new fact (the calm Tools page): the browser's status and the choice of its panel are a card of their own on the page, with a head; the rows that a person seldom changes (the
    // engine, the zoom, the browsers found, the profile) are behind More.
    for card in ["settings-row-browser", "settings-browser-panel-auto", "settings-browser-panel-manual"] {
        assert!(boxes.has(card), "{card} is on the page with More shut: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    for behind in ["settings-row-search-engine", "settings-row-default-zoom", "settings-row-browsers-found", "settings-browser-reset"] {
        assert!(!boxes.has(behind), "{behind} is behind More: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    let headings: Vec<&str> = boxes.0.keys().filter(|name| name.starts_with("settings-header-")).map(|name| name.as_str()).collect();
    assert_eq!(headings, ["settings-header-browser"], "no word over either list, and the head of the browser's card");
    // One step is left for the three rows that need it, and none for the rest; nothing can be taken away before a row is opened.
    for (agent, step) in [("claude-code", true), ("codex", false), ("cursor-agent", true), ("omp", true), ("pi", false), ("opencode", false)] {
        assert_eq!(boxes.has(&format!("tools-give-{agent}")), step, "{agent}: {names:?}");
        assert!(boxes.has(&format!("tools-row-{agent}")) && boxes.has(&format!("tools-more-{agent}")), "{agent}");
        assert!(!boxes.has(&format!("tools-take-{agent}")), "{agent}: Take away is behind the row");
    }
    // The page says how it stands, in words that a script can read.
    let told = said(cx, &view);
    assert!(
        told.contains(concat!(
            "  tools: level Panes and browser; Threads in Cursio Has tools; Claude Code No tools, Codex Has tools, Cursor Agent Other level, ",
            "omp Points elsewhere, pi Not installed, OpenCode Cannot read its list; panel none; more shut\n"
        )),
        "{told}"
    );
}

/// Whether the agents that are not installed are listed, as the line `Not installed: N` says it.
fn listing_the_missing(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, shown: bool) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.tools_missing_shown = shown;
            cx.notify();
        })
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_agents_that_are_not_installed_stand_behind_one_line_that_counts_them_and_lists_them_and_with_none_installed_every_row_is_there(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    // The page as a person finds it: pi is the one that is not installed, and it stands behind its line, as the Agents list has its own.
    listing_the_missing(cx, handle, &view, false);
    let boxes = drawn(cx, handle);
    for slug in SLUGS.iter().filter(|slug| **slug != "pi") {
        assert!(boxes.has(&format!("tools-row-{slug}")), "{slug} is installed and has its row: {:?}", page_names(&boxes));
    }
    assert!(!boxes.has("tools-row-pi") && !boxes.has("tools-more-pi") && !boxes.has("tools-give-pi"), "pi is not installed and has no row: {:?}", page_names(&boxes));
    assert!(boxes.has("tools-agent-missing") && boxes.has("tools-missing-toggle"), "the line that counts them and its button: {:?}", boxes.0.keys().filter(|name| name.starts_with("tools-")).collect::<Vec<_>>());
    // The readout still says how every agent stands, the one that is folded too: the fold is of what is drawn.
    assert!(said(cx, &view).contains("pi Not installed"), "{}", said(cx, &view));
    // The button lists it and folds it again.
    let boxes = press_on(cx, handle, &view, "tools-missing-toggle");
    assert!(boxes.has("tools-row-pi") && boxes.has("tools-more-pi"), "{:?}", page_names(&boxes));
    let boxes = press_on(cx, handle, &view, "tools-missing-toggle");
    assert!(!boxes.has("tools-row-pi"), "{:?}", page_names(&boxes));
    // A panel that is open on a row that goes behind the line goes with it, so that the page never holds an open row that is not drawn.
    press_on(cx, handle, &view, "tools-missing-toggle");
    press_on(cx, handle, &view, "tools-more-pi");
    assert!(said(cx, &view).contains("panel pi;"), "{}", said(cx, &view));
    press_on(cx, handle, &view, "tools-missing-toggle");
    assert!(said(cx, &view).contains("panel none;"), "{}", said(cx, &view));
    // Nothing installed: there is no short list to fold the rest behind, so every agent has its row and no line says `Not installed`.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            for entry in view.tools.iter_mut() {
                entry.here = false;
            }
            cx.notify();
        })
    })
    .expect("the window is open");
    let boxes = drawn(cx, handle);
    for slug in SLUGS {
        assert!(boxes.has(&format!("tools-row-{slug}")), "{slug}: {:?}", page_names(&boxes));
    }
    assert!(!boxes.has("tools-agent-missing") && !boxes.has("tools-missing-toggle"), "there is nothing to fold: {:?}", page_names(&boxes));
}

#[gpui_kit::test]
fn a_row_opens_by_its_chevron_and_by_a_press_on_its_words_and_one_is_open_at_a_time(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    // A row that has tools opens to what they are and `Take away`.
    let boxes = press_on(cx, handle, &view, "tools-more-codex");
    assert!(boxes.has("tools-take-codex"), "{:?}", page_names(&boxes));
    assert!(said(cx, &view).contains("panel Codex; more shut"), "{}", said(cx, &view));
    // The words of another row open that one and shut the first.
    let boxes = press_on(cx, handle, &view, "tools-row-cursor-agent");
    assert!(boxes.has("tools-take-cursor-agent") && !boxes.has("tools-take-codex"), "{:?}", page_names(&boxes));
    assert!(said(cx, &view).contains("panel Cursor Agent;"), "{}", said(cx, &view));
    // The same press shuts it.
    let boxes = press_on(cx, handle, &view, "tools-row-cursor-agent");
    assert!(!boxes.has("tools-take-cursor-agent"));
    assert!(said(cx, &view).contains("panel none;"), "{}", said(cx, &view));
    // A row that has none of the tools, or is not on this Mac, or cannot be read opens to what it says and has nothing to take away; the
    // one that starts a Cursio that is gone has.
    for (chevron, agent, take) in [
        ("tools-more-claude-code", "claude-code", false),
        ("tools-more-pi", "pi", false),
        ("tools-more-opencode", "opencode", false),
        ("tools-more-omp", "omp", true),
    ] {
        let boxes = press_on(cx, handle, &view, chevron);
        assert_eq!(boxes.has(&format!("tools-take-{agent}")), take, "{agent}: {:?}", page_names(&boxes));
        assert!(boxes.at(chevron).h >= 24.0 && boxes.at(chevron).w >= 24.0, "{agent}: the chevron is a hand wide");
    }
    // A change of page shuts the row: it is not left open for the next visit.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.go(Page::Terminal, window, cx);
            view.go(Page::Tools, window, cx);
        })
    })
    .expect("the window is open");
    assert!(said(cx, &view).contains("panel none;"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn tab_comes_to_each_steps_button_and_chevron_in_the_order_they_are_drawn_and_enter_space_and_esc_work_the_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    let (closes, _listening) = count_closes(cx, &view);

    // The chevron of the first row is a stop with the ring; before it is the step of that row (a button, `other` to the window), and
    // after it every row's stops follow in the order of the list, to the line of `More`.
    assert!(tab_to(cx, handle, &view, "tools-more-claude-code", 80), "Tab comes to the chevron of the first agent");
    assert_eq!(keyboard_is(cx, &view), ("tools-more-claude-code".to_string(), true), "the ring is drawn on it");
    let mut walk = vec![keyboard_is(cx, &view).0];
    for _ in 0..40 {
        tap(cx, handle, "tab");
        let now = keyboard_is(cx, &view);
        walk.push(now.0.clone());
        if now.0 == "tools-fold" {
            assert!(now.1, "the ring is drawn on the line of More");
            break;
        }
    }
    // Mended to the new fact (b3783): the controls of the browser's card are stops between the last agent and the line of `More`, so the walk is counted to the last agent and ends at the line.
    let last_agent = walk.iter().position(|name| name == "tools-more-opencode").expect("Tab comes to the chevron of the last agent");
    assert_eq!(
        walk[..=last_agent].to_vec(),
        [
            "tools-more-claude-code",
            "tools-more-codex",
            "other",
            "tools-more-cursor-agent",
            "other",
            "tools-more-omp",
            "tools-more-pi",
            "tools-more-opencode",
        ],
        "the steps are stops too: Update on Cursor Agent and on omp are `other`, and Give on Claude Code was before the first chevron"
    );
    assert_eq!(walk.last().map(String::as_str), Some("tools-fold"), "the browser's card is between the last agent and the line of More: {walk:?}");
    // Shift-Tab goes back the same way and brings the keyboard to the step of the first row, which was before its chevron.
    assert!(
        (0..40).any(|_| {
            tap(cx, handle, "shift-tab");
            keyboard_is(cx, &view).0 == "tools-more-claude-code"
        }),
        "Shift-Tab comes back to the first chevron"
    );
    tap(cx, handle, "shift-tab");
    assert_eq!(keyboard_is(cx, &view).0, "other", "the step of the first row is a stop, and is before its chevron");

    // Enter on a chevron opens its row and the keyboard stays on it; Space shuts it; Enter opens it again.
    assert!(tab_to(cx, handle, &view, "tools-more-codex", 80));
    tap(cx, handle, "enter");
    assert!(said(cx, &view).contains("panel Codex;"), "{}", said(cx, &view));
    assert_eq!(keyboard_is(cx, &view), ("tools-more-codex".to_string(), true), "the keyboard stays on the chevron that was pressed");
    tap(cx, handle, "space");
    assert!(said(cx, &view).contains("panel none;"), "{}", said(cx, &view));
    tap(cx, handle, "enter");
    assert!(said(cx, &view).contains("panel Codex;"), "{}", said(cx, &view));
    assert!(drawn(cx, handle).has("tools-take-codex"));

    // What is under the open row is reached from the chevron by Tab, and Esc from there shuts the row and puts the keyboard back on the
    // chevron: the window stays.
    assert!(tab_to(cx, handle, &view, "tools-take-codex", 4), "Tab goes on into the panel: Take away");
    tap(cx, handle, "escape");
    assert!(said(cx, &view).contains("panel none;"), "{}", said(cx, &view));
    assert_eq!(keyboard_is(cx, &view).0, "tools-more-codex", "Esc from the panel comes back to the row's chevron");
    assert_eq!(*closes.borrow(), 0, "the first Esc shut the row and not the window");
    // From the chevron itself the same Esc does the same, and the one after it, with nothing open, is the window's own.
    tap(cx, handle, "enter");
    assert!(said(cx, &view).contains("panel Codex;"));
    tap(cx, handle, "escape");
    assert!(said(cx, &view).contains("panel none;"), "{}", said(cx, &view));
    assert_eq!(keyboard_is(cx, &view).0, "tools-more-codex");
    assert_eq!(*closes.borrow(), 0);
    tap(cx, handle, "escape");
    assert_eq!(*closes.borrow(), 1, "with no row open Esc is the window's");
}

#[gpui_kit::test]
fn the_line_of_more_is_a_stop_that_opens_with_enter_and_keeps_the_keyboard_and_shuts_with_space(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    assert!(tab_to(cx, handle, &view, "tools-fold", 80), "Tab comes to the line of More");
    assert!(!drawn(cx, handle).has("region-now"));
    tap(cx, handle, "enter");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("region-now") && boxes.has("link-point-at-the-screen") && boxes.has("claude-limits"), "{:?}", page_names(&boxes));
    assert!(said(cx, &view).contains("more open"), "{}", said(cx, &view));
    assert_eq!(keyboard_is(cx, &view), ("tools-fold".to_string(), true), "the keyboard stays on the line that was opened");
    tap(cx, handle, "space");
    assert!(!drawn(cx, handle).has("region-now"));
    assert!(said(cx, &view).contains("more shut"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn more_holds_the_pointing_and_the_limits_the_browser_has_a_card_on_the_page_and_a_search_finds_each(cx: &mut TestAppContext) {
    // Open, `More` has the pointing at the screen, Claude Code's limits and the switch of where an agent runs; the browser's rows are the page's own card (b3783), drawn with `More` shut.
    {
        let (_guard, handle, view) = tools_window(cx, &Config::default());
        let shut = drawn(cx, handle);
        for name in ["settings-header-browser", "settings-browser-panel-auto", "settings-browser-panel-manual"] {
            assert!(shut.has(name), "{name} is on the page with More shut: {:?}", page_names(&shut));
        }
        assert!(!shut.has("settings-browser-reset"), "the profile's reset is behind More");
        let boxes = press_on(cx, handle, &view, "settings-advanced-tools");
        for name in ["link-point-at-the-screen", "region-now", "claude-limits", "client-prompt", "settings-browser-reset", "select-settings-browser-search"] {
            assert!(boxes.has(name), "{name} is in More: {:?}", page_names(&boxes));
        }
        // The card has its place after the list and before the line of `More`, which stays at the foot of the page, with the browser's other rows under it.
        assert!(boxes.at("settings-header-browser").y > boxes.at("tools-restart-note").y);
        assert!(boxes.at("settings-advanced-tools").y < boxes.at("settings-browser-reset").y);
    }

    // Each row of `More` is found by a word of its own, from the page's search, which says the group it is in; the result opens `More` and the
    // row is drawn where the search went (the rows have the names that scripts read a page's rows by).
    for (typed, title, drawn_as) in [
        ("frame", "Try pointing", "region-now"),
        ("weekly", "Claude Code limits", "claude-limits"),
        ("where it runs", "Thread briefing", "client-prompt"),
    ] {
        let (_guard, handle, view) = tools_window(cx, &Config::default());
        assert!(said(cx, &view).contains("more shut"), "{typed}: More is shut when the page opens");
        let hits = found(cx, handle, &view, typed);
        let at = hits
            .iter()
            .position(|hit| *hit == (Page::Tools, title, Some("tools")))
            .unwrap_or_else(|| panic!("{typed:?} does not find {title:?} in More: {hits:?}"));
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
        let boxes = drawn(cx, handle);
        assert!(said(cx, &view).contains("more open"), "{typed}: the result opens More: {}", said(cx, &view));
        let row = format!("settings-row-{}", crate::probe::slug(title, || title.to_string()));
        assert!(boxes.has(&row), "{typed}: {row} is drawn where the search went: {:?}", page_names(&boxes));
        if !drawn_as.is_empty() {
            assert!(boxes.has(drawn_as), "{typed}: {drawn_as}");
        }
    }

    // The rows of the browser's card are found too: the status and the panel are in no fold and the result leaves `More` as it was; the profile and the browsers found are behind it and the result opens it.
    for (typed, title, drawn_as, fold) in [
        ("manual", "Open browser panel", "settings-browser-panel-manual", None),
        ("cookies", "Browser profile", "settings-browser-reset", Some("tools")),
        ("chromium", "Browsers found", "", Some("tools")),
    ] {
        let (_guard, handle, view) = tools_window(cx, &Config::default());
        let hits = found(cx, handle, &view, typed);
        let at = hits
            .iter()
            .position(|hit| *hit == (Page::Tools, title, fold))
            .unwrap_or_else(|| panic!("{typed:?} does not find {title:?} in the browser's card: {hits:?}"));
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
        let boxes = drawn(cx, handle);
        let more = if fold.is_some() { "more open" } else { "more shut" };
        assert!(said(cx, &view).contains(more), "{typed}: the result of a row of the card leaves More as the row needs it ({more}): {}", said(cx, &view));
        let row = format!("settings-row-{}", crate::probe::slug(title, || title.to_string()));
        assert!(boxes.has(&row), "{typed}: {row} is drawn where the search went: {:?}", page_names(&boxes));
        if !drawn_as.is_empty() {
            assert!(boxes.has(drawn_as), "{typed}: {drawn_as}");
        }
    }

    // The two cards of the page are found as cards, by what the page said under its headings that are gone: the levels by `screen` and by
    // `read only`, the list by the name of the Threads' row and by the Welcome's word for the tools. None of them opens More.
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    for (typed, card) in [("screen", "What agents may do"), ("read only", "What agents may do"), ("threads", page_words::AGENTS_WITH_THE_TOOLS), ("cockpit", page_words::AGENTS_WITH_THE_TOOLS)] {
        let hits = found(cx, handle, &view, typed);
        assert!(hits.contains(&(Page::Tools, card, None)), "{typed:?} does not find {card:?}: {hits:?}");
    }
    assert!(said(cx, &view).contains("more shut"));
}

#[gpui_kit::test]
fn the_levels_are_three_rows_one_stop_of_the_tab_key_and_the_arrows_choose_inside_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // A press on a row chooses its level, as a press on the segment did.
    click(cx, handle, "tools-set-look-only");
    click(cx, handle, "tools-set-also-the-screen");
    click(cx, handle, "tools-set-panes-and-browser");
    assert_eq!(
        *picked.borrow(),
        [Pick::Tools(config::ToolsSet::Look), Pick::Tools(config::ToolsSet::Screen), Pick::Tools(config::ToolsSet::Panes)]
    );
    // The three are drawn one under the other, each as wide as the card, and tall enough for what they say.
    let boxes = drawn(cx, handle);
    let rows: Vec<Spot> = ["tools-set-panes-and-browser", "tools-set-look-only", "tools-set-also-the-screen"].map(|name| boxes.at(name)).into();
    assert!(rows.windows(2).all(|pair| pair[0].bottom() <= pair[1].y + 0.5 && same(pair[0].w, pair[1].w)), "{rows:?}");
    // The pin that a row is 60 points tall for its name, what an agent can do and an example is DELETED (a size, rule 8): the example line is gone from the rows.
    // The three are ONE stop, and the arrows choose inside it: the next level, the last, the first.
    assert!(tab_to(cx, handle, &view, "tools-set", 80), "Tab comes to the levels");
    picked.borrow_mut().clear();
    tap(cx, handle, "down");
    tap(cx, handle, "end");
    tap(cx, handle, "home");
    assert_eq!(
        *picked.borrow(),
        [Pick::Tools(config::ToolsSet::Look), Pick::Tools(config::ToolsSet::Screen)],
        "down from the first is the second, end is the last, and home is the first, which is the one that is chosen and is not chosen again"
    );
    // What is chosen is what the page says it is.
    let look = Config { tools: config::ToolsConfig { set: config::ToolsSet::Look }, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&look, ThemeChoice::Auto, cx))).expect("the window is open");
    assert!(said(cx, &view).contains("tools: level Look only;"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn the_threads_row_is_one_switch_and_a_press_on_its_words_is_a_press_on_the_switch(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    press_on(cx, handle, &view, "chat-tools");
    assert_eq!(*picked.borrow(), [Pick::ChatTools(config::ChatTools::None)], "on to begin with, so a press turns it off, once");
    press_on(cx, handle, &view, "tools-row-threads");
    assert_eq!(*picked.borrow(), [Pick::ChatTools(config::ChatTools::None), Pick::ChatTools(config::ChatTools::None)], "the row's words are the switch's");
    // Off, with the level of Look chosen, a press turns the Threads' tools on at that level, and the row says so.
    let off = Config { chat_tools: Some(config::ChatTools::None), tools: config::ToolsConfig { set: config::ToolsSet::Look }, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).expect("the window is open");
    agents_stand(cx, handle, &view);
    drawn(cx, handle);
    assert!(said(cx, &view).contains("Threads in Cursio No tools;"), "{}", said(cx, &view));
    press_on(cx, handle, &view, "chat-tools");
    assert_eq!(picked.borrow().last(), Some(&Pick::ChatTools(config::ChatTools::Read)));
}

#[gpui_kit::test]
fn the_page_at_the_narrowest_settings_window_shows_its_rows_whole_with_a_row_and_more_open(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    let rest = narrow(cx, handle, 560.0, 900.0);
    press_on(cx, handle, &view, "tools-more-omp");
    let open = press_on(cx, handle, &view, "settings-advanced-tools");
    let body = rest.at("settings-body");
    assert!(body.w < 560.0 && body.w > 300.0, "the page is drawn in the narrow window: {body:?}");
    for (label, boxes) in [("at rest", &rest), ("a row and More open", &open)] {
        for name in page_names(boxes) {
            let spot = boxes.at(&name);
            assert!(spot.x >= body.x - 0.5 && spot.right() <= body.right() + 0.5, "{label}: {name} {spot:?} is not whole in {body:?}");
            assert!((spot.w >= 24.0 && spot.h >= 24.0) || name.starts_with("settings-browser-panel-") || name.starts_with("settings-row-"), "{label}: {name} is squeezed to {spot:?}");
        }
    }
    // Each agent's words end before its own buttons begin, and the chevrons stand in one column at the right of the card.
    let chevrons: Vec<Spot> = SLUGS.iter().map(|slug| open.at(&format!("tools-more-{slug}"))).collect();
    assert!(chevrons.windows(2).all(|pair| same(pair[0].right(), pair[1].right())), "{chevrons:?}");
    for slug in SLUGS {
        let (words, chevron) = (open.at(&format!("tools-row-{slug}")), open.at(&format!("tools-more-{slug}")));
        assert!(words.right() <= chevron.x + 0.5, "the words of {slug} run under its chevron: {words:?} {chevron:?}");
        if let Some(give) = open.0.get(&format!("tools-give-{slug}")) {
            assert!(words.right() <= give.x + 0.5 && give.right() <= chevron.x + 0.5, "the step of {slug} is between its words and its chevron: {words:?} {give:?}");
        }
    }
    // The switch of the Threads is at the right of its row, and the levels fill the card.
    let (threads, switch) = (open.at("tools-row-threads"), open.at("chat-tools"));
    assert!(threads.right() <= switch.x + 0.5, "{threads:?} {switch:?}");
    let level = open.at("tools-set-look-only");
    assert!(level.w > body.w - 100.0, "the level row fills the card: {level:?} in {body:?}");
    // What was opened is drawn, whole, in the same window.
    assert!(open.has("tools-take-omp") && open.has("region-now"), "{:?}", page_names(&open));
}

#[gpui_kit::test]
fn every_control_of_the_page_is_a_hand_wide_with_a_row_and_more_open(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    press_on(cx, handle, &view, "tools-more-omp");
    let boxes = press_on(cx, handle, &view, "settings-advanced-tools");
    assert!(boxes.has("tools-take-omp") && boxes.has("tools-give-omp") && boxes.has("region-now"), "{:?}", page_names(&boxes));
    let misses = crate::controls::under_hit(super::agents::NOT_PRESSED);
    assert!(misses.is_empty(), "controls of the Tools page that are under {} points a side:\n{}", crate::controls::HIT, misses.join("\n"));
}
