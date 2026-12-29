//! The look itself: which of the tasks that may be looked at (`access`) say the words, and where.
//!
//! Order is what keeps a look honest and cheap:
//!
//! 1. The tasks come in already judged, so nothing of a task that may not be looked at is ever matched, counted or cut into a sentence. The index is the one thing that is asked here too: a task whose
//!    Thread it has, in a folder where another account keeps its Threads, is left out by the same rule (`access::Kept`).
//! 2. The filters (assistant id, Project id) are applied to the tasks, before one word of one is read. A preview that was taken back and made again is left out the same way, for the one that stands in
//!    its place is the task (`assistant_tasks::replaced`): it is judged among the tasks that may be looked at and no others, so that a task that may not be looked at (whatever it was made under)
//!    never takes another out of a look, and nothing in what a look gives tells that one is there.
//! 3. A task is looked at by its record first (its title, the brief that was kept, its questions and its report), which is a few lines. Its Thread is looked at through the index of the words
//!    that the one search already keeps (`session_index`): the words are turned into numbers once, a Thread that does not hold all of them is passed over by one binary search for each, and
//!    only a Thread that does is read message by message. No Thread is read from its file, no text of the index is copied (a hit cuts one sentence), and no request goes anywhere.
//! 4. What a look does is counted in what it looked at (`Limits::looked`), not in time, so it ends the same way on a slow Mac and a fast one: at that count, and when asked to stop. A look
//!    that was asked to stop gives nothing, so that nothing of a query that has moved on is ever shown.
//!
//! A task is ONE row, whatever number of places say the words (its title, the brief, the answer, the same answer that its Thread said as a message): the place that says them best, where a
//! place that is in a Thread wins a tie because it can be gone to. Two tasks that say the same words are two rows, as they are two assignments; a preview that was taken back and made again is not
//! a second one, and a task that was taken back with nothing made in its place, or that stopped some other way, is a row like any other.

use super::access::{Gated, Standing, View, product_of};
use crate::task_find::hit::{Executor, Found, Hit, Owner, Part, Place, Said, Skipped, Source, Stopped};
use super::query::Query;
use crate::assistant_tasks::record::Operation;
use crate::assistant_tasks::replaced::superseded;
use crate::assistants::record::Scope;
use crate::session_index::within::{Looking, sentence, tally};
use crate::session_index::{Index, Who, Words};
use crate::sessions::Product;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// The most rows that a look gives, the newest of what says the words first.
pub const MOST_ROWS: usize = 200;
/// The most that one look reads: a message of the index counts one, a text that is not in it counts one for each 512 bytes. At that, the look gives what it has and says so.
pub const MOST_LOOKED: usize = 200_000;

/// How much one look may do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub rows: usize,
    pub looked: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { rows: MOST_ROWS, looked: MOST_LOOKED }
    }
}

/// Where the Thread that did a task is, as far as this Computer can say.
pub(super) enum Where<'a> {
    /// No Thread was begun (the task was only asked for, or it never started).
    Nothing,
    /// The task ran on another Computer: its Thread is looked through and opened there.
    Elsewhere(&'a str),
    /// The agent is not one that sessions are kept of here.
    Unknown,
    Here(Product, &'a str),
}

pub(super) fn where_is<'a>(view: &View<'a>) -> Where<'a> {
    let Some(child) = &view.op.child else { return Where::Nothing };
    if view.standing == Standing::Elsewhere {
        return Where::Elsewhere(&view.op.host);
    }
    match product_of(&view.op.executor.agent) {
        Some(product) => Where::Here(product, &child.native),
        None => Where::Unknown,
    }
}

/// Where the Thread of each task (as `where_is` said it) is among the sessions of the index, in the order of the tasks: none for a task whose Thread is not one that the index can have, and for every
/// task where there is no index.
fn places_of(index: Option<&Index>, wheres: &[Where<'_>]) -> Vec<Option<usize>> {
    let Some(index) = index else { return vec![None; wheres.len()] };
    let asked: Vec<(Product, &str)> = wheres.iter().filter_map(|at| if let Where::Here(product, native) = at { product.keeps_files().then_some((*product, *native)) } else { None }).collect();
    let mut found_at = index.places(&asked).into_iter();
    wheres.iter().map(|at| if matches!(at, Where::Here(product, _) if product.keeps_files()) { found_at.next().flatten() } else { None }).collect()
}

/// Whether the task may be looked at for where its Thread lies: a Thread that the index has has to lie where the account of the task keeps its Threads (`View::keeps`). A task whose Thread the
/// index does not have is not judged by this: nothing there says whose the Thread is.
fn is_ours(index: Option<&Index>, view: &View<'_>, place: Option<usize>) -> bool {
    match (index, place) {
        (Some(index), Some(place)) => view.keeps(&index.record_at(place).file),
        _ => true,
    }
}

/// One place in a task that says the words, before the best of them is chosen. It borrows its text from where that is kept, so no history is copied to look at it.
struct Cand<'a> {
    part: Part,
    /// How many of the words it says themselves.
    exact: usize,
    who: Option<Who>,
    text: &'a str,
    /// For a message of the Thread: the session in the index, the place of the message among those the index keeps of it, and how many messages before it say the words too (what the
    /// Thread finds the message by).
    at: Option<(usize, usize, usize)>,
}

impl Cand<'_> {
    /// What wins a tie: a place that can be gone to, then the result over a message over a question over the assignment.
    fn rank(&self) -> (usize, usize, usize) {
        let part = match self.part {
            Part::Answer => 3,
            Part::Reply => 2,
            Part::Question => 1,
            Part::Assignment => 0,
        };
        (self.exact, usize::from(self.at.is_some()), part)
    }
}

/// What a look carries from task to task.
struct Ctx<'a> {
    index: Option<&'a Index>,
    words: &'a Words,
    looking: Option<Looking>,
    looked: usize,
    skipped: Skipped,
}

impl Ctx<'_> {
    /// Counts a text that is not in the index.
    fn read(&mut self, text: &str) {
        self.looked += 1 + text.len() / 512;
    }
}

/// The places of the record of a task that say the words: what is in the file of the tasks, whatever the Thread says.
fn of_record<'a>(ctx: &mut Ctx<'_>, op: &'a Operation, answer: Option<&'a str>, into: &mut Vec<Cand<'a>>) {
    let mut say = |ctx: &mut Ctx<'_>, part: Part, text: &'a str| {
        ctx.read(text);
        if let Some(exact) = tally(ctx.words, text) {
            into.push(Cand { part, exact, who: None, text, at: None });
        }
    };
    say(ctx, Part::Assignment, &op.title);
    if let Some(brief) = &op.packet.text {
        say(ctx, Part::Assignment, brief);
    }
    for ask in &op.asks {
        say(ctx, Part::Question, &ask.text);
    }
    // More that the assistant asked for, for as long as the record keeps the words: once the Thread has the message it says them itself, as a message of its own.
    for follow in &op.follows {
        if let Some(text) = &follow.text {
            say(ctx, Part::Assignment, text);
        }
    }
    if let Some(text) = answer {
        say(ctx, Part::Answer, text);
    }
}

/// The places of the Thread of a task that say the words: its first message is what the assistant asked for, and the best of the others is a reply. Only a Thread that the index has, whose file
/// is still there, and that holds every word somewhere is read at all.
fn of_thread<'a, 'idx: 'a>(ctx: &mut Ctx<'idx>, place: usize, into: &mut Vec<Cand<'a>>) {
    let (Some(index), Some(looking)) = (ctx.index, ctx.looking.as_ref()) else { return };
    if !index.may_say(place, looking) {
        return;
    }
    let record = index.record_at(place);
    // Keep the task record searchable when its indexed reply is stale.
    if !record.file.symlink_metadata().is_ok_and(|meta| {
        meta.is_file() && meta.len() == record.len && crate::session_index::stamp_of(&meta) == record.stamp
    }) {
        ctx.skipped.not_read += 1;
        return;
    }
    let mut first = 0;
    if let Some(brief) = record.messages.first().filter(|said| said.who == Who::You) {
        first = 1;
        ctx.read(&brief.text);
        if let Some(exact) = tally(ctx.words, &brief.text)
            && visible_message(&brief.text)
        {
            into.push(Cand { part: Part::Assignment, exact, who: None, text: &brief.text, at: Some((place, 0, 0)) });
        }
    }
    let looking = ctx.looking.as_ref().expect("checked above");
    let Some(found) = index.best_in(place, first, looking, &mut ctx.looked) else { return };
    if visible_message(found.text) {
        into.push(Cand { part: Part::Reply, exact: found.exact, who: Some(found.who), text: found.text, at: Some((place, found.message, found.nth)) });
        return;
    }
    // A hidden reply can outrank an earlier public prefix match. Scan once
    // on this exceptional path, counting even hidden occurrences for the jump.
    let mut nth = 0;
    let mut best: Option<Cand<'a>> = None;
    for (message, said) in record.messages.iter().enumerate() {
        ctx.looked += 1;
        let Some(exact) = tally(ctx.words, &said.text) else { continue };
        if message >= first && best.as_ref().is_none_or(|old| exact > old.exact) && visible_message(&said.text) {
            best = Some(Cand { part: Part::Reply, exact, who: Some(said.who), text: &said.text, at: Some((place, message, nth)) });
            if exact == ctx.words.list().len() {
                break;
            }
        }
        nth += 1;
    }
    into.extend(best);
}

fn visible_message(text: &str) -> bool {
    // The preview normalizes line endings. Whitespace alone must not
    // prevent a jump to the unchanged original.
    super::history::searchable_report(text).lines().eq(text.lines())
}

/// The name of the last folder of a path, or the whole path where it has none.
fn folder_name(root: &str) -> String {
    Path::new(root).file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_else(|| root.to_string())
}

fn owner_of(view: &View<'_>) -> Owner {
    let assistant = view.assistant;
    let own = match &assistant.scope {
        Scope::Personal => None,
        Scope::Project { project } => assistant.allowed.iter().find(|allowed| &allowed.project == project).map(|allowed| folder_name(&allowed.root)),
    };
    Owner {
        id: assistant.id.to_string(),
        name: assistant.name.clone(),
        personal: matches!(assistant.scope, Scope::Personal),
        own_project: own,
        computer: assistant.host.clone(),
        clash: false,
    }
}

fn place_of(view: &View<'_>) -> Place {
    let root = view.assistant.allowed.iter().find(|allowed| allowed.project == view.op.project).map_or(view.op.folder.as_str(), |allowed| allowed.root.as_str());
    Place {
        id: view.op.project.to_string(),
        root: root.to_string(),
        name: folder_name(root),
        parent: Path::new(root).parent().map(|parent| folder_name(&parent.to_string_lossy())).unwrap_or_default(),
        computer: view.op.host.clone(),
        clash: false,
    }
}

fn executor_of(view: &View<'_>) -> Executor {
    let agent = &view.op.executor.agent;
    let name = product_of(agent).map(|product| product.name().to_string()).unwrap_or_else(|| agent.clone());
    Executor { agent: agent.clone(), name, model: view.op.executor.model.clone() }
}

/// Where a row is gone to when it is not a message: the Thread of the task, where this Computer has it.
pub(super) fn thread_source(view: &View<'_>) -> Source {
    match where_is(view) {
        Where::Here(product, native) => {
            let cwd = view.op.place.as_ref().map_or_else(|| view.op.folder.clone(), |place| place.cwd.clone());
            Source::Thread { product, id: native.to_string(), cwd, title: view.op.title.clone() }
        }
        _ => Source::Nowhere,
    }
}

/// Whether two texts are the same words, whatever the spaces and the line breaks between them.
fn same_words(a: &str, b: &str) -> bool {
    a.split_whitespace().eq(b.split_whitespace())
}

/// The row of a task for the place that says the words best.
fn row_of(ctx: &Ctx<'_>, view: &View<'_>, best: &Cand<'_>) -> Hit {
    let (line, marks) = sentence(ctx.words, best.text);
    let mut part = best.part;
    // The same words that the report holds, said again as a message of the Thread, are the answer and not a reply: one task, one row, with the name of the place that it is told in first.
    if part == Part::Reply && view.op.report.as_ref().is_some_and(|report| same_words(&report.text, best.text)) {
        part = Part::Answer;
    }
    let source = match (best.at, ctx.index) {
        (Some((place, message, nth)), Some(index)) => {
            // The hit is made where every hit is (`session_index::Hit::new`), so that the one search and the tasks of assistants say the same of a message.
            let record = index.record_at(place);
            Source::Message(Box::new(crate::session_index::Hit::new(record, message, nth, line.clone(), marks.clone(), ctx.words.clone())))
        }
        _ => thread_source(view),
    };
    Hit {
        task: view.op.id.to_string(),
        owner: owner_of(view),
        project: place_of(view),
        executor: executor_of(view),
        part,
        who: best.who.filter(|_| part == Part::Reply),
        sentence: line,
        marks,
        at: view.op.changed,
        source,
        words: Some(ctx.words.clone()),
    }
}

/// The row of a task in a list that is made by filters alone: its title.
fn listed(view: &View<'_>) -> Hit {
    Hit {
        task: view.op.id.to_string(),
        owner: owner_of(view),
        project: place_of(view),
        executor: executor_of(view),
        part: Part::Assignment,
        who: None,
        sentence: view.op.title.lines().next().unwrap_or_default().to_string(),
        marks: Vec::new(),
        at: view.op.changed,
        source: thread_source(view),
        words: None,
    }
}

/// Marks the owners and the Projects of the rows that cannot be told apart by their names: two of the same name, which are two.
fn tell_apart(hits: &mut [Hit]) {
    let key = |name: &str| crate::assistants::names::key(name);
    let mut owners: Vec<(String, String)> = hits.iter().map(|hit| (key(&hit.owner.name), hit.owner.id.clone())).collect();
    owners.sort();
    owners.dedup();
    let mut places: Vec<(String, String)> = hits.iter().map(|hit| (key(&hit.project.name), hit.project.id.clone())).collect();
    places.sort();
    places.dedup();
    let twice = |all: &[(String, String)], name: &str| {
        let first = all.partition_point(|(each, _)| each.as_str() < name);
        all.get(first + 1).is_some_and(|(each, _)| each == name)
    };
    for hit in hits.iter_mut() {
        hit.owner.clash = twice(&owners, &key(&hit.owner.name));
        hit.project.clash = twice(&places, &key(&hit.project.name));
    }
}

/// What a look gives when it was asked to stop: nothing, for what it had found belongs to a query that has moved on.
pub(super) fn stopped() -> Found {
    Found { stopped: Some(Stopped::Asked), ..Found::default() }
}

/// Looks through the tasks of `gated` that `query` lets through, for its words, and gives one row for each that says them. Without words it lists the tasks that the filters let through.
///
/// `index` is the index of the words that the one search keeps (none where that search is off or not ready): the Threads of tasks are looked through by it and by nothing else. `stop` is
/// looked at between tasks.
pub fn search(gated: &Gated, index: Option<&Index>, query: &Query, limits: &Limits, stop: &AtomicBool) -> Found {
    search_where(gated, index, query, limits, stop, |_| true, |_, _| true)
}

/// The Bots lens takes literal words. Apply its exact owner and Project pairs
/// before ranking or counting, even when two bots have the same display name.
pub fn completed(gated: &Gated, index: Option<&Index>, words: Words, limits: &Limits, stop: &AtomicBool,
    permits: impl Fn(&Operation) -> bool) -> Found {
    use super::query::Only;
    let query = Query { words: Some(words), assistants: Only::Any, projects: Only::Any, said: Said::Nothing };
    search_where(gated, index, &query, limits, stop, |op| {
        op.phase.is_ended() && op.host.is_empty() && op.caller.host.is_empty() && permits(op)
    }, |op, record| {
        // A provider id can also occur in a different Project. Never look
        // through its indexed messages, even if both use the same login.
        let cwd = op.place.as_ref().map_or(op.folder.as_str(), |place| place.cwd.as_str());
        Path::new(&record.cwd) == Path::new(cwd) && op.child.as_ref().is_some_and(|child| child.native == record.id)
    })
}

fn search_where(gated: &Gated, index: Option<&Index>, query: &Query, limits: &Limits, stop: &AtomicBool,
    permits: impl Fn(&Operation) -> bool, same_project: impl Fn(&Operation, &crate::session_index::Record) -> bool) -> Found {
    if stop.load(Ordering::Relaxed) {
        return stopped();
    }
    let mut found = Found::default();
    if let Some(why) = gated.unreadable() {
        found.said = Said::Unreadable(why);
        return found;
    }
    if !gated.has_assistants() {
        found.said = Said::NoAssistants;
        return found;
    }
    if query.words.is_none() && query.said == Said::TooShort {
        // Words that are too short ask for nothing, and are not taken for a list of everything.
        found.said = Said::TooShort;
        return found;
    }
    let views: Vec<View<'_>> = gated.views().into_iter().filter(|view| permits(view.op) && query.assistants.admits(&view.assistant.id) && query.projects.admits(&view.op.project)).collect();
    let wheres: Vec<Where<'_>> = views.iter().map(where_is).collect();
    let places = places_of(index, &wheres);
    // A task whose Thread lies where another account keeps its Threads is that account's, whatever its record says of the account: it is left out like a task that the gate left out, in a list as
    // in a look for words, and nothing is said of it.
    let ours: Vec<bool> = views.iter().zip(&places).map(|(view, place)| {
        is_ours(index, view, *place) && index.zip(*place).is_none_or(|(index, at)| same_project(view.op, index.record_at(at)))
    }).collect();
    // A preview that was taken back and made again is no task of its own: the one that stands in its place is the row, in a list as in a look for words. It is judged among the tasks that are let
    // through (by the gate, and by where the Thread lies, above) and no others, so that a task that this look would not show never takes another out of it: the earlier preview is then the row
    // that there is, and the rows are what they would be if the task that was left out were not in the file at all.
    let replaced = superseded(views.iter().zip(&ours).filter(|(_, ours)| **ours).map(|(view, _)| view.op));
    let shown: Vec<bool> = views.iter().zip(&ours).map(|(view, ours)| *ours && !replaced.contains(&view.op.id)).collect();
    let mut rows: Vec<(usize, Hit)> = Vec::new();
    let Some(words) = query.words.as_ref() else {
        // No words: the tasks that the filters let through, the newest first.
        for (view, shown) in views.iter().zip(&shown) {
            if stop.load(Ordering::Relaxed) {
                return stopped();
            }
            if *shown {
                rows.push((0, listed(view)));
            }
        }
        return finish(found, rows, Skipped::default(), query, limits);
    };
    let mut ctx = Ctx { index, words, looking: index.and_then(|index| index.looking(words)), looked: 0, skipped: Skipped::default() };
    for (((view, at), place), shown) in views.iter().zip(&wheres).zip(places).zip(shown) {
        if stop.load(Ordering::Relaxed) {
            return stopped();
        }
        if !shown {
            continue;
        }
        if ctx.looked >= limits.looked {
            found.stopped = Some(Stopped::Budget);
            break;
        }
        match at {
            Where::Elsewhere(host) => {
                if !ctx.skipped.elsewhere.iter().any(|each| each == host) {
                    ctx.skipped.elsewhere.push(host.to_string());
                }
            }
            Where::Unknown => ctx.skipped.not_kept += 1,
            Where::Here(product, _) if !product.keeps_files() => ctx.skipped.not_kept += 1,
            Where::Here(..) if place.is_none() => ctx.skipped.not_read += 1,
            _ => {}
        }
        let mut cands = Vec::new();
        // Match before cutting the excerpt, using the same disclosure rules as History.
        let answer = view.op.report.as_ref().map(|report| super::history::searchable_report(&report.text));
        of_record(&mut ctx, view.op, answer.as_deref(), &mut cands);
        if let Some(place) = place {
            of_thread(&mut ctx, place, &mut cands);
        }
        if let Some(best) = cands.into_iter().max_by_key(|cand| cand.rank()) {
            let hit = row_of(&ctx, view, &best);
            rows.push((best.exact, hit));
        }
    }
    if stop.load(Ordering::Relaxed) {
        return stopped();
    }
    let skipped = std::mem::take(&mut ctx.skipped);
    found.looked = ctx.looked;
    finish(found, rows, skipped, query, limits)
}

/// Orders the rows (the most of the words themselves first, and of those the newest task), cuts them to the limit, and says what the look has to say.
fn finish(mut found: Found, mut rows: Vec<(usize, Hit)>, skipped: Skipped, query: &Query, limits: &Limits) -> Found {
    // A stable sort: of the same count the order of the tasks, newest first, stays.
    rows.sort_by_key(|row| std::cmp::Reverse(row.0));
    found.more = rows.len().saturating_sub(limits.rows);
    rows.truncate(limits.rows);
    let mut hits: Vec<Hit> = rows.into_iter().map(|(_, hit)| hit).collect();
    tell_apart(&mut hits);
    found.hits = hits;
    found.skipped = skipped;
    if found.hits.is_empty() {
        found.said = query.said.clone();
    }
    found
}

#[cfg(test)]
mod tests {
    use crate::assistant_find::fixtures::{World, Spec, index, thread_in};
    use crate::session_index::Who;
    use crate::sessions::Product;

    #[test]
    fn rewritten_thread_loses_its_reply_but_keeps_the_assignment() {
        let mut world = World::new("changed-thread");
        let project = world.folder("app");
        let owner = world.personal("Mira", &[&project]);
        world.add(Spec::new(&owner, &project).title("parser").child("history-child"));
        let row = thread_in(&world.top, Product::Claude, "history-child", &[(Who::Agent, "delta")]);
        let file = row.file.clone();
        let threads = index(vec![row]);
        let find = |word: &str| world.library_find(word, Some(&threads));
        assert_eq!(find("delta").hits.len(), 1);
        std::fs::write(&file, b"{}\n{}").unwrap();
        let stale = find("delta");
        assert!(stale.hits.is_empty());
        assert_eq!(stale.skipped.not_read, 1);
        assert_eq!(find("parser").hits.len(), 1);
    }
}
