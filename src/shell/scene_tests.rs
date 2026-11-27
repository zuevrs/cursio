//! The card that chooses what stands behind the Threads, as the shell holds it (A1145): the palette's `Scene...` and the row of Settings ask for it; the settings STEP ASIDE (not drawn, not
//! closed) while it is over the window and are the very sheet that was open when it is put away; what the pointer is on is worn by every Thread and nothing is written; Escape, the key
//! that closes a pane and the close button put the old one back. The shell is GPUI's test platform over a session that is closed.

use super::*;
use crate::chat_ui::backdrops;
use crate::chat_ui::scene_card::{SceneCard, SceneCardEvent};
use crate::config::{Config, State, ThreadBackground};
use crate::session::Session;
use crate::settings_ui::SettingsEvent;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The window's shell.
fn opened(cx: &mut TestAppContext) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    backdrops::set_preview(None);
    let look = crate::theme::schemes::find("nord").expect("Nord is built in");
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            cx.new(|cx| Shell::new(look, Config::default(), session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

fn ask(cx: &mut TestAppContext, o: &Opened, what: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>)) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| what(shell, window, cx))).expect("the window is open");
}

fn card_of(cx: &mut TestAppContext, o: &Opened) -> Option<Entity<SceneCard>> {
    o.shell.read_with(cx, |shell, _| shell.scene_card_view())
}

/// What the card says it is on, by the key of the entry (`describe`).
fn pointed(cx: &mut TestAppContext, card: &Entity<SceneCard>) -> String {
    card.read_with(cx, |card, _| card.describe()).split("pointed ").nth(1).and_then(|rest| rest.split(',').next()).unwrap_or_default().to_string()
}

fn aurora() -> ThreadBackground {
    ThreadBackground::from_word("aurora").expect("Aurora is one of the five")
}

#[gpui_kit::test]
fn the_palettes_scene_opens_the_card_and_the_card_is_put_away_by_escape_with_nothing_changed(cx: &mut TestAppContext) {
    let o = opened(cx);
    assert!(card_of(cx, &o).is_none(), "no card before it is asked for");
    cx.update(|cx| {
        let local = o.shell.read(cx).local();
        local.update(cx, |_, cx| cx.emit(WorkspaceEvent::Scene));
    });
    let card = card_of(cx, &o).expect("the palette's Scene... opens the card");
    assert_eq!(pointed(cx, &card), "glyphs", "the card opens on the background that stands: the field of letters is what a file that says nothing gets");
    cx.update(|cx| card.update(cx, |_, cx| cx.emit(SceneCardEvent::Close)));
    assert!(card_of(cx, &o).is_none(), "Escape, or the close button, puts the card away");
    assert_eq!(backdrops::preview(), None, "nothing is tried any more");
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.config.thread_background.clone()), ThreadBackground::Glyphs, "and nothing was written");
}

#[gpui_kit::test]
fn the_settings_step_aside_for_the_card_and_are_the_very_sheet_that_was_open_when_it_is_put_away(cx: &mut TestAppContext) {
    let o = opened(cx);
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    let sheet = o.shell.read_with(cx, |shell, _| shell.settings_view()).expect("the settings are open");
    let sheet_id = sheet.entity_id();
    cx.update(|cx| sheet.update(cx, |_, cx| cx.emit(SettingsEvent::ChooseScene)));
    let card = card_of(cx, &o).expect("the row's Choose... opens the card");
    assert!(o.shell.read_with(cx, |shell, _| shell.settings_stepped_aside()), "the settings are still there, and not drawn");
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.settings_view().map(|view| view.entity_id())), Some(sheet_id), "it is the same sheet, not another one made again");
    cx.update(|cx| card.update(cx, |_, cx| cx.emit(SceneCardEvent::Close)));
    assert!(card_of(cx, &o).is_none());
    assert!(!o.shell.read_with(cx, |shell, _| shell.settings_stepped_aside()), "the settings are drawn again");
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.settings_view().map(|view| view.entity_id())), Some(sheet_id), "and are the very sheet that was open: its page, its scroll and its search are where they were");
}

#[gpui_kit::test]
fn what_the_pointer_is_on_is_worn_by_every_thread_and_nothing_is_written_and_putting_the_card_away_takes_it_off(cx: &mut TestAppContext) {
    let o = opened(cx);
    ask(cx, &o, |shell, window, cx| shell.open_scene_card(window, cx));
    let card = card_of(cx, &o).expect("the card is open");
    assert_eq!(backdrops::worn(), ThreadBackground::Glyphs, "before anything is tried the Threads wear the setting");
    cx.update(|cx| card.update(cx, |card, cx| card.point_at(2, cx)));
    assert_eq!(backdrops::preview(), Some(aurora()), "the third of the list is Aurora, and every Thread wears it from the next frame");
    assert_eq!(backdrops::worn(), aurora());
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.config.thread_background.clone()), ThreadBackground::Glyphs, "the setting is not touched by a try");
    cx.update(|cx| card.update(cx, |card, cx| card.point_at(4, cx)));
    assert_eq!(backdrops::worn(), ThreadBackground::from_word("dusk").expect("Dusk is one of the five"), "from one to the next, with none put back between");
    ask(cx, &o, |shell, window, cx| shell.close_scene_card(window, cx));
    assert_eq!(backdrops::preview(), None, "the card going away takes what it tried off");
    assert_eq!(backdrops::worn(), ThreadBackground::Glyphs, "the Threads wear the setting again");
}

#[gpui_kit::test]
fn the_key_that_closes_a_pane_puts_the_card_away_before_it_closes_anything_under_it(cx: &mut TestAppContext) {
    let o = opened(cx);
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    ask(cx, &o, |shell, window, cx| shell.open_scene_card(window, cx));
    for _ in 0..3 {
        cx.update_window(o.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    }
    cx.update_window(o.handle, |_, window, cx| window.dispatch_action(Box::new(ClosePane), cx)).expect("the window is open");
    assert!(card_of(cx, &o).is_none(), "the card is the first that the key puts away");
    assert!(o.shell.read_with(cx, |shell, _| shell.settings_view().is_some()), "the settings under it stay open");
}
