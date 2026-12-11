//! The Tools page in a window, with a row for every agent that has a card (it listed Devin, which is not even installed, and not Antigravity and the rest):
//! what is drawn for each card, in which order, and what a row says when Cursio cannot give that agent tools or when what the tools come to is said for it. Nothing is
//! started and nothing is written; the agents that are on the Mac are set by hand, as the page reads the real Mac when it opens and a test must not depend on it.

use super::tools_calm::press_on;
use super::*;
use crate::vendors::VendorId;
use mcp_setup::Standing;

/// The word that names an agent's controls, as the page makes it from the agent's name.
fn slug_of(vendor: VendorId) -> String {
    probe::slug(vendor.spec().display_name, String::new)
}

/// The Mac that the test has: the agents `here` says yes to are installed, and none of them has Cursio's tools on its own list, except those `has` says yes to, which have the
/// level that the page has chosen.
fn mac_with(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, here: impl Fn(VendorId) -> bool, has: impl Fn(VendorId) -> bool) {
    let wanted = config::ToolsSet::Panes.options().words();
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.tools = tools_page::rows_of(
                mcp_setup::every_card(),
                here,
                |agent| if has(agent.id()) { Standing::Current(wanted.clone()) } else { Standing::Absent },
            );
            // The test is of the row of every card, so the ones that are not installed are listed: behind their line they are in `tools_calm.rs`.
            view.tools_missing_shown = true;
            cx.notify();
        })
    })
    .expect("the window is open");
}

/// What the page's readout says of how each agent stands, in the order the page draws them: `Grok Add by hand`, `Devin Not installed`.
fn rows_said(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Vec<String> {
    cx.update(|cx| {
        let view = view.read(cx);
        view.tools.iter().map(|entry| format!("{} {}", entry.agent.title(), view.tool_stands(entry).word())).collect()
    })
}

#[gpui_kit::test]
fn the_page_draws_a_row_for_every_card_and_one_line_of_why_for_each_agent_that_is_here_and_cannot_be_given_tools(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Tools, &Config::default());
    // Claude Code and Droid can be given tools; Grok and dsh are here and their cards say no way to put Cursio's tools on their lists (dsh's card names no file for the list, Grok's names its file since b3781 and no way
    // in); everything else is not on this Mac.
    let here = |vendor: VendorId| matches!(vendor, VendorId::Claude | VendorId::Droid | VendorId::Grok | VendorId::Dsh);
    mac_with(cx, handle, &view, here, |_| false);
    let boxes = drawn(cx, handle);
    let page: Vec<&String> = boxes.0.keys().filter(|name| name.starts_with("tools-")).collect();
    for card in crate::testkit::vendors::all() {
        let (slug, given) = (slug_of(*card), mcp_setup::Agent::try_from(*card).is_ok());
        assert!(boxes.has(&format!("tools-row-{slug}")), "{card:?} has no row on the page: {page:?}");
        // The line of why is for an agent that is here and takes none, and for no other row.
        assert_eq!(boxes.has(&format!("tools-why-{slug}")), here(*card) && !given, "{card:?}: {page:?}");
        // A row has its chevron, as every row of the page has, except the one of an agent that is here and cannot be given tools: nothing in that one is pressed.
        assert_eq!(boxes.has(&format!("tools-more-{slug}")), given || !here(*card), "{card:?}: {page:?}");
        assert!(!boxes.has(&format!("tools-take-{slug}")), "{card:?}: nothing is taken away from a row that is shut");
        if !given {
            assert!(!boxes.has(&format!("tools-give-{slug}")), "{card:?} cannot be given tools and has a Give: {page:?}");
        }
    }
    // The line stands inside the row it belongs to, under the name.
    // Mended to the new fact: a row is named by the card's name, which is Grok Build now (`tools-row-grok-build`), so the test takes the name from the card.
    for slug in [slug_of(VendorId::Grok), "dsh".to_string()] {
        let (row, why) = (boxes.at(&format!("tools-row-{slug}")), boxes.at(&format!("tools-why-{slug}")));
        assert!(why.x >= row.x && why.right() <= row.right() + 1.0 && why.y >= row.y && why.bottom() <= row.bottom() + 1.0, "{slug}: {why:?} in {row:?}");
    }

    // The readout says them in the order of the page: the agents that are here first, each group in the order of the cards, and one `Not installed` for each that is not here.
    let told = said(cx, &view);
    let rows = rows_said(cx, &view);
    assert_eq!(rows.len(), crate::testkit::vendors::all().len(), "{rows:?}");
    let mut from = 0;
    for row in &rows {
        let at = told[from..].find(row.as_str()).unwrap_or_else(|| panic!("{row:?} is not said in the page's order: {told}"));
        from += at + row.len();
    }
    let split = rows.iter().position(|row| row.ends_with(tools_page::Stands::NotHere.word())).unwrap_or(rows.len());
    assert!(rows[..split].iter().all(|row| !row.ends_with(tools_page::Stands::NotHere.word())) && rows[split..].iter().all(|row| row.ends_with(tools_page::Stands::NotHere.word())), "{rows:?}");
    assert_eq!(split, 4, "the four that are here come first: {rows:?}");
    for card in [VendorId::Grok, VendorId::Dsh] {
        let title = card.spec().display_name;
        assert!(told.contains(&format!("  tools apart: {title}: ")), "the readout has the line of why for {title}: {told}");
    }
    assert!(!told.contains("tools apart: Devin") && !told.contains("tools apart: Hermes"), "an agent that is not here says it is not installed and nothing else: {told}");
    assert!(!told.contains("tools apart: Droid") && !told.contains("tools apart: Claude"), "an agent that is given tools has no line of why: {told}");
    // The one word that says an agent is not installed is the same for a card that is given tools (Devin, Antigravity) and for one that is not (Hermes Agent).
    for title in ["Devin", "Antigravity", "Gemini CLI", "Hermes Agent"] {
        let row = rows.iter().find(|row| row.starts_with(title)).unwrap_or_else(|| panic!("{title} has no row: {rows:?}"));
        assert_eq!(row, &format!("{title} {}", tools_page::Stands::NotHere.word()), "{rows:?}");
    }
}

#[gpui_kit::test]
fn an_agent_that_takes_tools_says_what_they_come_to_for_it_when_its_row_is_open_and_one_that_takes_none_says_nothing(cx: &mut TestAppContext) {
    use mcp_setup::Agent;
    let (_guard, handle, view) = settings_window(cx, Page::Tools, &Config::default());
    // Codex and pi have the chosen level, Devin is not here, Grok is here and takes none.
    mac_with(cx, handle, &view, |vendor| vendor != VendorId::Devin, |vendor| Agent::try_from(vendor).is_ok_and(|agent| agent == Agent::Codex || agent == Agent::Pi));
    drawn(cx, handle);
    // The figures only: what the words around them say is not held here.
    let served = crate::mcp::cost::served_by(&config::ToolsSet::Panes.options());
    let tools = crate::diff::thousands(served.tools);
    let tokens = crate::diff::thousands((served.tokens() + 50) / 100 * 100);
    let count = |told: &str| told.lines().find_map(|line| line.trim_start().strip_prefix("tools count: ").map(str::to_string));

    assert_eq!(count(&said(cx, &view)), None, "a row that is shut says nothing of its count");
    press_on(cx, handle, &view, "tools-row-codex");
    let codex = count(&said(cx, &view)).unwrap_or_else(|| panic!("Codex has the tools and says no count: {}", said(cx, &view)));
    assert!(codex.contains(&tools) && codex.contains(&tokens), "{codex}");
    // pi finds its tools when it needs them, so what it says is the count and not what it would carry on every turn.
    press_on(cx, handle, &view, "tools-row-pi");
    let pi = count(&said(cx, &view)).unwrap_or_else(|| panic!("pi has the tools and says no count: {}", said(cx, &view)));
    assert!(pi.contains(&tools) && !pi.contains(&tokens), "{pi}");
    // An agent that is not here, and so takes none, has no count.
    press_on(cx, handle, &view, "tools-row-devin");
    assert_eq!(count(&said(cx, &view)), None, "Devin is not here: {}", said(cx, &view));
    // The count is the one of the line under the levels, which says it for the level that is chosen.
    let told = said(cx, &view);
    let cost = told.lines().find(|line| line.trim_start().starts_with("tools cost:")).unwrap_or_else(|| panic!("the page says no count under its levels: {told}"));
    assert!(cost.contains(&tools) && cost.contains(&tokens), "{cost}");
    // An agent that is here and takes none has no panel to open, so no count anywhere.
    let boxes = drawn(cx, handle);
    let grok = slug_of(VendorId::Grok);
    assert!(boxes.has(&format!("tools-why-{grok}")) && !boxes.has(&format!("tools-more-{grok}")));
}

#[gpui_kit::test]
fn the_card_that_only_the_test_build_has_is_a_row_like_the_others_and_is_given_tools(cx: &mut TestAppContext) {
    crate::testkit::vendors::with_tenth(|| {
        let (_guard, handle, view) = settings_window(cx, Page::Tools, &Config::default());
        mac_with(cx, handle, &view, |_| true, |_| false);
        let boxes = drawn(cx, handle);
        let slug = slug_of(VendorId::Tenth);
        // Its card says how a server is put in, so it is given tools: it has a step, and no line of why.
        assert!(boxes.has(&format!("tools-row-{slug}")) && boxes.has(&format!("tools-give-{slug}")), "{:?}", boxes.0.keys().filter(|name| name.starts_with("tools-")).collect::<Vec<_>>());
        assert!(!boxes.has(&format!("tools-why-{slug}")));
        // And the cards that are not given tools are rows with their line of why beside it.
        let grok = slug_of(VendorId::Grok);
        assert!(boxes.has(&format!("tools-why-{grok}")) && boxes.has(&format!("tools-row-{grok}")));
    });
}

#[gpui_kit::test]
fn gemini_cli_says_in_one_line_under_its_row_that_it_uses_the_tools_only_in_a_folder_it_trusts_and_no_other_agent_says_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Tools, &Config::default());
    // Gemini CLI, Codex and Claude Code are on this Mac with nothing of Cursio on their own lists.
    mac_with(cx, handle, &view, |vendor| matches!(vendor, VendorId::Claude | VendorId::Codex | VendorId::Gemini), |_| false);
    let shut = drawn(cx, handle);
    assert!(!shut.has("tools-note-gemini-cli") && !said(cx, &view).contains("tools note"), "a row that is shut draws and says nothing of what is behind it: {}", said(cx, &view));

    // Open, the panel has the line, and it is the program's own rule (a folder that it is told to trust) and not a fault of the entry.
    let open = press_on(cx, handle, &view, "tools-row-gemini-cli");
    assert!(open.has("tools-note-gemini-cli"), "Gemini CLI's panel has no line of it: {:?}", open.0.keys().filter(|name| name.starts_with("tools-")).collect::<Vec<_>>());
    let told = said(cx, &view);
    let line = told.lines().find(|line| line.trim_start().starts_with("tools note:")).unwrap_or_else(|| panic!("the readout has no line of it: {told}"));
    assert!(line.contains("Gemini CLI"), "the line is Gemini CLI's own: {line}");
    assert!(!line.contains("trusted_folders") && !line.contains("settings.json"), "no file and no key of the program is for a person: {line}");

    // The panel of another agent has no such line, and pi's line is not Gemini CLI's.
    let other = press_on(cx, handle, &view, "tools-row-codex");
    assert!(!other.has("tools-note-gemini-cli") && !other.has("tools-note-codex"), "{:?}", other.0.keys().filter(|name| name.starts_with("tools-")).collect::<Vec<_>>());
    assert!(!said(cx, &view).contains("tools note"), "{}", said(cx, &view));

    // Where Gemini CLI is not installed there is nothing to trust a folder with, and the row says only that it is not installed.
    mac_with(cx, handle, &view, |vendor| vendor == VendorId::Claude, |_| false);
    drawn(cx, handle);
    let away = press_on(cx, handle, &view, "tools-row-gemini-cli");
    assert!(!away.has("tools-note-gemini-cli"), "{:?}", away.0.keys().filter(|name| name.starts_with("tools-")).collect::<Vec<_>>());
    assert!(!said(cx, &view).contains("tools note"), "{}", said(cx, &view));
}
