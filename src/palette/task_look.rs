//! The look through the tasks that assistants gave to other agents, that the one search makes for the words typed after `=`: `task_find` says what was found, and this is what the palette does
//! with it.
//!
//! The palette asks for the look itself, as it does for the text of the files (`text_look`): it knows when the words have rested, and a look that was begun belongs to the field that is
//! typed in. What the look goes through is not here: the window gives one door (`Sources::tasks`), and every call of it judges again what may be looked at now. So that nothing that was
//! found stays on the screen after the leave to look at it went, the door's stamp is asked every little while while rows are shown, and the rows are let go of the moment it moves.

use super::*;
use crate::task_find::hit::{Found, Hit, Owner, Part, Place, Said, Stopped};
use std::sync::atomic::{AtomicBool, Ordering};

/// How long the words rest in the field before the tasks are looked through.
const REST: Duration = Duration::from_millis(200);
/// How often the door is asked whether what may be looked at has changed, while rows that it gave are shown.
const WATCH: Duration = Duration::from_millis(1000);

/// What came of a look.
pub(super) enum Outcome {
    /// The tasks are being looked through.
    Reading,
    Found(Arc<Found>),
}

/// The look that was asked for last, and what came of it. It tells the thread that goes through the tasks to leave the rest when it is let go of (the words moved on, or the palette went away).
pub(super) struct Look {
    /// What stood after `=`, trimmed: words, and the names of the assistants and Projects that narrow them.
    typed: String,
    door: Arc<dyn crate::task_find::port::Tasks>,
    /// The index of the words that the Threads of tasks are looked through by, as it was when the look was asked for.
    index: Option<Arc<crate::session_index::Index>>,
    outcome: Outcome,
    /// What the door's stamp was before the look read anything: the look is only as good as that.
    stamp: u64,
    stop: Arc<AtomicBool>,
}

impl Drop for Look {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Look {
    /// What the list says while it has no rows: the tasks are being looked through, or what the look has to say of what was typed.
    fn said(&self) -> (String, Option<String>) {
        let Outcome::Found(found) = &self.outcome else {
            return (tr!("Looking through the tasks\u{2026}").to_string(), None);
        };
        match &found.said {
            Said::NoAssistants => (crate::task_find::words::no_door().to_string(), None),
            Said::NoSuchAssistant(name) => (tr_f!("No assistant is called {name}", name = name), None),
            Said::NoSuchProject(name) => (tr_f!("No Project of an assistant is called {name}", name = name), None),
            Said::Renamed { was, now } if !now.is_empty() => (tr_f!("{was} is called {now} now", was = was, now = now.join(", ")), None),
            Said::Renamed { was, .. } => (tr_f!("No assistant is called {name}", name = was), None),
            Said::TooShort => (tr!("Words of three letters or more").to_string(), None),
            Said::Unreadable(why) => (tr_f!("The tasks could not be read: {why}", why = why), None),
            Said::Nothing if found.stopped == Some(Stopped::Budget) => {
                (tr!("The look stopped at its limit, and no task said these words yet").to_string(), Some(tr!("Type more to narrow it").to_string()))
            }
            Said::Nothing if !found.skipped.elsewhere.is_empty() => {
                (tr!("No task says these words").to_string(), Some(tr!("Threads on other Computers are not looked through").to_string()))
            }
            Said::Nothing => (tr!("No task says these words").to_string(), None),
        }
    }
}

impl Palette {
    /// What stands after `=` is looked for in the tasks of assistants, when it has rested. The same words as the look that is there are not looked for again, and a look for other words is let go of
    /// (it stops). Called whenever what is typed, or what the window gave, has changed; where nothing is typed after `=` the look is let go of.
    pub(super) fn look_in_tasks(&mut self, cx: &mut Context<Self>) {
        let query = self.query(cx);
        let (narrow, rest) = goto::split(&query);
        let typed = if narrow == Narrow::Tasks { rest.trim().to_string() } else { String::new() };
        let door = self.one.as_ref().and_then(|one| one.sources.tasks.clone()).filter(|_| !typed.is_empty());
        let index = self.one.as_ref().and_then(|one| one.sources.words.clone());
        let Some(door) = door else {
            self.tasks_look = None;
            return;
        };
        let same = |look: &Look| look.typed == typed && Arc::ptr_eq(&look.door, &door) && same_index(&look.index, &index);
        if self.tasks_look.as_ref().is_some_and(same) {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        // The look that was there is let go of here, and stops.
        self.tasks_look = Some(Look { typed: typed.clone(), door: door.clone(), index: index.clone(), outcome: Outcome::Reading, stamp: 0, stop: stop.clone() });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(REST).await;
            if stop.load(Ordering::Relaxed) {
                return;
            }
            let (found, before, after) = {
                let (door, typed, index, stop) = (door.clone(), typed.clone(), index.clone(), stop.clone());
                cx.background_executor()
                    .spawn(async move {
                        // The stamp is read on both sides of the look: what was found is shown only when the rights were the same all through it.
                        let before = door.stamp();
                        let found = door.find(&typed, index.as_deref(), &stop);
                        (found, before, door.stamp())
                    })
                    .await
            };
            if this.update(cx, |palette, cx| palette.looked_in_tasks(&typed, &stop, found, (before, after), cx)).is_err() {
                return;
            }
            // While rows are shown the door is asked whether what may be looked at has changed.
            loop {
                cx.background_executor().timer(WATCH).await;
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                let now = {
                    let door = door.clone();
                    cx.background_executor().spawn(async move { door.stamp() }).await
                };
                if !matches!(this.update(cx, |palette, cx| palette.watched_tasks(&stop, now, cx)), Ok(true)) {
                    return;
                }
            }
        })
        .detach();
    }

    /// The tasks were looked through for `typed`: the rows are made of what came, when it is the answer to what is typed still and what may be looked at did not change while it was read.
    fn looked_in_tasks(&mut self, typed: &str, stop: &Arc<AtomicBool>, found: Found, stamps: (u64, u64), cx: &mut Context<Self>) {
        let Some(look) = self.tasks_look.as_mut().filter(|look| Arc::ptr_eq(&look.stop, stop) && look.typed == typed) else { return };
        // The stamp that is the same before and after a look says nothing of the middle of it: an account that was turned and turned back leaves the rows made under the other account, and the same stamp on both
        // sides. A door that says which rights it judged by (`Found::stamp`) is held to them as well.
        if stamps.0 != stamps.1 || found.stamp.is_some_and(|judged| judged != stamps.1) {
            // An assistant was let go of, or a Project taken back, while the tasks were read: nothing of this look is shown, and it is made again with the rights as they are now.
            self.tasks_look = None;
            self.look_in_tasks(cx);
            self.rank_with(&self.query(cx));
            cx.notify();
            return;
        }
        look.outcome = Outcome::Found(Arc::new(found));
        look.stamp = stamps.0;
        let chosen = self.rows.get(self.selected).map(|row| row.entry.choice.clone());
        self.rank_with(&self.query(cx));
        self.selected = chosen.and_then(|chosen| self.rows.iter().position(|row| row.entry.choice == chosen)).unwrap_or(0);
        self.keep_selected_in_view();
        cx.notify();
    }

    /// The door was asked, while rows are shown, what its stamp is now. True while it is what the look was made under; when it moved the rows go at once, and the words are looked for again.
    fn watched_tasks(&mut self, stop: &Arc<AtomicBool>, now: u64, cx: &mut Context<Self>) -> bool {
        let Some(look) = self.tasks_look.as_ref().filter(|look| Arc::ptr_eq(&look.stop, stop)) else { return false };
        if look.stamp == now {
            return true;
        }
        self.tasks_look = None;
        self.look_in_tasks(cx);
        self.rank_with(&self.query(cx));
        self.selected = 0;
        cx.notify();
        false
    }

    /// What the list says when it has no rows under `=`, for the words `rest`: where there is no door, or what to type, or how the look stands.
    pub(super) fn tasks_said(&self, one: &One, rest: &str) -> (String, Option<String>) {
        if one.sources.tasks.is_none() {
            return (crate::task_find::words::no_door().to_string(), None);
        }
        let typed = rest.trim();
        if typed.is_empty() {
            return (tr!("Type words to look for").to_string(), Some(tr!("@ names an assistant, # a Project").to_string()));
        }
        match self.tasks_look.as_ref() {
            Some(look) if look.typed == typed => look.said(),
            _ => (tr!("Looking through the tasks\u{2026}").to_string(), None),
        }
    }
}

fn same_index(a: &Option<Arc<crate::session_index::Index>>, b: &Option<Arc<crate::session_index::Index>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        _ => false,
    }
}

/// The rows of the look that came, for `rest`: one for each task that says the words, as the look gave them, and at the end of them what was left out of the look and why. None while the tasks are
/// looked through, and for words that the look was not made for (a look that is behind what is typed has no rows to show).
pub(super) fn rows(look: Option<&Look>, rest: &str, now: SystemTime) -> Vec<Row> {
    let typed = rest.trim();
    let Some(Look { outcome: Outcome::Found(found), typed: asked, .. }) = look else { return Vec::new() };
    if asked != typed || found.hits.is_empty() {
        return Vec::new();
    }
    let mut rows: Vec<Row> = found
        .hits
        .iter()
        .map(|hit| Row { entry: Entry::task(hit, now), matched: hit.marks.clone(), matched_detail: Vec::new(), group: "", pinned: false })
        .collect();
    rows.extend(Entry::tasks_ends(found).into_iter().map(Row::plain));
    rows
}

impl Entry {
    /// A task that says the words: the words as it says them (with the part of the task that did), under them who gave it, to which agent, in which Project and how long ago, and at the right which part
    /// said them. Nothing of it can be copied from the list: what a task may show is judged again each time it is looked for, and a copy would outlive that.
    pub(super) fn task(hit: &Hit, now: SystemTime) -> Entry {
        let ago = crate::elapsed::ago_at(now, crate::asked::time_of_secs(hit.at).unwrap_or(UNIX_EPOCH));
        Entry {
            choice: Choice::Task(Box::new(hit.clone())),
            title: hit.sentence.clone(),
            detail: Some(format!("{} \u{b7} {} \u{b7} {} \u{b7} {ago}", assistant_said(&hit.owner), hit.executor.name, project_said(&hit.project))),
            keywords: String::new(),
            urgent: false,
            tint: None,
            show: Show::Value(part_said(hit.part).to_string()),
            copy: None,
            logo: None,
        }
    }

    /// What ends a list of tasks that has rows: what the look left out, each reason on a row of its own. The rows are not run.
    fn tasks_ends(found: &Found) -> Vec<Entry> {
        let end = |title: String, detail: Option<String>, count: usize| Entry {
            choice: Choice::More { narrow: Narrow::Tasks, count },
            title,
            detail,
            keywords: String::new(),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        };
        let mut ends = Vec::new();
        if found.more > 0 {
            ends.push(end(tr_n!(found.more, "{n} more task", "{n} more tasks"), Some(tr!("Type more to narrow it").to_string()), found.more));
        } else if found.stopped == Some(Stopped::Budget) {
            ends.push(end(tr!("The look stopped at its limit").to_string(), Some(tr!("Type more to narrow it").to_string()), 0));
        }
        if !found.skipped.elsewhere.is_empty() {
            ends.push(end(tr!("Threads on other Computers are not looked through").to_string(), Some(found.skipped.elsewhere.join(", ")), 0));
        }
        let unread = found.skipped.not_read + found.skipped.not_kept;
        if unread > 0 {
            ends.push(end(tr_n!(unread, "{n} Thread could not be looked through", "{n} Threads could not be looked through"), None, unread));
        }
        ends
    }
}

/// The assistant of a task as its row says it: its name, and, where another assistant has the same name, what tells them apart (the Project it is of, or that it is personal, and the Computer).
fn assistant_said(owner: &Owner) -> String {
    if !owner.clash {
        return owner.name.clone();
    }
    let mut apart = Vec::new();
    match (&owner.own_project, owner.personal) {
        (Some(project), _) => apart.push(project.clone()),
        (None, true) => apart.push(tr!("personal").to_string()),
        (None, false) => {}
    }
    if !owner.computer.is_empty() {
        apart.push(owner.computer.clone());
    }
    if apart.is_empty() { owner.name.clone() } else { format!("{} ({})", owner.name, apart.join(", ")) }
}

/// The Project of a task as its row says it: its name, and, where another Project has the same name, the folder it is in and the Computer it is on.
fn project_said(place: &Place) -> String {
    if !place.clash {
        return place.name.clone();
    }
    let mut apart = Vec::new();
    if !place.parent.is_empty() {
        apart.push(place.parent.clone());
    }
    if !place.computer.is_empty() {
        apart.push(place.computer.clone());
    }
    if apart.is_empty() { place.name.clone() } else { format!("{} ({})", place.name, apart.join(", ")) }
}

/// The word at the right of the row: which part of the task said the words.
fn part_said(part: Part) -> &'static str {
    match part {
        Part::Assignment => tr!("Assignment"),
        Part::Question => tr!("Question"),
        Part::Answer => tr!("Result"),
        Part::Reply => tr!("Thread reply"),
    }
}

#[cfg(test)]
#[path = "task_look_tests.rs"]
mod tests;
