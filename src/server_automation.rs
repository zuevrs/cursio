//! The Automations that an agent asks for (`Request::Automation`: `cursio automation add|edit|remove`, the `automation_*` tools of `cursio mcp`), as the server judges them and carries them to the person.
//!
//! An Automation starts programs by itself, with no person at the keys, so an agent never makes one by writing the config: it ASKS, and the person says yes on a card. The server decides what only it can:
//!
//! - Who asks (`Server::arranger`: an agent's pane, a shell that an agent typed in, or the MCP server for an agent). A person's own command is told that nothing is asked, and writes the file itself.
//! - That the maker is not part of a run that an Automation started (a pane that a run began, or one that a pane of a run began): an Automation never makes another, so a loop of them cannot grow. What shows it is the
//!   runs that the scheduler of this process made, which no disk can keep from being known, and the history file; a pane that neither shows to be a run's is no run's, and goes on to the person.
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

/// How long an ask waits for the person to answer the card before the agent is told that it has not been answered yet: the command line gives up on the server after fifteen seconds, so the words are told before that.
pub(super) const ANSWER_WITHIN: Duration = Duration::from_secs(10);

/// What a yes writes: the change, judged against the file as it was, and the file to write it to; and what is told of the answer.
pub(super) struct Proposal {
    path: PathBuf,
    change: Change,
    /// What the person is told when it is done (or why it was not): the name that the entry has now.
    name: String,
    verb: &'static str,
    /// The name that the entry has after the change (a rename gives it another), and when it runs, in words: what the Thread says after a yes.
    after: String,
    when: String,
    /// The pane that asked, for the line that its Thread is given when the card is answered (none: only the system is told).
    pane: Option<u32>,
    /// The entry that the card showed as being there (the one an edit changes, the one a removal takes out), and none for a make, where the name was free. A yes writes only while the file still has exactly that:
    /// a card can stand for an hour, and a change that was made meanwhile must not be written over or taken out by a person who saw the entry as it was.
    was: Option<ScheduleConfig>,
    /// Where the words for the agent go: it waits a little while for them (`ANSWER_WITHIN`) and is told that there is no answer yet when they do not come.
    told: mpsc::SyncSender<String>,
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

/// A fact of the card as ONE line, which the window wraps to its own width: cut after `ROWS` rows' worth of words with an ellipsis, as `rows_of` cuts it.
fn line_of(text: &str) -> String {
    rows_of(text).join(" ")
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

/// What an entry says, as lines of a card: when it runs (in words, as the list of Automations says it), what it starts and in which folder, and what the agent is asked.
pub(super) fn facts_of(entry: &ScheduleConfig) -> Vec<String> {
    let mut lines = vec![line_of(&tr_f!("When: {when}", when = crate::schedule_words::when_words(&entry.when))), line_of(&starts_words(entry))];
    if entry.agent_name().is_some()
        && let Some(prompt) = entry.prompt_text()
    {
        lines.push(line_of(&tr_f!("Prompt: {prompt}", prompt = prompt)));
    }
    lines
}

/// The question for the person: what is asked, who asks, and the two rows that answer it, with the facts as lines that are only read. `now` is the entry as it will be (or, for a removal, as it is), `was` the entry that an
/// edit changes, and `maker` the name of whoever asks. The title is for a window of an older build, which says `maker: title`; the placeholder says the whole of it for a window that draws the card in its own words.
pub(super) fn card_of(what: &Automation, now: &ScheduleConfig, was: Option<&ScheduleConfig>, maker: &str) -> PromptSpec {
    let name = crate::config::rig_word(what.name());
    // A name (`omp`) is said as it is written; the word for an agent that has none is the subject of the sentence here, and begins it.
    let maker = if maker == tr!("an agent") { tr!("The agent") } else { maker };
    let (title, asks, yes, sentence) = match what {
        Automation::Add { .. } => (
            tr_f!("Make the automation “{name}”?", name = name),
            tr_f!("{maker} asks to make an automation", maker = maker),
            tr!("Make it"),
            tr!("It will start by itself, with nobody at the keys"),
        ),
        Automation::Edit { .. } => (
            tr_f!("Change the automation “{name}”?", name = name),
            tr_f!("{maker} asks to change an automation", maker = maker),
            tr!("Change it"),
            tr!("It will start by itself, with nobody at the keys"),
        ),
        Automation::Remove { .. } => (
            tr_f!("Remove the automation “{name}”?", name = name),
            tr_f!("{maker} asks to remove an automation", maker = maker),
            tr!("Remove it"),
            tr!("It will not start any more"),
        ),
    };
    // The rows that answer come first, so that a window of an older build, which lists every item as a row, has `Not now` where the keys begin; a window that knows `quiet` draws the rest over them.
    let mut items = vec![
        PromptItem { id: NO.into(), title: tr!("Not now").to_string(), subtitle: tr!("Nothing changes").to_string(), ..PromptItem::default() },
        PromptItem { id: YES.into(), title: yes.to_string(), quick: true, ..PromptItem::default() },
    ];
    let mut facts = vec![sentence.to_string(), tr_f!("Name: {name}", name = name)];
    if let Some(was) = was {
        let before = format!("{}, {}", crate::schedule_words::when_words(&was.when), starts_words(was));
        facts.push(line_of(&tr_f!("Was: {was}", was = before)));
    }
    if let Automation::Edit { rename: Some(new), .. } = what {
        facts.push(tr_f!("Called {name} from now on", name = crate::config::rig_word(new)));
    }
    facts.extend(facts_of(now));
    items.extend(facts.into_iter().map(|title| PromptItem { id: FACT.into(), title, quiet: true, ..PromptItem::default() }));
    PromptSpec { title, placeholder: asks, timeout: CARD_LASTS, pick: Some(PickSpec { items, multiple: false, allow_other: false }), ..PromptSpec::default() }
}

/// Whether an answer is a yes: the one row that says it, and no other row or words.
pub(super) fn is_yes(answer: &PromptAnswer) -> bool {
    matches!(answer, PromptAnswer::Picked { ids, text: None } if ids.len() == 1 && ids[0] == YES)
}

/// The words that tell an agent why no card was drawn, for the reason that the draw gave. Each says that nothing is made and what to do.
fn no_card_words(reason: PromptReason) -> String {
    match reason {
        PromptReason::NoClient => "No window of Cursio is open to ask: ask again when one is".to_string(),
        PromptReason::Busy => "The person is answering another question and nothing is made: ask again in a minute".to_string(),
        _ => "No open window can show the person a question (a window of an older build) and nothing is made: ask again after Cursio is opened again".to_string(),
    }
}

/// `text` with its first letter small, for words that follow a colon (`Every 20 minutes` is said `every 20 minutes` in `Made the automation \u{201c}x\u{201d}: every 20 minutes`).
fn after_colon(text: &str) -> String {
    let mut letters = text.chars();
    match letters.next() {
        Some(first) => first.to_lowercase().chain(letters).collect(),
        None => String::new(),
    }
}

impl Server {
    /// `Request::Automation`: an agent asks for an Automation to be made, changed or taken out. A person's command is answered that nothing was asked. An agent's is judged (see the top of this file) and put to the
    /// person as a card in the windows; the answer says that it was asked, and the file is written only when a window says yes.
    pub(super) fn automation_asked(&self, what: Automation, from: Option<u32>, agent: bool) -> Reply {
        self.automation_asked_in(&config::config_path(), &crate::runs::path(), what, from, agent, ANSWER_WITHIN)
    }

    /// `automation_asked` for the config file at `config_file` and the history of runs at `history_file`. After the card is drawn the ask waits up to `wait` for the person's answer and tells the agent what it was; with no
    /// answer by then the agent is told that there is none yet, and what is written, if anything, is written when the person answers.
    pub(super) fn automation_asked_in(&self, config_file: &Path, history_file: &Path, what: Automation, from: Option<u32>, agent: bool, wait: Duration) -> Reply {
        let who = self.arranger(from, agent);
        if !who.by_agent {
            return Reply::Automation { by_person: true, said: String::new() };
        }
        // A history that cannot be read gives no run, and is no proof that there is none: what the scheduler made is known to it whatever the disk says (`run_behind`).
        if let Some(run) = self.run_behind(&crate::runs::load(history_file), &crate::scheduler::runs_known(history_file), from, &who) {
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
        let maker = self.maker_name(who.root);
        let spec = card_of(&what, &now, if matches!(what, Automation::Edit { .. }) { was.as_ref() } else { None }, &maker);
        let (told, heard) = mpsc::sync_channel(1);
        let proposal = Proposal {
            path: config_file.to_path_buf(),
            change,
            name: crate::config::rig_word(what.name()),
            verb: what.verb(),
            after: crate::config::rig_word(name_after),
            when: after_colon(&crate::schedule_words::when_words(&now.when)),
            pane: who.root,
            was: was.clone(),
            told,
        };
        if let Err(reason) = self.card_open(&maker, self.next_card_number(), &spec, Some(proposal)) {
            return failed(no_card_words(reason));
        }
        let said = match heard.recv_timeout(wait) {
            Ok(words) => words,
            Err(mpsc::RecvTimeoutError::Timeout) => "The person was asked and has not answered; nothing is made until they say yes: tell them to answer the card in the window (`cursio automation list` shows what is there)".to_string(),
            Err(mpsc::RecvTimeoutError::Disconnected) => "The card was taken away before the person answered it and nothing is made: ask again if it is still wanted".to_string(),
        };
        Reply::Automation { by_person: false, said }
    }

    /// What the card calls the one that asks: the agent that spoke in its pane (`omp`), else the name that the pane was given, else what runs in it, else the word for an agent that has none. A Thread's program is
    /// `cursio`, which says nothing of who asks, so it is no name.
    pub(super) fn maker_name(&self, root: Option<u32>) -> String {
        let pane = root.and_then(|root| self.pane(root));
        let (said, given, program) = pane.as_ref().map_or((None, None, None), |pane| {
            let inner = lock(&pane.inner);
            let plain = |text: Option<String>| text.filter(|text| !text.trim().is_empty());
            (plain(inner.status.as_ref().and_then(|status| status.agent.clone())), plain(inner.name.clone()), plain(Some(inner.process.clone())).filter(|process| process != "cursio"))
        });
        match (said, given, program) {
            // A pane that has a name of its own and an agent that speaks in it: both tell the person which one asks.
            (Some(said), Some(given), _) if !said.eq_ignore_ascii_case(&given) => format!("{given} ({said})"),
            (Some(name), ..) | (None, Some(name), _) | (None, None, Some(name)) => name,
            _ => tr!("an agent").to_string(),
        }
    }

    /// The name of the Automation whose run the caller belongs to, if it does: a pane that a run began and is there still, or a pane that one of those began, in any depth. The caller is the pane it runs in, and the agent
    /// whose hands a plain shell is. The runs are those of the history file (`file`) and those that the scheduler of this process made (`known`), as `runs_to_go_by` takes them. The seats of another computer are not
    /// panes of this server.
    fn run_behind(&self, file: &[crate::runs::Run], known: &[crate::runs::Run], from: Option<u32>, who: &super::arranging::Arranger) -> Option<String> {
        let mine: Vec<u32> = [from, who.root].into_iter().flatten().collect();
        let panes: Vec<Arc<Pane>> = lock(&self.panes).values().cloned().collect();
        let parents: std::collections::HashMap<u32, Option<u32>> = panes.iter().map(|pane| (pane.id, pane.parent())).collect();
        // What the panes that the lines of the file give a seat to are called, asked of those panes alone and with no other lock held while each pane's is taken.
        let numbered: std::collections::HashSet<u32> = file.iter().flat_map(|run| run.seats.iter().map(|seat| seat.pane)).collect();
        let names: std::collections::HashMap<u32, Option<String>> =
            panes.iter().filter(|pane| numbered.contains(&pane.id)).map(|pane| (pane.id, lock(&pane.inner).name.clone())).collect();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
        seat_of_a_run(&runs_to_go_by(file, known, &names), now, &mine, &parents)
    }

    /// A window answered the question that the server asked for itself: a yes writes the change that was judged, while the file still has the entry as the card showed it (an entry that changed meanwhile is not written over, and a change that the file no longer allows is not made: the person is told). Any other
    /// answer writes nothing. The agent that waits is told what became of its ask, and the person is told in the Thread that asked (`Reply::Banner::noted`), whichever way the answer went.
    pub(super) fn automation_answered(&self, proposal: &Proposal, answer: &PromptAnswer) {
        let done = match proposal.verb {
            "add" => "made",
            "edit" => "changed",
            _ => "removed",
        };
        let (said, told) = if is_yes(answer) && changed_since_asked(proposal) {
            // The entry is not what the card showed any more (a hand on the file, another window, another yes): the person said yes to a change of what is no longer there, so nothing is written.
            (
                tr_f!("The automation “{name}” was not changed: {why}", name = proposal.name, why = tr!("it changed after it was asked about, so ask again")),
                format!("The person said yes, but the automation {} changed after the card was drawn, so nothing is {done}: look at it again, and ask again if it is still wanted", proposal.name),
            )
        } else if is_yes(answer) {
            match config_edit::save_in(&proposal.path, std::slice::from_ref(&proposal.change)) {
                Ok(_) => (
                    match proposal.verb {
                        "add" => tr_f!("Made the automation “{name}”: {when}", name = proposal.after, when = proposal.when),
                        "edit" => tr_f!("Changed the automation “{name}”: {when}", name = proposal.after, when = proposal.when),
                        _ => tr_f!("Removed the automation “{name}”", name = proposal.name),
                    },
                    format!("The person said yes and the automation {} is {done}", proposal.after),
                ),
                Err(why) => (
                    tr_f!("The automation “{name}” was not changed: {why}", name = proposal.name, why = why),
                    format!("The person said yes, but the automation {} is not {done}: {why}", proposal.name),
                ),
            }
        } else {
            (
                match proposal.verb {
                    "add" => tr_f!("Not made: “{name}”", name = proposal.name),
                    "edit" => tr_f!("Not changed: “{name}”", name = proposal.name),
                    _ => tr_f!("Not removed: “{name}”", name = proposal.name),
                },
                format!("The person said no; nothing was {done}"),
            )
        };
        let _ = proposal.told.try_send(told);
        let title = tr!("Automation").to_string();
        // The pane that asked may be gone by the time the person answers: the words are then said on their own, as a banner of no pane.
        if matches!(self.banner_with(&said, Some(&title), proposal.pane, proposal.pane.is_some()), Reply::Error { .. }) {
            let _ = self.banner(&said, Some(&title), None);
        }
    }
}

/// Whether the file no longer has the Automation as the card showed it: changed, taken out, or (for a make) made by someone else under the same name meanwhile. A file that cannot be read has none, so it is a change.
fn changed_since_asked(proposal: &Proposal) -> bool {
    let text = std::fs::read_to_string(&proposal.path).unwrap_or_else(|_| config::template().into_owned());
    let now = Config::parse_keeping_the_good_keys(&text).map(|(config, _)| config).unwrap_or_default();
    schedule_make::find(&now, &proposal.name) != proposal.was.as_ref()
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

/// The runs that the guard goes by, from the lines of the history file (`file`) and the runs that the scheduler of this process made (`known`), with what each pane that is there is called (`names`: none for a pane that is not).
/// A run that the scheduler made is the newer word where the file has a line of the same number, and its seats are panes of this life of the server, whose numbers are no other pane's: a seat of it is its number, and
/// stays its seat when a program names its pane again (`cursio name`). A seat of a line that only the file has may carry the number of another pane now: a server that is started again counts its panes from the same
/// place, and a run that was going when it was, or ended not long before, is in the file with the numbers that its panes had. What the run called the pane is part of what the seat is (`Run::began`, and `scheduler::Held` for
/// the same reason), so such a seat whose number is a pane that is there, called something else, is no seat of that run. A pane that is not there says nothing against its number: the panes that it started may be there still.
pub(super) fn runs_to_go_by(file: &[crate::runs::Run], known: &[crate::runs::Run], names: &std::collections::HashMap<u32, Option<String>>) -> Vec<crate::runs::Run> {
    let made: std::collections::HashSet<u64> = known.iter().map(|run| run.id).collect();
    let mut runs: Vec<crate::runs::Run> = file
        .iter()
        .filter(|run| !made.contains(&run.id))
        .map(|run| {
            let mut run = run.clone();
            run.seats.retain(|seat| seat.machine.is_some() || names.get(&seat.pane).is_none_or(|name| name.as_deref().is_some_and(|name| is_called(seat, name))));
            run
        })
        .collect();
    runs.extend(known.iter().cloned());
    runs
}

/// Whether a pane that is called `name` is the one that a run gave the name of `seat`: that name, or the name as the server keeps it (`wire::tidy_name` cuts a long one, so the pane of an Automation with a long name is
/// called a part of what its run called it).
fn is_called(seat: &crate::runs::Seat, name: &str) -> bool {
    seat.name.eq_ignore_ascii_case(name) || crate::wire::tidy_name(&seat.name).is_some_and(|kept| kept.eq_ignore_ascii_case(name))
}
