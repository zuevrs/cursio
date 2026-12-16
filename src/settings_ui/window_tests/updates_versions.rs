//! The Updates page says under each name what the thing is on: the version that runs where it is up to date, both versions where a newer one is out, and the room that the line needs in a wide window,
//! so that a reason in any language is read whole. The versions were a tip on the name (read only by a person who rested on it) and a line was cut at the room that its controls left it. Where a
//! row has no version to say (a look not made, a reason) it says what it said. What each test reads is whether a line is drawn, what it says and where it ends; no size is pinned.

use super::row_kit::Probing;
use super::*;
use crate::i18n::Lang;
use crate::settings_ui::about_page::version_word;
use crate::settings_ui::updates_page::{LINE_CURSIO, Press, Says, versions_said};
use crate::update_check::Record;
use crate::update_check::agents::AgentLook;
use crate::update_check::download::Standing;
use crate::update_check::follow::{self, Said, Status};
use crate::vendors::VendorId;

const LATEST: &str = "https://github.com/cursio-dev/cursio/releases/latest";
const NEWEST: &str = "0.1.0-alpha.99";
const REFUSED: &str = "The download did not finish: the connection was refused (direct)";

/// One row of the page as it is planned.
struct Line {
    title: &'static str,
    /// Whether the line under the name is drawn, and not left as a tip on it.
    drawn: bool,
    said: String,
    /// The room that the line asks for before the word and the buttons stand beside it.
    room: Option<f32>,
}

fn look(key: &str, installed: &str, newest: &str) -> AgentLook {
    AgentLook { key: key.into(), installed: installed.into(), newest: newest.into() }
}

/// The page is told what the look found: Claude Code is behind, Codex is on the newest.
fn found(cx: &mut TestAppContext, view: &Entity<SettingsView>) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.answered = 1;
            view.agent_versions(&Record { agents: vec![look("claude", "2.1.2", "2.1.9"), look("codex", "0.30.0", "0.30.0")], ..Record::default() }, cx);
        })
    });
}

fn newer(cx: &mut TestAppContext, view: &Entity<SettingsView>) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.newer = Some((NEWEST.to_string(), LATEST.to_string()));
            cx.notify();
        })
    });
}

/// The rows of the page, as the page plans them (the folds are looked into).
fn lines(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<Line> {
    fn flat(items: &[Item], into: &mut Vec<Line>) {
        for item in items {
            match item {
                Item::Row(row) => into.push(Line {
                    title: row.title,
                    drawn: !row.tipped,
                    said: row.detail.as_ref().map(|(text, _)| text.to_string()).unwrap_or_default(),
                    room: row.words_least,
                }),
                Item::Advanced(more) => flat(&more.items, into),
                _ => {}
            }
        }
    }
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Updates, window, cx);
            let mut out = Vec::new();
            flat(&items, &mut out);
            out
        })
    })
    .expect("the window is open")
}

fn installed(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| version_word(&view.read(cx).about.installed).to_string())
}

#[gpui_kit::test]
fn a_thing_at_rest_says_what_it_runs_under_its_name_and_a_newer_one_says_both_versions(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    found(cx, &view);
    let planned = lines(cx, handle, &view);
    let row = |title: &str| planned.iter().find(|line| line.title == title).unwrap_or_else(|| panic!("{title} is not a row of the page: {:?}", planned.iter().map(|line| line.title).collect::<Vec<_>>()));
    let runs = installed(cx, &view);
    // On the newest: the version that runs, drawn.
    for (title, version) in [("Cursio", runs.as_str()), ("Codex", "0.30.0")] {
        assert!(row(title).drawn, "{title} says what it runs, and not only to a person who rests on its name");
        assert_eq!(row(title).said, version, "{title}");
    }
    // A newer one is out for the agent: both versions, the one that runs first.
    assert!(row("Claude Code").drawn && row("Claude Code").said.starts_with(&versions_said("2.1.2", "2.1.9")), "{}", row("Claude Code").said);
    // A newer Cursio: both versions as well.
    newer(cx, &view);
    let planned = lines(cx, handle, &view);
    let cursio = planned.iter().find(|line| line.title == "Cursio").expect("the row of Cursio");
    assert!(cursio.drawn && cursio.said.starts_with(&versions_said(&runs, NEWEST)), "{}", cursio.said);
}

#[gpui_kit::test]
fn what_an_update_does_to_open_sessions_is_a_tip_on_the_word_and_no_part_of_the_line(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Updates, &Config::default());
    found(cx, &view);
    let (hint, note, press) = cx.update(|cx| {
        let view = view.read(cx);
        let newer = view.about.agents.iter().find(|one| one.vendor == VendorId::Claude);
        let row = view.agent_row(VendorId::Claude, newer);
        (row.hint, row.note, row.press)
    });
    assert_eq!(press, Some(Press::Update), "the card has a line that runs in place");
    // The line is the two versions, which stand beside the word and the button in any language; what the update leaves alone is said to a person who rests on the word.
    assert_eq!(hint, versions_said("2.1.2", "2.1.9"));
    let note = note.expect("an update that runs under open sessions says what it leaves");
    assert!(!hint.contains(note) && !note.is_empty(), "{hint:?} and {note:?}");
}

#[gpui_kit::test]
fn an_update_that_goes_or_waits_keeps_the_two_versions_under_the_name_where_the_window_says_only_the_word_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    found(cx, &view);
    let versions = versions_said("2.1.2", "2.1.9");
    let offered = Vec::new();
    let goes = vec![Said { key: "claude", words: follow::UPDATING.to_string(), status: Status::Going }];
    let waits = vec![Said { key: "claude", words: follow::WAITS.to_string(), status: Status::Waits }];
    for (state, said) in [("offered", offered), ("goes", goes), ("waits", waits)] {
        cx.update(|cx| view.update(cx, |view, cx| view.agent_updates(said, cx)));
        let planned = lines(cx, handle, &view);
        let row = planned.iter().find(|line| line.title == "Claude Code").expect("the row of Claude Code");
        assert!(row.drawn && row.said.starts_with(&versions), "{state}: the line says {:?}", row.said);
    }
}

#[gpui_kit::test]
fn where_nothing_was_looked_up_the_page_says_so_and_no_version_is_made_up_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    // No look was made: the row of Cursio says that, as it did, and draws no list of agents.
    let planned = lines(cx, handle, &view);
    let cursio = planned.iter().find(|line| line.title == "Cursio").expect("the row of Cursio");
    let (says, said) = cx.update(|cx| view.read(cx).cursio_state());
    assert_eq!(says, Says::NotChecked);
    assert!(cursio.drawn && cursio.said == said && !said.is_empty(), "{}", cursio.said);
    assert!(!planned.iter().any(|line| line.title == "Claude Code" || line.title == "Codex"), "no agent is listed before a look found one");
    // A file that is whole says between which versions it stands, before what was checked.
    newer(cx, &view);
    cx.update(|cx| view.update(cx, |view, cx| view.update_standing(Standing::Whole(std::path::PathBuf::from("/stand-in/updates/Cursio.dmg")), cx)));
    let runs = installed(cx, &view);
    let planned = lines(cx, handle, &view);
    let cursio = planned.iter().find(|line| line.title == "Cursio").expect("the row of Cursio");
    assert!(cursio.drawn && cursio.said.starts_with(&versions_said(&runs, NEWEST)) && cursio.said.contains('\u{b7}'), "{}", cursio.said);
}

/// How wide the window sets `text` on one line under a name, in design points.
fn measured(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str) -> f32 {
    cx.update_window(handle, |_, window, _| SettingsView::line_width(window, text)).expect("the window is open")
}

#[gpui_kit::test]
fn a_line_asks_for_its_own_width_where_the_window_is_wide_and_leaves_it_to_the_page_where_rows_wrap(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    found(cx, &view);
    newer(cx, &view);
    cx.update(|cx| view.update(cx, |view, cx| view.update_standing(Standing::Failed(REFUSED.to_string()), cx)));
    super::welcome_settings::narrow(cx, handle, 1280.0, 900.0);
    let said = cx.update(|cx| view.read(cx).cursio_state().1);
    let planned = lines(cx, handle, &view);
    let room = planned.iter().find(|line| line.title == "Cursio").and_then(|line| line.room).expect("a wide window gives a drawn line the room that it needs");
    let width = measured(cx, handle, &crate::settings_ui::calm::cut_hint(&said));
    let most = cx.update(|cx| view.read(cx).row_room());
    assert!(room + 0.5 >= width.min(most), "the room is the line's own width, or the whole row where it is longer: {room} against {width} in {most}");
    // Where the rows wrap (a narrow window) a line may take a second line and the page's own rule gives it its room.
    super::welcome_settings::narrow(cx, handle, 660.0, 900.0);
    let planned = lines(cx, handle, &view);
    assert!(planned.iter().all(|line| line.room.is_none()), "{:?}", planned.iter().map(|line| (line.title, line.room)).collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_reason_is_read_whole_at_the_regular_widths_in_english_and_in_russian(cx: &mut TestAppContext) {
    for language in [None, Some(Lang::Ru)] {
        for width in [1000.0, 1280.0] {
            let _speaking = language.map(crate::testkit::i18n::forced::speak);
            let _probing = Probing::on();
            let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
            newer(cx, &view);
            cx.update(|cx| view.update(cx, |view, cx| view.update_standing(Standing::Failed(REFUSED.to_string()), cx)));
            let boxes = super::welcome_settings::narrow(cx, handle, width, 900.0);
            let said = crate::settings_ui::calm::cut_hint(&cx.update(|cx| view.read(cx).cursio_state().1));
            let (line, control) = (boxes.at(LINE_CURSIO), boxes.at("settings-control-cursio"));
            let whole = measured(cx, handle, &said);
            assert!(line.w + 1.0 >= whole, "{language:?} at {width}: the reason {said:?} is {whole} wide and its box {}", line.w);
            assert!(control.x >= line.right() - 0.5 || control.y >= line.bottom() - 0.5, "{language:?} at {width}: the word and the buttons stand over the reason");
        }
    }
}
