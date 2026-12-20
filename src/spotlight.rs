//! Spotlight finds the Threads of this Mac (b2583): the name of each Thread and the project it is in are given to the system's index, and a press on a result opens that Thread in the window the way the link
//! `cursio://thread?agent=KEY&session=ID` does (`deeplink`, b2578), which is what each item is known by in the index.
//!
//! What is given is what the Sessions panel lists for a Thread: its name (an agent often takes it from the first thing that was asked, and it is cut at `MOST_NAME`), the agent and the name of its folder. The rest of
//! what was said in a Thread does not leave it. The Threads are looked at a little after the program starts and every few minutes, and the index is given again only when the list has changed; an item stays in the
//! index for ninety days, so a Thread that was put away is gone at the first look of the next run, or by then.
//!
//! The first half is plain and is tested without the system: which Threads, and what is written on each. `system` is the half that talks to the index and to the application's delegate, and does nothing in a program
//! that is not an app bundle (a build that is run from its folder, a test, a script).

use crate::deeplink::{self, Handed, Link};
use crate::sessions::{self, Past};
use gpui_kit::App;
use log::{info, warn};
use std::collections::HashSet;
use std::time::{Duration, SystemTime};

mod system;

/// How many Threads are given: the newest. The list that a person looks through in Spotlight is short, and the index keeps what it is given.
pub const MOST_THREADS: usize = 300;

/// The most characters of a Thread's name that are given: a Thread is named by what was asked first, which can be a page.
const MOST_NAME: usize = 120;

/// What stands between the agent and the project on the second line of a result: the middle dot.
const DOT: char = '\u{b7}';

/// The program's own name, one of the words that find a Thread (Spotlight reads a word without regard to its case).
const PROGRAM: &str = "cursio";

/// How long after the start the first look is made (the window and the reads that it needs come first), and how often the Threads are looked at after that.
const FIRST_LOOK: Duration = Duration::from_secs(20);
const EVERY: Duration = Duration::from_secs(600);

/// What is given for one Thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The link that opens the Thread (`deeplink::thread_link`): what the item is known by, and what comes back when it is pressed.
    pub link: String,
    /// The name of the Thread, as the Sessions panel shows it.
    pub name: String,
    /// The agent and the folder's name, on the second line of a result.
    pub detail: String,
    /// What else finds it: the folder's name, the agent, the program's own name and the word for a Thread.
    pub keywords: Vec<String>,
    /// When the Thread was last written to.
    pub at: SystemTime,
}

/// The Threads that are given, from what the sessions of this Mac list: the newest first, at most `MOST_THREADS`. One that the agent has put away, one with no name to find it by and one that no link can name
/// (an agent that keeps no sessions, a session that is not a plain identifier) are left out, and a session that is listed twice is given once.
pub fn entries(past: &[Past]) -> Vec<Entry> {
    entries_in(past, &crate::assistants::store::Store::here())
}

/// `entries`, where the folder that Cursio made for one assistant alone is told by what that assistant is called now (`store` holds the assistants), as the Sessions tell it: the folder keeps on the disk the
/// name the assistant had when it was made. The file is read once, and only when such a folder is among the Threads.
pub(crate) fn entries_in(past: &[Past], store: &crate::assistants::store::Store) -> Vec<Entry> {
    let assistants = std::cell::OnceCell::new();
    let home_name = |folder: &std::path::Path| -> Option<String> {
        if !folder.to_str().is_some_and(crate::assistants::store::is_home) {
            return None;
        }
        assistants.get_or_init(|| store.read()).home_name(folder).map(str::to_string)
    };
    let mut newest: Vec<&Past> = past.iter().filter(|past| !past.archived).collect();
    newest.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for past in newest {
        let Some(link) = deeplink::thread_link(past.product.key(), &past.id) else { continue };
        let one_line = past.title.split_whitespace().collect::<Vec<_>>().join(" ");
        let name = crate::graphemes::head(&one_line, MOST_NAME).trim_end().to_string();
        if name.is_empty() || !seen.insert(link.clone()) {
            continue;
        }
        let agent = past.product.name().to_string();
        let project = if past.cwd.as_os_str().is_empty() { String::new() } else { home_name(&past.cwd).unwrap_or_else(|| crate::projects::name_of(&past.cwd)) };
        let detail = if project.is_empty() { agent.clone() } else { format!("{agent} {DOT} {project}") };
        let mut keywords = vec![project, agent, PROGRAM.to_string(), tr!("Thread").to_string()];
        keywords.retain(|word| !word.is_empty());
        found.push(Entry { link, name, detail, keywords, at: past.at });
        if found.len() == MOST_THREADS {
            break;
        }
    }
    found
}

/// What the index was given last, so that a list that has not changed is not given again.
#[derive(Default)]
pub struct Kept {
    given: Option<Vec<Entry>>,
}

impl Kept {
    /// Whether `entries` differ from what was given last, and from now on what was last given.
    pub fn changed(&mut self, entries: &[Entry]) -> bool {
        if self.given.as_deref() == Some(entries) {
            return false;
        }
        self.given = Some(entries.to_vec());
        true
    }

    /// What was given is not known to have arrived: the next list is given whatever it is.
    pub fn forget(&mut self) {
        self.given = None;
    }
}

/// The Threads of this Mac as the index is given them: those of the folders of the Projects and the ones that Cursio began, and not the rest of what the agents keep (`sessions::scope`).
/// None are listed where the folders of the agents cannot be found, and none until a window has said where the Projects are.
fn read() -> Vec<Entry> {
    let Some(homes) = sessions::Homes::here() else { return Vec::new() };
    let wanted = sessions::scope::Wanted::for_projects(&sessions::scope::published(), &sessions::begun::all());
    entries(&sessions::scope::earlier_wanted_counted(&wanted, &homes, MOST_THREADS, sessions::wall_now()).0)
}

/// The link that a pressed result carries, when it is one of ours that opens a Thread: any other address that an item of the index could be known by is no Thread, and what is not read is never opened.
pub fn thread_of(identifier: &str) -> Option<Handed> {
    match deeplink::parse(identifier)? {
        Ok(link @ Link::Thread { .. }) => Some(Ok(link)),
        _ => None,
    }
}

/// The application hears a press on a result of the index: the window is handed the Thread as it is handed a link that the system gave, so that a program that was not running opens it once its window is there.
/// Called before the application runs; whether the delegate took it.
pub fn hear_selection() -> bool {
    system::hear_selection()
}

/// The Threads are given to the index a little after the start and again whenever the list has changed. Nothing is done in a program that is not an app bundle.
pub fn keep(cx: &mut App) {
    if !system::available() {
        return;
    }
    cx.spawn(async move |cx| {
        let mut kept = Kept::default();
        cx.background_executor().timer(FIRST_LOOK).await;
        loop {
            let found = cx.background_executor().spawn(async { read() }).await;
            // A look that finds nothing is not a list to give: it would empty the index of Threads that are still there where the folders could not be read for a moment.
            if !found.is_empty() && kept.changed(&found) {
                let count = found.len();
                match cx.background_executor().spawn(async move { system::give(&found) }).await {
                    Ok(()) => info!("{count} Threads were given to the index of Spotlight"),
                    Err(why) => {
                        warn!("the Threads were not given to the index of Spotlight: {why}");
                        kept.forget();
                    }
                }
            }
            cx.background_executor().timer(EVERY).await;
        }
    })
    .detach();
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod home_tests;
