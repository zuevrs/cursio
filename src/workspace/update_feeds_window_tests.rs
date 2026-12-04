//! A newer Droid, Devin CLI, Hermes Agent or dsh gets its row in the notice of the window, one test for each kind of feed that their cards name: a page (`Text`), a JSON file (`Manifest`), the
//! release of a GitHub repository (`GithubTag`) and an npm package (`Npm`). The window runs its own pass, as it does at its start, with the stand-ins of `update_check::agents_tests` (a `curl`
//! that answers from files, and programs that print a version): the answers are the bodies that were seen on 2026-11-21 (the file of Devin is the one a build after the installed one would
//! make). What the notice shows is the one layout that every agent has (`update_rows_tests.rs` has its sizes and places): one row with its two versions, the card that says it once, the mark,
//! the list with the row and, where the card has a line to update by, its `Update` (every card has one: dsh's, as Gemini CLI's, is the npm line of its package). Nothing here asks the network or starts a real agent, and no
//! file of the person who runs the tests is read or written.

#[cfg(unix)]
use super::popover_kit::click;
#[cfg(unix)]
use super::update_notice::{Action, Newer};
#[cfg(unix)]
use super::update_rows_tests::{boxes, drawn, open};
#[cfg(unix)]
use crate::testkit::update_check::agents_tests::{agent, curl, feed_url, folder, says};
#[cfg(unix)]
use crate::testkit::update_check::real_feeds_tests::{tag_head, DEVIN_BODY, DSH_BODY};
#[cfg(unix)]
use crate::update_check::{agents, Record};
#[cfg(unix)]
use crate::vendors::VendorId;
#[cfg(unix)]
use gpui_kit::TestAppContext;

/// The address of each request that the stand-in `curl` was made, in order: the last word before each `--end`.
#[cfg(unix)]
fn asked(dir: &std::path::Path) -> Vec<String> {
    let calls = std::fs::read_to_string(dir.join("calls")).unwrap_or_default();
    let words: Vec<&str> = calls.lines().collect();
    words.iter().enumerate().filter(|(_, word)| **word == "--end").filter_map(|(at, _)| at.checked_sub(1).map(|before| words[before].to_string())).collect()
}

/// The window of `name` runs its pass over the stand-ins of `dir` (no repository is told, so only the agents' half asks) and the notice shows `vendor` as newer: the one request went to the place
/// that the card names, the row has the two versions and the card's line (or none), the card is said once, and the card, the mark and the list draw it with the buttons that the card allows.
#[cfg(unix)]
fn a_newer_agent_gets_its_row(cx: &mut TestAppContext, name: &str, dir: &std::path::Path, vendor: VendorId, installed: &str, newest: &str) {
    let spec = vendor.spec();
    let (_guard, handle, workspace, _) = open(cx, 1440.0, name, Record::default(), false);
    let (program, path) = (dir.join("curl"), dir.join("update.json"));
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            // What is counted here is what the stand-in is asked: a newer version is told, not downloaded.
            ws.config.download_updates = Some(false);
            ws.update_check_with(None, program.into(), path, vec![dir.join("bin")], cx)
        })
    });
    cx.run_until_parked();
    super::update_now_window_tests::after(cx, agents::PAUSE);
    assert_eq!(asked(dir), [feed_url(vendor)], "one request, to the place that the card names");
    // The row is the card's: its name, the two versions, and what its button does (type the card's line; none: told).
    let action = match spec.update_line {
        Some(line) => Action::RunLine { key: spec.key, line },
        None => Action::Told { key: spec.key },
    };
    let row = Newer { name: spec.display_name.to_string(), installed: installed.to_string(), newest: newest.to_string(), action };
    let (rows, card, waiting, marks) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.update.rows.clone(), ws.update.card.clone(), ws.update.waiting, ws.update_mark_count())
    });
    assert_eq!((rows, card, waiting, marks), (vec![row.clone()], vec![row.clone()], false, 1), "one row, said once by one card, and the mark stands for it");
    assert!(row.headline().contains(spec.display_name) && row.headline().contains(newest), "the card names the agent and the version that is out: {}", row.headline());
    // The card of one agent: its own button where the card has a line, and only `Later` where it has none.
    let all = boxes(cx, handle);
    assert!(drawn(&all, "update-card") && drawn(&all, "update-card-later"), "{:?}", all.keys().collect::<Vec<_>>());
    assert_eq!(drawn(&all, "update-card-update"), spec.update_line.is_some(), "{}: the button of the card is the card's line", spec.key);
    assert!(!drawn(&all, "update-card-review"), "one thing has no list to review");
    // The list that the mark opens has the row, and in it the button where there is a line.
    click(cx, handle, "", "update-mark");
    let all = boxes(cx, handle);
    assert!(drawn(&all, "update-list") && drawn(&all, &format!("update-list-row-{}", spec.key)), "{:?}", all.keys().collect::<Vec<_>>());
    assert_eq!(drawn(&all, &format!("update-list-update-{}", spec.key)), spec.update_line.is_some(), "{}: the row has `Update` where its card has a line", spec.key);
    // What was found is kept for the next start, and the program was run once, for its version.
    let kept = Record::load(&dir.join("update.json"));
    assert_eq!(kept.agents.iter().map(|look| (look.key.as_str(), look.installed.as_str(), look.newest.as_str())).collect::<Vec<_>>(), [(spec.key, installed, newest)]);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_newer_droid_is_read_from_the_page_of_its_text_feed_and_gets_its_row_with_its_update(cx: &mut TestAppContext) {
    let dir = folder("window-feed-text");
    curl(&dir);
    agent(&dir, "droid", "1.17.0");
    says(&dir, &feed_url(VendorId::Droid), "1.17.1");
    a_newer_agent_gets_its_row(cx, "feeds-droid", &dir, VendorId::Droid, "1.17.0", "1.17.1");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_newer_devin_is_read_from_the_json_file_of_its_manifest_feed_and_gets_its_row_with_its_update(cx: &mut TestAppContext) {
    let dir = folder("window-feed-manifest");
    curl(&dir);
    agent(&dir, "devin", "devin 3000.14.30821 (a09cd7f323ee)");
    // The file that was seen names the build that is installed; a build after it is what a later day's file says.
    says(&dir, &feed_url(VendorId::Devin), &DEVIN_BODY.replace("3000.14.30821", "3000.14.31002"));
    a_newer_agent_gets_its_row(cx, "feeds-devin", &dir, VendorId::Devin, "3000.14.30821", "3000.14.31002");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_newer_hermes_agent_is_read_from_the_release_of_its_repository_and_gets_its_row_with_its_update(cx: &mut TestAppContext) {
    let dir = folder("window-feed-github");
    curl(&dir);
    // What the program prints for `--version` (SEEN): its name, the version and the day in one line, and the install folder on the next, which the read never reaches.
    agent(&dir, "hermes", "Hermes Agent v0.23.2 (2026.9.24) \u{b7} upstream 27ea115f");
    says(&dir, &feed_url(VendorId::Hermes), &tag_head("NousResearch/hermes-agent", "v0.23.3"));
    a_newer_agent_gets_its_row(cx, "feeds-hermes", &dir, VendorId::Hermes, "0.23.2", "0.23.3");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_newer_dsh_is_read_from_the_latest_of_its_npm_package_and_has_its_npm_way_of_getting_it_for_its_button(cx: &mut TestAppContext) {
    let dir = folder("window-feed-npm");
    curl(&dir);
    agent(&dir, "dsh", "0.1.5-rc.2");
    says(&dir, &feed_url(VendorId::Dsh), DSH_BODY);
    assert_eq!(VendorId::Dsh.spec().update_line, Some("npm install -g @deepseek-ai/dsh"), "no command of dsh's own help updates it, so its button runs the card's npm way of getting it, as Gemini CLI's does");
    a_newer_agent_gets_its_row(cx, "feeds-dsh", &dir, VendorId::Dsh, "0.1.5-rc.2", "0.2.2-rc.5");
}
