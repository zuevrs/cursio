//! The optional extension that gives a Thread of omp the breakdown of its context (`plugins::omp_context`), as the page of omp in Settings offers it: the line `Context breakdown` of the
//! frame `Cursio in omp`. It is a file of Cursio's in omp's own folder, put there only when a person asks, so the line is built on the way `Take out` already is (`take_out_look`): the first press
//! writes nothing and puts under the line what the second press would do, `Cancel` lets that go, and the second press does it. What is said before and what is done is what `cursio hooks install omp
//! --context [--dry-run]` says and does (`omp_context::command_in`), so a person who never typed that command gets the same file, after the same words, and the same recovery: `Take out` takes only a
//! file that is Cursio's, a file that is somebody else's or that a person changed is left alone and said, and where the environment selects a named profile of omp nothing is offered at all.
//!
//! The decisions are plain functions of facts (`facts`) so that a table can test them; the file is read and written through `Places`, which a test points at a folder of its own.

use super::press::Record;
use super::*;
use crate::plugins::omp_context::{self, Around, Standing};

/// How the extension stands, as the page has read it (`Breakdown::read`): one small file, read where the rows of the page are made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) struct Breakdown {
    pub standing: Standing,
    /// The named profile of omp that the environment selects: it reads its own folder of extensions and not the one that the page would put the file in.
    pub profile: Option<String>,
}

impl Breakdown {
    pub(in crate::settings_ui) fn read(places: &Places) -> Breakdown {
        Breakdown { standing: omp_context::standing_in(&places.omp_folder()), profile: places.omp_profile() }
    }
}

/// What a button of the line does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) enum Offer {
    /// No button: there is nothing to do, or nothing that Cursio may do.
    Nothing,
    /// The file is not there: put it in.
    Install,
    /// An older Cursio's file is there: put it right.
    Update,
    /// Cursio's file is there: take it out.
    TakeOut,
}

impl Offer {
    /// Whether the button writes the file or removes it.
    pub(in crate::settings_ui) fn removes(self) -> bool {
        self == Offer::TakeOut
    }
}

/// The ink of a quiet line under the title of the line: the page gives each its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) enum Tone {
    /// What the line is, in the quiet ink.
    Quiet,
    /// What is read before a press, and what a press came to: the plain ink.
    Plain,
    /// What a person has to know, in the warm ink.
    Warn,
    /// What went wrong.
    Danger,
}

/// What the line says and offers: one fact, drawn by the line and said by the dump.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) struct Facts {
    /// How it stands, in a word, or what is being done now.
    pub word: &'static str,
    /// The quiet lines under the title.
    pub says: Vec<(String, Tone)>,
    /// The button that is offered, and where `confirming` is set, the one that the press after it is.
    pub offer: Offer,
    /// What the button would do has been read and put under the line: the buttons are `Cancel` and the one that does it.
    pub confirming: bool,
}

/// What the line says of the extension and which button it offers, from how it stands (`standing`), the version of the omp that is here when it is known, what the last press of the line is
/// doing or came to, and what the first press read (`looking`: whether it takes out, and the lines).
pub(in crate::settings_ui) fn facts(breakdown: &Breakdown, version: Option<&str>, record: Option<&Record>, looking: Option<(bool, &[String])>) -> Facts {
    let going = record.and_then(|record| matches!(record.course, Course::Going(_)).then_some(record.press));
    let (stands, mut offer) = match &breakdown.standing {
        Standing::Absent => (tr!("Not installed"), Offer::Install),
        Standing::Current => (tr!("Installed"), Offer::TakeOut),
        Standing::Older => (tr!("Out of date"), Offer::Update),
        Standing::Left(_) => (tr!("Left alone"), Offer::Nothing),
    };
    // A named profile reads its own folder: the file is not put in a folder that it does not read, and the line says why there is no button.
    if breakdown.profile.is_some() {
        offer = Offer::Nothing;
    }
    let word = match going {
        Some(Press::ContextOut) => tr!("Taking out\u{2026}"),
        Some(_) => tr!("Installing\u{2026}"),
        None => stands,
    };
    if going.is_some() {
        offer = Offer::Nothing;
    }
    let confirming = offer != Offer::Nothing && looking.is_some_and(|(remove, _)| remove == offer.removes());
    let mut says = vec![(tr!("Optional. A Thread then shows what omp\u{2019}s context is made of, without being asked.").to_string(), Tone::Quiet)];
    if !confirming && let Some(version) = version.filter(|version| crate::vendors::npm_spec::is_older(version, omp_context::FIRST_WITH)) {
        says.push((tr_f!("omp {version} gives an extension no breakdown: it needs {first} or newer", version = version, first = omp_context::FIRST_WITH), Tone::Warn));
    }
    if let Some(profile) = &breakdown.profile {
        says.push((tr_f!("omp\u{2019}s profile {profile} is selected here, and it reads only its own folder of extensions: Cursio puts nothing in it", profile = profile), Tone::Warn));
        says.push((tr!("cursio hooks omp --context prints the file, to put there yourself").to_string(), Tone::Quiet));
    }
    if let Standing::Left(why) = &breakdown.standing {
        says.push((why.clone(), Tone::Warn));
    }
    if let Some(record) = record {
        match &record.course {
            Course::Failed(lines) => says.extend(lines.iter().map(|line| (line.clone(), Tone::Danger))),
            // The note of what a press that put the file in comes to is true while the file is there.
            Course::Done(Some(note)) if breakdown.standing == Standing::Current => says.push((note.clone(), Tone::Quiet)),
            Course::Going(_) | Course::Done(_) => {}
        }
    }
    if confirming && let Some((_, lines)) = looking {
        says.push((tr!("What this changes:").to_string(), Tone::Quiet));
        says.extend(lines.iter().map(|line| (line.clone(), Tone::Plain)));
    }
    Facts { word, says, offer, confirming }
}

/// What a press says it came to when the file is in: it works from the next Thread of omp, for omp reads its extensions when a session starts.
pub(in crate::settings_ui) fn put_in_note() -> String {
    tr!("Works from the next Thread of omp. A Thread that runs keeps what it began with.").to_string()
}

/// What a press that failed says first, over the lines that say why: what could not be done, with its subject first.
pub(in crate::settings_ui) fn failed(remove: bool) -> String {
    if remove { tr!("The extension could not be taken out of omp").to_string() } else { tr!("The extension could not be installed in omp").to_string() }
}

/// What the first press reads: what the second would change, said and not done, as `cursio hooks install|uninstall omp --context --dry-run` says it, without the words that a dry run ends its
/// line with (the page says that nothing was written in its own: the lines are under the line until the press that does it). A window that keeps its data apart says that it leaves the folders of the
/// agents as they are, which is what the second press would say too.
pub(in crate::settings_ui) fn look(places: &Places, around: &Around, remove: bool) -> Vec<String> {
    if places.keeps_apart() {
        return left_alone(welcome::Agent::Omp);
    }
    let (said, problem) = omp_context::command_in(if remove { "uninstall" } else { "install" }, &places.omp_folder(), true, around);
    let mut lines: Vec<String> = said
        .into_iter()
        .map(|line| line.strip_suffix(" (nothing was written)").or_else(|| line.strip_suffix(" (nothing was removed)")).unwrap_or(&line).to_string())
        .collect();
    lines.extend(problem);
    if lines.is_empty() {
        lines.push(tr!("Nothing would change.").to_string());
    }
    lines
}

/// Puts the extension in omp's folder, or takes it out (`remove`), as `cursio hooks install|uninstall omp --context` does: the note that the press carries when it went well, and the lines of what went
/// wrong (a title and then each cause) when it did not.
pub(in crate::settings_ui) fn change(places: &Places, around: &Around, remove: bool) -> Result<Option<String>, Vec<String>> {
    if places.keeps_apart() {
        return Err(std::iter::once(failed(remove)).chain(left_alone(welcome::Agent::Omp)).collect());
    }
    let (_, problem) = omp_context::command_in(if remove { "uninstall" } else { "install" }, &places.omp_folder(), false, around);
    match problem {
        Some(problem) => Err(vec![failed(remove), format!("{}: {problem}", welcome::Agent::Omp.title())]),
        None => Ok((!remove).then(put_in_note)),
    }
}
