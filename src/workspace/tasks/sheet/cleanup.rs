//! The sheet `Clean up branches` (`build85_git_extras_and_session_notes`, d2): the local branches of the project that are merged into the
//! default branch or whose upstream is gone, each with a tick, and one button that deletes the ticked ones. What the sheet says and which
//! rows it has is `card/branch_cleanup.rs` (plain functions that a test reads); what git does is `gitops::branches`, asked through
//! `cursio git branches` as every other git question of the window is, so a project on another Computer is cleaned the same way.
//!
//! It is a sheet of the one kind that the tasks have (`Dialog`): one thing at a time over the window, Escape and a click beside it put
//! it away, and not while git is deleting. Nothing leaves the sheet until the person presses the button: the branches whose upstream is
//! gone are ticked at the start (what a merged pull request leaves), the ones that are only merged are not. A ticked branch that git does
//! not see as merged is asked about a second time, in plain words, before one press deletes it, and one Undo on the line that follows
//! brings the whole batch back (`gitops::branches::restore`: the tips are kept for seven days under `refs/cursio/undo`).

use super::*;
use crate::design::{self, Tone};
use crate::gitops::branches::{Cleaned, Cleanup, Restored};
use crate::workspace::card::branch_cleanup::{self as model, Stage};
use std::collections::BTreeSet;
use crate::design::{Form, Shaped};

/// How tall a row of the list is: the name of a kind of branch and a branch.
const ROW: f32 = 28.0;
const KIND_ROW: f32 = 26.0;

/// What the card keeps of its height besides the list at the most: its head, its lines, the line of what is left alone and its foot.
const AROUND: f32 = 220.0;

/// How long after the second question is put a press is no answer to it: a double click, or an Enter that is pressed twice, comes as the second of two presses a
/// finger makes in a moment, and the person has not read the question that the first of them put. Escape and the left button are never held back.
const QUIET: std::time::Duration = std::time::Duration::from_millis(400);

/// The sheet: what git offered, what is ticked, and how far it has come.
pub(in crate::workspace) struct CleanSheet {
    /// Where git is asked, and the Computer's name for the line that Undo is on (none: this Mac).
    place: ship::Place,
    machine: Option<String>,
    root: PathBuf,
    project: String,
    /// What git said, once it has; why it could not, when it could not.
    found: Option<Result<Cleanup, String>>,
    /// The first look ticks what a merged pull request leaves, once: a later look (after something stayed) keeps what was ticked.
    looked: bool,
    ticked: BTreeSet<String>,
    /// The row that the keys are on.
    cursor: usize,
    stage: Stage,
    /// When the second question was put: a press that comes within `QUIET` of it is the press that asked it, and is no answer to it.
    asked_at: Option<std::time::Instant>,
    problem: Option<String>,
    pub(in crate::workspace::tasks) focus: FocusHandle,
    scroll: ScrollHandle,
    work: Option<Task<()>>,
}

impl CleanSheet {
    /// The second question is up: Escape goes back to the list.
    pub(in crate::workspace::tasks) fn asks_again(&self) -> bool {
        self.stage == Stage::Sure
    }

    /// Git is deleting: the sheet is not put away over it.
    pub(in crate::workspace::tasks) fn works(&self) -> bool {
        self.stage == Stage::Working
    }

    fn view(&self) -> model::View {
        model::view(self.found.as_ref(), &self.ticked, self.stage, &self.project, wall_secs())
    }
}

/// The moment that the ages of the rows are told from: the window's wall clock, which a scripted run holds still (`sessions::wall_now`), so
/// that a picture of the sheet says the same thing on every day. What is written to disk (the time of a batch) takes the real clock.
fn wall_secs() -> i64 {
    crate::sessions::wall_now().duration_since(std::time::UNIX_EPOCH).map(|since| since.as_secs() as i64).unwrap_or(0)
}

/// Asks git what can be cleaned up in `root`: the one question of the sheet, on the thread that waits for it.
fn cleanup_read(place: &ship::Place, root: &Path) -> Result<Cleanup, String> {
    let said = ship::ask(place, root, &ship::Do::Cleanup).map_err(|error| error.to_string())?;
    ship::field::<Cleanup>(&said, "cleanup").map(|found| model::home_as_tilde(found, crate::procinfo::home().as_deref())).ok_or_else(|| tr!("what git said could not be read").to_string())
}

impl Workspace {
    /// Opens the sheet for the project that is shown: git is asked first, away from the window.
    pub(in crate::workspace) fn open_cleanup_branches(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (place, root) = match self.ship_target() {
            Ok(target) => target,
            Err(why) => {
                cx.emit(WorkspaceEvent::Tell(why));
                return;
            }
        };
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let work = self.cleanup_look(place.clone(), root.clone(), cx);
        let project = self.config.project_label(&root);
        self.task = Some(Dialog::Cleanup(Box::new(CleanSheet {
            place,
            machine: self.machine.clone(),
            root,
            project,
            found: None,
            looked: false,
            ticked: BTreeSet::new(),
            cursor: 0,
            stage: Stage::Pick,
            asked_at: None,
            problem: None,
            focus,
            scroll: ScrollHandle::new(),
            work: Some(work),
        })));
        cx.notify();
    }

    /// The job that asks git what can be cleaned up, and tells the sheet what it said.
    fn cleanup_look(&mut self, place: ship::Place, root: PathBuf, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { cleanup_read(&place, &root) }).await;
            let _ = this.update(cx, |this, cx| this.cleanup_found(found, cx));
        })
    }

    /// Git said what can be cleaned up (or why it could not).
    fn cleanup_found(&mut self, found: Result<Cleanup, String>, cx: &mut Context<Self>) {
        let Some(Dialog::Cleanup(sheet)) = &mut self.task else { return };
        sheet.work = None;
        match &found {
            Ok(list) if !sheet.looked => {
                sheet.ticked = model::start_ticks(list);
                sheet.looked = true;
            }
            Ok(list) => sheet.ticked.retain(|name| list.candidates.iter().any(|branch| branch.name == *name)),
            Err(_) => {}
        }
        if let Ok(list) = &found {
            sheet.cursor = sheet.cursor.min(list.candidates.len().saturating_sub(1));
        }
        sheet.found = Some(found);
        cx.notify();
    }

    /// A tick of the row `ix` is put or taken away, and the keys are on that row now.
    pub(in crate::workspace::tasks) fn cleanup_toggle(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(Dialog::Cleanup(sheet)) = &mut self.task else { return };
        if sheet.stage != Stage::Pick {
            return;
        }
        let Some(Ok(found)) = &sheet.found else { return };
        let Some(name) = found.candidates.get(ix).map(|branch| branch.name.clone()) else { return };
        sheet.cursor = ix;
        if !sheet.ticked.remove(&name) {
            sheet.ticked.insert(name);
        }
        sheet.problem = None;
        cx.notify();
    }

    /// The keys are on the next row, or the one before it: the list follows them. The arrows come round at the ends of this list as the arrows of every list do, and stop
    /// there while the key is `held` (`controls::walk`); Home and End go to its first and its last branch, and the page keys a page (`controls::step`).
    pub(in crate::workspace::tasks) fn cleanup_step(&mut self, key: &str, held: bool, cx: &mut Context<Self>) {
        let Some(Dialog::Cleanup(sheet)) = &mut self.task else { return };
        let Some(Ok(found)) = &sheet.found else { return };
        if sheet.stage != Stage::Pick || found.candidates.is_empty() {
            return;
        }
        let len = found.candidates.len();
        sheet.cursor = match key {
            "down" | "up" => controls::walk(key, sheet.cursor, len, held).unwrap_or(sheet.cursor),
            _ => controls::step(sheet.cursor, key, len, controls::PAGE),
        };
        // The scroll counts the names of the kinds among its rows: the gone ones have one above them, the merged ones another.
        let gone = found.candidates.iter().filter(|branch| branch.gone).count();
        let merged = found.candidates.len() - gone;
        let child = sheet.cursor + usize::from(gone > 0) + usize::from(sheet.cursor >= gone && merged > 0);
        sheet.scroll.scroll_to_item(child);
        cx.notify();
    }

    /// The space bar ticks the row that the keys are on.
    pub(in crate::workspace::tasks) fn cleanup_toggle_at_cursor(&mut self, cx: &mut Context<Self>) {
        let Some(Dialog::Cleanup(sheet)) = &self.task else { return };
        let ix = sheet.cursor;
        self.cleanup_toggle(ix, cx);
    }

    /// The button, and Enter: the second question when a ticked branch needs it, else the deleting. It does nothing while nothing is ticked,
    /// while git is still being asked, or while git deletes.
    pub(in crate::workspace::tasks) fn cleanup_press(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dialog::Cleanup(sheet)) = &mut self.task else { return };
        let Some(Ok(found)) = &sheet.found else { return };
        let force = match sheet.stage {
            Stage::Working => return,
            // The press right behind the one that asked the question is that press again, and no yes.
            Stage::Sure if sheet.asked_at.is_some_and(|at| at.elapsed() < QUIET) => return,
            Stage::Sure => true,
            Stage::Pick => {
                if model::ticked_names(found, &sheet.ticked).is_empty() {
                    return;
                }
                if !model::unmerged_ticks(found, &sheet.ticked).is_empty() {
                    sheet.stage = Stage::Sure;
                    sheet.asked_at = Some(std::time::Instant::now());
                    sheet.problem = None;
                    cx.notify();
                    return;
                }
                false
            }
        };
        self.cleanup_delete(force, window, cx);
    }

    /// The left button, and Escape: back from the second question to the list, and from the list out of the sheet.
    pub(in crate::workspace::tasks) fn cleanup_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Dialog::Cleanup(sheet)) = &mut self.task
            && sheet.stage == Stage::Sure
        {
            sheet.stage = Stage::Pick;
            cx.notify();
            return;
        }
        self.close_task(window, cx);
    }

    /// For a test: the second question was put just now (its quiet moment begins), or a good while ago (it is over). A test does not wait for the clock.
    #[cfg(test)]
    pub(in crate::workspace::tasks) fn cleanup_asked(&mut self, just_now: bool) {
        if let Some(Dialog::Cleanup(sheet)) = &mut self.task {
            sheet.asked_at = just_now.then(std::time::Instant::now);
        }
    }

    /// Asks git to delete the ticked branches (`force` is the yes of the second question), away from the window. Git decides again, for each
    /// one, that it is offered and not left alone: what was ticked here is a request, and not the last word.
    fn cleanup_delete(&mut self, force: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dialog::Cleanup(sheet)) = &mut self.task else { return };
        let Some(Ok(found)) = &sheet.found else { return };
        let names = model::ticked_names(found, &sheet.ticked);
        if names.is_empty() || sheet.stage == Stage::Working {
            return;
        }
        let (place, root) = (sheet.place.clone(), sheet.root.clone());
        sheet.stage = Stage::Working;
        sheet.problem = None;
        sheet.work = Some(cx.spawn_in(window, async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move {
                    let said = ship::ask(&place, &root, &ship::Do::CleanupDelete { names, force }).map_err(|error| error.to_string())?;
                    ship::field::<Cleaned>(&said, "cleaned").ok_or_else(|| tr!("what git said could not be read").to_string())
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| this.cleanup_done(done, window, cx));
        }));
        cx.notify();
    }

    /// Git deleted what it could. Where something went, the sheet goes and one line says what, with the Undo that brings the batch back; where
    /// nothing went, the sheet stays, says why in one line, and looks again so that its list is what git has now.
    fn cleanup_done(&mut self, done: Result<Cleaned, String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dialog::Cleanup(sheet)) = &mut self.task else { return };
        match done {
            Ok(done) if !done.deleted.is_empty() => {
                let (machine, root) = (sheet.machine.clone(), sheet.root.clone());
                self.task = None;
                probe::forget_named("task-");
                self.keyboard_after_form(window, cx);
                let words = model::deleted_words(&done);
                match done.batch {
                    Some(batch) => self.notice_offering_to_read(words, notice::Action::UndoBranches { machine, root, batch }, cx),
                    None => self.notice(words, false, cx),
                }
            }
            other => {
                sheet.stage = Stage::Pick;
                sheet.problem = Some(match other {
                    Ok(done) => model::nothing_deleted_words(&done),
                    Err(problem) => problem,
                });
                let (place, root) = (sheet.place.clone(), sheet.root.clone());
                let again = self.cleanup_look(place, root, cx);
                if let Some(Dialog::Cleanup(sheet)) = &mut self.task {
                    sheet.work = Some(again);
                }
            }
        }
        cx.notify();
    }

    /// The Undo of the line that follows a clean-up: the branches that the batch deleted are back at their tips, and one line says how many.
    /// A branch whose name is in use again is left as it is, and said so.
    pub(in crate::workspace) fn undo_branch_cleanup(&mut self, machine: Option<String>, root: PathBuf, batch: String, cx: &mut Context<Self>) {
        let place = match ship::place_of(&self.config, machine.as_deref()) {
            Ok(place) => place,
            Err(why) => {
                self.notice(why, true, cx);
                return;
            }
        };
        cx.spawn(async move |this, cx| {
            let back = cx
                .background_executor()
                .spawn(async move {
                    let said = ship::ask(&place, &root, &ship::Do::CleanupRestore { batch }).map_err(|error| error.to_string())?;
                    ship::field::<Restored>(&said, "restored").ok_or_else(|| tr!("what git said could not be read").to_string())
                })
                .await;
            let _ = this.update(cx, |this, cx| match back {
                Ok(back) => this.notice(model::restored_words(&back), false, cx),
                Err(problem) => this.notice_error(tr_f!("The branches were not brought back: {problem}", problem = problem), cx),
            });
        })
        .detach();
    }

    // ---- for a script -----------------------------------------------------------

    /// What the sheet says, for a script: its title, lines, rows with their ticks, what is left alone, the problem and the button.
    pub(in crate::workspace::tasks) fn cleanup_report(&self, sheet: &CleanSheet) -> String {
        let view = sheet.view();
        let stage = match sheet.stage {
            Stage::Pick => "list",
            Stage::Sure => "second question",
            Stage::Working => "deleting",
        };
        let mut report = format!(
            "task cleanup: {}, {stage}, {} ticked{}\n    title: {}\n",
            sheet.project,
            view.ticked,
            sheet.problem.as_ref().map(|problem| format!(", problem: {problem}")).unwrap_or_default(),
            view.title,
        );
        for line in &view.lines {
            report.push_str(&format!("    {line}\n"));
        }
        for section in &view.sections {
            report.push_str(&format!("    {}\n", section.title));
            for row in &section.rows {
                report.push_str(&format!("      [{}] {}\n", if row.ticked { "x" } else { " " }, row.name));
            }
        }
        if let Some(left) = &view.left_alone {
            report.push_str(&format!("    {left}\n"));
        }
        report.push_str(&format!("    button: {}{}\n", view.button, if view.ready { "" } else { " (held)" }));
        report
    }

    // ---- what is drawn ------------------------------------------------------------

    /// The name of a kind of branch over its rows, and why the kind is on the list.
    fn cleanup_kind(&self, title: &str, why: &str) -> gpui_kit::AnyElement {
        let theme = self.theme;
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(controls::SM))
            .h(px(KIND_ROW))
            .px(px(controls::SM))
            .child(div().flex_none().text_size(px(12.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text_dim).child(SharedString::from(title.to_string())))
            .child(div().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(why.to_string())))
            .into_any_element()
    }

    /// A branch of the list: its tick, its name, the words of its last commit and how long ago it was made. A press anywhere on the row
    /// puts the tick or takes it away.
    fn cleanup_row(&self, ix: usize, row: &model::Row, on_cursor: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let line = div()
            .id(("task-cleanup-row", ix))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(controls::SM))
            .h(px(ROW))
            .px(px(controls::SM))
            .shaped(Form::Chip)
            .cursor_pointer()
            .when(on_cursor, |line| line.bg(design::selected(&theme, Tone::Floating)))
            .map(|line| crate::controls::fade_fill(line, design::hover(&theme, Tone::Floating)))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.cleanup_toggle(ix, cx)))
            .child(probe::named(model::tick_box(("task-cleanup-tick", ix), row.ticked, theme), move || format!("task-cleanup-tick-{ix}")))
            .child(
                div()
                    .flex_none()
                    .max_w(gpui_kit::relative(0.5))
                    .truncate()
                    .text_size(px(13.0))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(SharedString::from(row.name.clone())),
            )
            .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(row.subject.clone())))
            .children(row.age.clone().map(|age| div().flex_none().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(age))));
        probe::named(line, move || format!("task-cleanup-row-{ix}")).into_any_element()
    }

    /// The sheet: its head, what it says, the list of branches that scrolls inside it, what is left alone, the problem, and the two buttons.
    pub(in crate::workspace::tasks) fn cleanup_task_body(&self, sheet: &CleanSheet, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let view = sheet.view();
        let working = sheet.stage == Stage::Working;
        let mut rows: Vec<gpui_kit::AnyElement> = Vec::new();
        let mut ix = 0;
        for section in &view.sections {
            rows.push(self.cleanup_kind(&section.title, &section.why));
            for row in &section.rows {
                rows.push(self.cleanup_row(ix, row, ix == sheet.cursor && sheet.stage == Stage::Pick, cx));
                ix += 1;
            }
        }
        // The rows of a list that is not up are not where they were last drawn.
        if rows.is_empty() {
            probe::forget_named("task-cleanup-row-");
            probe::forget_named("task-cleanup-tick-");
        }
        let list = (!rows.is_empty()).then(|| {
            let area = div().id("task-cleanup-scroll").track_scroll(&sheet.scroll).flex().flex_col().gap(px(2.0)).overflow_y_scroll().children(rows);
            probe::named(widgets::scrolling(area, &sheet.scroll), || "task-cleanup-list".to_string())
        });
        let cancel = probe::named(
            widgets::button("task-cleanup-cancel", view.back, widgets::Kind::Secondary, theme)
                .when(working, |button| button.opacity(0.5))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.cleanup_back(window, cx))),
            || "task-cleanup-cancel".to_string(),
        );
        let go = probe::named(
            widgets::button("task-cleanup-confirm", view.button.clone(), if view.anyway { widgets::Kind::Secondary } else { widgets::Kind::Primary }, theme)
                .when(view.anyway, |button| button.text_color(theme.danger))
                .when(!view.ready, |button| button.opacity(0.5))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.cleanup_press(window, cx))),
            || "task-cleanup-confirm".to_string(),
        );
        let how = |at: usize| if view.anyway && at == 0 { Line::Warning } else { Line::Plain };
        let lines = view.lines.iter().enumerate().map(|(at, words)| self.task_line(words.clone(), how(at)));
        let left_alone = view.left_alone.clone().map(|words| self.task_line(words, Line::Plain));
        let status = sheet.problem.clone().map(|problem| self.task_line(problem, Line::Bad));
        let title = probe::named(anatomy::head(&theme, view.title.clone(), std::iter::empty()), || "task-cleanup-title".to_string());
        let foot = anatomy::foot([cancel.into_any_element(), go.into_any_element()]);
        // A list that has more than the window holds scrolls inside the card, and its head and foot stay.
        let room = card_room(f32::from(crate::scale::viewport(window).height));
        probe::named(
            panel(&theme).max_h(px(room.max(AROUND))).child(title).children(lines).children(list).children(left_alone).children(status).child(foot),
            || "task-cleanup-card".to_string(),
        )
        .into_any_element()
    }
}
