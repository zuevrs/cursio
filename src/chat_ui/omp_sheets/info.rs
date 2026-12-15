//! The small windows of omp that only tell: `/session`, `/usage`, `/jobs` and `/hotkeys` (`build72_omp_windows_2` q4). Each is a short table of a name and
//! what it is, made of what the Thread already knows, and a line under the head that says what the table cannot give and where to look for it: a thing
//! that is not read here is never an empty window. omp has words of its own for the first three (a note in the Thread, as it always was): one button asks
//! for them. Nothing here asks omp, reads a file or draws: `view.rs` draws what `props` made, and the Thread finds the one file that `/session` shows.

use super::picker::{Action, Do, Group, Item, Layout, Props, Size};
use crate::acp::plan::{AgentStatus, Subagent};
use crate::assets;
use crate::chat::{Cost, Usage};
use crate::chat_offer::ScreenWay;
use crate::elapsed;
use std::path::Path;
use std::time::SystemTime;

/// What the controls of each window are named after.
pub(in crate::chat_ui) const SESSION: &str = "omp-session";
pub(in crate::chat_ui) const USAGE: &str = "omp-usage";
pub(in crate::chat_ui) const JOBS: &str = "omp-jobs";
pub(in crate::chat_ui) const HOTKEYS: &str = "omp-hotkeys";

/// Which of the small windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) enum Kind {
    Session,
    Usage,
    Jobs,
    Hotkeys,
}

impl Kind {
    /// The window that a sheet of this name is.
    pub(in crate::chat_ui) fn of(name: &str) -> Option<Kind> {
        [Kind::Session, Kind::Usage, Kind::Jobs, Kind::Hotkeys].into_iter().find(|kind| kind.name() == name)
    }

    pub(in crate::chat_ui) fn name(self) -> &'static str {
        match self {
            Kind::Session => SESSION,
            Kind::Usage => USAGE,
            Kind::Jobs => JOBS,
            Kind::Hotkeys => HOTKEYS,
        }
    }

    /// The command that opens it, as it is typed after the slash, and as omp is asked for its own words.
    pub(in crate::chat_ui) fn command(self) -> &'static str {
        match self {
            Kind::Session => "session",
            Kind::Usage => "usage",
            Kind::Jobs => "jobs",
            Kind::Hotkeys => "hotkeys",
        }
    }

    /// omp answers this command in the Thread in words of its own. It does not answer `/hotkeys` there: the keys are those of its own screen.
    pub(in crate::chat_ui) fn has_own_words(self) -> bool {
        self != Kind::Hotkeys
    }
}

/// What a window of the session knows of the file that omp keeps it in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::chat_ui) enum FileFact {
    /// Being looked for.
    Looking,
    /// The Thread is on another computer: its file is there, and is not looked for here.
    Elsewhere,
    /// Not under omp's folder of sessions on this computer (a session that has said nothing yet has none).
    #[default]
    Missing,
    Found {
        path: String,
        bytes: u64,
        written: Option<SystemTime>,
    },
}

/// Where omp's own screen is, in the lines that say where to look, the way the window names it now (`ScreenWay`, told by `ChatView::screen_way`): the
/// Terminal icon at the top of the pane while the head draws it, the key of the switch where the person hid the icon (the calm head does), and the
/// palette's line where the key is unbound as well. A line that names an icon that is not there sends a person to look for it (build137, t4).
fn its_screen(way: ScreenWay) -> String {
    match way {
        ScreenWay::Button => tr!("the Terminal icon at the top of the pane").to_string(),
        ScreenWay::Key(key) => key.to_string(),
        ScreenWay::Palette => tr!("Switch omp to Terminal, in the palette").to_string(),
    }
}

/// What is said when a table has nothing to list, and the line under the head of each window.
pub(super) const NO_USAGE: &str = tr_const!("omp has not said yet how full its context is");
pub(super) const NO_JOBS: &str = tr_const!("No jobs that omp has told this Thread about");
pub(super) const NO_ID: &str = tr_const!("not said yet");
pub(super) const SESSION_LOOKING: &str = tr_const!("Looking for the file of this session\u{2026}");
pub(super) const SESSION_MISSING: &str = tr_const!("The file of this session was not found on this computer. omp writes it with the first message.");
pub(super) const SESSION_ELSEWHERE: &str = tr_const!("This session is on another computer: its file is there.");
pub(super) const HOTKEYS_NOTE: &str = tr_const!("omp's keys belong to its own composer, which this Thread does not use, so none are listed.");

/// The line under the head of `/usage`: what the table cannot give and where omp says it.
pub(super) fn usage_note(way: ScreenWay) -> String {
    tr_f!(
        "Limits and reset times are not shown here. Ask omp with the last button, or open its own screen ({}, then /usage).",
        its_screen(way)
    )
}

/// The line under the head of `/jobs`.
pub(super) fn jobs_note(way: ScreenWay) -> String {
    tr_f!(
        "Only what omp has told this Thread about is listed. For the full list, use the last button or omp's own screen ({}, then /jobs).",
        its_screen(way)
    )
}

/// One line of a table: its name, and what it is. `mono` where it is a path or an id.
fn line(name: &str, value: &str, mono: bool) -> Item {
    Item { id: name.to_lowercase(), label: name.to_string(), facts: vec![value.to_string()], mono, ..Item::default() }
}

fn close() -> Action {
    Action { what: Do::Close, label: tr!("Close").to_string(), key: tr!("Esc"), primary: false, left: false, off: None }
}

/// The button that asks omp for its own words for the command: they come into the Thread as a note, as they did before the window.
fn ask() -> Action {
    Action { what: Do::Ask, label: tr!("Ask omp").to_string(), key: "", primary: false, left: false, off: None }
}

/// The button that asks omp what its context is made of: `/context` is said to it as it would be typed, and omp's own reply comes into the Thread as the card of the command (parity study A, X10:
/// no turn of the model). Only where omp advertises the command.
fn ask_parts() -> Action {
    Action { what: Do::AskContext, label: tr!("Context breakdown").to_string(), key: "", primary: false, left: false, off: None }
}

/// What every one of the windows has the same: no search, a table that only tells, the size of a small sheet.
fn base(title: &str, subtitle: &str, icon: &'static str, items: Vec<Item>, empty: &str, note: &str, actions: Vec<Action>) -> Props {
    Props {
        title: title.to_string(),
        subtitle: subtitle.to_string(),
        icon,
        noun: tr_const!("lines"),
        size: Size::Md,
        layout: Layout::Info,
        // One group with no heading: the rows are listed only through their group.
        groups: vec![Group { label: String::new() }],
        items,
        actions,
        empty: empty.to_string(),
        note: note.to_string(),
        no_search: true,
        ..Props::default()
    }
}

/// What the window of the session knows when its table is made.
pub(super) struct SessionFacts<'a> {
    pub id: Option<&'a str>,
    pub title: Option<&'a str>,
    pub folder: &'a str,
    pub file: &'a FileFact,
    /// How many messages the person wrote, how many answers the agent gave and how many tools it called, as the Thread shows them.
    pub you: usize,
    pub answers: usize,
    pub tools: usize,
    /// The models that served the answers and the edits that omp refused, by why, as omp counted them (`Event::Stats`): nothing where it has not said.
    pub served: &'a [(String, u64)],
    pub refused: &'a [(String, u64)],
}

/// The models that served the answers, as omp's own `/session` says them: each name, with `\u{d7}N` where it served more than once, the most first.
fn served_words(served: &[(String, u64)]) -> String {
    let names: Vec<String> = served.iter().map(|(name, count)| if *count > 1 { format!("{name} \u{d7}{count}") } else { name.clone() }).collect();
    names.join(", ")
}

/// The edits that omp refused, as omp's own `/session` says them: how many in all, and how many for each why (its `errorKind`, with the underscores as spaces).
fn refused_words(refused: &[(String, u64)]) -> String {
    let total: u64 = refused.iter().map(|(_, count)| count).sum();
    let why: Vec<String> = refused.iter().map(|(kind, count)| format!("{} {count}", kind.replace('_', " "))).collect();
    format!("{total} ({})", why.join(", "))
}

/// `/session`: the ids, the file, the folder and the counts of this session, with a button for the id and one for the path.
pub(super) fn session_props(facts: &SessionFacts, now: SystemTime) -> Props {
    let mut rows = vec![line(tr!("Session ID"), facts.id.unwrap_or(tr!(NO_ID)), facts.id.is_some())];
    if let Some(title) = facts.title.filter(|title| !title.trim().is_empty()) {
        rows.push(line(tr!("Title"), title, false));
    }
    rows.push(line(tr!("Folder"), facts.folder, true));
    let (path, note) = match facts.file {
        FileFact::Found { path, bytes, written } => {
            rows.push(line(tr!("File"), path, true));
            rows.push(line(tr!("Size"), &crate::chat_tools::size_words(*bytes as usize), false));
            if let Some(written) = written {
                rows.push(line(tr!("Last written"), &elapsed::ago_at(now, *written), false));
            }
            (Some(path.clone()), "")
        }
        FileFact::Looking => {
            rows.push(line(tr!("File"), tr!("looking\u{2026}"), false));
            (None, tr!(SESSION_LOOKING))
        }
        FileFact::Elsewhere => {
            rows.push(line(tr!("File"), tr!("on the other computer"), false));
            (None, tr!(SESSION_ELSEWHERE))
        }
        FileFact::Missing => {
            rows.push(line(tr!("File"), tr!("not found"), false));
            (None, tr!(SESSION_MISSING))
        }
    };
    rows.push(line(tr!("Your messages"), &facts.you.to_string(), false));
    rows.push(line(tr!("Answers"), &facts.answers.to_string(), false));
    rows.push(line(tr!("Tool calls"), &facts.tools.to_string(), false));
    if !facts.served.is_empty() {
        rows.push(line(tr!("Served by"), &served_words(facts.served), false));
    }
    if !facts.refused.is_empty() {
        rows.push(line(tr!("Edits refused"), &refused_words(facts.refused), false));
    }
    let copy_id = Action {
        what: Do::Copy(0),
        label: tr!("Copy session ID").to_string(),
        key: "",
        primary: false,
        left: false,
        off: facts.id.is_none().then_some(tr!("omp has not said the ID of this session yet")),
    };
    let copy_path = Action {
        what: Do::Copy(1),
        label: tr!("Copy file path").to_string(),
        key: "",
        primary: false,
        left: false,
        off: path.is_none().then_some(tr!("The file of this session is not known")),
    };
    let mut props = base(tr!("Session info"), tr!("This session of omp"), assets::FILE_TEXT, rows, "", note, vec![copy_id, copy_path, ask(), close()]);
    props.copies = vec![facts.id.unwrap_or_default().to_string(), path.unwrap_or_default()];
    props
}

/// `/usage`: how full the context is and what the session cost, as far as omp has said; and where the rest is. `parts` is whether omp has a `/context` to be asked for what the context is made of
/// (`Talk::shows_context`): the window has a button for it, since the table has only the totals that omp tells with each answer.
pub(super) fn usage_props(usage: Option<&Usage>, way: ScreenWay, parts: bool) -> Props {
    let mut rows = Vec::new();
    if let Some(usage) = usage {
        let tokens = tr_f!("{} tokens", crate::diff::thousands(usage.used as usize));
        match usage.context_words() {
            // The window is known: how full it is, and what is left of it.
            Some(context) => {
                rows.push(line(tr!("Context"), &context, false));
                rows.push(line(tr!("In the context"), &tokens, false));
                rows.push(line(tr!("Window"), &tr_f!("{} tokens", crate::diff::thousands(usage.size as usize)), false));
                // What is left is a share of its own, cut down like the share that is used: 700 tokens of 200,000 are `<1%`, and what is left of a window that is full is `0%`.
                let room = usage.size.saturating_sub(usage.used);
                let left = crate::figures::percent_words(crate::figures::share(room, usage.size).unwrap_or(0), room > 0);
                rows.push(line(tr!("Left"), &tr_f!("{} tokens ({left})", crate::diff::thousands(room as usize), left = left), false));
            }
            // It is not: only what is in it.
            None => rows.push(line(tr!("In the context"), &tokens, false)),
        }
        if let Some(cost) = usage.cost.as_ref().and_then(Cost::words) {
            rows.push(line(tr!("Cost so far"), &cost, false));
        }
    }
    let mut actions = Vec::new();
    if parts {
        actions.push(ask_parts());
    }
    actions.push(ask());
    actions.push(close());
    base(tr!("Usage"), tr!("What this session has used"), assets::ZAP, rows, tr!(NO_USAGE), &usage_note(way), actions)
}

/// How a job is doing, in words.
fn status_words(status: AgentStatus) -> &'static str {
    match status {
        AgentStatus::Pending => tr!("Waiting"),
        AgentStatus::Running => tr!("Running"),
        AgentStatus::Completed => tr!("Done"),
        AgentStatus::Failed => tr!("Failed"),
        AgentStatus::Aborted => tr!("Stopped"),
    }
}

/// What a job is called: its task, else what it is for, else its kind.
fn job_name(job: &Subagent) -> String {
    let name = [&job.task, &job.description, &job.agent, &job.id].into_iter().map(|text| text.trim()).find(|text| !text.is_empty()).unwrap_or_default();
    crate::graphemes::head(&name.split_whitespace().collect::<Vec<_>>().join(" "), 60).to_string()
}

/// `/jobs`: what omp runs besides the conversation, as it has told this Thread: each with how it is doing and what kind it is.
pub(super) fn jobs_props(jobs: &[Subagent], way: ScreenWay) -> Props {
    let rows = jobs
        .iter()
        .take(super::picker::MOST_ROWS)
        .map(|job| {
            let place = if job.detached { tr!("in the background") } else { tr!("part of a task") };
            let kind = if job.agent.trim().is_empty() { place.to_string() } else { format!("{}, {place}", job.agent.trim()) };
            let mut row = line(&job_name(job), &format!("{} \u{b7} {kind}", status_words(job.status)), false);
            row.id = job.id.clone();
            row
        })
        .collect();
    base(tr!("Jobs"), tr!("What omp runs besides this Thread"), assets::LIST, rows, tr!(NO_JOBS), &jobs_note(way), vec![ask(), close()])
}

/// `/hotkeys`: omp's keys are the keys of omp's own composer and the Thread does not use them, so the window says where they are, and tells the two keys
/// that this Thread has for omp.
pub(super) fn hotkeys_props(way: ScreenWay) -> Props {
    let rows = vec![
        line(tr!("omp's keys"), tr!("belong to omp's own screen"), false),
        line(tr!("To see them"), &tr_f!("omp's own screen: {}, then /hotkeys", its_screen(way)), false),
        line(tr!("In this Thread"), tr!("ctrl+r is the History, and Escape twice on an empty field is the Rewind"), false),
    ];
    base(tr!("Keys of omp"), tr!("Where they are"), assets::COMMAND, rows, "", tr!(HOTKEYS_NOTE), vec![close()])
}

/// The file of omp's session `id`: `<time>_<id>.jsonl` in a folder of `home/sessions` (one for each project). Reads folders and one file's facts: it is
/// called off the window's thread. An id that could name a place outside the folder (a slash, a dot-dot) finds nothing.
pub(super) fn find_file(home: &Path, id: &str) -> FileFact {
    if id.is_empty() || id.contains(['/', '\\']) || id.contains("..") {
        return FileFact::Missing;
    }
    let ending = format!("_{id}.jsonl");
    let Ok(folders) = std::fs::read_dir(home.join("sessions")) else { return FileFact::Missing };
    for folder in folders.flatten().filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir())) {
        let Ok(inside) = std::fs::read_dir(folder.path()) else { continue };
        for file in inside.flatten().filter(|entry| entry.file_name().to_string_lossy().ends_with(&ending)) {
            let Ok(meta) = file.metadata() else { continue };
            if !meta.is_file() {
                continue;
            }
            return FileFact::Found { path: file.path().display().to_string(), bytes: meta.len(), written: meta.modified().ok() };
        }
    }
    FileFact::Missing
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn now() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
    }

    fn facts<'a>(id: Option<&'a str>, file: &'a FileFact) -> SessionFacts<'a> {
        SessionFacts { id, title: Some("Fix the build"), folder: "/w", file, you: 3, answers: 3, tools: 5, served: &[], refused: &[] }
    }

    /// The table as `name: value` lines.
    fn said(props: &Props) -> Vec<String> {
        props.items.iter().map(|item| format!("{}: {}", item.label, item.facts[0])).collect()
    }

    #[test]
    fn the_session_says_its_id_folder_file_and_counts_and_has_a_button_for_the_id_and_one_for_the_path() {
        let found = FileFact::Found { path: "/h/sessions/--w--/2026_live-0001.jsonl".into(), bytes: 12_288, written: Some(now() - Duration::from_secs(3 * 3600)) };
        let props = session_props(&facts(Some("live-0001"), &found), now());
        assert_eq!(props.title, "Session info");
        assert_eq!(
            said(&props),
            [
                "Session ID: live-0001",
                "Title: Fix the build",
                "Folder: /w",
                "File: /h/sessions/--w--/2026_live-0001.jsonl",
                "Size: 12 KB",
                "Last written: 3h ago",
                "Your messages: 3",
                "Answers: 3",
                "Tool calls: 5",
            ]
        );
        assert_eq!(props.copies, ["live-0001", "/h/sessions/--w--/2026_live-0001.jsonl"]);
        let buttons: Vec<(String, bool)> = props.actions.iter().map(|action| (action.label.clone(), action.off.is_some())).collect();
        assert_eq!(buttons, [("Copy session ID".to_string(), false), ("Copy file path".to_string(), false), ("Ask omp".to_string(), false), ("Close".to_string(), false)]);
        assert!(props.no_search && props.layout == Layout::Info && props.note.is_empty());
        assert!(props.items[0].mono && props.items[2].mono && props.items[3].mono && !props.items[1].mono, "ids and paths are in the figures' letters");
    }

    #[test]
    fn session_window_lists_refused_edits_and_routed_models() {
        let found = FileFact::Found { path: "/h/sessions/--w--/2026_live-0001.jsonl".into(), bytes: 12_288, written: None };
        let served = [("openai/gpt-5".to_string(), 3), ("anthropic/claude-sonnet-4-5".to_string(), 1)];
        let refused = [("unseen_lines".to_string(), 2), ("stale_tag".to_string(), 1)];
        let props = session_props(&SessionFacts { served: &served, refused: &refused, ..facts(Some("live-0001"), &found) }, now());
        let rows = said(&props);
        // After the counts, in omp's own words: the models that served (with how often when more than once) and the edits it refused, by why.
        assert_eq!(
            rows[rows.len() - 2..],
            ["Served by: openai/gpt-5 \u{d7}3, anthropic/claude-sonnet-4-5", "Edits refused: 3 (unseen lines 2, stale tag 1)"],
            "{rows:?}"
        );
        // A session that was served by none that omp names and refused no edit has the rows that it had.
        let bare = said(&session_props(&facts(Some("live-0001"), &found), now()));
        assert!(!bare.iter().any(|row| row.starts_with("Served by") || row.starts_with("Edits refused")), "{bare:?}");
        assert_eq!(bare.len() + 2, rows.len());
    }

    #[test]
    fn what_is_not_known_of_the_session_is_said_and_the_button_of_it_is_off_with_its_reason() {
        for (file, line, note) in [
            (FileFact::Looking, "File: looking\u{2026}", SESSION_LOOKING),
            (FileFact::Elsewhere, "File: on the other computer", SESSION_ELSEWHERE),
            (FileFact::Missing, "File: not found", SESSION_MISSING),
        ] {
            let props = session_props(&facts(None, &file), now());
            assert!(said(&props).contains(&line.to_string()), "{:?}", said(&props));
            assert!(said(&props)[0].starts_with("Session ID: not said yet"));
            assert_eq!(props.note, note, "the line under the head says why the file is not shown and where to look");
            assert!(props.actions[0].off.is_some() && props.actions[1].off.is_some(), "nothing to copy: both buttons are off and say why");
            assert_eq!(props.copies, ["", ""]);
            assert!(props.actions[2].off.is_none() && props.actions[3].off.is_none(), "Ask omp and Close stay");
        }
    }

    #[test]
    fn the_file_is_found_by_its_id_in_any_folder_and_an_id_that_names_a_place_finds_nothing() {
        let home = crate::testkit::scratch::fresh("info-find");
        let folder = home.join("sessions").join("--w--");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(home.join("sessions").join("--other--")).unwrap();
        std::fs::write(folder.join("2026-10-27T09-00-00-000Z_aaaa1111.jsonl"), "twelve bytes").unwrap();
        std::fs::write(folder.join("2026-10-27T09-00-00-000Z_zzaaaa1111.jsonl"), "another").unwrap();
        match find_file(&home, "aaaa1111") {
            FileFact::Found { path, bytes, written } => {
                assert!(path.ends_with("2026-10-27T09-00-00-000Z_aaaa1111.jsonl"), "{path}");
                assert_eq!(bytes, 12);
                assert!(written.is_some());
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(find_file(&home, "aaaa"), FileFact::Missing, "a part of an id is not the id");
        assert_eq!(find_file(&home, ""), FileFact::Missing);
        assert_eq!(find_file(&home, "../x"), FileFact::Missing);
        assert_eq!(find_file(&home, "a/b"), FileFact::Missing);
        assert_eq!(find_file(&home.join("nowhere"), "aaaa1111"), FileFact::Missing, "no folder of sessions is no file");
    }

    #[test]
    fn the_usage_says_the_context_and_the_cost_and_where_the_limits_are() {
        let usage = Usage { used: 42_000, size: 200_000, cost: Some(Cost { amount: 0.31, currency: "USD".into() }) };
        let props = usage_props(Some(&usage), ScreenWay::Button, false);
        assert_eq!(
            said(&props),
            ["Context: 21% of 200k", "In the context: 42,000 tokens", "Window: 200,000 tokens", "Left: 158,000 tokens (79%)", "Cost so far: $0.31"]
        );
        assert_eq!(props.note, usage_note(ScreenWay::Button));
        assert!(props.note.contains("/usage") && props.note.contains("Terminal icon"));
        assert_eq!(props.actions.iter().map(|action| action.what).collect::<Vec<_>>(), [Do::Ask, Do::Close]);
    }

    #[test]
    fn the_usage_has_a_button_for_the_breakdown_only_where_omp_has_one_to_be_asked_for() {
        let usage = Usage { used: 42_000, size: 200_000, cost: None };
        let with = usage_props(Some(&usage), ScreenWay::Button, true);
        assert_eq!(with.actions.iter().map(|action| action.what).collect::<Vec<_>>(), [Do::AskContext, Do::Ask, Do::Close], "the breakdown first, then omp's own words on /usage");
        assert_eq!(with.actions[0].label, "Context breakdown");
        assert!(with.actions[0].off.is_none(), "it is never a button that is drawn and does nothing");
        assert_eq!(said(&with), said(&usage_props(Some(&usage), ScreenWay::Button, false)), "the table is the same: the parts are omp's words, not rows that the window makes up");
        // Without the button the window is what it was, and the button of omp's `/usage` is still the one before Close.
        let without = usage_props(Some(&usage), ScreenWay::Button, false);
        assert_eq!(without.actions.iter().map(|action| action.what).collect::<Vec<_>>(), [Do::Ask, Do::Close]);
    }

    #[test]
    fn a_context_with_no_window_and_a_full_one_are_said_without_a_wrong_figure() {
        let no_window = usage_props(Some(&Usage { used: 5_000, size: 0, cost: None }), ScreenWay::Button, false);
        assert_eq!(said(&no_window), ["In the context: 5,000 tokens"], "no window is no percent, and no figure for what is left");
        let over = usage_props(Some(&Usage { used: 210_000, size: 200_000, cost: Some(Cost { amount: 0.0, currency: "USD".into() }) }), ScreenWay::Button, false);
        assert!(said(&over).contains(&"Left: 0 tokens (0%)".to_string()), "{:?}", said(&over));
        assert!(!said(&over).iter().any(|line| line.starts_with("Cost")), "a cost of nothing is not a line");
    }

    #[test]
    fn a_window_that_is_nearly_full_is_not_said_to_be_full_and_what_is_left_of_it_is_not_said_to_be_nothing() {
        let said_of = |used| said(&usage_props(Some(&Usage { used, size: 200_000, cost: None }), ScreenWay::Button, false));
        let near = said_of(199_300);
        assert!(near.contains(&"Context: 99% of 200k".to_string()) && near.contains(&"Left: 700 tokens (<1%)".to_string()), "{near:?}");
        let full = said_of(200_000);
        assert!(full.contains(&"Context: 100% of 200k".to_string()) && full.contains(&"Left: 0 tokens (0%)".to_string()), "{full:?}");
        let half = said_of(100_000);
        assert!(half.contains(&"Left: 100,000 tokens (50%)".to_string()), "{half:?}");
    }

    #[test]
    fn a_usage_that_omp_has_not_told_is_a_table_with_the_reason_and_not_an_empty_window() {
        let props = usage_props(None, ScreenWay::Button, false);
        assert!(props.items.is_empty());
        assert_eq!(props.empty, NO_USAGE);
        assert!(!props.note.is_empty());
    }

    fn job(id: &str, agent: &str, task: &str, status: AgentStatus, detached: bool) -> Subagent {
        Subagent { id: id.into(), agent: agent.into(), task: task.into(), status, detached, ..Subagent::default() }
    }

    #[test]
    fn the_jobs_are_listed_with_how_they_do_and_whether_they_run_in_the_background() {
        let props = jobs_props(&[
            job("j1", "explore", "find the callers", AgentStatus::Running, true),
            job("j2", "task", "", AgentStatus::Completed, false),
            Subagent { id: "j3".into(), status: AgentStatus::Failed, description: "check the   docs\nonce more".into(), ..Subagent::default() },
        ], ScreenWay::Button);
        assert_eq!(
            said(&props),
            [
                "find the callers: Running \u{b7} explore, in the background",
                "task: Done \u{b7} task, part of a task",
                "check the docs once more: Failed \u{b7} part of a task",
            ]
        );
        assert_eq!(props.items.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(), ["j1", "j2", "j3"]);
        assert_eq!(props.note, jobs_note(ScreenWay::Button));
    }

    #[test]
    fn no_jobs_is_a_table_that_says_so_and_says_where_omps_own_list_is() {
        let props = jobs_props(&[], ScreenWay::Button);
        assert!(props.items.is_empty());
        assert_eq!(props.empty, NO_JOBS);
        assert!(props.note.contains("/jobs") && props.note.contains("Terminal icon"));
    }

    #[test]
    fn a_job_with_a_long_name_is_cut_whole_and_a_great_many_are_not_all_listed() {
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
        let long = format!("{}{family}", "w".repeat(59));
        let props = jobs_props(&[job("j1", "task", &long, AgentStatus::Pending, false)], ScreenWay::Button);
        assert_eq!(props.items[0].label, "w".repeat(59), "the family of emoji does not fit in the 60 letters whole, so none of it is kept");
        let many: Vec<Subagent> = (0..500).map(|n| job(&format!("j{n}"), "task", "t", AgentStatus::Running, true)).collect();
        assert_eq!(jobs_props(&many, ScreenWay::Button).items.len(), super::super::picker::MOST_ROWS);
    }

    #[test]
    fn the_keys_window_says_that_omps_keys_are_omps_own_and_where_to_see_them_and_has_only_close() {
        let props = hotkeys_props(ScreenWay::Button);
        assert_eq!(props.title, "Keys of omp");
        assert!(said(&props)[1].contains("Terminal icon") && said(&props)[1].contains("/hotkeys"));
        assert!(said(&props)[2].contains("ctrl+r") && said(&props)[2].contains("Escape twice"));
        assert_eq!(props.note, HOTKEYS_NOTE);
        assert_eq!(props.actions.iter().map(|action| action.what).collect::<Vec<_>>(), [Do::Close], "omp does not answer /hotkeys in a Thread: nothing to ask");
        assert!(!Kind::Hotkeys.has_own_words() && Kind::Session.has_own_words() && Kind::Usage.has_own_words() && Kind::Jobs.has_own_words());
    }

    #[test]
    fn the_sheet_lists_every_row_of_every_table_because_each_has_the_group_that_rows_are_listed_through() {
        let found = FileFact::Found { path: "/p".into(), bytes: 1, written: None };
        let tables = [
            session_props(&facts(Some("a"), &found), now()),
            usage_props(Some(&Usage { used: 1, size: 10, cost: None }), ScreenWay::Button, false),
            jobs_props(&[job("j1", "task", "t", AgentStatus::Running, true), job("j2", "task", "u", AgentStatus::Failed, false)], ScreenWay::Button),
            hotkeys_props(ScreenWay::Button),
        ];
        for props in tables {
            let listed = super::super::picker::shown(&props, "");
            assert_eq!(listed.count, props.items.len(), "{}: {:?}", props.title, listed.lines);
            assert!(listed.count > 0, "{}", props.title);
        }
    }

    #[test]
    fn a_window_is_known_by_the_name_of_its_sheet_and_none_else_is() {
        for kind in [Kind::Session, Kind::Usage, Kind::Jobs, Kind::Hotkeys] {
            assert_eq!(Kind::of(kind.name()), Some(kind));
            assert_eq!(kind.name(), format!("omp-{}", kind.command()));
        }
        assert_eq!(Kind::of("omp-tree"), None);
        assert_eq!(Kind::of(""), None);
    }

    #[test]
    fn the_three_windows_name_the_way_to_omps_own_screen_as_the_window_names_it_now_and_never_an_icon_that_is_hidden() {
        let (ways, key) = ([ScreenWay::Button, ScreenWay::Key("\u{2303}\u{2318}T"), ScreenWay::Palette], "\u{2303}\u{2318}T");
        for way in ways {
            let (usage, jobs, keys) = (usage_props(None, way, false), jobs_props(&[], way), hotkeys_props(way));
            let told = [usage.note.clone(), jobs.note.clone(), said(&keys)[1].clone()];
            for (words, command) in told.iter().zip(["/usage", "/jobs", "/hotkeys"]) {
                assert!(words.contains(command), "{way:?}: {words}");
                match way {
                    ScreenWay::Button => assert!(words.contains("the Terminal icon at the top of the pane"), "{words}"),
                    ScreenWay::Key(_) => assert!(words.contains(key) && !words.contains("icon"), "the key says it where the icon is hidden: {words}"),
                    ScreenWay::Palette => assert!(words.contains("Switch omp to Terminal, in the palette") && !words.contains("icon"), "{words}"),
                }
            }
        }
        // The line of a way that is not the icon is a whole sentence, as the icon's is. MENDED to the new fact: the sentence says `use the last button or omp's own screen`, not `look in`.
        assert!(jobs_props(&[], ScreenWay::Key("\u{2303}\u{2318}T")).note.ends_with("omp's own screen (\u{2303}\u{2318}T, then /jobs)."));
        assert!(usage_props(None, ScreenWay::Palette, false).note.ends_with("(Switch omp to Terminal, in the palette, then /usage)."));
    }
}
