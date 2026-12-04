//! The card of an agent whose version is known not to work says so in its headline (`fix292_pi_card_honest`, his A677: pi 0.73.1 stood `Ready` under
//! a green dot while the line under it said that it may be too old to start): the word in the head of its page is `Needs an update` in the warn ink, with the amber ring that
//! `Needs one step` has, and the one button is `Update`, which TYPES the line of the card into a new tab and never runs it. The version is the
//! one a stand-in program says, read as the window reads a real pi (`catalogue::known_bad_in`), and the page is told what that came to, as the other
//! tests of this page tell theirs: nothing real is started, and a tab that is asked for is only heard.

#[cfg(unix)]
use super::agents_update::the_page;
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::{scratch::Scratch, stage};
#[cfg(unix)]
use crate::vendors::VendorId;
#[cfg(unix)]
use crate::welcome::stand::Stand;
#[cfg(unix)]
use catalogue_page::rows;
#[cfg(unix)]
use std::path::Path;

/// What pi's row says to type: the old package out and the new one in, on ONE line, with no Return, so that the Return is the person's.
#[cfg(unix)]
const FIX: &str = "npm uninstall -g @mariozechner/pi-coding-agent && npm install -g @earendil-works/pi-coding-agent";

/// Gives `catalogue::known_bad_in` the folder of the test's own while it lives and takes it away again, also when the test fails.
#[cfg(unix)]
struct Searching;

#[cfg(unix)]
impl Searching {
    fn in_folder(dir: &Path) -> Searching {
        crate::testkit::catalogue::search_in_tests(Some(vec![dir.to_path_buf()]));
        Searching
    }
}

#[cfg(unix)]
impl Drop for Searching {
    fn drop(&mut self) {
        crate::testkit::catalogue::search_in_tests(None);
    }
}

/// A `pi` in `dir` that says `version` for `--version` and nothing else: the program that the look at the agent starts.
#[cfg(unix)]
fn pi_that_says(dir: &Path, version: &str) {
    stage::executable(&dir.join("pi"), format!("#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo '{version}'; exit 0; fi\nexit 1\n"));
}

/// The page told what the look at the stand-in pi found: the card's words for the version, or nothing where no row covers it.
#[cfg(unix)]
fn told_by_the_look(cx: &mut TestAppContext, view: &Entity<SettingsView>) {
    let found = crate::testkit::catalogue::known_bad_in(VendorId::Pi.spec()).map(|words| ("pi".to_string(), words));
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.catalogue_told_bad(found.into_iter().collect());
            cx.notify();
        })
    });
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_pi_whose_version_does_not_work_says_needs_an_update_and_its_update_types_the_cards_line_and_a_pi_that_works_stands_as_it_did(cx: &mut TestAppContext) {
    let scratch = Scratch::new("outdated-card");
    let dir = scratch.create().to_path_buf();
    let _searching = Searching::in_folder(&dir);
    let (_guard, handle, view) = the_page(cx, "agents-outdated", &["pi", "Codex"], Vec::new());
    let tabs: Rc<RefCell<Vec<(String, bool)>>> = Rc::default();
    let heard = tabs.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| match event {
            SettingsEvent::StartChat(line) => heard.borrow_mut().push((line.clone(), true)),
            SettingsEvent::TypeInNewTab(line) => heard.borrow_mut().push((line.clone(), false)),
            SettingsEvent::UpdateAgent(key) => heard.borrow_mut().push((format!("update {key}"), false)),
            _ => {}
        })
    });

    // The page is the one of pi: the page of an agent is the first of the list until a press on another.
    super::agent_page::pick(cx, handle, "pi");
    // A pi at 1.3.0 starts at once: nothing is known against it, so its row stands as it always did and says nothing of an update. It stands `Ready` (the
    // first draft asked for it; r221 mended it to `Needs one step` because a test's own home never had pi's extension written, so Set up was always left for
    // pi there). MENDED to the new fact (fix365): `Places::under` writes the extension of pi as the real folder gets it, so Set up is done for pi here too.
    pi_that_says(&dir, "1.3.0");
    told_by_the_look(cx, &view);
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("  stand pi: Ready [no button]\n"), "{seen}");
    assert!(!seen.contains("Needs an update"), "{seen}");
    assert!(!boxes.has("agent-page-bad") && !boxes.has("agent-page-action-update"), "{:?}", boxes.0.keys().collect::<Vec<_>>());

    // The old pi of the old npm name, 0.73.1, is inside the window of its card: the headline no longer promises what the line under it denies.
    pi_that_says(&dir, "0.73.1");
    told_by_the_look(cx, &view);
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("  stand pi: Needs an update [Update]\n"), "{seen}");
    assert!(seen.contains(&format!("  bad pi: {}\n", VendorId::Pi.spec().known_bad[0].words)), "the words under the headline stay: {seen}");
    assert!(boxes.has("agent-page-bad") && boxes.has("agent-page-action-update"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // Every other card is as it was: the page of Codex has no word of an update and no button.
    assert!(seen.contains("  stand codex: Ready [no button]\n"), "{seen}");
    // The word is the warn ink that a state's word takes, the same as `Needs one step`.
    let theme = cx.update(|cx| view.read(cx).theme);
    assert_eq!(rows::tone_of(Stand::Update, false, &theme), theme.warn);
    assert_eq!(rows::tone_of(Stand::Update, false, &theme), rows::tone_of(Stand::OneStep, false, &theme));

    // The button types the line of the card into a new tab, and the Return is left to the person.
    super::agents_calm::press_into(cx, handle, &view, "agent-page-action-update");
    assert_eq!(*tabs.borrow(), [(FIX.to_string(), false)]);
    assert!(!FIX.contains(['\n', '\r']), "one line, with no Return in it");
    let boxes = super::agent_page::pick(cx, handle, "codex");
    assert!(!boxes.has("agent-page-bad") && !boxes.has("agent-page-action-update"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}
