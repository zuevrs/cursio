//! The Agents page reads the computer again when its window comes to the front (the owner's A741: the Codex row went on saying that its adapter was older than this
//! Cursio uses after the window's own start, or a terminal, had moved it, until the page was left and opened again). What the page asks is files only
//! (`catalogue_ask_health`): it is asked when the page is opened, when a step of a row ends, and when the window is brought back.

use super::agent_list::home_of;
use super::agents_health_fix_buttons::the_row;
use super::*;
use crate::agents_health::adapter_of;
use crate::catalogue::State;
use crate::vendors::VendorId;
use std::path::Path;

/// The window comes back to the front: the system says it was not there and then was.
fn comes_back(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let mut away = gpui_kit::VisualTestContext::from_window(handle, cx);
    away.deactivate_window();
    cx.update_window(handle, |_, window, _| window.activate_window()).expect("the window is open");
    cx.run_until_parked();
}

/// An adapter of Codex of this version is on the computer and is the one that starts, as an install leaves it.
fn put_adapter(home: &Path, version: &str) {
    let codex = adapter_of(VendorId::Codex.spec()).expect("Codex goes through an adapter");
    let folder = format!("codex-{version}");
    let package = codex.package.split('/').fold(home.join("adapters").join(&folder).join("node_modules"), |path, part| path.join(part));
    std::fs::create_dir_all(package.join("dist")).unwrap();
    std::fs::write(package.join("package.json"), format!(r#"{{"name":"{}","version":"{version}","bin":{{"codex-acp":"dist/index.js"}}}}"#, codex.package)).unwrap();
    std::fs::write(package.join("dist/index.js"), "// stand-in\n").unwrap();
    std::fs::write(home.join("adapters/codex.current"), format!("{folder}\n")).unwrap();
}

#[gpui_kit::test]
fn the_agents_page_asks_the_computer_again_when_its_window_comes_back_to_the_front(cx: &mut TestAppContext) {
    let home = home_of("health-comes-back");
    let (_guard, handle, view, id) = the_row(cx, &home, "Codex", State::Ready);
    let pin = adapter_of(VendorId::Codex.spec()).and_then(|adapter| adapter.pin).expect("the card of Codex pins its adapter");
    let line = format!("  health {id}: adapter -- The adapter is 2.3.0, this Cursio uses {pin} [");
    assert!(said(cx, &view).contains(&format!("  health {id}: nothing to say\n")), "nothing is on the computer yet: {}", said(cx, &view));

    // While the window was away an adapter of another version was put on the computer (a terminal, another window): the page reads files when it is asked.
    put_adapter(&home, "2.3.0");
    assert!(said(cx, &view).contains(&format!("  health {id}: nothing to say\n")), "{}", said(cx, &view));

    comes_back(cx, handle);
    let (seen, boxes) = (said(cx, &view), drawn(cx, handle));
    assert!(seen.contains(&line), "the window came back, so the page read the computer again: {seen}");
    assert!(boxes.has(&format!("agents-health-{id}")), "{:?}", boxes.0.keys().collect::<Vec<_>>());

    // And again when what was wrong is mended while the window is away.
    put_adapter(&home, &pin);
    comes_back(cx, handle);
    let (seen, boxes) = (said(cx, &view), drawn(cx, handle));
    assert!(seen.contains(&format!("  health {id}: nothing to say\n")), "{seen}");
    assert!(!boxes.has(&format!("agents-health-{id}")), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}
