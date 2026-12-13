//! A stage of many files goes in steps. Five thousand files took 48 seconds in one call of git on a busy Mac, and for all that time the window said only that it was working and
//! could not be asked to stop. Each step is a call of its own (`STEP` files), the foot of the Changes view says how far it is, and Stop ends it between two steps with what was
//! staged kept. A call of git is never cut off halfway: that leaves `index.lock` behind.

use super::ship::Do;
use crate::diff::thousands;
use crate::gitops;

/// How many files one step holds: about a tenth of what took 48 seconds. A stage of no more than this is one call, as it always was.
pub(super) const STEP: usize = 500;

/// How far a stage in steps has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Steps {
    pub done: usize,
    pub total: usize,
    /// Stop was pressed: the step that is under way ends, and no other is begun.
    pub stop: bool,
}

impl Steps {
    pub(super) fn new(total: usize) -> Steps {
        Steps { done: 0, total, stop: false }
    }

    /// A step of `count` files is staged.
    pub(super) fn did(&mut self, count: usize) {
        self.done = (self.done + count).min(self.total);
    }

    /// Some of the files were not staged, because it was stopped.
    pub(super) fn cut_short(&self) -> bool {
        self.done < self.total
    }

    /// What the foot says of it while it goes on.
    pub(super) fn words(&self) -> String {
        if self.stop {
            return tr!("Stopping after this step\u{2026}").to_string();
        }
        tr_f!("Staging {done} of {total} files\u{2026}", done = thousands(self.done), total = thousands(self.total))
    }

    /// What is said when it was stopped before it was whole.
    pub(super) fn left_words(&self) -> String {
        tr_f!("Stopped: {done} of {total} files are staged, the rest are not", done = thousands(self.done), total = thousands(self.total))
    }
}

/// A stage cut into steps: the paths of each, and whether one call at the end stages what the list of changes could not show (a project that has more changes than the
/// list keeps, `gitops::Status::more`).
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Plan {
    pub groups: Vec<Vec<String>>,
    pub rest: bool,
}

impl Plan {
    pub(super) fn total(&self) -> usize {
        self.groups.iter().map(Vec::len).sum()
    }
}

/// How a stage is cut into steps; none when it is no more than one step, which is then asked in one call. A stage of everything is cut by the list of what has changed, which the
/// panel shows: no step is longer than `STEP` of its entries (a folder of new files is one entry, and git takes it whole).
pub(super) fn plan_of(what: &Do, status: Option<&gitops::Status>) -> Option<Plan> {
    let (paths, rest): (Vec<String>, bool) = match what {
        Do::Stage(paths) => (paths.clone(), false),
        Do::StageAll => {
            let status = status?;
            (status.unstaged().flat_map(|file| file.here()).collect(), status.more > 0)
        }
        _ => return None,
    };
    (paths.len() > STEP).then(|| Plan { groups: paths.chunks(STEP).map(<[String]>::to_vec).collect(), rest })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in change list: `count` files that are new or changed in the folder, and `more` that the list had no room for.
    fn status_of(count: usize, more: usize) -> gitops::Status {
        let files = (0..count)
            .map(|number| gitops::File {
                path: format!("src/part {}/file-{number:05}.rs", number % 7),
                worktree: (number % 2 == 0).then_some(gitops::Kind::Modified),
                untracked: number % 2 == 1,
                ..gitops::File::default()
            })
            .collect();
        gitops::Status { files, more, ..gitops::Status::default() }
    }

    #[test]
    fn a_stage_of_thousands_of_files_goes_in_steps_that_are_none_longer_than_a_step_and_lose_no_file() {
        let status = status_of(20_000, 0);
        let plan = plan_of(&Do::StageAll, Some(&status)).expect("twenty thousand files are cut into steps");
        assert!(plan.groups.iter().all(|group| !group.is_empty() && group.len() <= STEP));
        assert_eq!(plan.groups.len(), 20_000usize.div_ceil(STEP));
        let again: Vec<String> = plan.groups.concat();
        let listed: Vec<String> = status.unstaged().flat_map(|file| file.here()).collect();
        assert_eq!(again, listed, "the same files in the same order, each once");
        assert_eq!(plan.total(), 20_000);
        assert!(!plan.rest);
    }

    #[test]
    fn a_stage_of_a_step_or_less_is_still_one_call() {
        assert_eq!(plan_of(&Do::StageAll, Some(&status_of(STEP, 0))), None);
        assert_eq!(plan_of(&Do::StageAll, Some(&status_of(0, 0))), None);
        let paths: Vec<String> = (0..STEP).map(|number| format!("f{number}")).collect();
        assert_eq!(plan_of(&Do::Stage(paths.clone()), None), None);
        let mut one_more = paths;
        one_more.push("last".to_string());
        let plan = plan_of(&Do::Stage(one_more), None).expect("one file over a step is two steps");
        assert_eq!(plan.groups.iter().map(Vec::len).collect::<Vec<_>>(), [STEP, 1]);
        // Nothing but a stage is cut, and a stage of everything with no list to cut it by is one call.
        assert_eq!(plan_of(&Do::UnstageAll, Some(&status_of(5_000, 0))), None);
        assert_eq!(plan_of(&Do::StageAll, None), None);
    }

    #[test]
    fn a_list_that_was_cut_leaves_one_call_at_the_end_for_what_it_could_not_show() {
        let plan = plan_of(&Do::StageAll, Some(&status_of(3_000, 12_000))).expect("cut into steps");
        assert!(plan.rest, "twelve thousand more are staged by the call at the end");
        assert_eq!(plan.total(), 3_000);
        // Where the list that was cut holds few files to stage, the stage is one call for everything, as before.
        assert_eq!(plan_of(&Do::StageAll, Some(&status_of(20, 12_000))), None);
    }

    #[test]
    fn how_far_a_stage_is_never_runs_past_the_whole_and_a_stop_leaves_the_rest() {
        let mut steps = Steps::new(1_200);
        for group in [500, 500, 500] {
            steps.did(group);
        }
        assert_eq!((steps.done, steps.total), (1_200, 1_200), "a last step that was a short one does not overrun");
        assert!(!steps.cut_short());
        let mut stopped = Steps::new(5_000);
        stopped.did(STEP);
        stopped.stop = true;
        assert!(stopped.cut_short(), "a stop after the first step leaves the other nine");
        assert_ne!(stopped.words(), Steps::new(5_000).words(), "the foot says it is stopping");
    }
}
