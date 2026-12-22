//! Which program is in front of a pane, told by what a name cannot say.
//!
//! `watch_panes` tells the windows what runs in front of each pane by its name, and a window takes a program of the same name as the one before it for the one that was there. A command
//! that ends and the same command begun again at once (`make; make`, a loop of `sleep`, a program quit and started anew between two looks of the watch) leaves the name as it was and never lets
//! the shell be seen between, and a shell that marks nothing of its lines leaves nothing else to tell the two by. The system does tell them apart: each runs in a group of its own (a Windows has
//! the program's own number), and with that number and the moment it began a program is none other than itself for as long as it runs. This keeps that for each pane as one number that is another
//! each time another program takes the front and the same for as long as one stays (`Runs`). The windows are told it (`Reply::Info::front`) and only compare it with the one they were told
//! before: no name, no arguments and no line that anyone typed is read for it.

use crate::os_process::Pid;
use crate::procinfo;

/// The program in front of a pane as the system tells it from every other: the number of the group it leads (a Windows has no group, and gives the program's own number), and when it began,
/// where the system says (`procinfo::began_exactly`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Seen {
    group: Pid,
    began: Option<u64>,
}

impl Seen {
    pub(super) fn new(group: Pid, began: Option<u64>) -> Seen {
        Seen { group, began }
    }

    /// What is found of the program in front of the pane whose own program is `shell`, when `group` is what leads the pane's terminal. The pane's own program is not asked when it began: it is in
    /// front while the pane is at its prompt (and, in a Thread, for as long as the Thread lives), nothing that a restart would end runs in front of it, and its number is its own for as long as
    /// the pane lives.
    pub(super) fn of(group: Pid, shell: Pid) -> Seen {
        Seen::new(group, if group == shell { None } else { procinfo::began_exactly(group) })
    }
}

/// What has been seen in front of one pane, and the number of the program that is there now.
#[derive(Default)]
pub(super) struct Runs {
    seen: Option<Seen>,
    run: u32,
}

impl Runs {
    /// Takes one look at what is in front and says whether the number that the windows are told is another now, which is for the first look (it gives the first number, and a window that is told it has the
    /// one to compare the next with) and for a program that is another than the one the look before found. The same group is the same program for as long as it stays, and so is a group whose start
    /// could not be read at this look (a program of more rights than this one, or one that is on its way out) or at the one before. Only a group that is another, or a start that is another for the
    /// same group (its number was handed out again), is another program. A start that was not known and is now is kept, so that the program is told from the one that takes its number next.
    pub(super) fn look(&mut self, now: Seen) -> bool {
        let Some(last) = self.seen else {
            *self = Runs { seen: Some(now), run: 1 };
            return true;
        };
        let another = last.group != now.group || matches!((last.began, now.began), (Some(was), Some(is)) if was != is);
        if another {
            self.seen = Some(now);
            // The number is never nought once there is one: nought is what a window that was told none has.
            self.run = self.run.checked_add(1).unwrap_or(1);
        } else if last.began.is_none() && now.began.is_some() {
            self.seen = Some(Seen { began: now.began, ..last });
        }
        another
    }

    /// The number that the windows are told: none before the first look, and from then on that of the program that was last in front, which is another each time another takes the front.
    pub(super) fn told(&self) -> Option<u32> {
        Some(self.run).filter(|run| *run > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(group: Pid, began: u64) -> Seen {
        Seen::new(group, Some(began))
    }

    fn told_after(looks: &[Seen]) -> (Option<u32>, Vec<bool>) {
        let mut runs = Runs::default();
        let changes = looks.iter().map(|&look| runs.look(look)).collect();
        (runs.told(), changes)
    }

    #[test]
    fn nothing_is_told_before_the_first_look_and_the_first_look_gives_the_first_number() {
        assert_eq!(Runs::default().told(), None);
        assert_eq!(told_after(&[seen(100, 5)]), (Some(1), vec![true]));
    }

    #[test]
    fn a_program_that_stays_in_front_keeps_its_number_however_long_it_is_looked_at() {
        let looks = vec![seen(100, 5); 50];
        let (told, changes) = told_after(&looks);
        assert_eq!(told, Some(1));
        assert_eq!(changes.iter().filter(|&&changed| changed).count(), 1, "only the first look changes what the windows are told");
    }

    #[test]
    fn a_program_that_takes_the_front_of_one_that_ended_between_two_looks_is_another_whatever_it_is_called() {
        // The group is all the watch compares: the same command begun again at once leads a group of its own, with no shell between and no mark.
        assert_eq!(told_after(&[seen(100, 5), seen(137, 9)]), (Some(2), vec![true, true]));
        assert_eq!(told_after(&[seen(100, 5), seen(137, 9), seen(160, 12)]), (Some(3), vec![true, true, true]));
        // Two that began within one tick of the system's clock have one start, and the group is still another.
        assert_eq!(told_after(&[seen(100, 5), seen(137, 5)]), (Some(2), vec![true, true]));
    }

    #[test]
    fn a_group_number_that_is_handed_out_again_is_another_program_by_the_moment_it_began() {
        assert_eq!(told_after(&[seen(100, 5), seen(100, 90_000)]), (Some(2), vec![true, true]));
    }

    #[test]
    fn the_shell_taking_the_front_and_giving_it_away_is_a_change_each_way() {
        let shell = Seen::new(10, None);
        assert_eq!(told_after(&[seen(100, 5), shell, shell, seen(100, 5)]), (Some(3), vec![true, true, false, true]));
    }

    #[test]
    fn a_start_that_cannot_be_read_does_not_make_the_same_program_another() {
        // The look after an unreadable one finds the start again, and it is the one that was kept.
        let unread = Seen::new(100, None);
        assert_eq!(told_after(&[seen(100, 5), unread, unread, seen(100, 5)]), (Some(1), vec![true, false, false, false]));
        // The start that was read is kept through the looks that could not read it, so the program that takes the same group number after is told from it.
        assert_eq!(told_after(&[seen(100, 5), unread, seen(100, 6)]), (Some(2), vec![true, false, true]));
        // Still the program that was first told by its group alone, and still told from the one that takes its number after.
        assert_eq!(told_after(&[unread, seen(100, 5), seen(100, 5)]), (Some(1), vec![true, false, false]));
        assert_eq!(told_after(&[unread, seen(100, 5), seen(100, 6)]), (Some(2), vec![true, false, true]));
        // A group that is another is another though neither start is known.
        assert_eq!(told_after(&[unread, Seen::new(101, None)]), (Some(2), vec![true, true]));
    }

    #[test]
    fn the_number_never_goes_back_to_nought() {
        let mut runs = Runs { seen: Some(seen(1, 1)), run: u32::MAX };
        assert!(runs.look(seen(2, 2)));
        assert_eq!(runs.told(), Some(1));
    }

    #[test]
    fn the_shell_of_a_pane_is_not_asked_when_it_began_and_another_program_is() {
        let me = std::process::id() as Pid;
        assert_eq!(Seen::of(me, me), Seen::new(me, None));
        assert_eq!(Seen::of(me, me + 1), Seen::new(me, procinfo::began_exactly(me)));
        assert!(Seen::of(me, me + 1).began.is_some(), "a running program says when it began");
    }

    /// A process that runs says when it began, the same each time it is asked, and one that is gone says none: so a number that was handed out again is told from the process that had it.
    #[cfg(unix)]
    #[test]
    fn a_running_process_gives_the_same_start_each_time_and_none_once_it_is_gone() {
        let mut child = std::process::Command::new("sleep").arg("30").spawn().expect("sleep starts");
        let pid = child.id() as Pid;
        let began = procinfo::began_exactly(pid).expect("a running process says when it began");
        assert_eq!(procinfo::began_exactly(pid), Some(began));
        child.kill().expect("sleep is stopped");
        child.wait().expect("sleep is gathered");
        assert_eq!(procinfo::began_exactly(pid), None);
    }
}
