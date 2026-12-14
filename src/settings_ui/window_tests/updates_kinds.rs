//! What the Updates page makes of the update of an agent that the window follows is read from how the update stands (`follow::Status`), never from its words: the same word of the row, the same press and the
//! same counts whether the words were made in the language that the window speaks now or in the other one (a language is chosen on a page of the Settings while an update goes on, and the words were made
//! before). A page that compared the words with its own took a line that went on for one that was over, and one that waited for its turn for one that took. What each test reads is how the rows stand, their
//! press and the numbers of the page; no word is pinned. The windows are GPUI's test platform: nothing is read from the data folder and nothing is run.

use super::*;
use crate::i18n::Lang;
use crate::settings_ui::updates_page::{Press, Says};
use crate::update_check::Record;
use crate::update_check::agents::AgentLook;
use crate::update_check::follow::{self, Ending, Said, Stage, Status};
use crate::vendors::VendorId;

/// Where the words were made and where the page reads them: both in one language, and each way round.
const LANGUAGES: [(Lang, Lang); 4] = [(Lang::En, Lang::En), (Lang::Ru, Lang::Ru), (Lang::En, Lang::Ru), (Lang::Ru, Lang::En)];

/// Every way that the update of an agent can stand.
const ALL: [Status; 5] = [Status::Going, Status::Waits, Status::Took, Status::NeedsYou, Status::Failed];

/// The check found Claude Code behind, so that its row has the press of its own line.
fn behind() -> Record {
    Record { agents: vec![AgentLook { key: "claude".into(), installed: "2.1.2".into(), newest: "2.1.9".into() }], ..Record::default() }
}

/// What the window tells the page of the agent `key` when its update stands as `status`, in the words of `made`, which the window speaks while it makes them.
fn said_in(made: Lang, key: &'static str, status: Status) -> Said {
    let _speaking = crate::testkit::i18n::forced::speak(made);
    let stage = match status {
        Status::Going => Stage::Running,
        Status::Took => Stage::Over(Ending::Took { now: "2.1.9".into() }),
        Status::NeedsYou => Stage::Over(Ending::DidNotTake { still: "2.1.2".into() }),
        Status::Failed => Stage::Over(Ending::NotRun),
        Status::Waits => return Said { key, words: tr!(follow::WAITS).to_string(), status },
    };
    let said = Said::of(key, &stage).expect("a stage that says something");
    assert_eq!(said.status, status, "the stage stands as it was made to");
    said
}

fn told(cx: &mut TestAppContext, view: &Entity<SettingsView>, said: Vec<Said>) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.agent_updates(said, cx);
            view.agent_versions(&behind(), cx);
        })
    });
}

/// How the row of Claude Code stands and what the page counts for `Update all`.
fn page_says(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Says, Option<Press>, usize) {
    cx.update(|cx| {
        let view = view.read(cx);
        let newer = view.about.agents.iter().find(|one| one.vendor == VendorId::Claude);
        let row = view.agent_row(VendorId::Claude, newer);
        (row.says, row.press, view.updates_runnable())
    })
}

#[gpui_kit::test]
fn the_row_of_an_update_stands_as_the_update_does_whichever_language_its_words_were_made_in_and_read_in(cx: &mut TestAppContext) {
    let expected = [
        (Status::Going, (Says::Updating, None, 0)),
        (Status::Waits, (Says::Waiting, None, 0)),
        (Status::Took, (Says::UpToDate, None, 0)),
        (Status::NeedsYou, (Says::NeedsYou, Some(Press::Terminal), 0)),
        (Status::Failed, (Says::Failed, Some(Press::Update), 1)),
    ];
    assert_eq!(expected.map(|(status, _)| status), ALL, "the table has every way that an update stands");
    for (made, read) in LANGUAGES {
        let _speaking = crate::testkit::i18n::forced::speak(read);
        let (_guard, _handle, view) = settings_window(cx, Page::Updates, &Config::default());
        for (status, wanted) in expected {
            told(cx, &view, vec![said_in(made, "claude", status)]);
            assert_eq!(page_says(cx, &view), wanted, "{status:?}: its words made in {made:?} and read in {read:?}");
        }
    }
}

#[gpui_kit::test]
fn a_run_of_update_all_is_known_by_how_its_rows_stand_in_whichever_language_their_words_were_made_in(cx: &mut TestAppContext) {
    let runs: [(&[(&'static str, Status)], bool); 6] = [
        (&[("claude", Status::Going), ("codex", Status::Waits)], true),
        (&[("claude", Status::Waits), ("codex", Status::Waits)], true),
        (&[("claude", Status::Going), ("codex", Status::Going)], true),
        (&[("claude", Status::Going)], false),
        (&[("claude", Status::Took), ("codex", Status::Failed)], false),
        (&[("claude", Status::NeedsYou), ("codex", Status::Took)], false),
    ];
    for (made, read) in LANGUAGES {
        let _speaking = crate::testkit::i18n::forced::speak(read);
        let (_guard, _handle, view) = settings_window(cx, Page::Updates, &Config::default());
        for (rows, goes) in runs {
            told(cx, &view, rows.iter().map(|(key, status)| said_in(made, *key, *status)).collect());
            assert_eq!(cx.update(|cx| view.read(cx).updates_all_goes()), goes, "{rows:?}: their words made in {made:?} and read in {read:?}");
        }
    }
}
