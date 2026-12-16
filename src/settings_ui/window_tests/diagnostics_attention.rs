//! The first card of the Diagnostics page, `Needs attention` (`diagnostics_attention.rs`), in a window: it is there only while something is not as it should be, stands above the checks, has ONE button for
//! each fault, and none of those buttons changes a file or ends a process by itself. Nothing here asks the session server or runs a program: a test says what the look found and what the plugins are,
//! and the homes of the agents are the test's own.

use super::agent_list::{home_of, put_in};
use super::diagnostics::{clipboard, found, home, plugin, plugins_are, rows};
use super::*;
use crate::doctor::standing::Look;
use crate::plugin_proto::PluginStatus;
use crate::server::Probe;
use crate::testkit::doctor::standing::sample_look_at;
use crate::vendors::VendorId;
use gpui_kit::ClipboardItem;

fn troubled() -> Look {
    let mut look = sample_look_at(&home());
    look.server = Probe::Troubled("it answers in another build's words".to_string());
    look
}

/// The names of the controls of the faults that are drawn, in the order of the page.
fn fixes(boxes: &Drawn) -> Vec<String> {
    let mut names: Vec<(f32, String)> = boxes.0.iter().filter(|(name, _)| name.starts_with("diagnostics-fix-")).map(|(name, at)| (at.y, name.to_string())).collect();
    names.sort_by(|a, b| a.0.total_cmp(&b.0));
    names.into_iter().map(|(_, name)| name).collect()
}

#[gpui_kit::test]
fn there_is_no_card_of_faults_until_a_look_has_found_one_and_after_it_has_found_none(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    assert_eq!(fixes(&drawn(cx, handle)), Vec::<String>::new(), "while the first look is out nothing is known to be wrong");
    let mut fine = sample_look_at(&home());
    fine.agents.retain(|agent| !agent.here());
    found(cx, handle, &view, fine);
    assert_eq!(fixes(&drawn(cx, handle)), Vec::<String>::new(), "a computer that is as it should be has none");
    assert!(said(cx, &view).contains("  diagnostics attention: none\n"), "{}", said(cx, &view));
    found(cx, handle, &view, sample_look_at(&home()));
    assert_eq!(fixes(&drawn(cx, handle)), ["diagnostics-fix-claude", "diagnostics-fix-codex"], "one button for each agent, in the order of the cards");
    found(cx, handle, &view, sample_look_at(&home()).tap(|look| look.agents.retain(|agent| !agent.here())));
    assert_eq!(fixes(&drawn(cx, handle)), Vec::<String>::new(), "a fault that is mended is gone when the look is made again");
}

/// `tap` for a look that a test changes where it stands.
trait Tap: Sized {
    fn tap(mut self, change: impl FnOnce(&mut Self)) -> Self {
        change(&mut self);
        self
    }
}
impl Tap for Look {}

#[gpui_kit::test]
fn the_look_again_heads_the_page_and_the_faults_stand_above_the_logs_and_the_report(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    plugins_are(cx, handle, &view, vec![plugin("waiting", "", PluginStatus::NeedsApproval)], true);
    found(cx, handle, &view, troubled());
    let boxes = drawn(cx, handle);
    // MENDED to the new fact: `Check again` is the first control of the page, on the line of the name of the first card, and no row of the checks (that card has none while something needs attention).
    let order = [
        "diagnostics-check-again",
        "diagnostics-fix-server",
        "diagnostics-fix-claude",
        "diagnostics-fix-codex",
        "diagnostics-fix-plugin-waiting",
        "diagnostics-open-log",
        "about-copy-settings-path",
        "diagnostics-report-preview",
    ];
    for name in order {
        assert!(boxes.has(name), "{name} is not drawn: {:?}", boxes.0.keys().filter(|key| key.starts_with("diagnostics-")).collect::<Vec<_>>());
    }
    for pair in order.windows(2) {
        assert!(boxes.at(pair[0]).y < boxes.at(pair[1]).y, "{} stands above {}", pair[0], pair[1]);
    }
    // The server is told once: in the fault, and not again among the checks.
    assert!(boxes.has("diagnostics-server"), "the word of the fault keeps the name that the row had");
    let seen = said(cx, &view);
    assert!(seen.contains("  diagnostics attention server: "), "{seen}");
    assert!(seen.contains("button copy-command\n"), "{seen}");
    assert!(seen.contains("  diagnostics attention claude: ") && seen.contains("button set-up\n"), "{seen}");
    assert!(seen.contains("  diagnostics attention codex: ") && seen.contains("button open-agent\n"), "{seen}");
    assert!(seen.contains("  diagnostics attention plugin-waiting: ") && seen.contains("button open-plugins\n"), "{seen}");
}

#[gpui_kit::test]
fn the_search_finds_the_session_server_where_it_stands_and_the_faults_are_no_rows_of_their_own(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    for look in [sample_look_at(&home()), troubled()] {
        found(cx, handle, &view, look);
        drawn(cx, handle);
        let table = rows(cx, &view);
        assert_eq!(table.iter().filter(|(title, _)| *title == "Session server").count(), 1, "the server is one row of the search, fault or not: {table:?}");
        for title in ["Claude Code", "Codex"] {
            assert_eq!(table.iter().filter(|(own, _)| *own == title).count(), 1, "{title} is found once, as the row behind `More` that it always was, and the fault of it is no row of the search");
        }
    }
    // What the search is given is what the page draws, with a fault standing.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Diagnostics, window, cx);
            let mut from_items = Vec::new();
            super::searchable(&items, None, &mut from_items);
            assert_eq!(view.searchable_of(Page::Diagnostics), from_items, "a fault stands and the table of the search and the page's own rows differ");
        })
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_line_that_mends_the_server_is_copied_and_never_run(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    found(cx, handle, &view, troubled());
    drawn(cx, handle);
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("what I copied".to_string())));
    let opened = crate::files::opened().len();
    super::cursor_rows::into_view(cx, handle, &view, "diagnostics-fix-server");
    click(cx, handle, "diagnostics-fix-server");
    drawn(cx, handle);
    assert_eq!(clipboard(cx).as_deref(), Some("cursio --kill-server"), "the line is for the person to read and run");
    assert_eq!(crate::files::opened().len(), opened, "the press opened and started nothing");
    assert_eq!(cx.update(|cx| view.read(cx).diagnostics.fix_copied.clone()).as_deref(), Some("server"), "and its button says so");
    // The line that mends it stands under the row, where the button copies it from; the look again is at the head of the page, which the press on the fix scrolled away from.
    super::cursor_rows::into_view(cx, handle, &view, "diagnostics-check-again");
    click(cx, handle, "diagnostics-check-again");
    drawn(cx, handle);
    assert_eq!(cx.update(|cx| view.read(cx).diagnostics.fix_copied.clone()), None, "a look at the computer again says `Copy command` again");
}

#[gpui_kit::test]
fn the_button_of_hooks_that_are_not_in_place_opens_the_sheet_that_asks_before_it_writes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    let agents = home_of("diagnostics-fault-set-up");
    put_in(cx, handle, &view, Vec::new(), &agents);
    found(cx, handle, &view, sample_look_at(&home()));
    drawn(cx, handle);
    super::cursor_rows::into_view(cx, handle, &view, "diagnostics-fix-claude");
    click(cx, handle, "diagnostics-fix-claude");
    cx.run_until_parked();
    drawn(cx, handle);
    // MENDED to the new fact: the button opens the sheet of THIS agent over the page that it was pressed on (it used to open the Agents page and the sheet of every agent, which a window that keeps its data
    // apart could only refuse).
    assert_eq!(cx.update(|cx| view.read(cx).page), Page::Diagnostics, "the sheet stands over the page that the press was made on");
    assert!(cx.update(|cx| view.read(cx).bring_in.is_open()), "and it is open: it lists what it would write and waits for the person");
    assert!(said(cx, &view).contains("    only: claude\n"), "for that agent alone: {}", said(cx, &view));
    assert!(!agents.join(".claude").exists(), "nothing was written into the home of any agent");
}

#[gpui_kit::test]
fn the_button_of_hooks_that_are_not_trusted_yet_opens_the_page_of_that_agent(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    let agents = home_of("diagnostics-fault-agent-page");
    put_in(cx, handle, &view, Vec::new(), &agents);
    found(cx, handle, &view, sample_look_at(&home()));
    drawn(cx, handle);
    super::cursor_rows::into_view(cx, handle, &view, "diagnostics-fix-codex");
    click(cx, handle, "diagnostics-fix-codex");
    cx.run_until_parked();
    drawn(cx, handle);
    assert_eq!(cx.update(|cx| view.read(cx).page), Page::Agents);
    assert_eq!(cx.update(|cx| view.read(cx).agent_page_picked().0), Some(VendorId::Codex), "the page of that agent, where it says how its hooks are trusted");
    assert!(!cx.update(|cx| view.read(cx).bring_in.is_open()), "nothing is asked of a sheet that could do nothing for it");
}

#[gpui_kit::test]
fn the_button_of_a_plugin_that_is_not_as_it_should_be_opens_the_page_of_the_plugins(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    plugins_are(cx, handle, &view, vec![plugin("waiting", "", PluginStatus::NeedsApproval)], true);
    found(cx, handle, &view, sample_look_at(&home()).tap(|look| look.agents.retain(|agent| !agent.here())));
    drawn(cx, handle);
    assert_eq!(fixes(&drawn(cx, handle)), ["diagnostics-fix-plugin-waiting"]);
    super::cursor_rows::into_view(cx, handle, &view, "diagnostics-fix-plugin-waiting");
    click(cx, handle, "diagnostics-fix-plugin-waiting");
    drawn(cx, handle);
    assert_eq!(cx.update(|cx| view.read(cx).page), Page::Plugins);
    // A session server that does not host the plugins says nothing of them as faults: the list is not this computer's.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Diagnostics, window, cx))).expect("the window is open");
    plugins_are(cx, handle, &view, vec![plugin("waiting", "", PluginStatus::NeedsApproval)], false);
    assert_eq!(fixes(&drawn(cx, handle)), Vec::<String>::new());
}

#[gpui_kit::test]
fn the_verdict_of_the_agents_and_plugins_is_given_while_nothing_is_wrong_with_them_and_what_is_wrong_is_not_counted_a_second_time(cx: &mut TestAppContext) {
    use crate::settings_ui::diagnostics_page::{ALL_WELL, AGENTS_WELL};
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    let verdict = |cx: &mut TestAppContext| rows(cx, &view).into_iter().find(|(title, _)| *title == "Agents and plugins").map(|(_, said)| said);
    let nothing_wrong = |known: bool, cx: &mut TestAppContext| {
        plugins_are(cx, handle, &view, Vec::new(), known);
        found(cx, handle, &view, troubled().tap(|look| look.agents.retain(|agent| !agent.here())));
        drawn(cx, handle);
        verdict(cx)
    };
    assert_eq!(nothing_wrong(true, cx).as_deref(), Some(tr!(ALL_WELL)), "the server is in trouble and the agents and plugins are not");
    assert_eq!(nothing_wrong(false, cx).as_deref(), Some(tr!(AGENTS_WELL)), "plugins that were not looked at are not said to be well");
    // MENDED to the new fact: two agents need a look, and the card above (`Needs attention`) names them with a button each; the row of the checks that counted them a second time ("2 need a look") is gone,
    // so the page says it once.
    found(cx, handle, &view, sample_look_at(&home()));
    drawn(cx, handle);
    assert_eq!(verdict(cx), None, "what needs a look is told by the card of faults, not by a count under the checks as well");
    assert_eq!(fixes(&drawn(cx, handle)), ["diagnostics-fix-claude", "diagnostics-fix-codex"]);
}
