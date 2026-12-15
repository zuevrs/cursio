//! The commits of a branch beside its base, as data a card can draw: what the branch has that the base has not, what the base has gained
//! since the branch left it, and the commit where the two parted, newest first, on two lanes (the branch's own and the base's). Nothing
//! here knows a window; `cursio git graph` says it as JSON.
//!
//! ONE `git log` reads it all. `BASE...HEAD` (three dots, the symmetric difference) is `BASE..HEAD` and `HEAD..BASE` in one: written one
//! after the other the two ranges are not added up by git (it takes the first as what to show and the second as what to leave out, which
//! shows nothing), so it is the three dots, with `--left-right` to say which side a commit is on and `--boundary` for the commit where
//! the sides parted. The names come out of the same log (`%D`), and only the branch's own and the base's are kept: nobody else's branch
//! is named, so a teammate's and a remote's cannot show.
//!
//! The order is made here and not taken from git. Git puts the boundary commits after all the others, but the commit where the lanes
//! parted belongs at the foot of what it parted, and a clock that ran fast must not put a parent over its child.

use super::*;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

/// How many rows a graph has; the commits after them are counted (`Graph::earlier`).
pub const MOST_ROWS: usize = 6;

/// How many commits one log is asked for. A branch further from its base than that is told as a count that stops here (`Graph::capped`):
/// it has its newest rows, and the commit where it left the base is not among what was read.
const READ: usize = 500;

/// What the log is asked to say of each commit, the fields apart by 0x1f and the commits by 0x1e and a line break: the side (`%m`: `>` the branch's,
/// `<` the base's, `-` the boundary), the hash, the short hash, the parents, the author, when it was written, when it was committed
/// (what git's own date order goes by), the subject and the names that point at it. The author is followed by a `<` and not by a 0x1f: a person may
/// have put a 0x1f in a name, and git's name never has a `<` (it ends where the address begins).
const FORMAT: &str = "--format=%m%x1f%H%x1f%h%x1f%P%x1f%an%x3c%at%x1f%ct%x1f%s%x1f%D%x1e";

/// Which of the two lanes a commit is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lane {
    /// The branch's own: what the base has not.
    Branch,
    /// The base's: what it has gained since the branch left it, and the commit where they parted.
    Base,
}

/// One commit of the graph.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    #[serde(flatten)]
    pub commit: Commit,
    pub lane: Lane,
    /// Its parents, in full and in the order git has them: a merge has two, and the second is the one that came in.
    pub parents: Vec<Oid>,
    /// The names that point at it: the branch's own and the base's, and no others.
    pub refs: Vec<String>,
    /// The commit where the branch and the base parted (the newest that both have). It is on the base's lane.
    #[serde(default, skip_serializing_if = "is_false")]
    pub fork: bool,
}

/// A branch beside its base.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Graph {
    /// The base it was read against, as it was asked for.
    pub base: String,
    /// The branch the folder is on; none when HEAD is not on one (or when the folder is on the base and there is nothing to show).
    pub branch: Option<String>,
    /// At most `MOST_ROWS`, the newest first.
    pub rows: Vec<Row>,
    /// How many commits there are after the rows (`+3 earlier`).
    pub earlier: usize,
    /// The log stopped at its limit: `earlier` is what was read, and there is more.
    #[serde(default, skip_serializing_if = "is_false")]
    pub capped: bool,
}

/// Which side of the three dots a commit is on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Branch,
    Base,
    Boundary,
}

/// A commit as the log said it, before it is a row.
struct Raw {
    side: Side,
    commit: Commit,
    committed: i64,
    parents: Vec<Oid>,
    decorations: Vec<String>,
}

/// Whether a word is a commit's hash in full (40 letters of hex, or 64 in a repository that uses SHA-256).
pub(super) fn is_oid(word: &str) -> bool {
    matches!(word.len(), 40 | 64) && word.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// One commit of what the log said; none for a piece that is not one (the end of the output, or a record that was cut). A record ends with the mark
/// and a line break, which git writes after every commit: a subject has no line break, so a mark in one ends nothing. A log that was cut may end on the
/// mark alone.
fn raw(record: &str) -> Option<Raw> {
    let record = record.trim_start_matches('\n');
    let record = record.strip_suffix('\x1e').unwrap_or(record);
    let mark = record.chars().next()?;
    let side = match mark {
        '>' => Side::Branch,
        '<' => Side::Base,
        '-' => Side::Boundary,
        _ => return None,
    };
    let rest = record[mark.len_utf8()..].strip_prefix('\x1f')?;
    let (oid, rest) = rest.split_once('\x1f')?;
    let (short, rest) = rest.split_once('\x1f')?;
    let (parents, rest) = rest.split_once('\x1f')?;
    let (author, rest) = rest.split_once('<')?;
    let (written, rest) = rest.split_once('\x1f')?;
    let (committed, rest) = rest.split_once('\x1f')?;
    // The names are last and have no 0x1f in them, so a subject that has one keeps it.
    let (subject, decorations) = rest.rsplit_once('\x1f')?;
    let parents: Vec<Oid> = parents.split_whitespace().map(str::to_string).collect();
    if !is_oid(oid) || !parents.iter().all(|parent| is_oid(parent)) {
        return None;
    }
    let time = written.parse().unwrap_or(0);
    Some(Raw {
        side,
        commit: Commit { oid: oid.to_string(), short: short.to_string(), subject: subject.to_string(), author: author.to_string(), time },
        committed: committed.parse().unwrap_or(time),
        parents,
        // `%D` is `HEAD -> feat, origin/feat, tag: v1` and a name has no space in it.
        decorations: decorations.split(", ").filter(|name| !name.is_empty()).map(str::to_string).collect(),
    })
}

/// Newest first by the time of the commit, and never a parent before a child of it (what `git log --date-order` does, here for the
/// boundary commits as well). A tie goes to the one that git said first.
fn date_order(raws: Vec<Raw>) -> Vec<Raw> {
    let order = {
        let at: HashMap<&str, usize> = raws.iter().enumerate().map(|(index, raw)| (raw.commit.oid.as_str(), index)).collect();
        let mut waiting = vec![0usize; raws.len()];
        for raw in &raws {
            for parent in &raw.parents {
                if let Some(&index) = at.get(parent.as_str()) {
                    waiting[index] += 1;
                }
            }
        }
        let mut ready: BinaryHeap<(i64, Reverse<usize>)> =
            (0..raws.len()).filter(|&index| waiting[index] == 0).map(|index| (raws[index].committed, Reverse(index))).collect();
        let mut order = Vec::with_capacity(raws.len());
        while let Some((_, Reverse(index))) = ready.pop() {
            order.push(index);
            for parent in &raws[index].parents {
                if let Some(&parent) = at.get(parent.as_str()) {
                    waiting[parent] -= 1;
                    if waiting[parent] == 0 {
                        ready.push((raws[parent].committed, Reverse(parent)));
                    }
                }
            }
        }
        // A history has no loop, but a log that was cut could be read as one: what is left follows as git said it.
        if order.len() < raws.len() {
            let placed: HashSet<usize> = order.iter().copied().collect();
            order.extend((0..raws.len()).filter(|index| !placed.contains(index)));
        }
        order
    };
    let mut raws: Vec<Option<Raw>> = raws.into_iter().map(Some).collect();
    order.into_iter().filter_map(|index| raws[index].take()).collect()
}

/// The names of a commit that are the branch's own or the base's, the branch's first.
fn own_names(decorations: &[String], base: &str, branch: Option<&str>) -> Vec<String> {
    let points = |wanted: &str| decorations.iter().any(|name| name.strip_prefix("HEAD -> ").unwrap_or(name) == wanted);
    let mut found: Vec<String> = Vec::new();
    for name in branch.into_iter().chain([base]) {
        if points(name) && !found.iter().any(|known| known == name) {
            found.push(name.to_string());
        }
    }
    found
}

/// What the log said, as a graph. `cut` is true when the output was cut short.
fn read(said: &str, base: &str, cut: bool) -> Graph {
    let mut seen = HashSet::new();
    let mut raws: Vec<Raw> = said.split("\x1e\n").filter_map(raw).filter(|found| seen.insert(found.commit.oid.clone())).collect();
    // `-n` cuts the walk, and git then calls the commits that it did not get to boundary commits: with the limit reached they are not
    // the place where the lanes parted, so they are not rows.
    let capped = cut || raws.iter().filter(|raw| raw.side != Side::Boundary).count() >= READ;
    if capped {
        raws.retain(|raw| raw.side != Side::Boundary);
    }
    let branch = raws.iter().flat_map(|raw| raw.decorations.iter()).find_map(|name| name.strip_prefix("HEAD -> ")).map(str::to_string);
    let ordered = date_order(raws);
    // Only the newest boundary commit is where the lanes parted. When the base has been merged into the branch there is an older one as
    // well (where the branch first left the base), and that is a row of the base's lane like the others.
    let fork = ordered.iter().position(|found| found.side == Side::Boundary);
    let mut rows: Vec<Row> = ordered
        .into_iter()
        .enumerate()
        .map(|(index, found)| Row {
            lane: if found.side == Side::Branch { Lane::Branch } else { Lane::Base },
            fork: Some(index) == fork,
            refs: own_names(&found.decorations, base, branch.as_deref()),
            parents: found.parents,
            commit: found.commit,
        })
        .collect();
    let earlier = rows.len().saturating_sub(MOST_ROWS);
    rows.truncate(MOST_ROWS);
    Graph { base: base.to_string(), branch, rows, earlier, capped }
}

/// The branch the folder is on beside `base`: at most six commits of what the two have apart, and how many more there are. A folder
/// that is on the very commit of the base has none to show.
pub fn graph(root: &Path, base: &str) -> Result<Graph, Error> {
    if !branch_name(base) {
        return Err(Error::BadName { name: crate::graphemes::head(base, 200).to_string() });
    }
    // The base is a branch, so git is given the branch's whole name: a tag of the same name would be read first for a short one (`base_ref`).
    let range = format!("{}...HEAD", base_ref::full(root, base));
    let most = format!("-n{READ}");
    // The names that point at a commit are asked for as git writes them by default (`main`, `origin/main`, `tag: v1`): a person whose `log.decorate` is `full` would have them as
    // `refs/heads/main`, and the branch that is checked out and the base would not be found by their names.
    let args = ["log", &most, "--no-color", "--no-show-signature", "--encoding=UTF-8", "--decorate=short", "--date-order", "--boundary", "--left-right", FORMAT, &range, "--"];
    let ran = git(root, &args, QUICK, true, None)?;
    if !ran.ok() {
        return Err(failure(&ran));
    }
    Ok(read(&ran.out(), base, ran.cut))
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod hostile_tests;
