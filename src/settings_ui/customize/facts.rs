//! What the page knows of its things without drawing them: how many of a kind there are under what is narrowed (the numbers of the tabs and of the agents' chips), and how one agent stands with one
//! thing (the line of the agent in the open thing, the one word of a row when the list is narrowed to that agent, and the faults that the list says at a glance). Nothing here draws or writes, so the
//! tests at the foot ask it with no window: a thing of the library, an agent's own, one that an agent reads from another's folder, a kind that an agent has none of.

use super::*;

/// What narrows the list: the places that are ticked, the agent that was chosen and the words that were typed. Every number on the page is made under it, so that a tab says how many things
/// the list under it would show, and a search that finds nothing on this tab says where it does find something.
#[derive(Clone, Debug)]
pub(super) struct Look {
    pub ticks: Ticks,
    pub only: Option<VendorId>,
    pub query: String,
}

impl Look {
    /// The things of a kind that a person sees: the places that are ticked, the agent that is chosen, and what the search says.
    pub(super) fn rows<'a>(&self, list: &'a Customize, sort: Sort) -> Vec<Thing<'a>> {
        self.rows_for(list, sort, self.only)
    }

    /// The same for one agent whatever the list is narrowed to, or for all of them: what a chip of an agent says before it is pressed.
    pub(super) fn rows_for<'a>(&self, list: &'a Customize, sort: Sort, agent: Option<VendorId>) -> Vec<Thing<'a>> {
        list.rows_where(sort, |entry| self.ticks.has(entry.scope) && agent.is_none_or(|agent| entry.readers.contains(&agent)))
            .into_iter()
            .filter(|row| said_in(&row.name, &row.about, &self.query))
            .collect()
    }

    /// The number that the tab of a kind carries: how many things it holds under what is narrowed. Nothing for a kind that no agent here is read for: a count of none would say
    /// that there is nothing, when Cursio has not looked. A kind that is read and has none says so with a 0.
    pub(super) fn tab_count(&self, list: &Customize, sort: Sort) -> Option<usize> {
        list.here
            .iter()
            .any(|agent| agent.spec().customize.cell(sort).standing() == Standing::Reads)
            .then(|| self.rows_for(list, sort, self.only).len())
    }

    /// The number on the chip of an agent: what it reads of this kind under the places and the words (not under the agent that is chosen, which would make every other chip say 0).
    /// Nothing for an agent that has none of the kind or that Cursio does not read for it.
    pub(super) fn agent_count(&self, list: &Customize, sort: Sort, agent: VendorId) -> Option<usize> {
        (agent.spec().customize.cell(sort).standing() == Standing::Reads).then(|| self.rows_for(list, sort, Some(agent)).len())
    }
}

/// How one agent stands with one thing: what its line says, and which group of the open thing it is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Line {
    /// The agent has none of this kind at all.
    HasNoKind,
    /// The agent has this kind and Cursio does not read it.
    NotRead,
    /// A thing of Cursio's own (its tools, its hooks, its skill): whether the agent has it, and what its files say of it when they say more.
    Cursios { has: bool, note: Option<String> },
    /// A thing of the library with a link that Cursio made in the agent's own folder.
    Linked,
    /// A thing of the library that the agent reads from another agent's folder (or from one that belongs to no agent), with no link of its own.
    ReadsLibrary(Option<VendorId>),
    /// A thing of the library that was not given to the agent, and that it can be given.
    NotGiven,
    /// A thing of the library, and the agent has its own with that name: Cursio does not write over it.
    Conflict,
    /// The agent's own thing, in its own folder.
    Own,
    /// A thing that is another's own, which this agent reads from that agent's folder (or from one that belongs to no agent).
    Reads(Option<VendorId>),
    /// The agent does not have it, and nothing here can give it.
    Lacks,
}

/// The groups of the open thing, in the order that they are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Group {
    /// What is wrong: a conflict, a file that cannot be read.
    Look,
    Has,
    Could,
    Without,
}

impl Line {
    /// Whether the agent has the thing, by what its folders hold or what it reads.
    pub(super) fn has(&self) -> bool {
        match self {
            Line::Cursios { has, .. } => *has,
            Line::Linked | Line::ReadsLibrary(_) | Line::Own | Line::Reads(_) => true,
            Line::HasNoKind | Line::NotRead | Line::NotGiven | Line::Conflict | Line::Lacks => false,
        }
    }

    /// The group of the line. A thing that is wrong comes first wherever it would stand otherwise (`broken`: its own file could not be read).
    pub(super) fn group(&self, broken: bool) -> Group {
        match self {
            _ if broken => Group::Look,
            Line::Conflict => Group::Look,
            Line::NotGiven => Group::Could,
            line if line.has() => Group::Has,
            _ => Group::Without,
        }
    }

    /// The one button of the line, which is the state it can go to: a link Cursio made can be taken back, a thing that is not given can be given. A thing that an agent reads from
    /// another agent's folder can be given too (a link of its own), which the button's tip says.
    pub(super) fn can(&self) -> Option<Has> {
        match self {
            Line::Linked => Some(Has::Installed),
            Line::NotGiven | Line::ReadsLibrary(_) => Some(Has::Not),
            _ => None,
        }
    }
}

/// Whose folder an agent reads a thing from, when it does not have it in its own: `Some(None)` for a folder that belongs to no agent (`~/.agents/skills`, the library).
fn reads_from(row: &Thing<'_>, agent: VendorId) -> Option<Option<VendorId>> {
    row.entries.iter().find(|entry| entry.readers.contains(&agent) && entry.agent != Some(agent)).map(|entry| entry.agent)
}

/// How `agent` stands with `row`. `library` is what the library says of the thing and the agent (`SettingsView::library_state_of`), where the thing is a skill or a server of the library
/// that the agent is one of those given to.
pub(super) fn line_of(row: &Thing<'_>, agent: VendorId, library: Option<&Has>) -> Line {
    let card = agent.spec();
    let sort = row.kind;
    let reads = row.agents.contains(&agent);
    match card.customize.cell(sort) {
        Cell::Not(_) => return Line::HasNoKind,
        Cell::Unknown => return Line::NotRead,
        Cell::Has(_) => {}
    }
    if row.source == Source::Cursio {
        let note = row.entries.iter().find(|entry| entry.agent == Some(agent)).map(|entry| entry.note.clone()).filter(|note| !note.is_empty());
        return Line::Cursios { has: reads, note };
    }
    let own = row.entries.iter().any(|entry| entry.agent == Some(agent));
    if row.source == Source::Library && matches!(sort, Sort::Skills | Sort::Servers) {
        return match library {
            Some(Has::Installed) => Line::Linked,
            Some(Has::Different(_)) => Line::Conflict,
            Some(Has::Not) if reads => Line::ReadsLibrary(reads_from(row, agent).flatten()),
            Some(Has::Not) => Line::NotGiven,
            None if reads => Line::Reads(reads_from(row, agent).flatten()),
            None => Line::Lacks,
        };
    }
    // A row that is the agent's own alone (a list narrowed to one agent leaves the library's copy out of it) stands in the way of the library's thing of that name as much as in the whole list:
    // the library's own check (`Has::Different`) is the one fact, whichever way the list is narrowed.
    if own && row.source == Source::Own && matches!(sort, Sort::Skills | Sort::Servers) && matches!(library, Some(Has::Different(_))) {
        return Line::Conflict;
    }
    if own {
        Line::Own
    } else if reads {
        Line::Reads(reads_from(row, agent).flatten())
    } else {
        Line::Lacks
    }
}

/// Why the agent's own file for the thing could not be read, as a clause of its own (`io_words::why`: `it is not there`, `permission was denied`): the thing is wrong, and the line says how.
pub(super) fn broken_of(row: &Thing<'_>, agent: VendorId) -> Option<String> {
    row.entries.iter().find(|entry| entry.agent == Some(agent)).and_then(|entry| match &entry.reading {
        Reading::Unreadable(why) => Some(why.clone()),
        Reading::Read => None,
    })
}

/// What is wrong with a thing, for the row to say at a glance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fault {
    /// A file of it could not be read: it is a link to nothing, it is not text.
    Broken,
    /// An agent has its own with the name of a thing of the library.
    Conflict,
}

impl Fault {
    /// The fault in one word that does not change with the language, for the page's readout.
    pub(super) fn word(self) -> &'static str {
        match self {
            Fault::Broken => "broken",
            Fault::Conflict => "conflict",
        }
    }
}

/// The fault of a thing, from the lines of the agents that are here.
pub(super) fn fault_of(lines: &[(VendorId, Line)], row: &Thing<'_>) -> Option<Fault> {
    if lines.iter().any(|(agent, _)| broken_of(row, *agent).is_some()) || row.entries.iter().any(|entry| entry.agent.is_none() && matches!(entry.reading, Reading::Unreadable(_))) {
        Some(Fault::Broken)
    } else if lines.iter().any(|(_, line)| *line == Line::Conflict) {
        Some(Fault::Conflict)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::customize::Entry;
    use crate::library_mcp::ServerSwitch;

    fn entry(name: &str, agent: Option<VendorId>, readers: &[VendorId], scope: Scope, source: Source) -> Entry {
        Entry {
            kind: Sort::Skills,
            name: name.to_string(),
            about: String::new(),
            scope,
            source,
            agent,
            readers: readers.to_vec(),
            file: None,
            stamp: (0, 0),
            reading: Reading::Read,
            note: String::new(),
            switch: ServerSwitch::None,
        }
    }

    fn row<'a>(entries: &'a [Entry]) -> Thing<'a> {
        let mut agents: Vec<VendorId> = entries.iter().flat_map(|entry| entry.readers.iter().copied()).collect();
        agents.dedup();
        Thing {
            kind: Sort::Skills,
            name: entries[0].name.clone(),
            about: String::new(),
            scopes: vec![entries[0].scope],
            source: entries.iter().map(|entry| entry.source).min().unwrap(),
            agents,
            entries: entries.iter().collect(),
        }
    }

    #[test]
    fn a_thing_of_the_library_is_linked_given_or_in_conflict_by_what_the_library_says_of_the_agent() {
        let entries = [entry("review", Some(VendorId::Claude), &[VendorId::Claude], Scope::Library, Source::Library)];
        let thing = row(&entries);
        assert_eq!(line_of(&thing, VendorId::Claude, Some(&Has::Installed)), Line::Linked);
        assert_eq!(line_of(&thing, VendorId::Codex, Some(&Has::Not)), Line::NotGiven);
        assert_eq!(line_of(&thing, VendorId::Codex, Some(&Has::Different("its own".to_string()))), Line::Conflict);
        assert_eq!(Line::Linked.can(), Some(Has::Installed));
        assert_eq!(Line::NotGiven.can(), Some(Has::Not));
        assert_eq!(Line::Conflict.can(), None, "Cursio does not write over a thing that is an agent's own");
    }

    #[test]
    fn an_agent_that_reads_anothers_folder_reads_it_and_is_not_said_to_lack_it() {
        let entries = [entry("review", Some(VendorId::Claude), &[VendorId::Claude, VendorId::Omp], Scope::Library, Source::Library)];
        let thing = row(&entries);
        // omp has no link of its own, and Claude's folder is one that it reads: not "not given", and still a thing that it can be given a link of its own for.
        let line = line_of(&thing, VendorId::Omp, Some(&Has::Not));
        assert_eq!(line, Line::ReadsLibrary(Some(VendorId::Claude)));
        assert!(line.has() && line.group(false) == Group::Has);
        assert_eq!(line.can(), Some(Has::Not));
        // An agent's own thing is read the same way, and its owner has it as its own.
        let own = [entry("pdf", Some(VendorId::Claude), &[VendorId::Claude, VendorId::Omp], Scope::User, Source::Own)];
        let thing = row(&own);
        assert_eq!(line_of(&thing, VendorId::Claude, None), Line::Own);
        assert_eq!(line_of(&thing, VendorId::Omp, None), Line::Reads(Some(VendorId::Claude)));
        assert_eq!(line_of(&thing, VendorId::Codex, None), Line::Lacks);
        assert_eq!(Line::Lacks.group(false), Group::Without);
    }

    #[test]
    fn a_kind_that_an_agent_has_none_of_or_that_is_not_read_says_so_before_anything_else() {
        let entries = [entry("review", Some(VendorId::Claude), &[VendorId::Claude], Scope::User, Source::Own)];
        let thing = row(&entries);
        for agent in VendorId::ALL {
            let line = line_of(&thing, agent, None);
            match agent.spec().customize.cell(Sort::Skills) {
                Cell::Not(_) => assert_eq!(line, Line::HasNoKind, "{}", agent.spec().key),
                Cell::Unknown => assert_eq!(line, Line::NotRead, "{}", agent.spec().key),
                Cell::Has(_) => assert!(!matches!(line, Line::HasNoKind | Line::NotRead), "{}", agent.spec().key),
            }
        }
    }

    #[test]
    fn what_is_wrong_comes_first_and_is_named_for_the_row() {
        let mut broken = entry("ghost", Some(VendorId::Claude), &[VendorId::Claude], Scope::User, Source::Own);
        broken.reading = Reading::Unreadable("it is not there".to_string());
        let entries = [broken];
        let thing = row(&entries);
        assert_eq!(broken_of(&thing, VendorId::Claude).as_deref(), Some("it is not there"));
        assert_eq!(broken_of(&thing, VendorId::Codex), None);
        let lines = vec![(VendorId::Claude, Line::Own), (VendorId::Codex, Line::Lacks)];
        assert_eq!(fault_of(&lines, &thing), Some(Fault::Broken));
        assert_eq!(Line::Own.group(true), Group::Look, "a broken file is looked at before what is fine");
        // A thing of the library that an agent has its own copy of is a conflict, and a row with nothing wrong says none.
        let fine = [entry("review", None, &[], Scope::Library, Source::Library)];
        let thing = row(&fine);
        assert_eq!(fault_of(&[(VendorId::Codex, Line::Conflict)], &thing), Some(Fault::Conflict));
        assert_eq!(fault_of(&[(VendorId::Codex, Line::NotGiven)], &thing), None);
        assert!(Group::Look < Group::Has && Group::Has < Group::Could && Group::Could < Group::Without);
    }

    #[test]
    fn the_numbers_are_made_under_the_places_the_words_and_the_agent_that_are_chosen() {
        let mut list = Customize { here: vec![VendorId::Claude, VendorId::Codex], ..Customize::default() };
        let skills = Sort::Skills.index();
        list.entries[skills] = vec![
            entry("review", Some(VendorId::Claude), &[VendorId::Claude], Scope::User, Source::Own),
            entry("review", Some(VendorId::Codex), &[VendorId::Codex], Scope::User, Source::Own),
            entry("pdf", Some(VendorId::Claude), &[VendorId::Claude], Scope::User, Source::Own),
            entry("lib-only", None, &[], Scope::Library, Source::Library),
        ];
        let all = Look { ticks: Ticks::FIRST, only: None, query: String::new() };
        assert_eq!(all.tab_count(&list, Sort::Skills), Some(3), "one name in two folders is one thing");
        assert_eq!(all.agent_count(&list, Sort::Skills, VendorId::Claude), Some(2));
        assert_eq!(all.agent_count(&list, Sort::Skills, VendorId::Codex), Some(1));
        // The chip of an agent says what the agent reads, also while the list is narrowed to another one.
        let codex = Look { only: Some(VendorId::Codex), ..all.clone() };
        assert_eq!(codex.tab_count(&list, Sort::Skills), Some(1));
        assert_eq!(codex.agent_count(&list, Sort::Skills, VendorId::Claude), Some(2));
        // A search narrows every number, and a kind that is read and has none says 0.
        let found = Look { query: "pdf".to_string(), ..all.clone() };
        assert_eq!(found.tab_count(&list, Sort::Skills), Some(1));
        assert_eq!(all.tab_count(&list, Sort::Commands), Some(0));
        // A place that is not ticked takes its things out of every number.
        let no_library = Look { ticks: Ticks { library: false, ..Ticks::FIRST }, ..all };
        assert_eq!(no_library.tab_count(&list, Sort::Skills), Some(2));
        // An agent that has none of a kind, or that is not read for it, has no number on its chip.
        for agent in VendorId::ALL {
            let standing = agent.spec().customize.cell(Sort::Skills).standing();
            assert_eq!(no_library.agent_count(&list, Sort::Skills, agent).is_some(), standing == Standing::Reads, "{}", agent.spec().key);
        }
    }
}
