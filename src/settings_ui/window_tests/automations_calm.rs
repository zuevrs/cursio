//! The Automations page reads at a glance (the owner's point 10: "the Computers tab is overloaded with text, bad UX, and so is
//! Automations; look at how Cursor does it"). A rule is one row of one line, its last run is one word, and what else there is to say
//! sits behind a press on the row. These tests keep that promise: each names it. The Computers page is `computers_calm.rs`.

use super::*;
use crate::runs::{Run, Status};

/// A line of a list: the 44 points of a row (37 when the density is compact), and room for the rounding of a half point.
const LINE: f32 = 48.0;

fn ran(id: u64, schedule: &str, status: Status, note: Option<&str>) -> Run {
    Run {
        id,
        schedule: schedule.to_string(),
        started: 1,
        finished: Some(2),
        status,
        why: "manual".into(),
        seats: Vec::new(),
        note: note.map(str::to_string),
        read: false,
        finding: None,
        spent: None,
    }
}

fn with_history(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, history: Vec<Run>) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.set_schedule_history(history))).expect("the window is open");
}

/// The three rules of the owner's scene: one that ran, one that is running, one that failed.
fn three_rules() -> Config {
    Config::parse(concat!(
        "[[schedule]]\nname = \"morning-triage\"\nwhen = \"weekdays 09:00\"\ncommand = \"make\"\nproject = \"~/app\"\n",
        "[[schedule]]\nname = \"slow-sweep\"\nwhen = \"daily 03:00\"\ncommand = \"sleep 40\"\n",
        "[[schedule]]\nname = \"oops\"\nwhen = \"every 1h\"\ncommand = \"false\"\n",
    ))
    .unwrap()
}

fn three_runs() -> Vec<Run> {
    vec![
        ran(1, "morning-triage", Status::Done, None),
        ran(2, "slow-sweep", Status::Running, None),
        ran(3, "oops", Status::Failed, Some("oops-3/run ended with code 3")),
    ]
}

/// "A rule of an automation is one row": a dot, its name, how long to its next run and its switch, in one line (a word before the next run
/// only for a run that failed, asks or goes on); when it runs in words, when it comes next, what it starts, how its runs went and Run now,
/// Edit and Delete are behind a press on the line, and opening them moves nothing of the line itself.
/// MENDED to the new fact (the calm line): the old test also pinned the words of the time and the word for the last run on every line, from left to
/// right; those two pins of look are deleted with the line that had them.
#[gpui_kit::test]
fn a_rule_of_an_automation_is_one_row_of_one_line_and_the_rest_is_behind_a_press(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &three_rules());
    with_history(cx, handle, &view, three_runs());
    let shut = drawn(cx, handle);
    for n in 1..=3 {
        let at = |what: &str| shut.at(&format!("schedule-{what}-{n}"));
        let (row, text, switch) = (at("row"), at("text"), at("switch"));
        assert!(row.h <= LINE, "rule {n} is one line, and its row is {} points high", row.h);
        assert!(text.right() <= switch.x + 1.0, "rule {n}: its name, then its switch: {text:?} {switch:?}");
        for (what, spot) in [("name", text), ("switch", switch)] {
            assert!(spot.y >= row.y - 1.0 && spot.bottom() <= row.bottom() + 1.0, "rule {n}: its {what} is on the line {row:?}, and is {spot:?}");
        }
        assert!(text.h <= 28.0, "rule {n}: its name is one line of words, not {} points high", text.h);
    }
    // A run that is fine says nothing but its dot; the one that goes on and the one that failed say a word before the next run.
    assert!(!shut.has("schedule-result-1") && shut.has("schedule-result-2") && shut.has("schedule-result-3"), "a word only for a run that is not quiet: {:?}", shut.0.keys().collect::<Vec<_>>());
    // Mended to the NEW fact (his A1455, row 9), not loosened: a rule has one more line, under its name, that says how its last run went and what starts and where, so the next row is under
    // that line and not under the row. The old pin of the gap between two rows was a pin of a look, and is gone: what is kept is the order.
    for n in 1..3 {
        let (above, under, below) = (shut.at(&format!("schedule-row-{n}")), shut.at(&format!("schedule-sub-{n}")), shut.at(&format!("schedule-row-{}", n + 1)));
        assert!(under.y >= above.bottom() - 1.0, "the line under the name is under its row: {above:?} {under:?}");
        assert!(below.y >= under.bottom() - 1.0, "the next row is under that line: {under:?} {below:?}");
    }
    for behind in ["schedule-run-1", "schedule-edit-morning-triage", "schedule-delete-morning-triage", "schedule-history-1", "schedule-more-1"] {
        assert!(!shut.has(behind), "{behind} is behind a press on the row, and the row is shut");
    }
    let told = said(cx, &view);
    let said_word = crate::schedule_words::ending_word(Status::Done.ending(false));
    assert!(told.contains("1: morning-triage | on | Every weekday at 09:00") && told.contains(&format!("last {said_word}")), "{told}");
    assert!(told.contains("3: oops | on | Every 1 hour"), "{told}");
    assert!(told.contains("last Failed") && !told.contains("history shown"), "{told}");

    // A press on the line opens the rest under it, and what is beside the press, the switch, is not a press on the row.
    click(cx, handle, "schedule-row-1");
    let open = drawn(cx, handle);
    assert!(said(cx, &view).contains("1: morning-triage") && said(cx, &view).contains("| history shown"), "{}", said(cx, &view));
    for behind in ["schedule-run-1", "schedule-edit-morning-triage", "schedule-delete-morning-triage", "schedule-open-when-1"] {
        assert!(open.has(behind), "{behind} is under the row once it is pressed; what is drawn: {:?}", open.0.keys().collect::<Vec<_>>());
    }
    let (run, edit, delete) = (open.at("schedule-run-1"), open.at("schedule-edit-morning-triage"), open.at("schedule-delete-morning-triage"));
    assert!(run.y >= open.at("schedule-row-1").bottom(), "under the line");
    assert!(same(run.y, edit.y) && same(edit.y, delete.y) && run.right() <= edit.x && edit.right() <= delete.x, "Run now, Edit and Delete are one row of buttons");
    for what in ["row", "text", "switch"] {
        let name = format!("schedule-{what}-1");
        let (before, after) = (shut.at(&name), open.at(&name));
        assert!(
            same(before.x, after.x) && same(before.y, after.y) && same(before.w, after.w) && same(before.h, after.h),
            "{name} was {before:?} and is {after:?} with the row open: the line does not move"
        );
    }
    assert!(open.at("schedule-row-2").y > shut.at("schedule-row-2").y + 40.0, "the next rule is under what opened");
    assert!(same(open.at("schedule-row-2").h, shut.at("schedule-row-2").h), "and is still one line");

    // The same press puts it away.
    click(cx, handle, "schedule-row-1");
    let again = drawn(cx, handle);
    assert!(!again.has("schedule-run-1") && !said(cx, &view).contains("history shown"));
    assert!(same(again.at("schedule-row-2").y, shut.at("schedule-row-2").y), "the rows are where they were");
}

/// What a rule that the reader of the config refused is: a line (its name and "Not read") and the one sentence of what is wrong.
#[gpui_kit::test]
fn a_rule_that_was_not_read_is_a_line_and_one_sentence(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_few_schedules());
    let page = drawn(cx, handle);
    let (said_why, last_row) = (page.at("schedule-refused-1"), page.at("schedule-row-2"));
    assert!(said_why.y >= last_row.bottom(), "it is under the rules that were read");
    assert!(said_why.h <= 40.0, "one sentence, whatever width it wraps in: {} points", said_why.h);
    let told = said(cx, &view);
    assert!(told.contains("refused: bad | Not read: \"sometimes\" is not a time. Try every 30m or weekdays 09:00."), "{told}");
    assert!(!told.contains("It will not run until"), "the word Not read says it: {told}");
}

/// "The page has at most one sentence under its title": the empty page has one ("No automations yet") and a list of four
/// names; a page with rules has none, only the line that names the list, with the button at its right, over the rows.
#[gpui_kit::test]
fn the_automations_page_has_at_most_one_sentence_under_its_title(cx: &mut TestAppContext) {
    // With rules: the button, and the rows right under it.
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &three_rules());
    let page = drawn(cx, handle);
    let (button, first) = (page.at("schedule-new"), page.at("schedule-row-1"));
    assert!(!page.has("schedules-empty"), "a page with rules says nothing of having none");
    assert!(first.y - button.bottom() <= 44.0, "the first rule is under the button and the word over the list, and no line is between: {button:?} {first:?}");
    assert!(!page.has("schedule-glance-active") && !page.has("schedules-open-config"), "no strip and no link: the one link is at the foot of the window");
    let told = said(cx, &view);
    assert_eq!(told.matches("nothing:").count(), 0, "{told}");
    drop(_guard);

    // Without: one sentence, then the four names. The sentence is one line, and the names are a plain list.
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &Config::default());
    let page = drawn(cx, handle);
    let (words, button) = (page.at("schedules-empty"), page.at("schedule-new"));
    assert!(words.h <= 22.0, "the sentence is one line: {} points high", words.h);
    assert!(button.x >= words.right() - 1.0 || button.y >= words.bottom(), "the button is at the right of the sentence (or under it, in a narrow window)");
    let first = page.at("schedule-tpl-triage");
    // Mended to the NEW fact (design51, his A835): the name over the list has 10 more points of room over it (36, where it was 26), so the bound is the old 64 with those 10 added and no looser.
    assert!(first.y >= words.bottom() && first.y - words.bottom() <= 64.0 + 10.0, "the names follow the sentence, with the word over them between: {words:?} {first:?}");
    let told = said(cx, &view);
    assert_eq!(told.matches("nothing: No automations yet").count(), 1, "{told}");
    assert!(told.contains("templates: Morning triage, Nightly test sweep, Repo health check, Weekly changelog"), "{told}");

    // The form is the page while it is open: no sentence is left under it.
    click(cx, handle, "schedule-new");
    let open = drawn(cx, handle);
    assert!(!open.has("schedules-open-config") && !open.has("schedules-empty") && !open.has("schedule-tpl-triage"), "nothing but the form");
    assert_eq!(said(cx, &view).matches("nothing:").count(), 0);
}

/// "The search finds what it found": what the page's blocks were found by before (the strip, the file line, the empty line, the
/// templates) is still found, now by the blocks that are left, in both states of the page. A person who typed "failed" or "config"
/// to reach this page still reaches it.
#[gpui_kit::test]
fn the_search_finds_what_it_found_on_the_automations_page(cx: &mut TestAppContext) {
    // What either state of the page was found by: its own words, the strip's (now the rows'), the file line's (now the window's foot).
    let both = [
        "schedule", "schedules", "automation", "automations", "new automation", "run", "runs", "every", "daily", "weekly", "cron", "timer", "history", "inbox",
        "edit", "delete", "glance", "active", "ok", "failed", "next", "due", "count", "config", "options", "file",
    ];
    // What only the empty page was found by: the four names to start from are on it alone.
    let empty_only = ["template", "templates", "triage", "changelog", "nightly", "sweep", "health", "start"];
    for (which, config, queries) in [
        ("an empty page", Config::default(), [&both[..], &empty_only[..]].concat()),
        ("a page with rules", three_rules(), both.to_vec()),
    ] {
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
        for query in queries {
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| {
                    view.search.update(cx, |field, cx| field.clear(window, cx));
                    view.type_search(query, window, cx);
                });
            })
            .expect("the window is open");
            drawn(cx, handle);
            let hits = cx.update(|cx| view.read(cx).results_shown.clone());
            assert!(hits.iter().any(|(page, _, _)| *page == Page::Schedules), "{which}: {query:?} found {hits:?}, and none of it on the Automations page");
        }
    }
}
