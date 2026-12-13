//! The Automations that an agent asks for (`Request::Automation`: `cursio automation add|edit|remove`, the `automation_*` tools of `cursio mcp`), as the server judges them and carries them to the person.
//!
//! An Automation starts programs by itself, with no person at the keys, so an agent never makes one by writing the config: it ASKS, and the person says yes on a card. The server decides what only it can:
//!
//! - Who asks (`Server::arranger`: an agent's pane, a shell that an agent typed in, or the MCP server for an agent). A person's own command is told that nothing is asked, and writes the file itself.
//! - That the maker is not part of a run that an Automation started (a pane that a run began, or one that a pane of a run began): an Automation never makes another, so a loop of them cannot grow.
//! - That the change is one that the config would keep (`config_edit::apply` on a copy of the text: nothing is written), so the person is never asked to say yes to what cannot be made.
//! - That what it would start is no more than the maker may start itself (`Server::check_power`, on the line that the scheduler would type): a start by an Automation has no parent pane, so it is a person's
//!   start to the door of the server, and only here is the maker's power what holds it.
//! - That what the card shows is all of what the Automation sends: the keys of the ask are held to what the card has room for, and a text with a character that shows nothing or a control character, which the card would leave out or
//!   show as a blank, is refused, so that the card says each key whole.
//!
//! Then the question is drawn the way the questions of plugins are (`server_plugin_prompts`: one at a time, the first window that answers decides, Esc is no), with `Not now` as the row that Enter takes. The
//! file is written when a window answers yes, from the change that was judged, and not before. A card is never put over a question that is open, except one that has stood for an hour (`CARD_LASTS`: a card that
//! nobody answers must not shut the door for ever), and a question of a plugin that arrives later takes the card, as it takes any: what was asked is then lost, and the agent may ask again.

use super::*;
use super::plugin_prompts::CARD_LASTS;
use std::path::{Path, PathBuf};
use crate::config::{Config, ScheduleConfig};
use crate::config_edit::{self, Change};
use crate::plugin_proto::prompt::{PickSpec, PromptAnswer, PromptItem, PromptReason, PromptSpec};
use crate::schedule_make;
use crate::wire::{Automation, AutomationFields, REFUSED};

/// How long after it ended a run still counts as the place that its panes belong to: a run's panes are ended at twice its time limit, and the numbers of panes begin again when the server does, so an old run's seat
/// must not be taken for a pane that is only called by the same number. A run that has not ended always counts.
const RUN_COUNTS_FOR: i64 = 48 * 3600;

/// What the rows of the card are told apart by in the answer: the words are never shown.
pub(super) const YES: &str = "yes";
pub(super) const NO: &str = "no";
/// A row that says a fact of the Automation. It is no answer: taking it changes nothing, as `Not now` does.
pub(super) const FACT: &str = "fact";

/// How many characters a row of the card is wrapped at, and how many rows each fact may have before it is cut.
pub(super) const ROW: usize = 76;
const ROWS: usize = 3;

/// How much of each key an ask may carry, in characters once it is made one line: what the card has room to say whole. A prompt that is longer is the agent's to put in a file of the Project that a short one points to.
pub(super) const MOST_PROMPT: usize = ROW * ROWS - 8;
pub(super) const MOST_COMMAND: usize = 160;
pub(super) const MOST_WORD: usize = 100;

/// What a yes writes: the change, judged against the file as it was, and the file to write it to.
pub(super) struct Proposal {
    path: PathBuf,
    change: Change,
    /// What the person is told when it is done (or why it was not).
    name: String,
    verb: &'static str,
}

/// The words of a refusal.
fn refused(why: impl std::fmt::Display) -> Reply {
    Reply::Error { pane: None, message: format!("{REFUSED}{why}") }
}

/// The words of an error that is no refusal: what cannot be made, said as the config says it.
fn failed(why: impl Into<String>) -> Reply {
    Reply::Error { pane: None, message: why.into() }
}

/// The keys of the ask that are longer than the card can say whole, as the words that say which; none when all of them fit.
pub(super) fn too_long_for_the_card(what: &Automation) -> Option<String> {
    let (Automation::Add { fields, .. } | Automation::Edit { fields, .. }) = what else { return None };
    let plain = |text: &Option<String>| text.as_deref().map_or(0, |text| crate::program_status::shown(text, usize::MAX).chars().count());
    let renamed = match what {
        Automation::Edit { rename, .. } => plain(rename),
        _ => 0,
    };
    let limits = [
        ("prompt", plain(&fields.prompt), MOST_PROMPT),
        ("command", plain(&fields.command), MOST_COMMAND),
        ("name", crate::program_status::shown(what.name(), usize::MAX).chars().count().max(renamed), MOST_WORD),
        ("when", plain(&fields.when), MOST_WORD),
        ("project", plain(&fields.project), MOST_WORD),
        ("agent", plain(&fields.agent), MOST_WORD),
    ];
    limits.iter().find(|(_, length, most)| length > most).map(|(key, length, most)| {
        format!("the {key} is {length} characters, and the card that the person decides on shows {most} at most: make it shorter (a long prompt can stand in a file of the Project that a short one points to)")
    })
}

/// Whether the card shows `text` as it stands: the card shows a text made plain (`program_status::shown`: what shows nothing is left out, a control character is a space, the blanks are one), so a text with a character
/// that shows nothing, which a model reads and a person does not, or with a control character, is more than the card says. A `free` text (the prompt) may have its blanks and line breaks, which the person reads as one blank
/// each; any other key is one line with single blanks, for a command's line breaks are not blanks to the shell.
fn is_shown_as_it_stands(text: &str, free: bool) -> bool {
    let plain = crate::program_status::shown(text, usize::MAX);
    if free { plain == text.split_whitespace().collect::<Vec<_>>().join(" ") } else { plain == text }
}

/// The keys of an ask, each with its text and whether it is free text, in the order that they are looked at.
fn keys_of(fields: &AutomationFields) -> Vec<(&'static str, &str, bool)> {
    [("when", &fields.when, false), ("project", &fields.project, false), ("agent", &fields.agent, false), ("command", &fields.command, false), ("prompt", &fields.prompt, true)]
        .into_iter()
        .filter_map(|(key, text, free)| text.as_deref().map(|text| (key, text, free)))
        .collect()
}

/// The key of the ask whose text the card would not show as it stands, as the words that say which; none when each is shown whole. What the person says yes to is what is written, so what the card cannot show is refused.
pub(super) fn not_shown_as_it_stands(what: &Automation) -> Option<String> {
    let mut keys: Vec<(&'static str, &str, bool)> = vec![("name", what.name(), false)];
    match what {
        Automation::Add { fields, .. } => keys.extend(keys_of(fields)),
        Automation::Edit { rename, fields, .. } => {
            keys.extend(rename.as_deref().map(|text| ("new name", text, false)));
            keys.extend(keys_of(fields));
        }
        Automation::Remove { .. } => {}
    }
    keys.into_iter().find(|(_, text, free)| !is_shown_as_it_stands(text, *free)).map(|(key, _, free)| {
        let has = if free { "a character that shows nothing or a control character" } else { "a character that shows nothing, a control character or more than one blank in a row" };
        format!("the {key} has {has}, which the card that the person decides on cannot show as it stands: write it as plain words on one line")
    })
}

/// A text as rows of at most `width` characters, broken between words (a word that is longer is broken inside), from the text made plain: one line, with what shows nothing taken out.
pub(super) fn wrap(text: &str, width: usize) -> Vec<String> {
    let flat = crate::program_status::shown(text, usize::MAX);
    let mut rows: Vec<String> = Vec::new();
    let mut row = String::new();
    for word in flat.split(' ').filter(|word| !word.is_empty()) {
        let mut rest = word;
        while rest.chars().count() > width {
            let head = crate::graphemes::head(rest, width);
            if head.is_empty() {
                break;
            }
            if !row.is_empty() {
                rows.push(std::mem::take(&mut row));
            }
            rows.push(head.to_string());
            rest = &rest[head.len()..];
        }
        if row.is_empty() {
            row = rest.to_string();
        } else if row.chars().count() + 1 + rest.chars().count() <= width {
            row.push(' ');
            row.push_str(rest);
        } else {
            rows.push(std::mem::take(&mut row));
            row = rest.to_string();
        }
    }
    if !row.is_empty() {
        rows.push(row);
    }
    rows
}

/// `wrap`, cut after `ROWS` rows with an ellipsis at the end of the last: what the card says of what the person's own entry already says, which an ask did not set.
fn rows_of(text: &str) -> Vec<String> {
    let mut rows = wrap(text, ROW);
    if rows.len() > ROWS {
        rows.truncate(ROWS);
        if let Some(last) = rows.last_mut() {
            *last = crate::program_status::shown(&format!("{last} \u{2026}"), ROW);
        }
    }
    rows
}

/// What an entry starts, in words: `Runs sh -c 'echo hi' in ~/app`, `Starts claude in ~/app` (the words of the list in Settings, `schedule_words::what_words`, which the headless server has not).
fn starts_words(entry: &ScheduleConfig) -> String {
    let place = entry.project_dir().map(|dir| tr_f!("in {dir}", dir = dir));
    let (what, place) = if let Some(command) = entry.command_text() {
        (tr_f!("Runs {command}", command = command), place)
    } else if let Some(agent) = entry.agent_name() {
        (tr_f!("Starts {agent}", agent = agent), place)
    } else {
        (tr!("Starts nothing").to_string(), None)
    };
    [Some(what), place].into_iter().flatten().collect::<Vec<_>>().join(" ")
}

/// What an entry says, as rows of a card: when it runs (as it is written), what it starts and in which folder, and what the agent is asked.
pub(super) fn facts_of(entry: &ScheduleConfig) -> Vec<String> {
    let mut rows = rows_of(&tr_f!("When: {when}", when = entry.when));
    rows.extend(rows_of(&starts_words(entry)));
    if entry.agent_name().is_some()
        && let Some(prompt) = entry.prompt_text()
    {
        rows.extend(rows_of(&tr_f!("Prompt: {prompt}", prompt = prompt)));
    }
    rows
}

/// The question for the person: what is asked, and the rows that answer it. `now` is the entry as it will be (or, for a removal, as it is), `was` the entry that an edit changes.
pub(super) fn card_of(what: &Automation, now: &ScheduleConfig, was: Option<&ScheduleConfig>) -> PromptSpec {
    let name = crate::config::rig_word(what.name());
    let (title, yes) = match what {
        Automation::Add { .. } => (tr_f!("Make the automation “{name}”?", name = name), tr!("Make it").to_string()),
        Automation::Edit { .. } => (tr_f!("Change the automation “{name}”?", name = name), tr!("Change it").to_string()),
        Automation::Remove { .. } => (tr_f!("Remove the automation “{name}”?", name = name), tr!("Remove it").to_string()),
    };
    let mut items = vec![
        PromptItem { id: NO.into(), title: tr!("Not now").to_string(), subtitle: tr!("Nothing changes").to_string(), ..PromptItem::default() },
        PromptItem { id: YES.into(), title: yes, ..PromptItem::default() },
    ];
    let mut facts = Vec::new();
    if let Some(was) = was {
        let before = format!("{}, {}", was.when, starts_words(was));
        facts.extend(rows_of(&tr_f!("Was: {was}", was = before)).into_iter().take(2));
    }
    if let Automation::Edit { rename: Some(new), .. } = what {
        facts.push(tr_f!("Called {name} from now on", name = crate::config::rig_word(new)));
    }
    facts.extend(facts_of(now));
    items.extend(facts.into_iter().map(|title| PromptItem { id: FACT.into(), title, ..PromptItem::default() }));
    PromptSpec { title, timeout: CARD_LASTS, pick: Some(PickSpec { items, multiple: false, allow_other: false }), ..PromptSpec::default() }
}

/// Whether an answer is a yes: the one row that says it, and no other row or words.
pub(super) fn is_yes(answer: &PromptAnswer) -> bool {
    matches!(answer, PromptAnswer::Picked { ids, text: None } if ids.len() == 1 && ids[0] == YES)
}

/// The words that tell an agent why no card was drawn, for the reason that the draw gave.
fn no_card_words(reason: PromptReason) -> String {
    match reason {
        PromptReason::NoClient => "no window of Cursio is open to ask the person: ask again when one is".to_string(),
        PromptReason::Busy => "the person is answering another question: ask again in a minute".to_string(),
        _ => "no open window can show the person a question (a window of an older build): ask again after Cursio is opened again".to_string(),
    }
}

impl Server {
    /// `Request::Automation`: an agent asks for an Automation to be made, changed or taken out. A person's command is answered that nothing was asked. An agent's is judged (see the top of this file) and put to the
    /// person as a card in the windows; the answer says that it was asked, and the file is written only when a window says yes.
    pub(super) fn automation_asked(&self, what: Automation, from: Option<u32>, agent: bool) -> Reply {
        self.automation_asked_in(&config::config_path(), &crate::runs::path(), what, from, agent)
    }

    /// `automation_asked` for the config file at `config_file` and the history of runs at `history_file`.
    pub(super) fn automation_asked_in(&self, config_file: &Path, history_file: &Path, what: Automation, from: Option<u32>, agent: bool) -> Reply {
        let who = self.arranger(from, agent);
        if !who.by_agent {
            return Reply::Automation { by_person: true, said: String::new() };
        }
        if let Some(run) = self.run_behind(&crate::runs::load(history_file), from, &who) {
            return refused(format!("this is part of a run that the automation {} started, and an automation does not make automations: ask the person to make it", crate::config::rig_word(&run)));
        }
        if let Some(why) = too_long_for_the_card(&what).or_else(|| not_shown_as_it_stands(&what)) {
            return refused(why);
        }
        // What the config says now, and what it would say after the change: the card shows the second, and the file is not touched.
        let text = std::fs::read_to_string(config_file).unwrap_or_else(|_| config::template().into_owned());
        let current = Config::parse_keeping_the_good_keys(&text).map(|(config, _)| config).unwrap_or_default();
        let change = match schedule_make::change_of(&what, &current) {
            Ok(change) => change,
            Err(why) => return failed(why),
        };
        let after = match config_edit::apply(&text, std::slice::from_ref(&change)) {
            Ok(after) => after,
            Err(why) => return failed(why),
        };
        let was = schedule_make::find(&current, what.name()).cloned();
        let name_after = match &what {
            Automation::Edit { rename: Some(new), .. } => new.as_str(),
            other => other.name(),
        };
        let now = match &what {
            Automation::Remove { .. } => was.clone(),
            _ => Config::parse(&after).ok().and_then(|config| schedule_make::find(&config, name_after).cloned()),
        };
        let Some(now) = now else { return failed("the automation would not be kept by the reader of the settings file") };
        // What a run of it would start is judged as the scheduler would start it: by the line it types, as the Manager of the maker.
        if !matches!(what, Automation::Remove { .. }) {
            let job = match crate::scheduler::job_for(&now, 0) {
                Ok(job) => job,
                Err(why) => return failed(why),
            };
            let start = Request::Launch(Launch { cwd: None, name: None, input: Some(job.command), parent_pane: who.manager(), idem: None });
            if let Err(message) = self.check_power(&start) {
                return Reply::Error { pane: None, message: if message.starts_with(REFUSED) { message } else { format!("{REFUSED}{message}") } };
            }
        }
        let spec = card_of(&what, &now, if matches!(what, Automation::Edit { .. }) { was.as_ref() } else { None });
        let proposal = Proposal { path: config_file.to_path_buf(), change, name: crate::config::rig_word(what.name()), verb: what.verb() };
        if let Err(reason) = self.card_open(&self.maker_name(who.root), self.next_card_number(), &spec, Some(proposal)) {
            return failed(no_card_words(reason));
        }
        let (verb, done) = match what {
            Automation::Add { .. } => ("make", "made"),
            Automation::Edit { .. } => ("change", "changed"),
            Automation::Remove { .. } => ("remove", "removed"),
        };
        Reply::Automation {
            by_person: false,
            said: format!("asked the person to {verb} the automation {}: it is {done} when they say yes on the card in the window (`cursio automation list` shows what is there)", crate::config::rig_word(what.name())),
        }
    }

    /// What the card calls the one that asks: the name of its pane, or what runs in it, or the word for an agent that has none.
    fn maker_name(&self, root: Option<u32>) -> String {
        let pane = root.and_then(|root| self.pane(root));
        let named = pane.as_ref().and_then(|pane| {
            let inner = lock(&pane.inner);
            inner.name.clone().filter(|name| !name.trim().is_empty()).or_else(|| Some(inner.process.clone()).filter(|process| !process.trim().is_empty()))
        });
        named.unwrap_or_else(|| tr!("an agent").to_string())
    }

    /// The name of the Automation whose run the caller belongs to, if it does: a pane that a run of the history began and is there still, or a pane that one of those began, in any depth. The caller is the pane it
    /// runs in, and the agent whose hands a plain shell is. The seats of another computer are not panes of this server.
    fn run_behind(&self, history: &[crate::runs::Run], from: Option<u32>, who: &super::arranging::Arranger) -> Option<String> {
        let mine: Vec<u32> = [from, who.root].into_iter().flatten().collect();
        let parents: std::collections::HashMap<u32, Option<u32>> = lock(&self.panes).values().map(|pane| (pane.id, pane.parent())).collect();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
        seat_of_a_run(history, now, &mine, &parents)
    }

    /// A window answered the question that the server asked for itself: a yes writes the change that was judged, with the config as it is by then (a change that the file no longer allows is not made, and the person is told). Any other answer
    /// writes nothing.
    pub(super) fn automation_answered(&self, proposal: &Proposal, answer: &PromptAnswer) {
        if !is_yes(answer) {
            return;
        }
        let said = match config_edit::save_in(&proposal.path, std::slice::from_ref(&proposal.change)) {
            Ok(_) => match proposal.verb {
                "add" => tr_f!("The automation “{name}” is made", name = proposal.name),
                "edit" => tr_f!("The automation “{name}” is changed", name = proposal.name),
                _ => tr_f!("The automation “{name}” is removed", name = proposal.name),
            },
            Err(why) => tr_f!("The automation “{name}” was not changed: {why}", name = proposal.name, why = why),
        };
        let title = tr!("Automation").to_string();
        let _ = self.banner(&said, Some(&title), None);
    }
}

/// The name of the Automation whose seat is one of `mine`, or whose seat is above one of them in the family of panes (`parents`: each pane and the pane that started it), for the runs that still count at `now` (`RUN_COUNTS_FOR`). The climb
/// is bounded by the number of panes, so a family that loops on itself ends.
pub(super) fn seat_of_a_run(history: &[crate::runs::Run], now: i64, mine: &[u32], parents: &std::collections::HashMap<u32, Option<u32>>) -> Option<String> {
    let counting = history.iter().filter(|run| run.finished.is_none() || run.at().saturating_add(RUN_COUNTS_FOR) >= now);
    let seats: Vec<(u32, &str)> = counting.flat_map(|run| run.seats.iter().filter(|seat| seat.machine.is_none()).map(move |seat| (seat.pane, run.schedule.as_str()))).collect();
    for start in mine {
        let mut at = Some(*start);
        let mut steps = 0;
        while let Some(pane) = at {
            if let Some((_, schedule)) = seats.iter().find(|(seat, _)| *seat == pane) {
                return Some((*schedule).to_string());
            }
            steps += 1;
            if steps > parents.len() + 1 {
                break;
            }
            at = parents.get(&pane).copied().flatten();
        }
    }
    None
}
