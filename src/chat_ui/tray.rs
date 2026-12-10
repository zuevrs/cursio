//! The tray of what the agent left running (`b1422`; Paseo 0.16 and Zeron 0.3 put the background programs of an agent in the open, one row each with
//! a Stop, and keep them there after the turn is over): ONE quiet block above the field that lists the programs the Thread's agent started and that
//! are still there, and that has no room at all while there is none.
//!
//! The data is not new. What a Thread left running is read where the agent's program is known (the engine reads the processes below the adapter,
//! `running::scan`, and tells the window when the list changes: `Event::Running`, `ChatLog::running`); a program that the agent WAITS for in its
//! current call is not left behind and is not a row (`running::Watch::look`). This file is the window's side of it: what a row says, how many rows
//! there are, and which program a press is for. Everything here is data in and data out, so that a test makes the list up, hostile as it likes. The
//! drawing is `tray_view.rs`.
//!
//! The window does not trust the list it is told. A name is made one plain line and cut whole at a letter count (a newline, a control character, a
//! character that turns the text round are out), a program that is told twice is one row, a number that no program has is no row, and the press is
//! matched against the list as it is NOW by the program's number and its start together: a number that another program was given a moment later
//! is not the one that was drawn.

use crate::running::{self, Left, StopState};

/// How many rows the tray draws; the programs after them are one line, `and 3 more`.
pub(super) const MOST_ROWS: usize = 5;

/// The tray reads the list again, and so draws how long each program has been there again, every this many seconds of the Thread's own
/// ticker, which is a second long, and only while it has a row. A Thread that has nothing running draws nothing for it.
pub(super) const READ_EVERY: u32 = 3;

/// A program is named by its number and the second it began in: a number is given to another program when one ends.
pub(super) type Key = (i32, u64);

/// One program of the tray.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Row {
    pub(super) key: Key,
    /// What the row calls it: the name that the system gives it, with the first words after the name where it is a runner (`npm run dev`).
    pub(super) label: String,
    /// When it began, in whole seconds since 1970: how long it has been there is counted with the window's own clock.
    pub(super) since: u64,
    /// How far a Stop that was pressed has got, with its reason made plain.
    pub(super) stop: StopState,
}

/// The tray as it stands: the rows it draws, oldest first, and how many programs there are after them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Tray {
    pub(super) rows: Vec<Row>,
    pub(super) more: usize,
}

impl Tray {
    /// The tray of the programs a Thread was told of. Each program is listed once (a program told twice is one row), oldest first, and a number
    /// that cannot be a program's (zero or less: a signal to it would reach a whole group, or every program there is) is no row at all.
    pub(super) fn of(left: &[Left]) -> Tray {
        // The list is read as the pane's menu, its card and the card of its tab read it (`running::listed`, b2647): one reading, so that all say the same number.
        let each = running::listed(left);
        let more = each.len().saturating_sub(MOST_ROWS);
        Tray { rows: each.into_iter().take(MOST_ROWS).map(Row::of).collect(), more }
    }

    /// Every program of the list, oldest first, as the list of the Thread's helpers has them (`subagent_list`): it has no `and 3 more` line, and so it takes them all.
    pub(super) fn all(left: &[Left]) -> Vec<Row> {
        running::listed(left).into_iter().map(Row::of).collect()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// How many programs the list holds: the rows, and those behind them.
    pub(super) fn count(&self) -> usize {
        self.rows.len() + self.more
    }

    /// The program that a press on the Stop of the row `key` is for, found in THIS list, which is the Thread's as it is at the moment of the press and
    /// not the one that was drawn: a program that ended since is not there, and a number that was given to another program since does not match the
    /// start that was drawn, so the press is for nobody. A program that was asked to stop a moment ago has no Stop to press.
    pub(super) fn press(&self, key: Key) -> Option<i32> {
        self.rows.iter().find(|row| row.key == key).filter(|row| row.offers_a_press()).map(|row| row.key.0)
    }
}

impl Row {
    fn of(left: &Left) -> Row {
        let label = running::label(left).unwrap_or_else(|| tr!(crate::words_running::PROCESSES.unnamed).to_string());
        Row { key: (left.pid, left.since), label, since: left.since, stop: running::stop_of(left) }
    }

    /// Whether the row has a button: the first press asks the program to end, `Stop anyway` ends it with no asking once the wait is over, and a
    /// signal that could not be sent may be sent again. Between the ask and the wait there is nothing to press.
    pub(super) fn offers_a_press(&self) -> bool {
        !matches!(self.stop, StopState::Asked)
    }

    /// Whether the button is there at rest and not only where the pointer or the keyboard is: a program that did not end when it was asked is
    /// the thing the person is looking at, and what to press next is shown with the words that say so.
    pub(super) fn shows_its_press(&self) -> bool {
        matches!(self.stop, StopState::Stuck | StopState::Failed { .. })
    }
}

/// One background task of the agent that the tray lists under the programs: what the agent said it runs apart from its turns (`async_task_spawned`, a row of the roster that
/// has a kind). It is the agent's own task and has no number of a program: it is named by the id that the agent gave it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TaskRow {
    pub(super) id: String,
    /// What the row calls it: the agent's name for it made one plain line.
    pub(super) label: String,
    /// What kind the agent calls it (`shell`, `workflow`, `monitor`, `task`), made one plain word.
    pub(super) kind: String,
    /// The agent said in the frame of the task that it can end it itself (`canStop`): only then there is a Stop, and a press asks the agent by its own request.
    pub(super) can_stop: bool,
    /// A Stop was asked and the agent has not said the end yet: the row says so and has nothing to press.
    pub(super) stopping: bool,
    /// The file that the agent said keeps what the task prints (`outputFilePath`), as it wrote it: only then the row has a `Log`, and a press is looked at as the press on a path of a tool is.
    pub(super) log: Option<String>,
}

impl TaskRow {
    /// Whether the row has a button: the agent said it takes the Stop of this task, and no Stop of it waits for an answer.
    pub(super) fn offers_a_press(&self) -> bool {
        self.can_stop && !self.stopping
    }
}

/// The kind of task that the agent calls `turn` is the agent's own work between the person's messages (it is told so the Thread stays awake for it), and the Thread has its own
/// way to stop what the agent is doing: it is no row.
const OWN_TURN: &str = "turn";

/// Whether the agent told this row of the roster as a task of its own (it has a kind, and the kind is not its own turn): the tray draws such a row, so the roster of the agents
/// (`chip Agents`, its count and its card) does not list it a second time.
pub(super) fn is_task(sub: &crate::acp::plan::Subagent) -> bool {
    sub.task_type.as_deref().is_some_and(|kind| kind != OWN_TURN)
}

/// The background tasks of the agent as the tray draws them: the rows of the roster that the agent told as tasks of its own (they have a kind), that are still at work, in the order the
/// agent told them. The window does not trust the list: a name is made one plain line and cut, a task told twice is one row (the first telling stands), and a task with no id
/// is no row, since a press would have nobody to be for.
pub(super) fn tasks_of(roster: &[crate::acp::plan::Subagent]) -> Vec<TaskRow> {
    use crate::acp::plan::AgentStatus;
    let mut tasks: Vec<TaskRow> = Vec::new();
    for row in roster {
        let Some(kind) = row.task_type.as_deref() else { continue };
        let at_work = row.detached && matches!(row.status, AgentStatus::Pending | AgentStatus::Running);
        if !at_work || kind == OWN_TURN || row.id.trim().is_empty() || tasks.iter().any(|told| told.id == row.id) {
            continue;
        }
        tasks.push(TaskRow {
            id: row.id.clone(),
            // A task that the agent gave no name is said to have none: it is no process, and it never called itself a subagent.
            label: crate::wire::tidy(&row.description, running::LABEL_MOST).unwrap_or_else(|| tr!(crate::words_running::PROCESSES.unnamed_task).to_string()),
            kind: crate::wire::tidy(kind, 24).unwrap_or_default(),
            can_stop: row.can_stop,
            stopping: row.stopping,
            log: row.output_file.clone().filter(|path| !path.trim().is_empty() && !path.chars().any(char::is_control)),
        });
    }
    tasks
}

/// What the agent says it is at the right of a task's row: its own kind of task in plain words, or the word as the agent gave it where this window has none for it.
pub(super) fn kind_words(kind: &str) -> String {
    match kind {
        "shell" => tr!("command").to_string(),
        "workflow" => tr!("workflow").to_string(),
        "monitor" => tr!("monitor").to_string(),
        "task" => tr!("task").to_string(),
        other => other.to_string(),
    }
}

/// What the head of the tray says: the programs alone are processes; where the agent also has tasks of its own that are none, one count of everything it left going.
pub(super) fn head_words(programs: usize, tasks: usize) -> String {
    use crate::words_running::PROCESSES;
    if tasks == 0 { PROCESSES.count(programs) } else { PROCESSES.count_in_the_background(programs + tasks) }
}

/// What the line of the agent's own says: the group, and how many programs are in it. The line is shut until a press opens it (`tray_view.rs`).
pub(super) fn own_words(count: usize) -> String {
    tr_f!("The agent's own \u{b7} {n}", n = count)
}

/// Whether the Thread's second `n` (counted from when it was opened) is one at which the tray is drawn again.
pub(super) fn is_read_second(n: u32) -> bool {
    n.is_multiple_of(READ_EVERY)
}

/// Whether a tray may stand: the agent's program is up (a Thread whose program ended has nobody to take a Stop, and what it listed is no longer
/// read), the Thread is not a picture that is kept, and no question of the agent's has the place over the field.
pub(super) fn may_stand(over: bool, kept: bool, asking: bool) -> bool {
    !over && !kept && !asking
}

/// Whether the tray stands in the place of the chip `Running 2` of the row over the field. It does: the same programs are listed in the open, and
/// the chip is for where they are not (retired with its card when the tray is kept; `running_count`, which the chip counts with, asks `chip_count`).
const REPLACES_CHIP: bool = true;

#[cfg(test)]
thread_local! {
    /// A test of the chip's own card puts the chip back (`ChipBack`), so that what the card does is still pinned while it is in the code.
    static CHIP_BACK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the tray is drawn. When the chip is the one that says the programs (`REPLACES_CHIP` turned off, or a test of the chip's card) the tray is
/// not: the same programs are never said twice, and a card of the chip that lies over the tray would be pressed through.
pub(super) fn stands() -> bool {
    #[cfg(test)]
    if CHIP_BACK.with(std::cell::Cell::get) {
        return false;
    }
    REPLACES_CHIP
}

/// What the chip over the field counts: the programs, where the tray does not already say them.
pub(super) fn chip_count(running: usize) -> usize {
    if stands() { 0 } else { running }
}

/// Puts the chip back for as long as it lives, for a test of the chip's card; the flag of the process goes back where it was when the test ends,
/// also when an assertion fails.
#[cfg(test)]
pub(crate) struct ChipBack;

#[cfg(test)]
impl ChipBack {
    pub(crate) fn put() -> ChipBack {
        CHIP_BACK.with(|back| back.set(true));
        ChipBack
    }
}

#[cfg(test)]
impl Drop for ChipBack {
    fn drop(&mut self) {
        CHIP_BACK.with(|back| back.set(false));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_ui::running_card::stop_words;
    use crate::running::{LABEL_MOST, WHY_MOST};
    use crate::theme::{Appearance, Theme};

    fn left(pid: i32, since: u64, name: &str) -> Left {
        Left { pid, name: name.into(), folder: None, since, tail: Vec::new(), stop: StopState::Running }
    }

    fn many(n: i32) -> Vec<Left> {
        (1..=n).map(|pid| left(pid, 1_700_000_000 + pid as u64, &format!("sleep {pid}"))).collect()
    }

    #[test]
    fn a_tray_with_nothing_in_it_has_no_row_and_no_more() {
        let tray = Tray::of(&[]);
        assert!(tray.is_empty() && tray.more == 0 && tray == Tray::default());
    }

    #[test]
    fn one_program_is_one_row_with_its_name_and_when_it_began() {
        let tray = Tray::of(&[left(4101, 1_700_000_000, "npm run dev")]);
        assert_eq!(tray.rows.len(), 1);
        assert_eq!(tray.more, 0);
        assert_eq!((tray.rows[0].key, tray.rows[0].label.as_str(), tray.rows[0].since), ((4101, 1_700_000_000), "npm run dev", 1_700_000_000));
    }

    #[test]
    fn five_programs_are_five_rows_and_a_sixth_is_the_line_that_counts_the_rest() {
        assert_eq!((Tray::of(&many(5)).rows.len(), Tray::of(&many(5)).more), (5, 0), "five fill the tray and say nothing more");
        let eight = Tray::of(&many(8));
        assert_eq!((eight.rows.len(), eight.more), (MOST_ROWS, 3), "eight are five rows and `and 3 more`");
        assert_eq!(eight.rows.iter().map(|row| row.key.0).collect::<Vec<_>>(), [1, 2, 3, 4, 5], "the oldest are the rows: the ones that were left first");
        assert_eq!(Tray::of(&many(6)).more, 1);
    }

    #[test]
    fn two_hundred_programs_are_five_rows_and_the_count_of_the_rest_and_cost_nothing_to_draw() {
        let tray = Tray::of(&many(200));
        assert_eq!((tray.rows.len(), tray.more), (MOST_ROWS, 195));
        let mut hostile = many(200);
        hostile.iter_mut().for_each(|one| one.name = "x".repeat(10_000));
        let tray = Tray::of(&hostile);
        assert!(tray.rows.iter().all(|row| row.label.chars().count() <= LABEL_MOST), "only the rows that are drawn are made, and each is cut");
    }

    #[test]
    fn the_rows_are_oldest_first_whatever_order_they_were_told_in() {
        let told = vec![left(30, 1_700_000_300, "c"), left(10, 1_700_000_100, "a"), left(20, 1_700_000_100, "b")];
        let tray = Tray::of(&told);
        assert_eq!(tray.rows.iter().map(|row| row.key.0).collect::<Vec<_>>(), [10, 20, 30], "by the second it began in, and by the number for the same second");
    }

    #[test]
    fn a_name_of_ten_thousand_letters_is_one_short_line_that_ends_in_an_ellipsis() {
        let tray = Tray::of(&[left(1, 5, &"a".repeat(10_000))]);
        let label = &tray.rows[0].label;
        assert_eq!(label.chars().count(), LABEL_MOST, "cut to the count, the ellipsis is one of the letters: {label:?}");
        assert!(label.ends_with('\u{2026}'));
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
        // The family is seven chars and begins at letter 56 of 60: it does not fit whole, so none of it is there (half a family is worse than none).
        let tray = Tray::of(&[left(2, 5, &format!("{}{family}", "a".repeat(LABEL_MOST - 4)))]);
        assert_eq!(tray.rows[0].label, format!("{}\u{2026}", "a".repeat(LABEL_MOST - 4)), "a family is whole or it is not there");
    }

    #[test]
    fn a_name_with_a_newline_a_control_or_a_character_that_turns_the_text_round_is_one_plain_line() {
        let tray = Tray::of(&[left(1, 5, "npm run\ndev\r\n--port\t3000\u{1b}[31m\u{7}\u{0}"), left(2, 6, "file\u{202e}gpj.exe"), left(3, 7, "   \n\t  ")]);
        assert_eq!(tray.rows[0].label, "npm run dev --port 3000 [31m", "a newline and a tab are a space, an escape and a bell are not shown");
        assert!(!tray.rows[1].label.contains('\u{202e}'), "a right-to-left override would turn the end of a name round: {:?}", tray.rows[1].label);
        assert_eq!(tray.rows[2].label, crate::words_running::PROCESSES.unnamed, "a name of nothing but space is not a blank row");
        for row in &tray.rows {
            assert!(!row.label.chars().any(char::is_control), "{:?}", row.label);
        }
    }

    #[test]
    fn a_program_that_is_told_twice_is_one_row_and_two_that_share_a_name_are_two() {
        let one = left(4101, 1_700_000_000, "npm run dev");
        assert_eq!(Tray::of(&[one.clone(), one.clone(), one.clone()]).rows.len(), 1, "the same number and start is the same program");
        let twice = Tray::of(&[left(1, 5, "sleep 600"), left(2, 6, "sleep 600")]);
        assert_eq!(twice.rows.len(), 2, "two programs with one name are two programs");
        assert_ne!(twice.rows[0].key, twice.rows[1].key);
    }

    #[test]
    fn a_number_that_no_program_has_is_no_row_because_a_signal_to_it_would_reach_a_whole_group() {
        let tray = Tray::of(&[left(0, 5, "zero"), left(-1, 5, "every program"), left(-4101, 5, "a group"), left(7, 5, "real")]);
        assert_eq!(tray.rows.iter().map(|row| row.key.0).collect::<Vec<_>>(), [7]);
        assert_eq!(tray.more, 0, "and they are not counted in the rest");
        assert_eq!(tray.press((0, 5)), None);
        assert_eq!(tray.press((-1, 5)), None);
    }

    #[test]
    fn a_program_that_ends_between_two_reads_is_gone_with_its_row_and_a_press_that_was_drawn_for_it_is_for_nobody() {
        let before = Tray::of(&many(3));
        let drawn = before.rows[1].key;
        assert_eq!(before.press(drawn), Some(2), "while it runs the press is for it");
        let after = Tray::of(&[many(3)[0].clone(), many(3)[2].clone()]);
        assert_eq!(after.rows.len(), 2);
        assert_eq!(after.press(drawn), None, "it ended between the draw and the press: nothing is told, and nobody else is stopped");
        assert_eq!(Tray::of(&[]).press(drawn), None, "the last one ended: no tray, no press");
    }

    #[test]
    fn a_number_that_another_program_was_given_a_moment_later_is_not_the_program_that_was_drawn() {
        let drawn = Tray::of(&[left(4101, 1_700_000_000, "npm run dev")]).rows[0].key;
        let reused = Tray::of(&[left(4101, 1_700_000_300, "vim notes.md")]);
        assert_eq!(reused.rows.len(), 1, "the new program is a row of its own");
        assert_ne!(reused.rows[0].key, drawn);
        assert_eq!(reused.press(drawn), None, "the press that was drawn for the old one does not reach the new one");
        assert_eq!(reused.press(reused.rows[0].key), Some(4101));
    }

    #[test]
    fn two_programs_told_with_one_number_and_two_starts_are_two_rows_each_pressed_by_its_own_start() {
        let tray = Tray::of(&[left(9, 1_700_000_000, "old"), left(9, 1_700_000_050, "new")]);
        assert_eq!(tray.rows.len(), 2);
        assert_eq!((tray.press((9, 1_700_000_000)), tray.press((9, 1_700_000_050)), tray.press((9, 1_700_000_999))), (Some(9), Some(9), None));
    }

    #[test]
    fn a_program_that_is_hidden_behind_the_rest_has_no_stop_to_press() {
        let tray = Tray::of(&many(8));
        assert_eq!(tray.press((8, 1_700_000_008)), None, "it is one of `and 3 more`: a row is what has a button");
        assert_eq!(tray.press((5, 1_700_000_005)), Some(5));
    }

    #[test]
    fn a_stop_that_was_asked_has_nothing_to_press_until_the_wait_is_over_and_a_failed_one_may_be_tried_again() {
        let mut told = many(4);
        told[0].stop = StopState::Running;
        told[1].stop = StopState::Asked;
        told[2].stop = StopState::Stuck;
        told[3].stop = StopState::Failed { why: "not allowed".into() };
        let tray = Tray::of(&told);
        let pressed: Vec<Option<i32>> = tray.rows.iter().map(|row| tray.press(row.key)).collect();
        assert_eq!(pressed, [Some(1), None, Some(3), Some(4)]);
        let shown: Vec<bool> = tray.rows.iter().map(Row::shows_its_press).collect();
        assert_eq!(shown, [false, false, true, true], "the button is there at rest only where the first press did not end it");
    }

    #[test]
    fn what_a_row_offers_is_what_the_card_of_a_stop_says_for_every_state_so_that_the_two_cannot_part() {
        let theme = Theme::new(Appearance::Dark);
        let states = [StopState::Running, StopState::Asked, StopState::Stuck, StopState::Failed { why: "no".into() }];
        for stop in states {
            let row = Row { key: (1, 1), label: "x".into(), since: 1, stop: stop.clone() };
            let (_, _, button) = stop_words(&stop, theme);
            assert_eq!(row.offers_a_press(), button.is_some(), "{stop:?}");
        }
    }

    #[test]
    fn a_reason_that_a_stop_could_not_be_sent_is_one_short_line_and_a_reason_of_nothing_is_none() {
        let mut told = left(1, 5, "x");
        told.stop = StopState::Failed { why: format!("{}\nsecond line\u{202e}", "z".repeat(500)) };
        let tray = Tray::of(&[told]);
        let StopState::Failed { why } = &tray.rows[0].stop else { panic!("{:?}", tray.rows[0].stop) };
        assert!(why.chars().count() <= WHY_MOST && !why.contains('\n') && !why.contains('\u{202e}'), "{why:?}");
        let mut blank = left(2, 6, "y");
        blank.stop = StopState::Failed { why: " \n ".into() };
        assert_eq!(Tray::of(&[blank]).rows[0].stop, StopState::Failed { why: String::new() });
    }

    #[test]
    fn the_tray_is_read_again_every_third_second_and_stands_only_where_a_stop_can_be_taken() {
        let seconds: Vec<u32> = (1..=9).filter(|n| is_read_second(*n)).collect();
        assert_eq!(seconds, [3, 6, 9]);
        assert!(may_stand(false, false, false));
        assert!(!may_stand(true, false, false), "the agent's program ended: nobody takes a Stop");
        assert!(!may_stand(false, true, false), "a Thread kept as a picture");
        assert!(!may_stand(false, false, true), "a question has the place over the field");
    }

    #[test]
    fn the_chip_counts_nothing_where_the_tray_says_the_programs_and_a_test_of_its_card_puts_it_back() {
        assert_eq!(chip_count(3), 0);
        assert!(stands());
        {
            let _back = ChipBack::put();
            assert_eq!(chip_count(3), 3);
            assert!(!stands(), "the chip and the tray never say the same programs together");
        }
        assert_eq!(chip_count(3), 0, "and it goes where it was when the test ends");
        assert!(stands());
    }

    fn task(id: &str, name: &str, kind: &str, can_stop: bool) -> crate::acp::plan::Subagent {
        crate::acp::plan::Subagent {
            id: id.into(),
            description: name.into(),
            detached: true,
            task_type: Some(kind.into()),
            can_stop,
            status: crate::acp::plan::AgentStatus::Running,
            ..Default::default()
        }
    }

    #[test]
    fn a_background_task_is_a_row_and_has_a_stop_only_where_the_agent_said_in_its_frame_that_it_can_end_it() {
        let rows = tasks_of(&[task("bx1", "Run the build", "shell", true), task("wf2", "Review the diff", "workflow", false)]);
        assert_eq!(rows.iter().map(|row| (row.id.as_str(), row.label.as_str(), row.kind.as_str())).collect::<Vec<_>>(), [("bx1", "Run the build", "shell"), ("wf2", "Review the diff", "workflow")]);
        assert_eq!(rows.iter().map(TaskRow::offers_a_press).collect::<Vec<_>>(), [true, false], "a task whose frame said nothing of a stop has none: nothing pretends");
        assert_eq!(kind_words("shell"), "command");
        assert_eq!(kind_words("something-new"), "something-new", "a kind that the window has no word for is shown as the agent gave it");
    }

    #[test]
    fn the_agents_own_turn_a_helper_that_runs_apart_and_a_task_that_is_over_are_no_rows() {
        use crate::acp::plan::{AgentStatus, Subagent};
        let mut over = task("old", "Ran the tests", "shell", true);
        over.status = AgentStatus::Completed;
        let omp_job = Subagent { id: "job".into(), description: "Scout".into(), detached: true, status: AgentStatus::Running, ..Subagent::default() };
        let attached = Subagent { task_type: Some("shell".into()), detached: false, ..task("child", "A helper", "shell", true) };
        let rows = tasks_of(&[task("autonomous-turn-1", "Claude is working", "turn", true), over, omp_job, attached, task("keep", "Watch the logs", "monitor", false)]);
        assert_eq!(rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(), ["keep"], "the agent's own turn has the Thread's Stop, a helper that runs apart is the roster's row, and what ended is gone");
    }

    #[test]
    fn a_task_told_twice_is_one_row_one_with_no_id_is_none_and_a_name_is_one_plain_line() {
        let long = "x".repeat(10_000);
        let rows = tasks_of(&[task("a", "first", "shell", true), task("a", "second", "shell", true), task("  ", "no id", "shell", true), task("b", &format!("npm run\ndev\u{202e}{long}"), "shell\u{7}", false)]);
        assert_eq!(rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(rows[0].label, "first", "the first telling stands");
        assert!(rows[1].label.chars().count() <= LABEL_MOST && !rows[1].label.contains('\n') && !rows[1].label.contains('\u{202e}'), "{:?}", rows[1].label);
        assert!(!rows[1].kind.chars().any(char::is_control), "{:?}", rows[1].kind);
    }

    #[test]
    fn the_head_counts_processes_alone_and_says_in_the_background_where_the_agent_has_tasks_that_are_none() {
        assert_eq!(head_words(1, 0), "1 process");
        assert_eq!(head_words(3, 0), "3 processes");
        assert_eq!(head_words(0, 2), "2 in the background", "a workflow and a monitor are no process");
        assert_eq!(head_words(2, 1), "3 in the background", "programs and tasks are counted together under the one word that is true of both");
    }

    #[test]
    fn a_task_that_the_agent_gave_no_name_is_said_to_have_none_and_is_never_called_a_subagent() {
        let rows = tasks_of(&[task("t1", "", "workflow", false), task("t2", "  \n ", "monitor", false)]);
        assert_eq!(rows.iter().map(|row| row.label.as_str()).collect::<Vec<_>>(), ["Unnamed task", "Unnamed task"]);
        assert_eq!(rows.iter().map(|row| row.kind.as_str()).collect::<Vec<_>>(), ["workflow", "monitor"], "what the agent did say of it stays");
    }

    #[test]
    fn the_log_of_a_task_is_the_path_that_the_agent_said_and_none_where_it_said_nothing_or_a_path_with_a_control_character() {
        let mut said = task("bx1", "Run the build", "shell", true);
        said.output_file = Some("/tmp/claude/tasks/bx1.output".into());
        let mut blank = task("bx2", "Serve", "shell", true);
        blank.output_file = Some("   ".into());
        let mut hostile = task("bx3", "Watch", "shell", true);
        hostile.output_file = Some("/tmp/a\nb/../../etc/passwd\u{1b}[2J".into());
        let rows = tasks_of(&[said, blank, hostile, task("bx4", "Quiet", "shell", true)]);
        assert_eq!(rows.iter().map(|row| row.log.as_deref()).collect::<Vec<_>>(), [Some("/tmp/claude/tasks/bx1.output"), None, None, None]);
    }

    #[test]
    fn a_task_that_was_asked_to_stop_says_so_and_has_nothing_to_press() {
        let mut asked = task("bx1", "Run the build", "shell", true);
        asked.stopping = true;
        let rows = tasks_of(&[asked]);
        assert!(rows[0].stopping && !rows[0].offers_a_press());
    }
}
