//! The buttons and the line of help that the second pack of the settings form calms (`build170_settings_pages_calm`, item p2): a page has ONE filled
//! button, its own act (`Update` of the row of Cursio on the Updates page while a newer version is out (it was About's, then General's), and the file's `Show in Finder` once it is whole); the `Set up` button of the
//! page of an agent is one kind, and the state's word carries the colour; the help under `Profiles` stays in the column of the page. The kinds are
//! read from what `widgets::button` was asked for (`buttons_drawn`), the line from the box of the help (`agents-profiles-about`).
//! MENDED to the new fact (`agent_page_retire`): the rows of the old list, each with its own `Set up`, are gone; the button is the one of the hooks line on the page of each agent.

use super::agent_page::{pick, the_page};
use super::welcome_settings::narrow;
use super::*;
use crate::update_check::download::Standing;
use crate::widgets::{Kind, buttons_drawn, forget_buttons};
use std::path::PathBuf;

const LATEST: &str = "https://github.com/cursio-dev/cursio/releases/latest";
const NEWEST: &str = "0.1.0-alpha.99";

/// The ids of the buttons that were drawn Primary since the list was last forgotten.
fn primaries() -> Vec<String> {
    buttons_drawn().into_iter().filter(|(_, kind)| *kind == Kind::Primary).map(|(id, _)| id).collect()
}

/// A frame of the page, with the list of the buttons that it draws made afresh first.
fn drawn_afresh(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Drawn {
    forget_buttons();
    drawn(cx, handle)
}

#[gpui_kit::test]
fn updates_has_one_primary_button_only_while_a_newer_version_is_out_and_it_is_update_until_the_file_is_whole_and_then_the_files(cx: &mut TestAppContext) {
    // MENDED to the new fact: the row of Cursio, with its two buttons, is on the page Updates.
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    drawn_afresh(cx, handle);
    assert!(primaries().is_empty(), "no newer version: nothing on the page is the one thing to do, so no button is filled: {:?}", buttons_drawn());
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.newer = Some((NEWEST.to_string(), LATEST.to_string()));
            cx.notify();
        })
    });
    let boxes = drawn_afresh(cx, handle);
    assert!(boxes.has("about-update"), "the row of the newer version has its button");
    assert_eq!(primaries(), ["about-update"], "with a newer version out the page has exactly one Primary, `Update`: {:?}", buttons_drawn());
    // The file is whole: the page of the release is quieter, and the file's button is the one thing to do.
    cx.update(|cx| view.update(cx, |view, cx| view.update_standing(Standing::Whole(PathBuf::from("/stand-in/updates/Cursio-0.1.0-alpha.99-arm64.dmg")), cx)));
    let boxes = drawn_afresh(cx, handle);
    assert!(boxes.has("about-update") && boxes.has("about-update-show"));
    assert_eq!(primaries(), ["about-update-show"], "still one Primary, now `Show in Finder`: {:?}", buttons_drawn());
    assert_eq!(buttons_drawn().get("about-update"), Some(&Kind::Quiet), "`Update` is the quiet one beside it");
}

#[gpui_kit::test]
fn the_set_up_button_of_each_agents_page_is_one_kind_and_the_page_fills_no_button_at_rest(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _home) = the_page(cx, "set-up-kinds", &[]);
    let mut seen = Vec::new();
    for key in ["claude", "codex", "gemini", "opencode"] {
        pick(cx, handle, key);
        drawn_afresh(cx, handle);
        let kinds = buttons_drawn();
        if let Some(kind) = kinds.get("agent-page-hooks-set-up") {
            seen.push((key, *kind));
        }
        assert!(primaries().is_empty(), "{key}: the page of an agent fills no button at rest: {kinds:?}");
    }
    assert!(seen.len() >= 3, "the pages that need one step each have a `Set up`: {seen:?}");
    assert!(seen.iter().all(|(_, kind)| *kind == Kind::Secondary), "one look for every `Set up`: {seen:?}");
}

#[gpui_kit::test]
fn the_help_under_profiles_stays_in_the_column_of_the_page_in_at_most_two_lines(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _home) = the_page(cx, "profiles-line", &[]);
    // Mended to the new fact: the profiles stand on the page for every agent, which the first row of the list opens.
    super::agent_page::pick(cx, handle, "everyone");
    let boxes = narrow(cx, handle, 1000.0, 800.0);
    let (about, column) = (boxes.at("agents-profiles-about"), boxes.at("agent-page-column"));
    // MENDED to the new fact: the card stands in the column of the page, 360 wide, where the help had a list's width and was one line of 17 points; beside its button it is two lines of 17 at most.
    assert!(about.h <= 34.5, "the help is two lines of 17 points at most, and it is {about:?}");
    assert!(about.x >= column.x - 0.5 && about.right() <= column.right() + 0.5, "the help stays in the column of the page: {about:?} {column:?}");
}
