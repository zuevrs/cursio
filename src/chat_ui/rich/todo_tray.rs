//! The tray of the agent's to-dos, pinned at the top of the Thread under the message that sticks for its turn. It is the ONE place where the list is said: its head reads
//! the task that is at work with how far the list has come (`Change it  2/5`), or, with nothing at work, `3 of 5 to-dos completed`; a press opens it, and it opens IN PLACE, the
//! Thread under it going down by the room of its rows as they come out and back up as they go (`motion::Disclosures::way`, `ChatView::todos_room`), so that it never lies over a
//! line of the answer and never cuts a row in half. It is Cursor's tray in its numbers (the head is 32 high, a row is a line of 13 on 16 with a mark in a box of 16, the rows are
//! 6 apart, eight of them show and `+ N more` says the rest; the done ones are struck through and quiet), shut until it is pressed.
//!
//! A list of more than eight tasks is shown through a window of eight round the one at work (`window`), so that the open tray is as tall as eight rows and no more, and what
//! stands before or after the window is said in one row each. A task that waits for something has the reason on a second line of its row, in the warning's own colour; the
//! notes and the details that omp writes down are not drawn here (the rows of the tray are one line each, the way a list is read at a glance).

use super::*;
use crate::acp::plan::{Phase, TodoStatus, tally};

/// How tall the head of the tray is, in points.
pub(in crate::chat_ui) const HEAD: f32 = 32.0;
/// The size of the words of the tray and the line they stand on.
const WORDS: f32 = 13.0;
const LINE: f32 = 16.0;
/// The room between two rows, and between a mark and its words.
const GAP: f32 = 6.0;
/// The room at the sides of the head and of the rows.
const SIDE: f32 = 12.0;
/// The room between the head and the first row, and under the last row.
const BODY_TOP: f32 = 2.0;
const BODY_FOOT: f32 = 8.0;
/// How many rows (a phase's name counts as one) the open tray shows before it says the rest.
pub(in crate::chat_ui) const SHOWN: usize = 8;
/// How many rows before the one at work the window keeps in sight.
const BEFORE: usize = 2;
/// The tallest the body of the tray can be: eight rows, the two that say what is left out, and a second line for every task that waits. Only the test that holds the body to it reads it:
/// the page that holds the list reads the height that the tray measured.
#[cfg(test)]
pub(in crate::chat_ui) const BODY_MOST: f32 = BODY_TOP + BODY_FOOT + (2 * SHOWN + 2) as f32 * LINE + (SHOWN + 1) as f32 * GAP;

/// How wide the Thread must be for the head to say in words how many tasks are blocked, besides the colour of its ring: in a narrower one the words would take the room of the task's
/// own name, which is what the head is for, and the blocked task still has its row, in the warning's colour, when the tray is open.
pub(in crate::chat_ui) const WORDS_FROM: f32 = 320.0;
/// The name of the head, which the chevron of the head shows itself on when the head is pointed at.
const HEAD_GROUP: &str = "chat-todos-head";

/// One row of the open tray.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) enum Row {
    /// The name of a phase and how many of its tasks are over, over its tasks: only where the list has more than one phase.
    Group { at: usize, name: String, done: usize, total: usize },
    /// A task, by its place (phase, task), with the reason that it waits where it does.
    Task { at: (usize, usize), status: TodoStatus, words: String, why: Option<String> },
    /// How many tasks stand before the window.
    Earlier(usize),
    /// How many tasks stand after it.
    More(usize),
}

impl Row {
    /// How many lines the row takes: a task that waits says why on a second one.
    fn lines(&self) -> usize {
        match self {
            Row::Task { why: Some(_), .. } => 2,
            _ => 1,
        }
    }
}

/// The task that is at work: the first that is in progress; with none, the first that still waits to be taken (a blocked one is not at work).
fn at_work(phases: &[Phase]) -> Option<(usize, usize)> {
    let tasks = || phases.iter().enumerate().flat_map(|(p, phase)| phase.tasks.iter().enumerate().map(move |(t, todo)| ((p, t), todo.status)));
    tasks().find(|(_, status)| *status == TodoStatus::InProgress).or_else(|| tasks().find(|(_, status)| *status == TodoStatus::Pending)).map(|(at, _)| at)
}

/// The rows that the open tray shows for a list: every task, with the phases' names between them where there is more than one phase and all of it is no more than `SHOWN` rows;
/// else the window of the tasks round the one at work, with a row before it and a row after it that say how many are left out, and no names (a list that long is read as one).
pub(in crate::chat_ui) fn rows(phases: &[Phase]) -> Vec<Row> {
    let phases_with_tasks = || phases.iter().enumerate().filter(|(_, phase)| !phase.tasks.is_empty());
    let work = at_work(phases);
    let task = |p: usize, t: usize, todo: &crate::acp::plan::Todo| Row::Task {
        at: (p, t),
        status: todo.status,
        words: todo.content.clone(),
        why: blocker_words(todo.status, todo.blocker.as_deref()),
    };
    let tasks: Vec<Row> = phases_with_tasks().flat_map(|(p, phase)| phase.tasks.iter().enumerate().map(move |(t, todo)| (p, t, todo))).map(|(p, t, todo)| task(p, t, todo)).collect();
    let named = phases_with_tasks().count();
    if named > 1 && tasks.len() + named <= SHOWN {
        let mut lines = Vec::new();
        for (p, phase) in phases_with_tasks() {
            let done = phase.tasks.iter().filter(|todo| todo.status.is_over()).count();
            lines.push(Row::Group { at: p, name: phase.name.clone(), done, total: phase.tasks.len() });
            lines.extend(phase.tasks.iter().enumerate().map(|(t, todo)| task(p, t, todo)));
        }
        return lines;
    }
    let focus = tasks.iter().position(|row| matches!(row, Row::Task { at, .. } if Some(*at) == work));
    window(tasks, focus)
}

/// `tasks` as the open tray shows them: all of them when they are no more than `SHOWN`, else `SHOWN` of them with the one at `focus` in the window (`BEFORE` rows from its top
/// where the list allows it) and a row before and after that counts the tasks that are left out.
fn window(mut tasks: Vec<Row>, focus: Option<usize>) -> Vec<Row> {
    if tasks.len() <= SHOWN {
        return tasks;
    }
    let start = focus.unwrap_or(0).saturating_sub(BEFORE).min(tasks.len() - SHOWN);
    let more = tasks.len() - (start + SHOWN);
    tasks.truncate(start + SHOWN);
    let mut shown: Vec<Row> = tasks.split_off(start);
    if start > 0 {
        shown.insert(0, Row::Earlier(start));
    }
    if more > 0 {
        shown.push(Row::More(more));
    }
    shown
}

/// How tall the body of the tray is for these rows: the room over and under them, a line for each and a gap between rows.
pub(in crate::chat_ui) fn body_height(rows: &[Row]) -> f32 {
    if rows.is_empty() {
        return 0.0;
    }
    let lines: usize = rows.iter().map(Row::lines).sum();
    BODY_TOP + BODY_FOOT + lines as f32 * LINE + (rows.len() - 1) as f32 * GAP
}

/// What the head says: the task that is in progress with how far the list has come (`2/5`: two are done, as the plan's card and the chip said it before and the Thread's own card says it
/// still), else how many are over, else how many there are. The second piece is the count, which is said quietly after the task.
pub(in crate::chat_ui) fn head_words(phases: &[Phase]) -> (String, Option<String>) {
    let counts = tally(phases);
    let doing = phases.iter().flat_map(|phase| &phase.tasks).find(|todo| todo.status == TodoStatus::InProgress);
    match doing {
        Some(todo) => (todo.content.clone(), Some(format!("{}/{}", counts.done, counts.total))),
        None if counts.done > 0 => (tr_n!(counts.total, "{done} of {n} to-do completed", "{done} of {n} to-dos completed", done = counts.done), None),
        None => (tr_n!(counts.total, "{n} to-do", "{n} to-dos"), None),
    }
}

/// What a reader hears for the head: the words of the head, then what only the eye gets from it. The `2/5` after the task at work is how far the list has come, said as the words that the
/// head says with nothing at work, and the chip that counts what is blocked (left out of a narrow Thread) is said too.
pub(in crate::chat_ui) fn head_name(phases: &[Phase]) -> String {
    let counts = tally(phases);
    let (title, count) = head_words(phases);
    let mut parts = vec![title];
    // With nothing at work the head's own sentence is the count: it is not said twice.
    if count.is_some() {
        parts.push(tr_n!(counts.total, "{done} of {n} to-do completed", "{done} of {n} to-dos completed", done = counts.done));
    }
    if counts.blocked > 0 {
        parts.push(tr_f!("{n} blocked", n = counts.blocked));
    }
    parts.join(", ")
}

/// The mark of a task in a box of the icons' size, known as `name`: a ring for what waits, a filled dot for what is at work, a tick for what is done, the warning's mark for what
/// is blocked and a dash for what was given up. They are as quiet as the words beside them; only the warning has a colour.
fn mark(state: State, theme: Theme, name: String) -> AnyElement {
    let shape: AnyElement = match state {
        State::Done => glyph(assets::CHECK, 12.0, theme.text_faint).into_any_element(),
        State::Doing => div().size(px(8.0)).shaped(design::Form::Round).bg(theme.text).into_any_element(),
        State::Blocked => glyph(assets::ALERT, 12.0, legible(theme.warn, theme)).into_any_element(),
        State::Dropped => glyph(assets::MINUS, 12.0, theme.text_faint).into_any_element(),
        State::Pending => div().size(px(8.0)).shaped(design::Form::Round).border_1().border_color(theme.text_faint).into_any_element(),
    };
    named(div().flex_none().size(px(thread_card::SIGN)).flex().items_center().justify_center().child(shape), move || name).into_any_element()
}

/// One row of the open tray.
fn row(row: &Row, theme: Theme, mono: &SharedString) -> AnyElement {
    let dim = dim(theme);
    match row {
        Row::Group { at, name, done, total } => {
            let (name, count) = phase_head_words(name, *done, *total);
            let line = div()
                .w_full()
                .h(px(LINE))
                .flex()
                .items_center()
                .gap(px(GAP))
                .text_size(px(META))
                .font_weight(FontWeight::MEDIUM)
                .text_color(dim)
                .child(div().min_w_0().truncate().child(SharedString::from(name)))
                .child(div().flex_none().font_family(mono.clone()).child(SharedString::from(count)));
            let at = *at;
            named(line, move || format!("chat-todo-phase-{at}")).into_any_element()
        }
        Row::Task { at, status, words, why } => {
            let state = match status {
                TodoStatus::Completed => State::Done,
                TodoStatus::InProgress => State::Doing,
                TodoStatus::Blocked => State::Blocked,
                TodoStatus::Abandoned => State::Dropped,
                TodoStatus::Pending => State::Pending,
            };
            let over = status.is_over();
            let ink = match status {
                _ if over => theme.text_faint,
                TodoStatus::Pending => dim,
                _ => theme.text,
            };
            let words = div()
                .w_full()
                .h(px(LINE))
                .truncate()
                .text_color(ink)
                .when(over, |words| words.line_through())
                .child(SharedString::from(words.clone()));
            let reason = why.as_ref().map(|why| div().w_full().h(px(LINE)).truncate().text_size(px(META)).text_color(legible(theme.warn, theme)).child(SharedString::from(why.clone())));
            let (p, t) = *at;
            let mark = mark(state, theme, format!("chat-todo-mark-{p}-{t}-{}", state.word()));
            let line = div()
                .w_full()
                .flex()
                .items_start()
                .gap(px(GAP))
                .text_size(px(WORDS))
                .line_height(px(LINE))
                .child(mark)
                .child(div().flex_1().min_w_0().flex().flex_col().child(words).children(reason));
            named(line, move || format!("chat-todo-task-{p}-{t}")).into_any_element()
        }
        Row::Earlier(count) | Row::More(count) => {
            let (name, words) = match row {
                Row::Earlier(_) => ("chat-todo-earlier", tr_f!("+ {} earlier", count)),
                _ => ("chat-todo-more", tr_f!("+ {} more", count)),
            };
            let line = div().w_full().h(px(LINE)).flex().items_center().text_size(px(WORDS)).text_color(dim).child(SharedString::from(words));
            // The words begin where the words of the tasks do: the room of a mark and the gap after it.
            named(line.pl(px(thread_card::SIGN + GAP)), || name.to_string()).into_any_element()
        }
    }
}

/// The head: the icon, the task at work or how far the list has come, and its count. The icon is how far the list has come (a ring that fills, a tick when it is all done); the
/// chevron takes its place while the head is pointed at and while the tray is open, so that it says what a press does. Where `roomy` is false (a narrow Thread, `WORDS_FROM`) the count of
/// what is blocked is left to the ring's colour and to the rows.
fn head(phases: &[Phase], open: bool, roomy: bool, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let counts = tally(phases);
    let percent = counts.done as f64 * 100.0 / counts.total.max(1) as f64;
    let (title, count) = head_words(phases);
    let finished = counts.total > 0 && counts.done == counts.total;
    let dim = dim(theme);
    let progress: AnyElement = if finished {
        glyph(assets::CHECK, 12.0, theme.text).into_any_element()
    } else {
        widgets::ring(percent, 14.0, if counts.blocked > 0 { legible(theme.warn, theme) } else { dim }).into_any_element()
    };
    let slot = |child: AnyElement| div().absolute().inset_0().flex().items_center().justify_center().child(child);
    let chevron = glyph(if open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, 12.0, dim).into_any_element();
    // Where the tray is open the chevron is always there; where it is shut it comes as the head is pointed at, and the ring goes.
    let icon = div()
        .flex_none()
        .relative()
        .size(px(thread_card::SIGN))
        .child(slot(progress).when(open, |ring| ring.opacity(0.0)).when(!open, |ring| ring.group_hover(HEAD_GROUP, |style| style.opacity(0.0))))
        .child(slot(chevron).when(!open, |sign| sign.opacity(0.0).group_hover(HEAD_GROUP, |style| style.opacity(1.0))));
    let blocked = (counts.blocked > 0 && roomy).then(|| {
        let words = div().flex_none().ml_auto().text_size(px(META)).text_color(legible(theme.warn, theme)).child(tr_f!("{n} blocked", n = counts.blocked));
        named(words, || "chat-blocked-chip".to_string())
    });
    let toggle = view.clone();
    let title_ink = if finished { dim } else { theme.text };
    let line = div()
        .id("chat-todos-toggle")
        .group(HEAD_GROUP)
        .w_full()
        .h(px(HEAD))
        .flex_none()
        .px(px(SIDE))
        .flex()
        .items_center()
        .gap(px(GAP + 2.0))
        .text_size(px(WORDS))
        .line_height(px(LINE))
        .cursor_pointer()
        // A reader says what the head says, how far the list has come, and that a press opens or shuts the rows under it, as the line of a run does.
        .role(gpui_kit::Role::Button)
        .aria_label(SharedString::from(head_name(phases)))
        .aria_expanded(open)
        .on_click(move |_: &ClickEvent, _, cx| {
            toggle.update(cx, |this, cx| this.toggle_todos(cx)).ok();
        })
        .child(icon)
        .child(div().min_w_0().truncate().text_color(title_ink).child(SharedString::from(title)))
        .children(count.map(|count| div().flex_none().text_color(dim).child(SharedString::from(count))))
        .children(blocked);
    let line = named(line, || "chat-todos-toggle".to_string());
    // A window test reads the node that a reader is given (inert outside a test).
    #[cfg(test)]
    let line = gpui_kit::TestSupportExt::test_support(line);
    line.into_any_element()
}

/// The tray of a list of to-dos: its head, and, while it is open (or going one way or the other, `moving`), its body, which comes out and goes in by the same move as the room that
/// the Thread under it makes for it (`motion::reveal`; `ChatView::todos_room`).
pub(in crate::chat_ui) fn drawer(phases: &[Phase], open: bool, moving: Option<motion::Moving>, roomy: bool, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>) -> AnyElement {
    let body = (open || moving.is_some()).then(|| {
        let rows = rows(phases);
        let list = div()
            .id("chat-todos-body")
            .w_full()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .px(px(SIDE))
            .pt(px(BODY_TOP))
            .pb(px(BODY_FOOT))
            .children(rows.iter().map(|one| row(one, theme, mono)));
        motion::reveal(named(list, || "chat-todos-body".to_string()), ("chat-todos-reveal", 0), moving, widgets::Tempo::DRAWER)
    });
    let card = div()
        .w_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .shaped(design::Form::Card)
        .bg(code_blocks::card_ground(theme))
        .edged(design::edge_on(&theme, code_blocks::card_ground(theme)))
        .child(head(phases, open, roomy, theme, view))
        .children(body);
    named(card, || "chat-todos-drawer".to_string()).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acp::plan::Todo;
    use std::cmp::Ordering;

    fn todo(content: &str, status: TodoStatus) -> Todo {
        Todo { content: content.into(), status, blocker: None, notes: Vec::new(), details: None }
    }

    fn phase(name: &str, tasks: Vec<Todo>) -> Phase {
        Phase { name: name.into(), tasks }
    }

    /// One phase of `count` tasks: those before `at_work` done, that one in progress, the others to come.
    fn list(count: usize, at_work: usize) -> Vec<Phase> {
        let status = |at: usize| match at.cmp(&at_work) {
            Ordering::Less => TodoStatus::Completed,
            Ordering::Equal => TodoStatus::InProgress,
            Ordering::Greater => TodoStatus::Pending,
        };
        vec![phase("", (0..count).map(|at| todo(&format!("task {at}"), status(at))).collect())]
    }

    /// What each row says, in the order they are drawn.
    fn said(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|row| match row {
                Row::Group { name, done, total, .. } => format!("# {name} {done}/{total}"),
                Row::Task { words, .. } => words.clone(),
                Row::Earlier(count) => format!("+ {count} earlier"),
                Row::More(count) => format!("+ {count} more"),
            })
            .collect()
    }

    #[test]
    fn a_list_that_fits_is_all_there_in_its_order() {
        let rows = rows(&list(5, 2));
        assert_eq!(said(&rows), ["task 0", "task 1", "task 2", "task 3", "task 4"]);
        let rows = rows_of_eight();
        assert_eq!(rows.len(), SHOWN, "eight tasks are no more than the tray shows: no row says that some are left out");
    }

    fn rows_of_eight() -> Vec<Row> {
        rows(&list(8, 7))
    }

    #[test]
    fn a_longer_list_is_a_window_of_eight_tasks_round_the_one_at_work_with_a_row_for_what_it_leaves_out_before_and_after() {
        let rows = rows(&list(15, 8));
        let said = said(&rows);
        assert_eq!(said.first().map(String::as_str), Some("+ 6 earlier"), "the window starts two tasks before the one at work: {said:?}");
        assert_eq!(&said[1..9], ["task 6", "task 7", "task 8", "task 9", "task 10", "task 11", "task 12", "task 13"]);
        assert_eq!(said.last().map(String::as_str), Some("+ 1 more"));
        assert!(rows.iter().any(|row| matches!(row, Row::Task { at: (0, 8), status: TodoStatus::InProgress, .. })), "the task at work is in the window");
        // At the start of the list nothing is before the window, and at the end nothing is after it.
        let said_first = self::said(&super::rows(&list(15, 0)));
        assert_eq!((said_first.first().map(String::as_str), said_first.last().map(String::as_str)), (Some("task 0"), Some("+ 7 more")), "{said_first:?}");
        let said_last = self::said(&super::rows(&list(15, 14)));
        assert_eq!((said_last.first().map(String::as_str), said_last.last().map(String::as_str)), (Some("+ 7 earlier"), Some("task 14")), "{said_last:?}");
        for rows in [rows_at(15, 0), rows_at(15, 8), rows_at(15, 14)] {
            let tasks = rows.iter().filter(|row| matches!(row, Row::Task { .. })).count();
            let left_out: usize = rows.iter().map(|row| if let Row::Earlier(count) | Row::More(count) = row { *count } else { 0 }).sum();
            assert_eq!((tasks, tasks + left_out), (SHOWN, 15), "the rows and what they say is left out are the whole list: {rows:?}");
        }
    }

    fn rows_at(count: usize, at_work: usize) -> Vec<Row> {
        rows(&list(count, at_work))
    }

    #[test]
    fn the_names_of_phases_stand_where_the_whole_list_fits_and_not_in_a_window() {
        let two = vec![
            phase("Setup", vec![todo("Read it", TodoStatus::Completed), todo("Change it", TodoStatus::InProgress)]),
            phase("Check", vec![todo("Run the tests", TodoStatus::Pending)]),
        ];
        assert_eq!(said(&rows(&two)), ["# Setup 1/2", "Read it", "Change it", "# Check 0/1", "Run the tests"]);
        // One phase has no name said over it, and a phase with no tasks is nothing.
        let one = vec![phase("Setup", vec![todo("Read it", TodoStatus::Pending)]), phase("Empty", Vec::new())];
        assert_eq!(said(&rows(&one)), ["Read it"]);
        // Too many for the tray: the tasks alone, in a window.
        let many = vec![
            phase("One", (0..5).map(|at| todo(&format!("a{at}"), TodoStatus::Completed)).collect()),
            phase("Two", (0..5).map(|at| todo(&format!("b{at}"), if at == 0 { TodoStatus::InProgress } else { TodoStatus::Pending })).collect()),
        ];
        let rows = rows(&many);
        assert!(rows.iter().all(|row| !matches!(row, Row::Group { .. })), "a window has no names: {rows:?}");
        assert_eq!(said(&rows).first().map(String::as_str), Some("+ 2 earlier"), "the window of eight is kept inside the ten: {:?}", said(&rows));
    }

    #[test]
    fn the_task_at_work_is_the_one_in_progress_else_the_first_that_waits_and_never_one_that_is_blocked() {
        let blocked_first = vec![phase("", vec![todo("a", TodoStatus::Blocked), todo("b", TodoStatus::Pending), todo("c", TodoStatus::InProgress)])];
        assert_eq!(at_work(&blocked_first), Some((0, 2)), "what is in progress is at work even after one that waits");
        let none_in_progress = vec![phase("", vec![todo("a", TodoStatus::Completed), todo("b", TodoStatus::Blocked), todo("c", TodoStatus::Pending)])];
        assert_eq!(at_work(&none_in_progress), Some((0, 2)));
        let over = vec![phase("", vec![todo("a", TodoStatus::Completed), todo("b", TodoStatus::Abandoned)])];
        assert_eq!(at_work(&over), None);
    }

    #[test]
    fn the_head_says_the_task_in_progress_and_how_far_the_list_has_come_else_how_many_are_over_else_how_many_there_are() {
        let (title, count) = head_words(&list(5, 2));
        assert_eq!((title.as_str(), count.as_deref()), ("task 2", Some("2/5")), "the count is what is done, as the Thread's own card says it: the task at work is not counted");
        let all = vec![phase("", vec![todo("a", TodoStatus::Completed), todo("b", TodoStatus::Abandoned)])];
        // Mended to the new words of the head: `2 of 2 to-dos completed` and `2 to-dos`, as a count (one to-do is `1 to-do`).
        assert_eq!(head_words(&all), (tr_n!(2usize, "{done} of {n} to-do completed", "{done} of {n} to-dos completed", done = 2), None));
        let some_waiting = vec![phase("", vec![todo("a", TodoStatus::Completed), todo("b", TodoStatus::Pending)])];
        assert_eq!(head_words(&some_waiting), (tr_n!(2usize, "{done} of {n} to-do completed", "{done} of {n} to-dos completed", done = 1), None), "nothing in progress: the head says how far it has come");
        let none_begun = vec![phase("", vec![todo("a", TodoStatus::Pending), todo("b", TodoStatus::Pending)])];
        assert_eq!(head_words(&none_begun), (tr_n!(2usize, "{n} to-do", "{n} to-dos"), None));
        // The last task at work: all but it are done, and the count says so.
        let last = vec![phase("", vec![todo("a", TodoStatus::Completed), todo("b", TodoStatus::Completed), todo("c", TodoStatus::InProgress)])];
        assert_eq!(head_words(&last).1.as_deref(), Some("2/3"));
    }

    #[test]
    fn the_name_of_the_head_adds_how_far_the_list_has_come_and_what_is_blocked_to_the_words_of_the_head() {
        // A task at work: its words, then how far the list has come, said as the head says it with nothing at work.
        let at_work = head_name(&list(5, 2));
        assert!(at_work.starts_with(&head_words(&list(5, 2)).0), "the head's own words come first: {at_work}");
        assert!(at_work.contains(&tr_n!(5usize, "{done} of {n} to-do completed", "{done} of {n} to-dos completed", done = 2)), "{at_work}");
        // The list goes on, and the name goes with it.
        assert_ne!(at_work, head_name(&list(5, 3)));
        // Nothing at work: the head's sentence is already the count, and it is not said twice.
        let over = vec![phase("", vec![todo("a", TodoStatus::Completed), todo("b", TodoStatus::Abandoned)])];
        assert_eq!(head_name(&over), head_words(&over).0);
        // What is blocked is said, though a narrow Thread has no room for the chip that counts it.
        let blocked = vec![phase("", vec![todo("a", TodoStatus::InProgress), todo("b", TodoStatus::Blocked)])];
        assert!(head_name(&blocked).contains(&tr_f!("{n} blocked", n = 1)), "{}", head_name(&blocked));
        let unblocked = vec![phase("", vec![todo("a", TodoStatus::InProgress), todo("b", TodoStatus::Pending)])];
        assert!(!head_name(&unblocked).contains(&tr_f!("{n} blocked", n = 1)), "{}", head_name(&unblocked));
    }

    #[test]
    fn the_room_of_the_body_is_a_line_for_each_row_a_second_for_a_task_that_waits_and_a_gap_between_rows() {
        assert_eq!(body_height(&[]), 0.0, "no rows, no body");
        let plain = rows(&list(3, 1));
        assert_eq!(body_height(&plain), BODY_TOP + BODY_FOOT + 3.0 * LINE + 2.0 * GAP);
        let waiting = vec![phase("", vec![todo("a", TodoStatus::Completed), Todo { blocker: Some("the review".into()), ..todo("b", TodoStatus::Blocked) }])];
        let rows = rows(&waiting);
        assert_eq!(body_height(&rows), BODY_TOP + BODY_FOOT + 3.0 * LINE + GAP, "the reason is a second line of its row, with no gap before it");
        // The tallest the body can be is what the tray asks of a page that follows it.
        let tallest = rows_tallest();
        assert!(body_height(&tallest) <= BODY_MOST, "{} is within {BODY_MOST}", body_height(&tallest));
    }

    /// Eight tasks that all wait for something, in a list of more than eight: the window with both rows that say what is left out.
    fn rows_tallest() -> Vec<Row> {
        let blocked = |at: usize| Todo { blocker: Some("a reason".into()), ..todo(&format!("t{at}"), TodoStatus::Blocked) };
        rows(&[phase("", (0..20).map(blocked).collect())])
    }

}
