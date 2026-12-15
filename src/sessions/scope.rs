//! Which sessions the lists are made of by default, and how the rest of an agent is reached when it is asked for.
//!
//! The list of "All folders" used to be the newest sessions of every folder of this Mac, and the words, the palette and Spotlight each read the files of every agent besides: every agent's
//! files were pulled in whether or not a person ever looked at them. Now a list is made of what a person works in: the sessions in the folders of the Projects (with the panes that are
//! open), and the ones that Cursio began (`begun`), wherever they were. What an agent has besides those is its REST, and it comes only when it is asked for, one agent at a time and a
//! page of rows at a time, the newest first (`rest_of`). Only the agents that keep files of their own that `earlier` reads (Claude Code, Codex, omp, pi) have a rest here: the others
//! answer only for the folder they are asked about (`asked`), and say so.
//!
//! Whether a session is in scope is decided by names alone (`Wanted::holds`): the rest of an agent may be thousands of sessions, and asking the disk where each one's folder really is would
//! be the full read that this is for avoiding.

use super::everywhere::{Candidate, claude_files, omp_files, read_head};
use super::*;

/// How many rows of an agent's rest one press brings.
pub const PAGE: usize = 25;

/// The most rows of one agent's rest that the presses bring in all: a person who wants an older session than that has the search, which asks the rest when it is asked.
pub const MOST_REST: usize = 1000;

/// How many files of an agent are looked into for each row of its rest that is asked for, and the fewest: a rest that is mostly sessions in scope has to be walked through to find its rows.
const LOOK_PER_ROW: usize = 6;
pub(super) const LOOK_FLOOR: usize = 400;

/// How many distinct folders, besides the Projects', that begun sessions were in are read: the newest.
const MOST_BEGUN_PLACES: usize = 100;

/// The agents that keep files of their own, in the order their lines are drawn.
pub const FILE_AGENTS: [Product; 4] = [Product::Claude, Product::Codex, Product::Omp, Product::Pi];

/// What the default lists are made of: the places of the Projects and the sessions that were begun here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    /// The places of the Projects: each one's folder and its copies, as the agents may say them (`project_roots`).
    places: Vec<PathBuf>,
    /// The sessions that were begun here, by agent (`Product::key`) and id.
    begun: HashSet<(String, String)>,
    /// The folders that begun sessions were in and that are no Project's: they are read for those sessions, and for no other that is in them.
    begun_places: Vec<PathBuf>,
}

impl Wanted {
    /// What is wanted of these places (taken as they are given) and of these begun sessions, the newest first.
    pub fn of(places: Vec<PathBuf>, begun: &[begun::Kept]) -> Wanted {
        let mut wanted = Wanted { places, begun: HashSet::new(), begun_places: Vec::new() };
        for kept in begun {
            wanted.begun.insert((kept.agent.clone(), kept.id.clone()));
        }
        for kept in begun {
            let Some(cwd) = kept.cwd.as_deref().map(PathBuf::from) else { continue };
            if wanted.begun_places.len() >= MOST_BEGUN_PLACES {
                break;
            }
            if !wanted.in_a_place(&cwd) && !wanted.begun_places.contains(&cwd) {
                wanted.begun_places.push(cwd);
            }
        }
        wanted
    }

    /// What is wanted of the Projects at these folders, each with its copies and the other spellings of it that an agent may say (`project_roots`: this asks the disk). The home folder
    /// and the folders above it are no Project's place: a pane that stands in one would put every folder under it in scope, which is the list of everything again.
    pub fn for_projects(projects: &[PathBuf], begun: &[begun::Kept]) -> Wanted {
        Wanted::for_projects_at(projects, begun, crate::procinfo::home().as_deref())
    }

    pub(super) fn for_projects_at(projects: &[PathBuf], begun: &[begun::Kept], home: Option<&Path>) -> Wanted {
        let mut places: Vec<PathBuf> = Vec::new();
        for project in projects.iter().filter(|project| !home.is_some_and(|home| home.starts_with(project))) {
            for place in project_roots(project) {
                if !places.contains(&place) {
                    places.push(place);
                }
            }
        }
        Wanted::of(places, begun)
    }

    /// Whether a session is in scope: it was begun here, or its folder is a Project's or in one. By names only, so that it is cheap for each of a thousand.
    pub fn holds(&self, past: &Past) -> bool {
        self.begun.contains(&(past.product.key().to_string(), past.id.clone())) || self.in_a_place(&past.cwd)
    }

    fn in_a_place(&self, cwd: &Path) -> bool {
        let Some(cwd) = collapsed(cwd) else { return false };
        self.places.iter().any(|place| crate::os_fs::is_within(&cwd, place))
    }

    /// Where the files are looked into for what is wanted: the places of the Projects, and the folders that begun sessions were in.
    pub fn reads(&self) -> Vec<PathBuf> {
        self.places.iter().chain(&self.begun_places).cloned().collect()
    }

    /// Whether a session that was read from `reads` is what is wanted: `holds`, and a folder that a Project holds only as the disk tells it (a link) as well.
    fn keeps(&self, past: &Past) -> bool {
        self.holds(past) || within(&self.places, &past.cwd)
    }
}

/// The sessions that are in scope, the newest first: at most `most`, and whether there were more of them. What the agents that are asked say of the folders is not in it (the card has
/// those from `asked`), and neither are the one-offs of `Write for me`.
pub fn earlier_wanted_counted(wanted: &Wanted, homes: &Homes, most: usize, now: SystemTime) -> (Vec<Past>, bool) {
    let reads = wanted.reads();
    if reads.is_empty() {
        return (Vec::new(), false);
    }
    let (rows, total) = earlier_where_counted_in(&reads, homes, most, now, |past| listed_by_files(past) && wanted.keeps(past), Reach::ALL);
    (rows, total > most)
}

/// What an agent has that the lists do not hold: the newest of its sessions that `wanted` does not hold.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rest {
    pub rows: Vec<Past>,
    /// Whether there are sessions of the agent behind the rows that were asked for.
    pub more: bool,
}

/// The newest `most` sessions of `product` that `wanted` does not hold, the newest first, and whether it has more behind them. An agent that is not read from files has none here.
/// How far the files are looked into grows with `most` (`LOOK_PER_ROW`), so that a press that brings more rows always looks further than the one before it.
pub fn rest_of(product: Product, wanted: &Wanted, homes: &Homes, most: usize, now: SystemTime) -> Rest {
    let most = most.min(MOST_REST);
    let rest = match product {
        // Codex keeps one tree for every folder, and lists its newest files whole (`codex::all`): the rows that are in scope are taken out of them.
        Product::Codex => {
            let mut rows: Vec<Past> =
                codex::all(&homes.codex, usize::MAX, None, now, false).into_iter().filter(|past| !one_off::hidden(past) && !wanted.holds(past)).collect();
            let more = rows.len() > most;
            rows.truncate(most);
            Rest { rows, more }
        }
        Product::Claude | Product::Omp | Product::Pi => {
            let mut candidates: Vec<Candidate> = Vec::new();
            match product {
                Product::Claude => claude_files(&homes.claude, &mut candidates),
                Product::Omp => omp_files(Product::Omp, &homes.omp, &mut candidates),
                // In one folder that both are told to keep their sessions in, whose is which cannot be told: they are omp's (`earlier_where_counted_in`).
                _ if homes.pi != homes.omp => omp_files(Product::Pi, &homes.pi, &mut candidates),
                _ => {}
            }
            candidates.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.path.cmp(&b.path)));
            let live = claude_live(&homes.claude);
            let look = most.saturating_mul(LOOK_PER_ROW).max(LOOK_FLOOR);
            let mut rows: Vec<Past> = Vec::new();
            let mut looked = 0;
            for candidate in &candidates {
                // One more than is asked for says that there are more.
                if rows.len() > most || looked >= look {
                    break;
                }
                looked += 1;
                if let Some(past) = read_head(candidate, &live, now).filter(|past| !one_off::hidden(past) && !wanted.holds(past)) {
                    rows.push(past);
                }
            }
            let more = rows.len() > most || looked < candidates.len();
            rows.truncate(most);
            Rest { rows, more }
        }
        _ => Rest::default(),
    };
    // What the heads said of the files is written down for the next list (`head_index`).
    head_index::flush();
    rest
}

/// What stands behind the rows of one agent in a list of the default scope: the line at the foot of the list is made of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Behind {
    pub product: Product,
    /// How many of the agent's files are not rows of the list: an upper bound of its sessions (a file that nothing was asked in is no session), counted without reading a head. While
    /// its rest is open, what is left of it after the rows that were brought; none when it has no more.
    pub left: usize,
    /// Whether the rest was asked for: its rows are in the list.
    pub open: bool,
}

/// The list of the default scope and what stands behind it.
#[derive(Clone, Debug, Default)]
pub struct Scoped {
    pub rows: Vec<Past>,
    /// The list is cut at `most` with more sessions in scope behind it.
    pub cut: bool,
    /// For each agent that keeps files and has some beyond the rows: one line, in the order of `FILE_AGENTS`.
    pub behind: Vec<Behind>,
}

/// The default list: what is in scope (the newest `most`), and, for each agent in `open` (its rest was asked for, with the rows asked), the newest rows of its rest too; and what
/// stands behind them, for the line of each agent. One read: the heads that were opened for the rows, and none of the others.
pub fn earlier_scoped(wanted: &Wanted, open: &[(Product, usize)], homes: &Homes, most: usize, now: SystemTime) -> Scoped {
    let (mut rows, cut) = earlier_wanted_counted(wanted, homes, most, now);
    let mut behind = Vec::new();
    for product in FILE_AGENTS {
        // In one folder that both are told to keep their sessions in, whose is which cannot be told: they are omp's.
        if product == Product::Pi && homes.pi == homes.omp {
            continue;
        }
        let files = files_of(product, homes);
        let held = rows.iter().filter(|past| past.product == product).count();
        match open.iter().find(|(asked, _)| *asked == product) {
            Some(&(_, asked)) => {
                let rest = rest_of(product, wanted, homes, asked, now);
                let shown = rest.rows.len();
                rows.extend(rest.rows);
                let left = if rest.more { files.saturating_sub(held + shown).max(1) } else { 0 };
                behind.push(Behind { product, left, open: true });
            }
            None => {
                let left = files.saturating_sub(held);
                if left > 0 {
                    behind.push(Behind { product, left, open: false });
                }
            }
        }
    }
    rows.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
    // A session that the list holds and that the rest brings too (its folder is a Project's only as the disk tells it) is one row.
    let mut seen = HashSet::new();
    rows.retain(|past| past.id.is_empty() || seen.insert((past.product, past.id.clone())));
    Scoped { rows, cut, behind }
}

/// How many session files an agent has in all (each folder's newest `MOST_FILES`, as the lists reach them), counted without opening one.
fn files_of(product: Product, homes: &Homes) -> usize {
    match product {
        Product::Claude => count_in_folders(&homes.claude.join("projects")),
        Product::Omp => count_in_folders(&homes.omp.join("sessions")),
        Product::Pi => count_in_folders(&homes.pi.join("sessions")),
        Product::Codex => codex::count_rollouts(&homes.codex),
        _ => 0,
    }
}

/// The `.jsonl` files directly in the folders of `dir`, at most `MOST_FILES` in each.
fn count_in_folders(dir: &Path) -> usize {
    let Ok(folders) = std::fs::read_dir(dir) else { return 0 };
    folders
        .flatten()
        .filter_map(|folder| std::fs::read_dir(folder.path()).ok())
        .map(|files| {
            files
                .flatten()
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()) && entry.path().extension().and_then(|ext| ext.to_str()) == Some("jsonl"))
                .count()
                .min(MOST_FILES)
        })
        .sum()
}

/// The agent a word kept with the layout names, among those that have a rest: none for a word that no agent of files has (a card that was taken away).
pub fn file_agent_of(key: &str) -> Option<Product> {
    FILE_AGENTS.into_iter().find(|product| product.key() == key)
}

/// The Projects' folders that the readers that have no window ask (Spotlight): the window says them whenever it saves its layout, and they are what it listed then.
static PUBLISHED: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Says which folders the Projects are, for the readers that have no window to ask.
pub fn publish(projects: Vec<PathBuf>) {
    *PUBLISHED.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = projects;
}

/// The folders that were last published.
#[cfg(unix)]
pub fn published() -> Vec<PathBuf> {
    PUBLISHED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
}
