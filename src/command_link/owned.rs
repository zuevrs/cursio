//! Whose a link of the command is, for the two ways that take it away: the Remove of Settings (`world::World::remove`) and `cursio uninstall`.
//!
//! `remove_some` takes every link that goes to a Cursio app, and that is where every install of Cursio keeps its own command: a beta beside the release, or a copy of the app, has its link in the same folder
//! under the same name, and a command that another install made is not this install's to take away. `Owned` is the disk as the step reads it: a link that is not this install's is shown as a name that holds nothing of
//! Cursio's, so that `remove_some` leaves it where it is, and what was shown so is kept, to be said (`left_words`). It reads the disk each time it is asked, so what stands at the name when a press runs, and when a
//! second try runs after a failure, is what is looked at, whoever changed it meanwhile (another install, or the person).

use super::{Disk, Entry, Know, LINK_FILE, Refused, is_cursio_binary, real, remove_some, resolved, shown};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

/// Whose a link of the command is, as far as this install can tell.
#[derive(Debug, PartialEq, Eq)]
pub enum Owner {
    /// It goes to the program of this install, or to a Cursio app that is not there any more: no command runs through it, and no other install is on its way there.
    This,
    /// It goes to a Cursio app that is there and is not this one: another install keeps its command in it (the program of that app).
    Another(PathBuf),
    /// It goes to a Cursio app that is there, and this copy has no program of its own to tell its links by (a copy that does not stand in an Applications folder has none), so it cannot tell whose it is.
    Unknown(PathBuf),
    /// It cannot be read, so where it goes is not known.
    Unreadable,
    /// It goes to something that is no app of Cursio's: the person's own, which `remove_some` does not take.
    Foreign,
}

/// Whose the link in the folder `dir` is, which goes to `to` (as it was written, so a relative one is read from `dir`), and which does or does not work. `own` is the program of this install, where it has one.
/// The links of a place are followed only where two places are compared: neither the link nor what it goes to is opened or changed.
pub fn owner_of(dir: &Path, to: &Path, works: bool, own: Option<&Path>) -> Owner {
    if to.as_os_str().is_empty() {
        return Owner::Unreadable;
    }
    let target = resolved(dir, to);
    if !is_cursio_binary(&target) {
        return Owner::Foreign;
    }
    let target = real(&target);
    match (own, works) {
        (Some(own), _) if target == real(own) => Owner::This,
        (_, false) => Owner::This,
        (Some(_), true) => Owner::Another(target),
        (None, true) => Owner::Unknown(target),
    }
}

/// A link that was left, and why.
#[derive(Debug, PartialEq, Eq)]
pub struct Left {
    /// The name that stands in the folder.
    pub at: PathBuf,
    pub why: Owner,
}

/// What a person may do about a link that this install did not take.
const DELETE_IT_YOURSELF: &str = "If you want it gone, delete it yourself.";

/// What is said of a link that was left. The same line serves the plan and the run, and a window shows it under the step, as it shows the other lines that leave a step to the person.
pub fn left_words(left: &Left, home: &Path) -> String {
    let at = shown(&left.at, Some(home));
    let app = |program: &Path| shown(program.ancestors().nth(3).unwrap_or(program), Some(home));
    match &left.why {
        Owner::Another(program) => format!("The link {at} goes to another install of Cursio ({}), so it is left as it is. {DELETE_IT_YOURSELF}", app(program)),
        Owner::Unknown(program) => format!(
            "The link {at} goes to a Cursio app ({}), and this copy of Cursio does not stand in an Applications folder, so it cannot tell whether the link is its own and leaves it as it is. {DELETE_IT_YOURSELF}",
            app(program)
        ),
        Owner::Unreadable => format!("The link {at} cannot be read, so it is left as it is. {DELETE_IT_YOURSELF}"),
        Owner::This | Owner::Foreign => String::new(),
    }
}

/// The disk as the removal reads it: the same entries, but a link that is not this install's is shown as a name that holds nothing of Cursio's, so that `remove_some` takes only the links that are, and what was shown so
/// is kept, to be said (`into_left`). The plan, the preview of a window, the press and a second try each read the disk through one of these when they run, so what the person was told would go is not taken as read:
/// what stands at the name then is looked at again.
pub struct Owned<'a> {
    disk: &'a dyn Disk,
    own: Option<&'a Path>,
    left: RefCell<Vec<Left>>,
}

impl<'a> Owned<'a> {
    pub fn new(disk: &'a dyn Disk, own: Option<&'a Path>) -> Owned<'a> {
        Owned { disk, own, left: RefCell::new(Vec::new()) }
    }

    /// The links that were left, in the order they were looked at.
    pub fn into_left(self) -> Vec<Left> {
        self.left.into_inner()
    }
}

impl Disk for Owned<'_> {
    fn entry(&self, dir: &Path) -> Entry {
        let found = self.disk.entry(dir);
        if let Entry::Link { to, works } = &found {
            match owner_of(dir, to, *works, self.own) {
                Owner::This | Owner::Foreign => {}
                why => {
                    self.left.borrow_mut().push(Left { at: dir.join(LINK_FILE), why });
                    return Entry::Other;
                }
            }
        }
        found
    }

    fn writable(&self, dir: &Path) -> bool {
        self.disk.writable(dir)
    }

    fn link(&self, to: &Path, at: &Path) -> std::io::Result<()> {
        self.disk.link(to, at)
    }

    fn unlink(&self, at: &Path) -> std::io::Result<()> {
        self.disk.unlink(at)
    }

    fn make_dir(&self, dir: &Path) -> std::io::Result<()> {
        self.disk.make_dir(dir)
    }

    fn mine(&self, dir: &Path) -> bool {
        self.disk.mine(dir)
    }
}

/// What the Remove of Settings does: `remove_some` for the links of this install. A link that another install keeps its command in, one that this copy cannot tell the owner of, and one that cannot be read are left
/// where they are, and the words of the answer say so for each (`left_words`). A removal that left a link and took none is a refusal that took nothing, so no mark of a removal is kept for it; one that took some
/// and left others says what it took and what it left. What stands at each name is read when this runs, and so again at a second press.
pub fn remove_own(know: &Know, disk: &dyn Disk) -> Result<Vec<PathBuf>, Refused> {
    let owned = Owned::new(disk, know.binary);
    let done = remove_some(know, &owned);
    let left: Vec<String> = owned.into_left().iter().map(|one| left_words(one, know.home)).collect();
    if left.is_empty() {
        return done;
    }
    let left = left.join(" ");
    match done {
        Ok(gone) if gone.is_empty() => Err(Refused { words: left, taken: 0 }),
        Ok(gone) => Err(taken_and_left(&gone, left, know.home)),
        Err(refused) => Err(Refused { words: format!("{} {left}", refused.words), taken: refused.taken }),
    }
}

/// The words of a removal that took the links `gone` and left others: what was taken is said in the frame that a removal which took some and was refused the rest uses.
fn taken_and_left(gone: &[PathBuf], left: String, home: &Path) -> Refused {
    let taken: Vec<String> = gone.iter().map(|at| shown(at, Some(home))).collect();
    let words = match taken.as_slice() {
        [one] => tr_f!("{refused} The link at {one} was taken away.", refused = left, one = one),
        many => tr_f!("{refused} The links at {many} were taken away.", refused = left, many = many.join(", ")),
    };
    Refused { words, taken: taken.len() }
}
