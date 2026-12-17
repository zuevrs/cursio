//! What a window says of the folders that one Thread was asked to work in, from what its engine told (`reach::Told`) and from nothing else: the places that the head names after the Thread's own, and the sentences of
//! the tip of its path. A folder is named as being given only where the engine says the agent was given it; one that was held back is said with its reason and what to do, and one that was given and is no longer
//! what was given is said as a restart that is needed. A folder is never named for what a setting says.

use super::reach::{Entry, State, Status, Told, Why};
use super::store::Fault;
use super::{shown, Refused, Standing, MOST_FOLDERS};
use std::path::PathBuf;

/// The kinds of thing that the tip says, in the order that it says them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The agent has it.
    Given,
    /// The agent works in one folder, so nothing was given.
    OneFolder,
    /// The agent takes folders on the line of its program, and this run of it was begun without them.
    NotCarried,
    /// It was not where it was added when the Thread began.
    Missing,
    /// Another folder was where it was added when the Thread began.
    Changed,
    /// The disk would not let it be read when the Thread began.
    Unreadable,
    /// The disk did not answer when the Thread began.
    Slow,
    /// The list of the folders could not be read.
    NoList,
    /// The agent was given it and the Project has let it go since: it keeps it until it restarts.
    Left,
    /// The agent was given it, and another folder is at that place now.
    Replaced,
    /// The agent was given it, and it cannot be reached now.
    Away,
}

/// What the tip says of one entry, or none where it says nothing (a folder that the Project let go of before this run began is no part of the Thread: it is not named). It is the four-way status of the entry
/// (`Entry::status`) made finer by why, so that what the window says and what the engine told cannot disagree.
pub fn kind_of(entry: &Entry) -> Option<Kind> {
    match entry.status() {
        Status::Confirmed => Some(Kind::Given),
        Status::Unknown => None,
        Status::RestartNeeded(Why::Removed) => Some(Kind::Left),
        Status::RestartNeeded(_) => Some(Kind::Replaced),
        Status::Unavailable(_) if entry.state == State::Stale => Some(Kind::Away),
        Status::Unavailable(Why::Removed) => None,
        Status::Unavailable(Why::AgentTakesOne) => Some(Kind::OneFolder),
        Status::Unavailable(Why::NotCarried) => Some(Kind::NotCarried),
        Status::Unavailable(Why::Missing) => Some(Kind::Missing),
        Status::Unavailable(Why::Changed) => Some(Kind::Changed),
        Status::Unavailable(Why::Unreadable) => Some(Kind::Unreadable),
        Status::Unavailable(Why::Slow) => Some(Kind::Slow),
        Status::Unavailable(Why::NoList) => Some(Kind::NoList),
    }
}

/// The places that the head names after the Thread's own: the folders that the agent has, and the ones that it has until it restarts and that the Project let go of. Not one that another folder is at now.
pub fn head_places(told: Option<&Told>) -> Vec<PathBuf> {
    let Some(told) = told else { return Vec::new() };
    told.entries
        .iter()
        .filter(|entry| !entry.place.is_empty() && matches!(kind_of(entry), Some(Kind::Given | Kind::Left)))
        .map(|entry| PathBuf::from(&entry.place))
        .collect()
}

/// The names of the agents that take more than one folder, as the cards say it (`vendors::session_reach`).
pub fn takers() -> Vec<&'static str> {
    crate::vendors::VendorId::ALL.iter().filter(|id| crate::vendors::session_reach::of(**id).takes_folders()).map(|id| id.spec().display_name).collect()
}

/// The sentences of the tip for `told`, one for each kind of thing that is true of the Thread's folders, in a fixed order: none where the Thread asked for no folder.
pub fn tip_sentences(told: &Told) -> Vec<String> {
    let mut groups: Vec<(Kind, Vec<PathBuf>)> = Vec::new();
    for entry in &told.entries {
        let Some(kind) = kind_of(entry) else { continue };
        let place = PathBuf::from(&entry.place);
        match groups.iter_mut().find(|(has, _)| *has == kind) {
            Some((_, places)) => places.push(place),
            None => groups.push((kind, vec![place])),
        }
    }
    groups.sort_by_key(|(kind, _)| order(*kind));
    groups.into_iter().map(|(kind, places)| sentence(kind, &places)).collect()
}

fn order(kind: Kind) -> usize {
    [Kind::Given, Kind::Left, Kind::Replaced, Kind::Away, Kind::OneFolder, Kind::NotCarried, Kind::Missing, Kind::Changed, Kind::Unreadable, Kind::Slow, Kind::NoList]
        .iter()
        .position(|has| *has == kind)
        .unwrap_or(usize::MAX)
}

/// What the tip says while the Thread asked for folders and its engine has not told what it gave.
pub fn not_told_yet() -> String {
    tr!("The folders of this project are not confirmed yet").to_string()
}

fn sentence(kind: Kind, places: &[PathBuf]) -> String {
    let places: Vec<String> = places.iter().map(|place| place.to_string_lossy().into_owned()).collect();
    let names = super::place_labels(&places.iter().map(String::as_str).collect::<Vec<_>>());
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let folders = crate::firstrun::and_list(&names);
    match kind {
        Kind::Given => tr_f!("Also works in {folders}", folders = folders),
        Kind::Left => tr_f!("{folders}: taken out of this project. This Thread keeps access until it restarts", folders = folders),
        Kind::Replaced => tr_f!("{folders}: another folder is at this place now. Restart this Thread", folders = folders),
        Kind::Away => tr_f!("{folders}: cannot be reached now", folders = folders),
        Kind::OneFolder => tr_f!("{folders}: not given, this agent works in one folder. {agents} take more", folders = folders, agents = crate::firstrun::and_list(&takers())),
        Kind::NotCarried => tr_f!("{folders}: not given, the agent was started again without folders. Start a new Thread", folders = folders),
        Kind::Missing => tr_f!("{folders}: not found at the place that was chosen", folders = folders),
        Kind::Changed => tr_f!("{folders}: another folder is at this place now, so nothing was given", folders = folders),
        Kind::Unreadable => tr_f!("{folders}: could not be read", folders = folders),
        Kind::Slow => tr_f!("{folders}: no answer from the disk in time", folders = folders),
        Kind::NoList => tr!("The folders of this project could not be read").to_string(),
    }
}

/// What the page of a Project says of a folder that is not where it was chosen, in a few words, or none where it is there.
pub fn standing_note(standing: &Standing) -> Option<String> {
    match standing {
        Standing::Here(_) => None,
        Standing::Missing => Some(tr!("Not found at the place that was chosen").to_string()),
        Standing::Changed => Some(tr!("Another folder is at this place now").to_string()),
        Standing::Unreadable(why) => Some(tr_f!("This folder could not be read: {why}", why = why)),
        Standing::Slow => Some(tr!("No answer from the disk in time").to_string()),
    }
}

/// Why a folder cannot be added to a Project, and what to do.
pub fn refusal(refused: &Refused) -> String {
    match refused {
        Refused::Missing => tr!("That folder is not there").to_string(),
        Refused::Unreadable(why) => tr_f!("That folder could not be read: {why}", why = why),
        Refused::TooWide => tr!("That folder holds your home folder or is a whole disk. Choose a smaller one").to_string(),
        Refused::ProjectItself => tr!("That is the folder of this project: a Thread works in it already").to_string(),
        Refused::InsideProject => tr!("That folder is inside the folder of this project: a Thread works in it already").to_string(),
        Refused::HoldsProject => tr!("That folder holds the folder of this project, so everything beside it would be given too. Choose a smaller one").to_string(),
        Refused::Already(_) => tr!("That folder is added already").to_string(),
        Refused::InsideOther(place) => tr_f!("That folder is inside {place}, which is added already", place = shown(place)),
        Refused::HoldsOther(place) => tr_f!("That folder holds {place}, which is added already. Take that one out first", place = shown(place)),
        Refused::NotText => tr!("The name of that folder cannot be kept. Choose another").to_string(),
        Refused::TooMany => tr_f!("A project keeps up to {n} folders besides its own. Take one out first", n = MOST_FOLDERS),
        Refused::Changed => tr!("A different folder is there now. Choose it again").to_string(),
        Refused::OtherComputer => tr!("The folders of a project on another computer are kept on that computer").to_string(),
        Refused::ProjectMissing => tr!("The folder of this project is not there").to_string(),
    }
}

/// Why the folders could not be read or changed.
pub fn fault(fault: &Fault) -> String {
    match fault {
        Fault::Refused(refused) => refusal(refused),
        Fault::Newer(_) => tr!("A newer Cursio wrote the folders of the projects: they are left as they are").to_string(),
        Fault::Unreadable(why) => tr_f!("The folders of the projects could not be read: {why}", why = why),
        Fault::Disk(why) => tr_f!("The folders could not be saved: {why}", why = why),
        Fault::TooBig => tr!("The folders of the projects are too many to keep more").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_folders::reach::By;

    fn entry(place: &str, state: State, why: Option<Why>) -> Entry {
        Entry { id: format!("fld-{place}"), place: place.to_string(), state, why }
    }

    fn told(entries: Vec<Entry>) -> Told {
        Told { by: By::Request, entries }
    }

    #[test]
    fn a_folder_is_named_as_given_only_where_the_engine_says_it_was() {
        for state in [State::Given, State::Held, State::Stale] {
            for why in [None, Some(Why::Missing), Some(Why::Changed), Some(Why::Unreadable), Some(Why::Slow), Some(Why::Removed), Some(Why::AgentTakesOne), Some(Why::NotCarried), Some(Why::NoList)] {
                let one = entry("/w/web", state, why);
                let given = matches!(kind_of(&one), Some(Kind::Given));
                assert_eq!(given, state == State::Given, "{state:?} {why:?}");
                let named_in_head = !head_places(Some(&told(vec![one.clone()]))).is_empty();
                // The head names what the agent has: given, or kept until it restarts because the Project let it go. Never what was held back, and never what another folder is at.
                let has = state == State::Given || (state == State::Stale && why == Some(Why::Removed));
                assert_eq!(named_in_head, has, "{state:?} {why:?}");
            }
        }
    }

    #[test]
    fn what_the_head_names_agrees_with_what_the_window_reads_of_each_folder() {
        for (state, why) in [(State::Given, None), (State::Stale, Some(Why::Removed)), (State::Stale, Some(Why::Changed)), (State::Held, Some(Why::Missing))] {
            let one = entry("/w/web", state, why);
            let named = !head_places(Some(&told(vec![one.clone()]))).is_empty();
            let confirmed_or_kept = matches!(one.status(), Status::Confirmed | Status::RestartNeeded(Why::Removed));
            assert_eq!(named, confirmed_or_kept, "{state:?} {why:?}");
        }
    }

    #[test]
    fn a_folder_that_the_project_let_go_of_before_the_run_began_is_not_named() {
        assert_eq!(kind_of(&entry("", State::Held, Some(Why::Removed))), None);
        assert!(tip_sentences(&told(vec![entry("", State::Held, Some(Why::Removed))])).is_empty());
    }

    #[test]
    fn each_kind_of_thing_is_one_sentence_naming_every_folder_it_is_true_of() {
        let all = told(vec![
            entry("/w/web", State::Given, None),
            entry("/w/api", State::Given, None),
            entry("/w/docs", State::Held, Some(Why::Missing)),
            entry("/w/tools", State::Held, Some(Why::Missing)),
        ]);
        let sentences = tip_sentences(&all);
        assert_eq!(sentences.len(), 2, "{sentences:?}");
        assert!(sentences[0].contains("web") && sentences[0].contains("api"), "{sentences:?}");
        assert!(sentences[1].contains("docs") && sentences[1].contains("tools"), "{sentences:?}");
    }

    #[test]
    fn two_folders_of_one_name_are_told_apart_in_a_sentence() {
        let both = told(vec![entry("/front/app", State::Given, None), entry("/back/app", State::Given, None)]);
        let sentences = tip_sentences(&both);
        assert!(sentences[0].contains("/front/app") && sentences[0].contains("/back/app"), "{sentences:?}");
    }

    #[test]
    fn a_thread_that_asked_for_none_says_nothing() {
        assert!(tip_sentences(&Told::default()).is_empty());
        assert!(head_places(None).is_empty());
    }

    #[test]
    fn the_agents_that_take_more_folders_are_the_ones_whose_cards_say_so() {
        let on_cards = crate::vendors::VendorId::ALL.iter().filter(|id| crate::vendors::session_reach::of(**id).takes_folders()).count();
        assert_eq!(takers().len(), on_cards);
        assert!(on_cards > 0, "an agent that takes more folders is what the explanation sends a person to");
    }

    #[test]
    fn every_refusal_and_every_fault_says_something_and_names_what_to_do_where_there_is_something_to_do() {
        let refusals = [
            Refused::Missing,
            Refused::Unreadable("it is locked".to_string()),
            Refused::TooWide,
            Refused::ProjectItself,
            Refused::InsideProject,
            Refused::HoldsProject,
            Refused::Already("fld-x".to_string()),
            Refused::InsideOther("/w/docs".to_string()),
            Refused::HoldsOther("/w/docs".to_string()),
            Refused::NotText,
            Refused::TooMany,
            Refused::Changed,
            Refused::OtherComputer,
            Refused::ProjectMissing,
        ];
        let said: Vec<String> = refusals.iter().map(refusal).collect();
        assert!(said.iter().all(|text| text.len() > 10), "{said:?}");
        let mut alike = said.clone();
        alike.sort();
        alike.dedup();
        assert_eq!(alike.len(), said.len(), "two refusals that say the same thing cannot be told apart: {said:?}");
        assert!(refusal(&Refused::Unreadable("it is locked".to_string())).contains("it is locked"), "the disk's own words are kept");
        assert!(refusal(&Refused::InsideOther("/w/docs".to_string())).contains("/w/docs"), "the folder that stands in the way is named");
        assert!(refusal(&Refused::TooMany).contains(&MOST_FOLDERS.to_string()));
        for fault_one in [Fault::Newer(9), Fault::Unreadable("locked".to_string()), Fault::Disk("full".to_string()), Fault::TooBig, Fault::Refused(Refused::Missing)] {
            assert!(!fault(&fault_one).is_empty());
        }
    }

    #[test]
    fn a_folder_that_is_where_it_was_chosen_has_nothing_to_say_and_every_other_standing_does() {
        assert_eq!(standing_note(&Standing::Here(PathBuf::from("/w/web"))), None);
        let notes: Vec<String> = [Standing::Missing, Standing::Changed, Standing::Unreadable("locked".to_string()), Standing::Slow].iter().filter_map(standing_note).collect();
        assert_eq!(notes.len(), 4);
        assert!(notes[2].contains("locked"));
    }
}
