//! The line of the Agents page that says an agent's adapter is not the one this Cursio uses (`The adapter is 2.3.0, this Cursio uses 2.6.0`) says what to do
//! about it (the owner's A741: the row had only `Details`, and no word of what to do): the one button `Update adapter` TYPES the line that puts the pinned
//! version in place into a new tab, and the person sends it (Return is theirs, as it is for the card's own update line); the Details say in one sentence why
//! the versions differ. A fact that no line mends (an adapter that did not start) has no button.

use super::agents_health::{fine, told};
use super::agents_update::{tabs_asked, the_page};
use super::*;
use crate::adapters::OnDisk;
use crate::agents_health::{AdapterFound, Found, adapter_of};
use crate::vendors::VendorId;

/// What the look found of an adapter that is on this computer at this version.
fn at(version: &str) -> Option<AdapterFound> {
    Some(AdapterFound { disk: OnDisk::Installed { version: Some(version.into()), trial: false }, cached: None })
}

#[gpui_kit::test]
fn an_adapter_that_is_not_the_one_this_cursio_uses_has_a_button_that_types_the_line_that_puts_it_in_and_the_details_say_why_they_differ(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "agents-health-fix-adapter", &["Codex"], Vec::new());
    let (tabs, _listening) = tabs_asked(cx, &view);
    let pin = adapter_of(VendorId::Codex.spec()).and_then(|adapter| adapter.pin).expect("the card of Codex pins its adapter");
    told(cx, &view, vec![(VendorId::Codex, Found { adapter: at("2.3.0"), ..fine("/codex") })]);
    let (boxes, seen) = (drawn(cx, handle), said(cx, &view));
    assert!(seen.contains(&format!("  health codex: adapter -- The adapter is 2.3.0, this Cursio uses {pin} [Update adapter] (details shut)\n")), "{seen}");
    assert!(boxes.has("agents-health-codex") && boxes.has("agents-health-fix-codex") && boxes.has("agents-health-details-codex"), "{:?}", boxes.0.keys().collect::<Vec<_>>());

    // The button types the line of Cursio's own program that puts the pinned version in place beside the old one (the next start takes it), and runs nothing.
    click(cx, handle, "agents-health-fix-codex");
    assert_eq!(*tabs.borrow(), [("\"$CURSIO_BIN\" adapters update codex".to_string(), false)], "typed into a new tab, never run: Return is the person's");

    // Details say why the two versions differ, in one sentence under the line's own words.
    click(cx, handle, "agents-health-details-codex");
    let (boxes, seen) = (drawn(cx, handle), said(cx, &view));
    assert!(boxes.has("agents-health-line-codex-adapter"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let why = format!("    health codex adapter: attention -- The adapter is 2.3.0, this Cursio uses {pin}: another release of Cursio put it here, and each release uses the adapter it was tried with\n");
    assert!(seen.contains(&why), "{seen}");
}

#[gpui_kit::test]
fn an_adapter_that_did_not_start_has_no_button_for_no_line_mends_it_and_one_that_is_the_pinned_one_has_no_line(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "agents-health-fix-adapter-none", &["Codex"], Vec::new());
    let pin = adapter_of(VendorId::Codex.spec()).and_then(|adapter| adapter.pin).expect("the card of Codex pins its adapter");
    let found = |adapter: AdapterFound| vec![(VendorId::Codex, Found { adapter: Some(adapter), ..fine("/codex") })];
    told(cx, &view, found(AdapterFound { disk: OnDisk::DidNotStart, cached: None }));
    let (boxes, seen) = (drawn(cx, handle), said(cx, &view));
    assert!(seen.contains("  health codex: adapter -- The adapter that was installed did not start [no button] (details shut)\n"), "{seen}");
    assert!(boxes.has("agents-health-codex") && !boxes.has("agents-health-fix-codex"), "{:?}", boxes.0.keys().collect::<Vec<_>>());

    told(cx, &view, found(at(&pin).unwrap()));
    let (boxes, seen) = (drawn(cx, handle), said(cx, &view));
    assert!(seen.contains("  health codex: nothing to say\n"), "{seen}");
    assert!(!boxes.has("agents-health-codex") && !boxes.has("agents-health-fix-codex"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}
