//! The Agents page in the first hour of a person with agents (`fix164`): the one dim line of a row whose version the card knows to be bad (`A3`:
//! `VendorSpec::known_bad`). What a row is told is set on the page by the test as the About tests set theirs: nothing is read from the machine and
//! nothing is run.

use super::agent_list::{entries_named, home_of, the_list};
use super::*;
use crate::catalogue::State;

/// The page with these agents in its list, each in the state given, and the ones that are not here listed too.
fn the_page(cx: &mut TestAppContext, name: &str, agents: &[(&str, State)]) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let home = home_of(name);
    let names: Vec<&str> = agents.iter().map(|(name, _)| *name).collect();
    let list = entries_named(&names).into_iter().zip(agents).map(|(entry, (_, state))| (entry, state.clone())).collect();
    let (guard, handle, view) = the_list(cx, &Config::default(), list, &home);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.catalogue.all = true;
            cx.notify();
        })
    })
    .unwrap();
    (guard, handle, view)
}

#[gpui_kit::test]
fn a_known_bad_version_has_one_dim_line_under_its_row_and_no_other_row_has_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "first-hour-bad", &[("pi", State::Ready), ("Codex", State::Ready)]);
    // Before the page has been told, no row says anything of a version.
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("catalogue-bad-pi") && !boxes.has("catalogue-bad-codex"));
    let words = crate::vendors::VendorId::Pi.spec().known_bad[0].words;
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.catalogue_told_bad(vec![("pi".to_string(), words)]);
            cx.notify();
        })
    });
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(boxes.has("catalogue-bad-pi") && !boxes.has("catalogue-bad-codex"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(seen.contains(&format!("  bad pi: {words}\n")) && !seen.contains("  bad codex:"), "{seen}");
    // The line is under the row's head, in the room that the name has, and it is inside the card.
    let (name, line) = (boxes.at("catalogue-name-pi"), boxes.at("catalogue-bad-pi"));
    assert!(line.y >= name.bottom() && line.x <= name.x + 0.5, "{name:?} {line:?}");
}
