//! The Tools page in a window: two tabs, the first with ONE agent named at the top and what it may do (each line saying where it comes from) and under it what holds for every agent, the
//! second with the browser's rows. What the chooser lists and what a choice does (nothing is written by it), the steps that each state of an agent has, a late answer of one agent's own
//! rules that must not show under another, the Tab key, Enter, Space and Esc, what a search finds behind `More` and on the other tab, the narrowest window and the size of every control.
//! Nothing is started and nothing is written: a press is only heard from the window, and Give and Take away are never pressed here (they change an agent's own list), only reached.

use super::rows_keyboard::{keyboard_is, tab_to, tap};
use super::welcome_settings::narrow;
use super::*;
use crate::vendors::VendorId;
use crate::welcome::Agent;
use catalogue_page::agent_page::allowed::Own;
use mcp_setup::Standing;

/// The agents that the page lists, as their controls are named: the slug of what the line says.
const SLUGS: [&str; 6] = ["claude-code", "codex", "cursor-agent", "omp", "pi", "opencode"];

/// The names that belong to the page itself and not to the window's chrome (the pages, the search, the head).
const OURS: [&str; 10] = [
    "tools-",
    "select-tools-",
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
/// one whose list cannot be read. That is every word the page has for an agent, and every one of its steps.
fn the_list() -> Vec<ToolEntry> {
    let (wanted, look) = (config::ToolsSet::Panes.options().words(), config::ToolsSet::Look.options().words());
    vec![
        ToolEntry { agent: Agent::Claude, here: true, standing: Standing::Absent },
        ToolEntry { agent: Agent::Codex, here: true, standing: Standing::Current(wanted) },
        ToolEntry { agent: Agent::Cursor, here: true, standing: Standing::Current(look) },
        ToolEntry { agent: Agent::Omp, here: true, standing: Standing::Elsewhere { command: "/old/cursio".into(), gone: true } },
        ToolEntry { agent: Agent::Pi, here: false, standing: Standing::Absent },
        ToolEntry { agent: Agent::OpenCode, here: true, standing: Standing::Broken("its list is not valid JSON".into()) },
    ]
}

/// The page is given `the_list`. The agent that is not installed is LISTED here, as every test of a line wants it: where some agent is here the chooser folds the ones that are not behind one line,
/// and `the_agents_that_are_not_installed_...` is the test of that. What the page remembered (the tab, the agent that was chosen, what was read of the rules) is forgotten, as in a window that was
/// just opened: it was made from the Mac's own list.
pub(super) fn agents_stand(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.tools = the_list();
            view.tools_missing_shown = true;
            view.tools_memory = tools_page::tabs::Memory::default();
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

/// The Tools page with its second tab on show, where the browser's rows are, pressed as a person presses it: the tests of the browser start from here.
pub(super) fn browser_window(cx: &mut TestAppContext, config: &Config) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let (guard, handle, view) = tools_window(cx, config);
    click(cx, handle, "tools-tab-browser");
    drawn(cx, handle);
    (guard, handle, view)
}

/// An agent is chosen at the top of the first tab as the chooser's list chooses it, and the page is drawn again.
pub(super) fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, agent: Agent) -> Drawn {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.tools_choose(agent, cx))).expect("the window is open");
    drawn(cx, handle)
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

/// The words of the page that are text and not controls: a line that says how many agents are not installed, and the name and the word of the Threads' row.
const WORDS: [&str; 2] = ["tools-agent-missing", "tools-threads-"];

/// What the page names, wherever it is drawn: the controls, and the other boxes the tests read (not the words of the lines, `WORDS`).
pub(super) fn page_names(boxes: &Drawn) -> Vec<String> {
    boxes
        .0
        .keys()
        .filter(|name| OURS.iter().any(|start| name.starts_with(start)) && !WORDS.iter().any(|start| name.starts_with(start)))
        .cloned()
        .collect()
}

/// What the page names that is something a person presses or chooses with, as opposed to the lines and the words that stand in them.
fn is_control(name: &str) -> bool {
    // The mark inside the chip that names the agent is named for the tests, and is a picture of the chip, which takes the press.
    !name.ends_with("-lead")
        && (["tools-tab-", "select-tools-", "tools-give-", "tools-take-", "tools-rules-open", "tools-set-", "tools-missing-toggle"].iter().any(|start| name.starts_with(start))
            || ["chat-tools", "settings-advanced-tools", "region-now", "link-point-at-the-screen", "claude-limits", "client-prompt"].contains(&name))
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

/// What the stand-in's rules of an agent came to, in the words of the line that says them.
fn rules_of(value: &str) -> Own {
    Own { value: value.to_string(), says: "In its settings file".to_string(), fault: false, screen: None, place: String::new() }
}

/// What the line of the chosen agent's own rules says, as the readout has it.
fn rules_said(told: &str) -> String {
    told.lines().find_map(|line| line.trim_start().strip_prefix("tools rules: ")).unwrap_or_else(|| panic!("the page says nothing of the rules of the agent: {told}")).to_string()
}

#[gpui_kit::test]
fn the_page_names_one_agent_with_what_it_may_do_and_under_it_what_holds_for_every_agent(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    let boxes = drawn(cx, handle);

    // The first agent that is on this computer is the one named, on the first tab, with More shut; the readout says all of it in words that a script can read.
    assert!(
        said(cx, &view).contains(concat!(
            "  tools: level Panes and browser; Threads in Cursio Has tools; Claude Code No tools, Codex Has tools, Cursor Agent Other level, ",
            "omp Points elsewhere, pi Not installed, OpenCode Cannot read its list; panel Claude Code; more shut; tab permissions\n"
        )),
        "{}",
        said(cx, &view)
    );
    for name in [
        "tools-tab-permissions",
        "tools-tab-browser",
        "select-tools-chooser",
        "select-tools-agent-level",
        "tools-row-claude-code",
        "tools-line-rules",
        "tools-set-panes-and-browser",
        "tools-set-look-only",
        "tools-set-also-the-screen",
        "tools-row-threads",
        "chat-tools",
        "settings-advanced-tools",
    ] {
        assert!(boxes.has(name), "{name} is on the first tab: {:?}", page_names(&boxes));
    }
    // What is not the first tab's is not drawn on it: the browser's rows, and what is behind More.
    for name in ["settings-row-browser", "settings-browser-panel-auto", "region-now", "claude-limits", "client-prompt", "link-point-at-the-screen"] {
        assert!(!boxes.has(name), "{name} is drawn on the first tab with More shut: {:?}", page_names(&boxes));
    }
    // One agent only: the steps and the line of the agent that is named, and none of another's.
    for slug in SLUGS.iter().filter(|slug| **slug != "claude-code") {
        assert!(!boxes.has(&format!("tools-row-{slug}")) && !boxes.has(&format!("tools-give-{slug}")) && !boxes.has(&format!("tools-take-{slug}")), "{slug} is not the agent that is named");
    }
    // What is chosen for the agent comes before what holds for all of them.
    let (chooser, rules, levels) = (boxes.at("select-tools-chooser"), boxes.at("tools-line-rules"), boxes.at("tools-set-panes-and-browser"));
    assert!(chooser.bottom() <= boxes.at("tools-line-level").y + 0.5 && rules.bottom() <= levels.y + 0.5, "{chooser:?} {rules:?} {levels:?}");
}

#[gpui_kit::test]
fn each_agent_that_is_chosen_says_how_it_stands_and_has_only_the_steps_that_state_has(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    // (the agent, its title, the steps that its state has: Give or Update, and whether the tools can be taken away). Give and Take away are never pressed here: they change an agent's own list.
    for (agent, title, slug, step, take) in [
        (Agent::Claude, "Claude Code", "claude-code", true, false),
        (Agent::Codex, "Codex", "codex", false, true),
        (Agent::Cursor, "Cursor Agent", "cursor-agent", true, true),
        (Agent::Omp, "omp", "omp", true, true),
        (Agent::Pi, "pi", "pi", false, false),
        (Agent::OpenCode, "OpenCode", "opencode", false, false),
    ] {
        let boxes = choose(cx, handle, &view, agent);
        assert!(said(cx, &view).contains(&format!("; panel {title}; ")), "{title}: {}", said(cx, &view));
        assert!(boxes.has(&format!("tools-row-{slug}")), "{title} has its line: {:?}", page_names(&boxes));
        assert_eq!(boxes.has(&format!("tools-give-{slug}")), step, "{title}: {:?}", page_names(&boxes));
        assert_eq!(boxes.has(&format!("tools-take-{slug}")), take, "{title}: {:?}", page_names(&boxes));
        for other in SLUGS.iter().filter(|other| **other != slug) {
            assert!(!boxes.has(&format!("tools-give-{other}")) && !boxes.has(&format!("tools-take-{other}")), "{title} is named and {other} has a step: {:?}", page_names(&boxes));
        }
        // Every control that is there is a hand wide, whatever the state.
        for name in page_names(&boxes).into_iter().filter(|name| is_control(name)) {
            let spot = boxes.at(&name);
            assert!(spot.w >= 24.0 && spot.h >= 24.0, "{title}: {name} is squeezed to {spot:?}");
        }
    }
}

#[gpui_kit::test]
fn choosing_an_agent_from_the_list_changes_what_the_page_shows_and_writes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // The chip names the agent and its list names every agent that the page lists, the one that is not installed with the words that say so.
    click(cx, handle, "select-tools-chooser");
    let open = drawn(cx, handle);
    for slug in ["claude-code", "codex", "cursor-agent", "omp", "opencode", "pi---not-installed"] {
        assert!(open.has(&format!("tools-chooser-{slug}")), "{slug} is in the list: {:?}", open.0.keys().filter(|name| name.contains("chooser")).collect::<Vec<_>>());
    }
    click(cx, handle, "tools-chooser-codex");
    let boxes = drawn(cx, handle);
    assert!(said(cx, &view).contains("; panel Codex; "), "{}", said(cx, &view));
    assert!(boxes.has("tools-row-codex") && !boxes.has("tools-row-claude-code"), "{:?}", page_names(&boxes));
    // A choice of the agent is what the page is about and nothing in any file: no pick was made.
    assert!(picked.borrow().is_empty(), "choosing an agent wrote {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_agents_that_are_not_installed_stand_behind_one_line_and_an_agent_that_goes_behind_it_is_replaced(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    let listed = |cx: &mut TestAppContext| -> Vec<Agent> { cx.update(|cx| view.read(cx).tools_listed().iter().map(|entry| entry.agent).collect()) };
    // The page as a person finds it: pi is the one that is not installed, and it stands behind its line, as the Agents list has its own.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.tools_missing_shown = false;
            cx.notify();
        })
    })
    .expect("the window is open");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("tools-agent-missing") && boxes.has("tools-missing-toggle"), "the line that counts them and its button: {:?}", page_names(&boxes));
    assert_eq!(listed(cx), [Agent::Claude, Agent::Codex, Agent::Cursor, Agent::Omp, Agent::OpenCode], "pi is not listed");
    // The readout still says how every agent stands, the one that is folded too: the fold is of what the chooser lists.
    assert!(said(cx, &view).contains("pi Not installed"), "{}", said(cx, &view));
    // The button lists it and folds it again.
    press_on(cx, handle, &view, "tools-missing-toggle");
    assert!(listed(cx).contains(&Agent::Pi));
    press_on(cx, handle, &view, "tools-missing-toggle");
    assert!(!listed(cx).contains(&Agent::Pi));
    // The agent that is named and goes behind the line goes with it: the page never names an agent that its list does not hold, and the first one that is here stands for it.
    press_on(cx, handle, &view, "tools-missing-toggle");
    choose(cx, handle, &view, Agent::Pi);
    assert!(said(cx, &view).contains("; panel pi; "), "{}", said(cx, &view));
    press_on(cx, handle, &view, "tools-missing-toggle");
    assert!(said(cx, &view).contains("; panel Claude Code; "), "{}", said(cx, &view));
    // Nothing installed: there is no short list to fold the rest behind, so every agent is listed and no line says `Not installed`.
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
    assert_eq!(listed(cx).len(), SLUGS.len());
    assert!(!boxes.has("tools-agent-missing") && !boxes.has("tools-missing-toggle"), "there is nothing to fold: {:?}", page_names(&boxes));
    // An agent is named all the same, and it is the one that the person chose (pi, which went behind the line and stood in for by Claude Code) now that the list holds it again.
    assert!(boxes.has("tools-row-pi"), "an agent is named all the same: {:?}", page_names(&boxes));
}

#[gpui_kit::test]
fn the_agent_that_was_chosen_stays_while_the_page_is_left_and_is_replaced_when_the_list_has_no_such_agent(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    choose(cx, handle, &view, Agent::Cursor);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.go(Page::Terminal, window, cx);
            view.go(Page::Tools, window, cx);
        })
    })
    .expect("the window is open");
    // The page read the Mac's own list when it was opened again; the stand-in is put back, and what the page remembered is what it was.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.tools = the_list();
            cx.notify();
        })
    })
    .expect("the window is open");
    assert!(said(cx, &view).contains("; panel Cursor Agent; "), "{}", said(cx, &view));
    // The list is read again and the agent is not in it any more: the first one that is here stands in its place, and the choice is not kept for it.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.tools.retain(|entry| entry.agent != Agent::Cursor);
            cx.notify();
        })
    })
    .expect("the window is open");
    assert!(said(cx, &view).contains("; panel Claude Code; "), "{}", said(cx, &view));
    // With no agent in the list at all the page says it looks, names none, and keeps what holds for every agent.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.tools.clear();
            cx.notify();
        })
    })
    .expect("the window is open");
    let boxes = drawn(cx, handle);
    assert!(said(cx, &view).contains("; panel none; "), "{}", said(cx, &view));
    assert!(!SLUGS.iter().any(|slug| boxes.has(&format!("tools-row-{slug}"))), "{:?}", page_names(&boxes));
    assert!(boxes.has("tools-set-look-only") && boxes.has("chat-tools") && boxes.has("select-tools-chooser"), "{:?}", page_names(&boxes));
}

#[gpui_kit::test]
fn a_late_read_of_an_agents_own_rules_is_kept_for_that_agent_and_never_shown_under_another(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    // Nothing was read of Claude Code's rules: the line says it was not, and never that there are none.
    assert_eq!(rules_said(&said(cx, &view)), "Not read yet");
    // The answer for Codex lands while Claude Code is on show: Claude Code's line is as it was.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.tools_rules_got(VendorId::Codex, Some(rules_of("2 allowed, 1 denied")), cx))).expect("the window is open");
    drawn(cx, handle);
    assert_eq!(rules_said(&said(cx, &view)), "Not read yet", "{}", said(cx, &view));
    // Codex, chosen, has its own; the agent that was on show before has not got them.
    choose(cx, handle, &view, Agent::Codex);
    assert_eq!(rules_said(&said(cx, &view)), "2 allowed, 1 denied");
    // Claude Code is chosen again: its rules were not asked for until now, so they are asked for, and the line says it reads them. Codex's answer is not shown under it.
    choose(cx, handle, &view, Agent::Claude);
    assert_eq!(rules_said(&said(cx, &view)), "Reading\u{2026}");
    // An agent whose card holds no place for its rules says that it was not read, and the answer of nothing is not `None set`.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.tools_rules_got(VendorId::Claude, None, cx))).expect("the window is open");
    assert_eq!(rules_said(&said(cx, &view)), "Not read yet");
    // Choosing an agent whose rules were not asked for asks for them, and says so while they are read.
    choose(cx, handle, &view, Agent::Cursor);
    assert_eq!(rules_said(&said(cx, &view)), "Reading\u{2026}");
}

#[gpui_kit::test]
fn the_menu_of_an_agents_tools_writes_for_the_agent_it_was_drawn_for_and_for_no_other(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // The row of the menu that is not the one that is ticked: a press on the ticked one writes nothing.
    let other_row = |boxes: &Drawn| -> String {
        let tick = boxes.at("select-tools-agent-level-tick");
        boxes
            .0
            .keys()
            .filter(|name| name.starts_with("tools-agent-level-") && !name.ends_with("-lead"))
            .find(|name| {
                let row = boxes.at(name);
                !(tick.y >= row.y - 0.5 && tick.y <= row.bottom() + 0.5)
            })
            .cloned()
            .unwrap_or_else(|| panic!("the menu has a row that is not ticked: {:?}", boxes.0.keys().filter(|name| name.contains("agent-level")).collect::<Vec<_>>()))
    };
    for (agent, vendor) in [(Agent::Codex, VendorId::Codex), (Agent::Claude, VendorId::Claude)] {
        choose(cx, handle, &view, agent);
        if !drawn(cx, handle).has("select-tools-agent-level-list") {
            click(cx, handle, "select-tools-agent-level");
        }
        let name = other_row(&drawn(cx, handle));
        picked.borrow_mut().clear();
        click(cx, handle, &name);
        let picks = picked.borrow().clone();
        assert!(
            matches!(&picks[..], [Pick::AgentStart(key, config::StartWord::Tools, _)] if *key == vendor.spec().key),
            "a row of the menu of {agent:?} writes the tools of {agent:?} only: {picks:?}"
        );
    }
}

#[gpui_kit::test]
fn a_change_of_an_agents_tools_is_not_started_while_another_goes_and_nothing_is_said_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.tools_busy = Some(mcp_setup::Agent::Codex);
            cx.notify();
        })
    })
    .expect("the window is open");
    // The one that is changed says so, and the steps of the others are held.
    assert!(said(cx, &view).contains("Codex Working\u{2026}"), "{}", said(cx, &view));
    // A press that gets through anyway starts nothing: the change that goes is left as it is and no agent's list is touched for the second.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.change_tools(mcp_setup::Agent::Claude, false, cx))).expect("the window is open");
    let (busy, said_so) = cx.update(|cx| (view.read(cx).tools_busy, view.read(cx).tools_said.len()));
    assert!(busy == Some(mcp_setup::Agent::Codex), "the change that goes was left as it was");
    assert_eq!(said_so, 0, "nothing was said of an agent whose list was not changed");
}

#[gpui_kit::test]
fn the_two_tabs_are_one_stop_that_the_arrows_choose_in_and_each_draws_its_own_rows_and_keeps_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    choose(cx, handle, &view, Agent::Codex);
    // A press on the second tab draws the browser's rows and none of the agent's.
    click(cx, handle, "tools-tab-browser");
    let browser = drawn(cx, handle);
    assert!(said(cx, &view).contains("; tab browser\n"), "{}", said(cx, &view));
    assert!(browser.has("settings-row-browser") && browser.has("settings-browser-panel-auto"), "{:?}", browser.0.keys().collect::<Vec<_>>());
    assert!(!browser.has("select-tools-chooser") && !browser.has("tools-row-codex") && !browser.has("tools-set-look-only"), "{:?}", page_names(&browser));
    // And the first brings the agent back as it was left.
    click(cx, handle, "tools-tab-permissions");
    let first = drawn(cx, handle);
    assert!(said(cx, &view).contains("; panel Codex; more shut; tab permissions\n"), "{}", said(cx, &view));
    assert!(first.has("tools-row-codex") && !first.has("settings-row-browser"), "{:?}", page_names(&first));
    // The two are ONE stop of the Tab key and the arrows choose inside it, as they do in a segmented choice, with the keyboard staying on it.
    assert!(tab_to(cx, handle, &view, "tools-tabs", 80), "Tab comes to the tabs");
    tap(cx, handle, "end");
    assert!(said(cx, &view).contains("; tab browser\n"), "{}", said(cx, &view));
    assert_eq!(keyboard_is(cx, &view), ("tools-tabs".to_string(), true), "the keyboard stays on the tabs");
    tap(cx, handle, "home");
    assert!(said(cx, &view).contains("; tab permissions\n"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn tab_comes_to_the_tabs_the_chooser_the_menu_the_levels_and_the_line_of_more_in_the_order_they_are_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    let (closes, _listening) = count_closes(cx, &view);
    assert!(tab_to(cx, handle, &view, "tools-tabs", 80), "Tab comes to the tabs");
    let mut walk = vec![keyboard_is(cx, &view).0];
    for _ in 0..60 {
        tap(cx, handle, "tab");
        let now = keyboard_is(cx, &view);
        walk.push(now.0.clone());
        if now.0 == "tools-fold" {
            assert!(now.1, "the ring is drawn on the line of More");
            break;
        }
    }
    let at = |name: &str| walk.iter().position(|stop| stop == name).unwrap_or_else(|| panic!("Tab never came to {name}: {walk:?}"));
    assert!(
        at("tools-tabs") < at("tools-chooser") && at("tools-chooser") < at("tools-agent-level") && at("tools-agent-level") < at("tools-set") && at("tools-set") < at("tools-fold"),
        "the stops are in the order they are drawn: {walk:?}"
    );

    // Enter on the chooser opens its list and the keyboard stays on it; Down and Enter take the next agent; Esc puts the list away and the window stays.
    assert!(tab_to(cx, handle, &view, "tools-tabs", 80) && tab_to(cx, handle, &view, "tools-chooser", 4), "Tab comes on to the chooser");
    tap(cx, handle, "enter");
    assert!(drawn(cx, handle).has("select-tools-chooser-list"), "Enter opens the list");
    assert_eq!(keyboard_is(cx, &view).0, "tools-chooser", "the keyboard stays on the chooser");
    tap(cx, handle, "down");
    tap(cx, handle, "enter");
    assert!(said(cx, &view).contains("; panel Codex; "), "the next agent is taken: {}", said(cx, &view));
    tap(cx, handle, "enter");
    assert!(drawn(cx, handle).has("select-tools-chooser-list"));
    tap(cx, handle, "escape");
    assert!(!drawn(cx, handle).has("select-tools-chooser-list"), "Esc puts the list away");
    assert_eq!(*closes.borrow(), 0, "the first Esc put the list away and not the window");
    assert_eq!(keyboard_is(cx, &view).0, "tools-chooser");
    tap(cx, handle, "escape");
    assert_eq!(*closes.borrow(), 1, "with nothing open Esc is the window's");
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
fn more_holds_the_pointing_and_the_limits_and_the_browser_is_the_other_tab_and_a_search_finds_each_where_it_is(cx: &mut TestAppContext) {
    // Open, `More` has the pointing at the screen, Claude Code's limits and the switches of what an agent is told and may do; nothing of the browser is in it.
    {
        let (_guard, handle, view) = tools_window(cx, &Config::default());
        let boxes = press_on(cx, handle, &view, "settings-advanced-tools");
        for name in ["link-point-at-the-screen", "region-now", "claude-limits", "client-prompt"] {
            assert!(boxes.has(name), "{name} is in More: {:?}", page_names(&boxes));
        }
        for name in ["settings-browser-reset", "select-settings-browser-search", "settings-row-browser"] {
            assert!(!boxes.has(name), "{name} is the browser's and is not in More: {:?}", page_names(&boxes));
        }
        assert!(boxes.at("settings-advanced-tools").y > boxes.at("tools-row-threads").y, "More is at the foot of the page, under what holds for every agent");
    }

    // Each row of `More` is found by a word of its own, from the page's search, which says the group it is in; the result opens `More` and the
    // row is drawn where the search went (the rows have the names that scripts read a page's rows by).
    for (typed, title, drawn_as) in [("frame", "Try pointing", "region-now"), ("weekly", "Claude Code limits", "claude-limits"), ("where it runs", "Thread briefing", "client-prompt")] {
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
        assert!(boxes.has(drawn_as), "{typed}: {drawn_as}");
    }

    // The rows of the browser are found too, and the result takes the page to the tab that has them, with no fold to open: it was behind `More` and is the other tab now. A result that is a row of the
    // first tab takes the page back to it.
    for (typed, title, drawn_as) in [("manual", "Open browser panel", "settings-browser-panel-manual"), ("cookies", "Browser profile", "settings-browser-reset"), ("chromium", "Browsers found", "")] {
        let (_guard, handle, view) = tools_window(cx, &Config::default());
        assert!(said(cx, &view).contains("; tab permissions\n"));
        let hits = found(cx, handle, &view, typed);
        let at = hits
            .iter()
            .position(|hit| *hit == (Page::Tools, title, None))
            .unwrap_or_else(|| panic!("{typed:?} does not find {title:?} in the browser's rows: {hits:?}"));
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
        let boxes = drawn(cx, handle);
        assert!(said(cx, &view).contains("; tab browser\n"), "{typed}: the result takes the page to the browser's tab: {}", said(cx, &view));
        let row = format!("settings-row-{}", crate::probe::slug(title, || title.to_string()));
        assert!(boxes.has(&row), "{typed}: {row} is drawn where the search went: {:?}", boxes.0.keys().collect::<Vec<_>>());
        if !drawn_as.is_empty() {
            assert!(boxes.has(drawn_as), "{typed}: {drawn_as}");
        }
        // And one that is the first tab's takes it back.
        let hits = found(cx, handle, &view, "weekly");
        let at = hits.iter().position(|hit| *hit == (Page::Tools, "Claude Code limits", Some("tools"))).expect("the limits are found");
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
        drawn(cx, handle);
        assert!(said(cx, &view).contains("; tab permissions\n") && said(cx, &view).contains("more open"), "{}", said(cx, &view));
    }

    // The two cards of the first tab are found as cards, by what the page said under its headings that are gone: the levels by `screen` and by
    // `read only`, the access of an agent by the name of the Threads' row and by the Welcome's word for the tools. None of them opens More.
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    for (typed, card) in [("screen", "What agents may do"), ("read only", "What agents may do"), ("threads", page_words::AGENTS_WITH_THE_TOOLS), ("cockpit", page_words::AGENTS_WITH_THE_TOOLS)] {
        let hits = found(cx, handle, &view, typed);
        assert!(hits.contains(&(Page::Tools, card, None)), "{typed:?} does not find {card:?}: {hits:?}");
    }
    assert!(said(cx, &view).contains("more shut"));
}

/// A row of the browser's tab that was gone to is put back by Back on the tab that has it, whichever tab the page was left on since, and lit again.
#[gpui_kit::test]
fn back_to_a_row_of_the_browser_tab_puts_the_page_on_that_tab_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    let title = cx.update(|cx| view.read(cx).browser_searchable().first().map(|row| row.0)).expect("the browser's tab has rows");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_row(Page::Tools, title, window, cx))).expect("the window is open");
    drawn(cx, handle);
    assert!(said(cx, &view).contains("; tab browser\n"), "a row that is gone to is on its tab: {}", said(cx, &view));
    click(cx, handle, "tools-tab-permissions");
    click(cx, handle, "page-appearance");
    assert!(said(cx, &view).contains("page: appearance"), "{}", said(cx, &view));
    click(cx, handle, "settings-back");
    assert!(said(cx, &view).contains("page: tools") && said(cx, &view).contains("; tab browser\n"), "Back comes to the tab that has the row: {}", said(cx, &view));
    assert_eq!(cx.update(|cx| view.read(cx).flash.as_ref().map(|flash| flash.title)), Some(title), "and the row is lit where it stands");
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
    // The three are drawn one under the other.
    let boxes = drawn(cx, handle);
    let rows: Vec<Spot> = ["tools-set-panes-and-browser", "tools-set-look-only", "tools-set-also-the-screen"].map(|name| boxes.at(name)).into();
    assert!(rows.windows(2).all(|pair| pair[0].bottom() <= pair[1].y + 0.5), "{rows:?}");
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
fn the_page_at_the_narrowest_settings_window_shows_its_controls_whole_with_an_agent_that_has_steps_and_more_open(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    choose(cx, handle, &view, Agent::Omp);
    let rest = narrow(cx, handle, 560.0, 900.0);
    let open = press_on(cx, handle, &view, "settings-advanced-tools");
    let body = rest.at("settings-body");
    assert!(body.w < 560.0 && body.w > 300.0, "the page is drawn in the narrow window: {body:?}");
    for (label, boxes) in [("at rest", &rest), ("More open", &open)] {
        for name in page_names(boxes) {
            let spot = boxes.at(&name);
            assert!(spot.x >= body.x - 0.5 && spot.right() <= body.right() + 0.5, "{label}: {name} {spot:?} is not whole in {body:?}");
            if is_control(&name) {
                assert!(spot.w >= 24.0 && spot.h >= 24.0, "{label}: {name} is squeezed to {spot:?}");
            }
        }
    }
    // The agent's steps are inside its line, one beside the other and not over each other, and what holds for every agent is under what is chosen for the agent.
    let (line, give, take) = (open.at("tools-row-omp"), open.at("tools-give-omp"), open.at("tools-take-omp"));
    assert!(give.x >= line.x - 0.5 && take.right() <= line.right() + 0.5, "the steps are in the line: {line:?} {give:?} {take:?}");
    assert!(give.right() <= take.x + 0.5 || take.right() <= give.x + 0.5 || give.bottom() <= take.y + 0.5 || take.bottom() <= give.y + 0.5, "the steps do not overlap: {give:?} {take:?}");
    assert!(open.at("tools-line-rules").bottom() <= open.at("tools-set-panes-and-browser").y + 0.5);
    // What was opened is drawn, whole, in the same window.
    assert!(open.has("region-now"), "{:?}", page_names(&open));
}

#[gpui_kit::test]
fn every_control_of_the_page_is_a_hand_wide_with_an_agent_that_has_steps_and_more_open(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    choose(cx, handle, &view, Agent::Omp);
    let boxes = press_on(cx, handle, &view, "settings-advanced-tools");
    assert!(boxes.has("tools-take-omp") && boxes.has("tools-give-omp") && boxes.has("region-now"), "{:?}", page_names(&boxes));
    let misses = crate::controls::under_hit(super::agents::NOT_PRESSED);
    assert!(misses.is_empty(), "controls of the Tools page that are under {} points a side:\n{}", crate::controls::HIT, misses.join("\n"));
}
