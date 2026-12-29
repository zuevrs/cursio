//! The form of an Automation tells the runs that are to come, and what would start and where, before anything is saved (`schedule_form/preview.rs`); and the list says when each Automation runs next and how
//! the last run went, in a word for every state (`schedules.rs`). The history and the folders are read off the window's thread, and what the server says of a run that was asked for is told of the
//! Automation that was asked. Nothing is saved, armed or run for what is shown: the server is a stand-in of the test's own.

use super::*;
use crate::config::ScheduleConfig;
use crate::read_later::stood;
use crate::runs::{Run, Status};
use crate::settings_ui::schedules::facts_line;

/// The lines that follow a head in what the window says of itself, as long as they are the times of the card (six spaces in).
fn block_after(told: &str, head: &str) -> Vec<String> {
    let mut lines = told.lines().skip_while(|line| !line.starts_with(head));
    let first = lines.next().unwrap_or_default().to_string();
    std::iter::once(first).chain(lines.take_while(|line| line.starts_with("      ")).map(str::to_string)).collect()
}

fn show_config(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).expect("the window is open");
}

fn a_run(id: u64, schedule: &str, status: Status, started: i64) -> Run {
    Run { id, schedule: schedule.into(), started, finished: (status != Status::Running).then_some(started + 10), status, why: "schedule".into(), seats: Vec::new(), note: None, read: true, finding: None, spent: None }
}

fn history(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, runs: Vec<Run>) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.set_schedule_history(runs))).expect("the window is open");
}

/// The line that the card of the form says of what a run would start.
fn starts_line(told: &str) -> String {
    told.lines().find(|line| line.starts_with("    starts: ")).unwrap_or_else(|| panic!("what a run would start is said: {told}")).to_string()
}

#[gpui_kit::test]
fn the_form_tells_three_runs_under_when_and_what_would_start_before_anything_is_saved(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    type_schedule(cx, handle, &view, "name", "tidy");
    type_schedule(cx, handle, &view, "agent", "claude");
    type_schedule(cx, handle, &view, "project", "~/app");
    type_schedule(cx, handle, &view, "when", "every 30m");
    let open = drawn(cx, handle);
    let told = said(cx, &view);
    let card = block_after(&told, "    next runs: ");
    assert_ne!(card[0], "    next runs: -", "the clock that the times are on is named over them: {card:?}");
    assert_eq!(card.len(), 4, "the head and the three runs, and no more: {card:?}");
    assert!(card[1].contains("(in 30m)") && card[2].contains("(in 1h)") && card[3].contains("(in 1h 30m)"), "{card:?}");
    let named = crate::vendors::by_name("claude").expect("a card names claude").spec().display_name;
    let starts = starts_line(&told);
    assert!(starts.contains(named) && starts.contains("~/app"), "what a run would start is the agent as its card calls it, and the folder that is typed: {starts}");
    // They stand under the line of the time and over what the next group asks, the facts under the folder.
    let (check, next, project, effective) = (open.at("schedule-form-when-check"), open.at("schedule-form-next"), open.at("schedule-form-project"), open.at("schedule-form-effective"));
    assert!(next.y >= check.bottom() - 1.0, "under the line of the time: {check:?} {next:?}");
    assert!(effective.y >= project.bottom() - 1.0, "under the folder that is typed: {project:?} {effective:?}");
    assert!(next.bottom() <= open.at("schedule-form-label-where").y + 1.0, "and over Where: {next:?}");
    // Words that cannot be read have no times; the line under the time says why and the card says nothing.
    // Mended to the NEW fact, not loosened: the card keeps no room while there is nothing to list, so that no empty lines stand over Where; it has its height again once the time is put right.
    type_schedule(cx, handle, &view, "when", "sometimes");
    let unread = drawn(cx, handle);
    let told = said(cx, &view);
    assert_eq!(block_after(&told, "    next runs: "), ["    next runs: -"], "{told}");
    assert!(told.contains("    when is wrong: "), "the line under the time says what is wrong: {told}");
    assert!(unread.at("schedule-form-next").h < 1.0, "the card keeps no room for what it does not say: {:?}", unread.at("schedule-form-next"));
    type_schedule(cx, handle, &view, "when", "every 30m");
    let mended = drawn(cx, handle);
    assert!(same(mended.at("schedule-form-next").h, next.h), "and has its height again with the three runs: {:?} {next:?}", mended.at("schedule-form-next"));
    assert!(picked.borrow().is_empty(), "nothing is saved for a preview: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_form_of_an_automation_that_runs_on_a_computer_names_it_and_says_when_it_is_not_on_the_list(cx: &mut TestAppContext) {
    let text = "[[machine]]\nname = \"box\"\nhost = \"me@box\"\n[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ntz = \"UTC\"\ncommand = \"make\"\nproject = \"~/app\"\nmachine = \"box\"\n";
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &Config::parse(text).unwrap());
    drawn(cx, handle);
    click(cx, handle, "schedule-row-1");
    click(cx, handle, "schedule-edit-nightly");
    drawn(cx, handle);
    let told = said(cx, &view);
    let starts = starts_line(&told);
    assert!(starts.contains("make") && starts.contains("box") && starts.contains("~/app"), "the command, the Computer the entry names and the folder: {starts}");
    let card = block_after(&told, "    next runs: ");
    assert!(card[0].contains("UTC") && card.len() == 4, "the clock is named, and it is the one the entry names: {card:?}");
    // The Computer is forgotten while the form is open: the card still names it, and says it differently, for the run has no place now.
    let mut forgotten = Config::parse(text).unwrap();
    forgotten.machines.clear();
    show_config(cx, handle, &view, &forgotten);
    drawn(cx, handle);
    let after = said(cx, &view);
    assert!(after.contains("schedule form: changing nightly"), "{after}");
    let lost = starts_line(&after);
    assert!(lost.contains("box") && lost != starts, "the Computer is told as one that is not on the list: {lost}");
}

#[gpui_kit::test]
fn the_form_of_an_automation_and_its_row_in_the_list_tell_the_same_next_run(cx: &mut TestAppContext) {
    // One scheduler answers for both: the row says how long to the first run, and the form says the first of the runs under When, as long as the entry is not changed.
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    drawn(cx, handle);
    click(cx, handle, "schedule-row-1");
    click(cx, handle, "schedule-edit-nightly");
    drawn(cx, handle);
    let told = said(cx, &view);
    let row = at_rest(&told, 1).0;
    let card = block_after(&told, "    next runs: ");
    assert!(row.starts_with("in ") && card.len() == 4 && card[1].ends_with(&format!("({row})")), "{row}: {card:?}");
    // The time is changed in the form, and the row stays what the file says until Save writes it: the form tells what it would be.
    type_schedule(cx, handle, &view, "when", "every 10m");
    drawn(cx, handle);
    let told = said(cx, &view);
    let card = block_after(&told, "    next runs: ");
    assert_eq!(at_rest(&told, 1).0, row, "the row still says what the file says: {told}");
    assert!(card[1].ends_with("(in 10m)") && card[3].ends_with("(in 30m)"), "{card:?}");
}

/// The three kinds of a row that has no time to come, and the ones that have, as a person has them: one that runs, one that is off, an event, a moment that is far off, one that ran, one that
/// came while nothing ran it and one that went by long ago.
fn every_state() -> Config {
    let wall = |at: i64| {
        let civil = crate::zone::Zone::utc().civil(at);
        format!("at {:04}-{:02}-{:02} {:02}:{:02}", civil.year, civil.month, civil.day, civil.hour, civil.minute)
    };
    let now = crate::schedule_words::unix_now();
    let (late, long_ago, ahead) = (wall(now - 2 * 3600), wall(now - 40 * 3600), "at 2031-06-15 09:00".to_string());
    Config::parse(&format!(
        concat!(
            "[[schedule]]\nname = \"runs\"\nwhen = \"every 1h\"\ncommand = \"make\"\n",
            "[[schedule]]\nname = \"off\"\nwhen = \"every 1h\"\ncommand = \"make\"\nenabled = false\n",
            "[[schedule]]\nname = \"event\"\nwhen = 'on file_changed \"src/**\"'\ncommand = \"true\"\n",
            "[[schedule]]\nname = \"far\"\nwhen = \"{ahead}\"\ntz = \"UTC\"\ncommand = \"true\"\n",
            "[[schedule]]\nname = \"ran\"\nwhen = \"{ahead}\"\ntz = \"UTC\"\ncommand = \"true\"\ndone = \"{ahead}\"\n",
            "[[schedule]]\nname = \"late\"\nwhen = \"{late}\"\ntz = \"UTC\"\ncommand = \"true\"\n",
            "[[schedule]]\nname = \"gone\"\nwhen = \"{long_ago}\"\ntz = \"UTC\"\ncommand = \"true\"\n",
        ),
        ahead = ahead,
        late = late,
        long_ago = long_ago
    ))
    .expect("a config")
}

/// What the line of row `n` has at rest for the next run, and what stands under its name, from `describe`.
fn at_rest(told: &str, n: usize) -> (String, String) {
    let line = told.lines().find(|line| line.trim_start().starts_with(&format!("{n}: "))).unwrap_or_else(|| panic!("row {n}: {told}"));
    let rest = line.split(" | at rest ").nth(1).unwrap_or_else(|| panic!("{line}"));
    let (next, under) = rest.split_once(" | under ").unwrap_or_else(|| panic!("{rest}"));
    (next.to_string(), under.split(" | ").next().unwrap_or_default().to_string())
}

#[gpui_kit::test]
fn every_row_says_when_it_runs_next_in_a_word_for_each_state_and_never_a_blank(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &every_state());
    cx.run_until_parked();
    let boxes = drawn(cx, handle);
    let told = said(cx, &view);
    let nexts: Vec<String> = (1..=7).map(|n| at_rest(&told, n).0).collect();
    assert!(nexts[0].chars().any(|letter| letter.is_ascii_digit()), "one that runs says how long to it: {nexts:?}");
    assert!(nexts[3].contains("2031"), "one that is far off says its day, since how long to it is no help: {nexts:?}");
    // Each state has words of its own, and none is left blank: a person is never left to guess why a row has no time.
    let alike: std::collections::BTreeSet<&String> = nexts.iter().collect();
    assert!(nexts.iter().all(|next| !next.trim().is_empty()) && alike.len() == nexts.len(), "seven states, seven ways to say it: {nexts:?}");
    for n in 1..=7 {
        assert!(boxes.has(&format!("schedule-next-{n}")), "row {n} has its place filled: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    // The switches line up in a window that is wide, whichever words the rows have.
    let switch = boxes.at("schedule-switch-1").x;
    assert!((2..=7).all(|n| same(boxes.at(&format!("schedule-switch-{n}")).x, switch)));
}

#[gpui_kit::test]
fn under_its_name_a_row_says_how_the_last_run_went_what_starts_and_where_and_not_before_the_history_is_read(cx: &mut TestAppContext) {
    // The history is asked for and does not come: nothing is said of the last run, which would be told as one that never ran.
    let stalled = stood::hold();
    let before = stood::asked();
    // No folder is named, so what the page finds out of folders adds nothing to what is told here (`a_folder_that_is_not_there...` is the test of that).
    let config = Config::parse("[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &config);
    cx.run_until_parked();
    let boxes = drawn(cx, handle);
    assert!(boxes.has("schedule-row-1") && boxes.has("schedule-sub-1"), "the page is drawn while the disk is awaited: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(stood::asked() > before, "the history was asked for off the window's thread");
    let unread = at_rest(&said(cx, &view), 1).1;
    // It comes: a page that is looked at again asks once more, and the row says what it found.
    drop(stalled);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.look_at_schedules(cx))).expect("the window is open");
    cx.run_until_parked();
    let never = at_rest(&said(cx, &view), 1).1;
    let now = crate::schedule_words::unix_now();
    history(cx, handle, &view, vec![a_run(1, "nightly", Status::Done, now - 310)]);
    let done = at_rest(&said(cx, &view), 1).1;
    history(cx, handle, &view, vec![a_run(1, "nightly", Status::Done, now - 310), a_run(2, "nightly", Status::Failed, now - 30)]);
    let failed = at_rest(&said(cx, &view), 1).1;
    history(cx, handle, &view, vec![a_run(3, "nightly", Status::Running, now - 30)]);
    let running = at_rest(&said(cx, &view), 1).1;
    let lines = [&unread, &never, &done, &failed, &running];
    assert!(lines.iter().all(|line| line.contains("make")), "what starts is there in every state: {lines:?}");
    let alike: std::collections::BTreeSet<&&String> = lines.iter().collect();
    assert_eq!(alike.len(), lines.len(), "not read, never run, done, failed and going on are five things to say: {lines:?}");
    assert!(unread.len() < never.len(), "before the history is read nothing is said of the last run, not even that there is none: {unread:?} {never:?}");
    assert!(done.contains("5m"), "how long ago it ran, as the history has it: {done:?}");
    let sub = drawn(cx, handle);
    assert!(sub.at("schedule-sub-1").y >= sub.at("schedule-row-1").bottom() - 1.0, "under the line of the name: {:?} {:?}", sub.at("schedule-row-1"), sub.at("schedule-sub-1"));
}

#[gpui_kit::test]
fn a_folder_that_is_not_there_is_said_under_the_name_when_it_was_looked_for_and_a_folder_of_another_computer_is_not_looked_for(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("schedule-folders");
    let there = dir.display().to_string();
    let missing = dir.join("not-made").display().to_string();
    let elsewhere = dir.join("on-the-other-computer").display().to_string();
    // The first and the second are alike but for the folder; the third is on another Computer, whose folders this window cannot see.
    let text = format!(
        "[[machine]]\nname = \"box\"\nhost = \"me@box\"\n[[schedule]]\nname = \"here\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\nproject = '{there}'\n\
         [[schedule]]\nname = \"gone\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\nproject = '{missing}'\n\
         [[schedule]]\nname = \"away\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\nproject = '{elsewhere}'\nmachine = \"box\"\n"
    );
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &Config::parse(&text).unwrap());
    cx.run_until_parked();
    drawn(cx, handle);
    let asked = cx.update(|cx| view.read(cx).schedule_folders());
    assert!(asked.contains(&dir) && asked.contains(&dir.join("not-made")), "the folders of this computer are looked for: {asked:?}");
    assert!(!asked.iter().any(|folder| folder.ends_with("on-the-other-computer")), "a folder of another Computer is not looked for here: {asked:?}");
    let told = said(cx, &view);
    let (here, gone) = (at_rest(&told, 1).1, at_rest(&told, 2).1);
    assert!(gone.starts_with(&here) && gone.len() > here.len(), "a folder that is not there is one more thing under the name, after the rest: {here:?} {gone:?}");
    assert!(!told.contains(&elsewhere), "nothing is said of the folder of another Computer: {told}");
}

#[test]
fn what_stands_under_a_name_is_a_trouble_for_a_folder_that_is_not_there_and_for_a_computer_that_is_not_listed() {
    let entry = |machine: Option<&str>| ScheduleConfig { machine: machine.map(str::to_string), ..a_schedule().schedules.list[0].clone() };
    let machines = [crate::config::MachineConfig { name: "box".into(), host: "me@box".into(), command: None, ssh_args: Vec::new(), watch: false }];
    let now = 1_800_000_000;
    let (plain, care) = facts_line(&entry(None), Some(&[]), &machines, false, now);
    assert!(!care, "{plain}");
    let (more, care) = facts_line(&entry(None), Some(&[]), &machines, true, now);
    assert!(care && more.starts_with(&plain) && more.len() > plain.len(), "a folder that is not there is a trouble, said last: {plain:?} {more:?}");
    let (on_box, care) = facts_line(&entry(Some("box")), Some(&[]), &machines, false, now);
    assert!(!care && on_box.contains("box"), "{on_box}");
    let (lost, care) = facts_line(&entry(Some("gone")), Some(&[]), &machines, false, now);
    assert!(care && lost.contains("gone"), "a Computer that is not on the list is a trouble: {lost}");
    let (unread, _) = facts_line(&entry(None), None, &machines, false, now);
    assert!(unread.len() < plain.len(), "no word of the last run until the history is read, not even that there is none: {unread:?} {plain:?}");
}

#[test]
fn a_moment_that_was_used_is_never_said_not_to_have_run_even_where_the_history_has_no_run_of_it() {
    let once = |extra: &str| {
        let text = format!("[[schedule]]\nname = \"once\"\nwhen = \"at 2026-01-05 09:00\"\ntz = \"UTC\"\ncommand = \"true\"\n{extra}");
        Config::parse(&text).unwrap().schedules.list[0].clone()
    };
    let now = 1_800_000_000;
    let (never, _) = facts_line(&once(""), Some(&[]), &[], false, now);
    let (used, _) = facts_line(&once("done = \"at 2026-01-05 09:00\"\n"), Some(&[]), &[], false, now);
    assert_ne!(never.split("  \u{b7}  ").next(), used.split("  \u{b7}  ").next(), "a one that is told done is not the one that has not run: {never:?} {used:?}");
    let (recurring, _) = facts_line(&a_schedule().schedules.list[0], Some(&[]), &[], false, now);
    assert_eq!(recurring.split("  \u{b7}  ").next(), never.split("  \u{b7}  ").next(), "one that was never started says what it said: {recurring:?} {never:?}");
}

/// What the server says of a run that was asked for, as the test's own server says it.
fn the_server(name: &str) -> Result<String, String> {
    Ok(format!("run 3 of {name} started"))
}

#[gpui_kit::test]
fn what_the_server_says_of_a_run_is_told_of_the_automation_that_was_asked_and_of_no_other_that_has_its_name_by_then(cx: &mut TestAppContext) {
    let asked = |cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>| {
        cx.update_window(handle, |_, _, cx| {
            view.update(cx, |view, cx| {
                view.schedules.ask = the_server;
                view.run_schedule_now("nightly", cx);
            })
        })
        .expect("the window is open");
    };
    let _guard = lock_window();
    // Unchanged while it was asked: the answer is told under the row.
    let (handle, view) = settings_window_held(cx, Page::Schedules, &a_schedule());
    cx.run_until_parked();
    asked(cx, handle, &view);
    assert!(said(cx, &view).contains(" | said \""), "something is said under the row while the server is asked: {}", said(cx, &view));
    assert!(!said(cx, &view).contains("run 3 of nightly started"), "and it is not yet the answer");
    cx.run_until_parked();
    assert!(said(cx, &view).contains("run 3 of nightly started"), "the answer is told: {}", said(cx, &view));
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    // Changed while it was asked (its time, then the whole entry): what was said is of the one before.
    let (handle, view) = settings_window_held(cx, Page::Schedules, &a_schedule());
    cx.run_until_parked();
    asked(cx, handle, &view);
    let changed = Config::parse("[[schedule]]\nname = \"nightly\"\nwhen = \"daily 04:00\"\ncommand = \"make\"\nproject = \"~/app\"\n").unwrap();
    show_config(cx, handle, &view, &changed);
    cx.run_until_parked();
    assert!(!said(cx, &view).contains("said "), "nothing is told of the run that was asked of the entry that was there: {}", said(cx, &view));
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    // Taken out and not made again: the row is not there to say anything.
    let (handle, view) = settings_window_held(cx, Page::Schedules, &a_schedule());
    cx.run_until_parked();
    asked(cx, handle, &view);
    show_config(cx, handle, &view, &Config::default());
    cx.run_until_parked();
    assert!(!said(cx, &view).contains("said "), "{}", said(cx, &view));
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
}

#[test]
fn a_row_and_the_form_run_nothing_themselves_and_the_page_never_reads_the_disk_on_the_window_thread() {
    let source = crate::testkit::tree::read("src/settings_ui/schedules.rs");
    let page = source.split("#[cfg(test)]").next().unwrap_or(source);
    for line in page.lines().filter(|line| !line.trim_start().starts_with("//")) {
        assert!(!line.contains("Command::new") && !line.contains("fs::read") && !line.contains("is_dir()") || line.contains("fn folders_found") || line.contains("dir.is_dir()"), "{line}");
    }
    // The history is read in `look_at_schedules`, `read_schedules_now` and the closure that they run off the window: nothing else calls `runs::load`.
    let loads: Vec<&str> = page.lines().filter(|line| !line.trim_start().starts_with("//") && line.contains("runs::load(")).collect();
    assert_eq!(loads.len(), 2, "{loads:?}");
    assert!(loads.iter().all(|line| line.contains("off_the_window")), "each read is made off the window's thread: {loads:?}");
}

/// What room the words for the next run take in a window that shows `config`, as the page asks for it, with the language the test speaks.
fn next_room_of(cx: &mut TestAppContext, config: &Config) -> f32 {
    let (handle, view) = settings_window_held(cx, Page::Schedules, config);
    cx.run_until_parked();
    let room = cx.update(|cx| {
        let view = view.read(cx);
        view.next_room(config.schedules.list.iter().enumerate(), crate::schedule_words::unix_now())
    });
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    room
}

#[gpui_kit::test]
fn the_words_for_the_next_run_have_the_room_of_the_longest_of_them_so_that_a_longer_language_is_not_cut(cx: &mut TestAppContext) {
    // An entry that runs every 90 minutes counts from now, so its next run is `in 1h 29m`, and Russian says that in more letters.
    let config = Config::parse("[[schedule]]\nname = \"slow\"\nwhen = \"every 90m\"\ncommand = \"true\"\n").unwrap();
    let _guard = lock_window();
    let english = next_room_of(cx, &config);
    let russian = {
        let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        next_room_of(cx, &config)
    };
    assert!(russian > english, "a language that needs more letters is given more room: {english} {russian}");
    // The least room is the same for every list, and a list with no words that need more gets no more.
    let shortest = Config::parse("[[schedule]]\nname = \"idle\"\nwhen = \"every 1h\"\ncommand = \"true\"\nenabled = false\n").unwrap();
    let paused = next_room_of(cx, &shortest);
    assert!(paused <= english, "one word of a few letters is the least room: {paused} {english}");
}

#[gpui_kit::test]
fn two_folders_called_alike_are_two_chips_that_say_where_they_are(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let found: Vec<std::path::PathBuf> = ["/one/app", "/two/app", "/one/beta"].iter().map(std::path::PathBuf::from).collect();
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.roots_found = Some(found))).expect("the window is open");
    let chips = cx.update(|cx| view.read(cx).schedule_projects());
    assert_eq!(chips.len(), 3, "{chips:?}");
    assert_ne!(chips[0].0, chips[1].0, "two chips called `app` are told apart: {chips:?}");
    assert!(chips[0].0.contains("one") && chips[1].0.contains("two"), "by the folder they are in: {chips:?}");
    assert_eq!((chips[2].0.as_str(), chips[0].1.as_str()), ("beta", "/one/app"), "a name that is no other's is said alone, and a chip still puts its own folder: {chips:?}");
}
