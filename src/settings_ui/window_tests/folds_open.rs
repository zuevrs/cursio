//! The one rule that opens a fold of a Settings page (`advanced_set`: the `Advanced` line of Terminal and Agents, the `More` line of
//! Tools), for each page that has a fold, in the three moments it is about: the page is opened with a row inside that is not as it
//! starts, and the fold is open with the row drawn; every row is as it starts, and the fold is shut with nothing of it drawn; and what a
//! person shuts stays shut for the rest of the visit, through a redraw and through another setting that saves, until the page is opened
//! again. Nothing is started and nothing is written.

use super::tools_calm::{press_on, tools_window};
use super::*;

/// Whether the window has the group open, as it keeps it.
fn is_open(cx: &mut TestAppContext, view: &Entity<SettingsView>, id: &'static str) -> bool {
    cx.update(|cx| view.read(cx).expanded_advanced.contains(id))
}

/// The page opened again, as a press on its name in the list does: away to another page and back.
fn reopen(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, page: Page) -> Drawn {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.go(Page::Appearance, window, cx);
            view.go(page, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle)
}

/// What a person's press on the line of an open fold does, the same on every page: it shuts, it stays shut through redraws and through
/// the config coming again because another setting was saved (what is set is still set, but it was not set just now), and the page opened
/// again opens it, since what is in it is still not as it starts.
fn a_press_shuts_it_and_it_stays_shut_until_the_page_is_opened_again(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    view: &Entity<SettingsView>,
    (page, config): (Page, &Config),
    (id, line): (&'static str, &'static str),
    row: &str,
) {
    assert!(is_open(cx, view, id) && drawn(cx, handle).has(row), "{line} is open to begin with, with {row} drawn");
    let boxes = press_on(cx, handle, view, line);
    assert!(!is_open(cx, view, id), "a press on {line} shuts it");
    assert!(boxes.has(line) && !boxes.has(row), "the line stays and {row} goes: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // Redraws do not open it again.
    for _ in 0..3 {
        drawn(cx, handle);
    }
    assert!(!is_open(cx, view, id), "a redraw opened {line} again");
    // Another setting is saved, and the window is told the file as it is now, with what was set still set.
    let mut saved = config.clone();
    saved.terminal.visual_bell = !saved.terminal.visual_bell;
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&saved, ThemeChoice::Auto, cx)))
        .expect("the window is open");
    let boxes = drawn(cx, handle);
    assert!(!is_open(cx, view, id) && !boxes.has(row), "a save of another setting opened {line} again");
    // The page opened again is a new visit: what is set is in view again.
    let boxes = reopen(cx, handle, view, page);
    assert!(is_open(cx, view, id) && boxes.has(row), "{line} opens when the page is opened again");
}

#[gpui_kit::test]
fn the_more_of_tools_opens_for_limits_that_are_on_and_is_shut_for_the_rest_and_the_browsers_card_is_on_the_page_whatever_is_set(cx: &mut TestAppContext) {
    // Mended to the new fact (b3783): the Browser's rows (the panel among them) are a card of the page, drawn with `More` shut or open, so what a person set there opens nothing.
    // As they start (the panel on `Auto`, Claude Code's limits off): shut, the line is there and nothing of it is drawn, and the card is.
    {
        let (_guard, handle, view) = tools_window(cx, &Config::default());
        let boxes = drawn(cx, handle);
        assert!(boxes.has("settings-advanced-tools"));
        for row in ["claude-limits", "region-now"] {
            assert!(!boxes.has(row), "{row} is drawn while More is shut");
        }
        for row in ["settings-browser-panel-auto", "settings-browser-panel-manual"] {
            assert!(boxes.has(row), "{row} is in the card of the browser, which is not behind More");
        }
        assert!(!is_open(cx, &view, tools_page::ADVANCED_TOOLS) && said(cx, &view).contains("more shut"), "{}", said(cx, &view));
    }
    // The panel asked for by hand: the row that says so is drawn in the card, and More stays shut with what is in it.
    {
        let config = Config { browser_panel: config::BrowserPanel::Manual, ..Config::default() };
        let (_guard, handle, view) = tools_window(cx, &config);
        let boxes = drawn(cx, handle);
        assert!(!is_open(cx, &view, tools_page::ADVANCED_TOOLS) && said(cx, &view).contains("more shut"), "{}", said(cx, &view));
        assert!(boxes.has("settings-browser-panel-manual") && boxes.has("settings-browser-panel-auto"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
        for row in ["claude-limits", "region-now"] {
            assert!(!boxes.has(row), "{row} is drawn while More is shut");
        }
    }
    // Claude Code's limits on, with the config as it starts: they are in Claude Code's own file, which the page reads when it is opened.
    {
        let (_guard, handle, view) = tools_window(cx, &Config::default());
        assert!(!is_open(cx, &view, tools_page::ADVANCED_TOOLS), "off in the file, shut on the page");
        tools_page::set_test_limits(Some(true));
        let boxes = reopen(cx, handle, &view, Page::Tools);
        assert!(is_open(cx, &view, tools_page::ADVANCED_TOOLS) && said(cx, &view).contains("more open"), "{}", said(cx, &view));
        assert!(boxes.has("claude-limits") && boxes.has("region-now"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn what_a_person_shuts_of_more_stays_shut_through_a_redraw_and_a_save_until_the_page_is_opened_again(cx: &mut TestAppContext) {
    // Mended to the new fact (b3783): the panel asked for by hand no longer opens `More`, so the reason that does is Claude Code's limits being on, which the page reads when it is opened.
    let config = Config::default();
    let (_guard, handle, view) = tools_window(cx, &config);
    tools_page::set_test_limits(Some(true));
    reopen(cx, handle, &view, Page::Tools);
    a_press_shuts_it_and_it_stays_shut_until_the_page_is_opened_again(
        cx,
        handle,
        &view,
        (Page::Tools, &config),
        (tools_page::ADVANCED_TOOLS, "settings-advanced-tools"),
        "claude-limits",
    );
}

#[gpui_kit::test]
fn the_advanced_of_terminal_opens_for_a_history_file_that_was_named_and_is_shut_for_none_and_stays_shut_once_a_person_shuts_it(
    cx: &mut TestAppContext,
) {
    {
        let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
        let boxes = drawn(cx, handle);
        assert!(boxes.has("settings-advanced-terminal") && !boxes.has("history-file-field"));
        assert!(!is_open(cx, &view, ADVANCED_TERMINAL));
    }
    let mut config = Config::default();
    config.terminal.history_file = "/somewhere/history".into();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &config);
    let boxes = drawn(cx, handle);
    assert!(is_open(cx, &view, ADVANCED_TERMINAL) && boxes.has("history-file-field") && boxes.has("history-file-clear"));
    a_press_shuts_it_and_it_stays_shut_until_the_page_is_opened_again(
        cx,
        handle,
        &view,
        (Page::Terminal, &config),
        (ADVANCED_TERMINAL, "settings-advanced-terminal"),
        "history-file-field",
    );
}

#[gpui_kit::test]
fn the_advanced_of_agents_opens_for_a_program_followed_or_one_for_the_palette_and_is_shut_for_neither_and_stays_shut_once_shut(
    cx: &mut TestAppContext,
) {
    {
        let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
        let boxes = drawn(cx, handle);
        assert!(boxes.has("settings-advanced-agents") && !boxes.has("add-program") && !boxes.has("add-agent"));
        assert!(!is_open(cx, &view, ADVANCED_AGENTS));
    }
    // A program that Cursio follows as an agent, though it does not know it by name.
    let followed = Config { agent_programs: vec!["my-agent".to_string()], ..Config::default() };
    {
        let (_guard, handle, view) = settings_window(cx, Page::Agents, &followed);
        let boxes = drawn(cx, handle);
        assert!(is_open(cx, &view, ADVANCED_AGENTS) && boxes.has("forget-agent-0") && boxes.has("add-program"));
    }
    // A program of the user's own that the palette starts.
    let palette = Config {
        agents: vec![config::AgentConfig { name: "mine".to_string(), command: "mine --go".to_string() }],
        ..Config::default()
    };
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &palette);
    let boxes = drawn(cx, handle);
    assert!(is_open(cx, &view, ADVANCED_AGENTS) && boxes.has("forget-palette-0") && boxes.has("add-agent"));
    a_press_shuts_it_and_it_stays_shut_until_the_page_is_opened_again(
        cx,
        handle,
        &view,
        (Page::Agents, &palette),
        (ADVANCED_AGENTS, "settings-advanced-agents"),
        "forget-palette-0",
    );
}

#[gpui_kit::test]
fn the_more_of_agents_is_shut_for_a_file_that_says_nothing_or_what_is_so_already_and_for_the_note_a_set_up_switch_writes(
    cx: &mut TestAppContext,
) {
    // The note at a session's start is written by the Set up switch of an agent's row, above the fold: it is not a reason to open More.
    let said = Config::parse("show_thoughts = true\nretry_failed_turns = true\ncheckpoints = true\nresume_agents = true\nagents_may_focus = false").unwrap();
    let note = Config { tell_agents: true, ..Config::default() };
    for (what, config) in [("nothing", Config::default()), ("the defaults in as many words", said), ("the note at a session's start", note)] {
        let (_guard, handle, view) = settings_window(cx, Page::Agents, &config);
        let boxes = drawn(cx, handle);
        assert!(boxes.has("settings-advanced-agents"), "{what}: the line of More is there");
        // Mended to the new fact (the page for every agent): `agents-may-start` is a row of the card at the top of the page, which is drawn whether More is shut or not.
        for row in ["select-settings-thread-calls", "settings-retry-turns", "resume-agents", "keep-checkpoints", "add-program"] {
            assert!(!boxes.has(row), "{what}: {row} is drawn while More is shut");
        }
        assert!(!is_open(cx, &view, ADVANCED_AGENTS), "{what}: More is shut");
    }
}

#[gpui_kit::test]
fn the_more_of_agents_opens_for_thoughts_that_are_off_and_for_a_retry_that_is_off_and_draws_what_is_in_it(cx: &mut TestAppContext) {
    for (what, config) in [
        ("show_thoughts = false", Config { show_thoughts: Some(false), ..Config::default() }),
        ("retry_failed_turns = false", Config { retry_failed_turns: Some(false), ..Config::default() }),
    ] {
        let (_guard, handle, view) = settings_window(cx, Page::Agents, &config);
        let boxes = drawn(cx, handle);
        assert!(is_open(cx, &view, ADVANCED_AGENTS), "{what}: More is open from the first frame");
        for row in ["select-settings-thread-calls", "settings-retry-turns", "resume-agents", "keep-checkpoints"] {
            assert!(boxes.has(row), "{what}: {row} is in More, which is open: {:?}", boxes.0.keys().collect::<Vec<_>>());
        }
    }
}

#[gpui_kit::test]
fn the_more_of_agents_opens_when_the_file_comes_to_say_the_retry_is_off_and_not_for_a_save_that_changes_nothing_in_it(
    cx: &mut TestAppContext,
) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    assert!(!is_open(cx, &view, ADVANCED_AGENTS));
    // Another setting saves while More is shut: the window is told the file again and More has nothing new to show.
    let mut other = Config::default();
    other.terminal.visual_bell = !other.terminal.visual_bell;
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&other, ThemeChoice::Auto, cx))).expect("the window is open");
    assert!(!is_open(cx, &view, ADVANCED_AGENTS) && !drawn(cx, handle).has("settings-retry-turns"), "a save of another setting opened More");
    // The file comes to say that a failed turn is not sent again (an edit by hand, or the switch pressed in another window): More has it in view.
    let off = Config { retry_failed_turns: Some(false), ..other };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).expect("the window is open");
    assert!(is_open(cx, &view, ADVANCED_AGENTS) && drawn(cx, handle).has("settings-retry-turns"), "More did not open for what was set just now");
}

#[gpui_kit::test]
fn what_a_person_shuts_of_the_more_of_agents_stays_shut_through_a_redraw_and_a_save_until_the_page_is_opened_again(cx: &mut TestAppContext) {
    // The reason that opens it is the switch of the retry, and the row that goes with the fold is its own.
    let config = Config { retry_failed_turns: Some(false), ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &config);
    a_press_shuts_it_and_it_stays_shut_until_the_page_is_opened_again(
        cx,
        handle,
        &view,
        (Page::Agents, &config),
        (ADVANCED_AGENTS, "settings-advanced-agents"),
        "settings-retry-turns",
    );
}
