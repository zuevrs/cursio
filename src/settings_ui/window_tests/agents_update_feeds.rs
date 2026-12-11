//! The page of an agent when a newer Droid, Devin CLI, Hermes Agent or dsh was found, one test for each kind of feed that their cards name: a page (`Text`), a JSON file (`Manifest`), the release of
//! a GitHub repository (`GithubTag`) and an npm package (`Npm`). The page is told what a look of the window's own made over the stand-ins of `update_check::agents_tests` (a `curl` that answers
//! from files with the bodies that were seen on 2026-11-21, and programs that print a version), through the one function that the page reads the file of the check with
//! (`AgentNewer::found_in`): the line is the one layout that `agents_update.rs` holds (the word and the way to the Updates page; the readout says `2.1.9 is out, you have 2.1.2`), and the row of the agent
//! on the Updates page has the one `Update` that asks the window to update the agent where its card has a line, and none where it has none (every card has one: dsh's, as Gemini CLI's, is the npm line of
//! its package). Nothing here asks the network or starts a real agent, and a tab that is asked for is only heard.

#[cfg(unix)]
use super::agents_update::{open_updates, the_page, tabs_asked};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::update_check::agents_tests::{agent, curl, feed_url, folder, says};
#[cfg(unix)]
use crate::testkit::update_check::real_feeds_tests::{tag_head, DEVIN_BODY, DSH_BODY};
#[cfg(unix)]
use crate::vendors::VendorId;
#[cfg(unix)]
use about_page::AgentNewer;

/// The page of `vendor`'s agent after a look over the stand-ins of `dir`: the look finds the agent newer, and the page tells it in its line to the Updates page, where the row has the button that its card allows.
#[cfg(unix)]
fn the_page_of_a_newer_agent(cx: &mut TestAppContext, name: &str, dir: &std::path::Path, vendor: VendorId, installed: &str, newest: &str) {
    if !crate::testkit::links::allowed() {
        return;
    }
    let spec = vendor.spec();
    // The look, as the window makes it at its start but over the stand-ins: what it found is what the file of the check would hold.
    let record = crate::testkit::update_check::agents::run(dir.join("curl").as_os_str(), &[dir.join("bin")], &dir.join("update.json"), 1_800_000_000);
    let news = AgentNewer::found_in(&record);
    let found: Vec<_> = news.iter().map(|one| (one.vendor, one.installed.as_str(), one.newest.as_str(), one.line)).collect();
    assert_eq!(found, [(vendor, installed, newest, spec.update_line)], "the look found the agent newer, with the line of its card");
    let (_guard, handle, view) = the_page(cx, name, &[spec.display_name], news.clone());
    let (tabs, _listening) = tabs_asked(cx, &view);
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(
        seen.lines().any(|line| line.starts_with("  newer ") && line.contains(&news[0].sentence()) && line.ends_with("[Updates page]")),
        "the page says the versions of the look, with its way to the updates: {seen}"
    );
    assert!(boxes.has("agent-page-newer") && boxes.has("agent-page-updates-open") && !boxes.has("agent-page-update"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // The row of the agent on the page of the updates has the button where the card has a line; the press asks the window to update the agent by its card's key, and the line is never run by the page.
    let there = open_updates(cx, handle, &view);
    let button = format!("updates-update-{}", spec.key);
    assert_eq!(there.has(&button), spec.update_line.is_some(), "{}: the button is where the card has a line", spec.key);
    if spec.update_line.is_some() {
        click(cx, handle, &button);
        assert_eq!(*tabs.borrow(), [(format!("update {}", spec.key), false)]);
    } else {
        assert!(tabs.borrow().is_empty());
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_page_of_a_newer_droid_tells_the_version_that_its_text_feed_gave_with_the_update_of_its_card(cx: &mut TestAppContext) {
    let dir = folder("page-feed-text");
    curl(&dir);
    agent(&dir, "droid", "1.17.0");
    says(&dir, &feed_url(VendorId::Droid), "1.17.1");
    the_page_of_a_newer_agent(cx, "page-feed-droid", &dir, VendorId::Droid, "1.17.0", "1.17.1");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_page_of_a_newer_devin_tells_the_version_that_its_json_file_gave_with_the_update_of_its_card(cx: &mut TestAppContext) {
    let dir = folder("page-feed-manifest");
    curl(&dir);
    agent(&dir, "devin", "devin 3000.14.30821 (a09cd7f323ee)");
    // The file that was seen names the build that is installed; a build after it is what a later day's file says.
    says(&dir, &feed_url(VendorId::Devin), &DEVIN_BODY.replace("3000.14.30821", "3000.14.31002"));
    the_page_of_a_newer_agent(cx, "page-feed-devin", &dir, VendorId::Devin, "3000.14.30821", "3000.14.31002");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_page_of_a_newer_hermes_agent_tells_the_version_that_the_release_of_its_repository_gave_with_the_update_of_its_card(cx: &mut TestAppContext) {
    let dir = folder("page-feed-github");
    curl(&dir);
    agent(&dir, "hermes", "Hermes Agent v0.23.2 (2026.9.24) \u{b7} upstream 27ea115f");
    says(&dir, &feed_url(VendorId::Hermes), &tag_head("NousResearch/hermes-agent", "v0.23.3"));
    the_page_of_a_newer_agent(cx, "page-feed-hermes", &dir, VendorId::Hermes, "0.23.2", "0.23.3");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_page_of_a_newer_dsh_tells_the_version_that_its_npm_package_gave_with_the_update_of_its_npm_way_of_getting_it(cx: &mut TestAppContext) {
    let dir = folder("page-feed-npm");
    curl(&dir);
    agent(&dir, "dsh", "0.1.5-rc.2");
    says(&dir, &feed_url(VendorId::Dsh), DSH_BODY);
    assert_eq!(VendorId::Dsh.spec().update_line, Some("npm install -g @deepseek-ai/dsh"), "no command of dsh's own help updates it, so its button runs the card's npm way of getting it, as Gemini CLI's does");
    the_page_of_a_newer_agent(cx, "page-feed-dsh", &dir, VendorId::Dsh, "0.1.5-rc.2", "0.2.2-rc.5");
}
