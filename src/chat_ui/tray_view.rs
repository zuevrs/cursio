//! The list of what the agent left running, drawn (`b1422`; the tray of the chip `Running 3`, `foot_chips`): ONE card, which stands over the field only while the person has opened it and
//! has no room anywhere while nothing is left. Its head says what it is, `Left running by the agent`; under it a row for each command in the rows of the Thread's own cards: a small dot in
//! the ink of `waiting`, its name in the quiet ink, how long it has been there at the right, and at the far right a `Stop` that is a word and not a button's fill. Under the name, quietly,
//! the last line that the command printed where it can be read. At rest the Stop is not drawn (it keeps its room, so nothing moves when the pointer comes); it shows where the pointer is on the
//! row and where the keyboard is among the row's words. A command that did not end when it was asked says so under its name and keeps its button in view, because that is the thing to
//! look at then.
//!
//! After the commands come the tasks that the agent runs apart from its turns, and under them, when the agent has helpers of its own (b2648, his A1009: the runner of its scripts, the servers
//! of its plugins), ONE shut line that says `The agent's own · 3`. It opens to a row for each, a dot, a name and how long, and has no Stop, since none of it is the person's to end.
//!
//! What a row is and which command a press is for is `tray.rs`; what a Stop has come to is the program's own word (`running_card::stop_words`, the table of `words_running`), and the press
//! only tells which program (`Input::StopRun`), never a signal.

use super::foot_card::DOT;
use super::running_card::{how_long, now_secs, stop_words};
use super::thread_card::{self, Head, Row as Line, Seat, ThreadCard};
use super::tray::{self, Row, TaskRow, Tray};
use super::undo::quiet;
use super::*;
use crate::running::StopState;
use crate::words_running::PROCESSES;

impl ChatView {
    /// The commands that the list holds now, a row for each, or none where it may not stand (`tray::may_stand`).
    fn tray_now(&self, asking: bool, cx: &App) -> Tray {
        match self.terminal.read(cx).chat() {
            Some(log) if tray::may_stand(log.over, self.still, asking) => Tray::all(&log.running),
            _ => Tray::default(),
        }
    }

    /// The background tasks that the agent told as tasks of its own and that the list holds under the commands (`tray::tasks_of`), or none where it may not stand.
    pub(super) fn tray_tasks_now(&self, asking: bool, cx: &App) -> Vec<TaskRow> {
        match self.terminal.read(cx).chat() {
            Some(log) if tray::may_stand(log.over, self.still, asking) => tray::tasks_of(&log.subagents),
            _ => Vec::new(),
        }
    }

    /// The word of the agent's own screen that lists and ends its background tasks (`vendors::own_screen`), where this Thread's agent has one and a screen to go to from the Thread: what a task that
    /// has no Stop of its own is ended by. None for an agent that has no such word on its card, and for a Thread that has no screen to go to.
    fn tray_tasks_door(&self, cx: &App) -> Option<&'static str> {
        let log = self.terminal.read(cx).chat()?;
        let word = crate::vendors::by_name(&log.who)?.spec().own_screen.tasks.on_screen()?;
        crate::chat_offer::Talk::of(log, self.local).screen.then_some(word)
    }

    /// The agent's own helpers that the shut line at the end of the list stands for (`ChatLog::own_running`), or none where the list may not stand.
    fn tray_own_now(&self, asking: bool, cx: &App) -> Tray {
        match self.terminal.read(cx).chat() {
            Some(log) if tray::may_stand(log.over, self.still, asking) => Tray::of(&log.own_running),
            _ => Tray::default(),
        }
    }

    /// How many rows the list holds: the commands that the agent left going and the tasks that it runs apart from its turns. It is the number on the chip `Running 3`, and the chip is
    /// there only while it is more than none. Zero where the list may not stand (a Thread whose program ended, a picture that is kept).
    pub fn running_count(&self, cx: &App) -> usize {
        self.tray_now(false, cx).count() + self.tray_tasks_now(false, cx).len()
    }

    /// The tray of the chip `Running 3`: ONE card whose head says `Left running by the agent` and under it a row for each command, each task, and the agent's own in one shut line.
    /// None where nothing is left running: the chip is gone with it, and the tray with the chip (`Hold::keep`).
    pub(super) fn running_tray(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        // What was named in the last frame and is not in this one is not there to be pressed.
        forget_named("chat-tray");
        let theme = self.theme;
        let tray = self.tray_now(false, cx);
        // What the agent runs in the background without a program of ours to name (a workflow, a monitor, a command that its own adapter keeps) is listed with the commands, so that
        // what keeps the Thread awake is never left unnamed.
        let tasks = self.tray_tasks_now(false, cx);
        if tray.is_empty() && tasks.is_empty() {
            self.tray_own_open = false;
            return None;
        }
        // The agent's own stand under what a command left and never alone: with nothing left there is no list, and no line for the helpers that every agent has.
        // The line comes back shut when the helpers were gone for a moment, so that it is open only for as long as there is something in it.
        let own = self.tray_own_now(false, cx);
        if own.is_empty() {
            self.tray_own_open = false;
        }
        let now = now_secs();
        let mut rows: Vec<Line> = tray.rows.iter().enumerate().map(|(n, row)| self.tray_row(n, row, now, cx)).collect();
        // Where the agent's own screen lists and ends its tasks, the word of it is offered to a task that has no Stop of its own.
        let door = self.tray_tasks_door(cx);
        rows.extend(tasks.iter().enumerate().map(|(n, row)| self.tray_task_row(n, row, door, cx)));
        if !own.is_empty() {
            rows.extend(self.tray_own(&own, now, cx));
        }
        let head = Head::new(("chat-tray", 0), tr!("Left running by the agent"))
            .title_ink(theme.text)
            .sign(glyph(assets::TERMINAL, crate::controls::ICON_SMALL, theme.text_faint))
            .mark("chat-tray-head")
            .title_mark("chat-tray-title");
        // It keeps the height its rows come to: the tray scrolls what is taller than its cap (`tray_shell`).
        Some(ThreadCard::new(Seat::Field, theme).named("chat-tray").head(head).rows(rows).frame().flex_none().into_any_element())
    }

    /// The agent's own, under what a command left (his A1009, way A): ONE line that says the group and how many are in it, with a chevron that points where the
    /// rows come, and while it is open a row for each helper with how long it has been there. No Stop is drawn for any of them: they are the agent's machinery and
    /// not the person's to end, and one that is ended is started again or breaks the agent.
    fn tray_own(&self, own: &Tray, now: u64, cx: &mut Context<Self>) -> Vec<Line> {
        let theme = self.theme;
        let open = self.tray_own_open;
        let stop = self.stop_handle("chat-tray-own-btn-0", cx);
        // The line is as a row of a tool in the Thread is: the whole of it is pressed, by the pointer and by Enter and Space once the keyboard is on it.
        let line = Line::new(("chat-tray-own-btn", 0))
            .sign(rich::chevron(open, None, ("chat-tray-own-chevron", 0), theme))
            .quiet()
            .name(tray::own_words(own.count()))
            .press(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.tray_own_open = !this.tray_own_open;
                cx.notify();
            }))
            .stop(stop, "chat-tray-own-btn-0")
            .mark("chat-tray-own-line");
        let mut lines = vec![line];
        if open {
            lines.extend(own.rows.iter().enumerate().map(|(n, row)| self.tray_own_row(n, row, now)));
            if own.more > 0 {
                lines.push(Line::new(("chat-tray-own-more", 0)).quiet().name(PROCESSES.and_more(own.more)).mark("chat-tray-own-more"));
            }
        }
        lines
    }

    /// One of the agent's own: a quiet dot, its name and how long it has been there, as a row above says them and with nothing at its right end.
    fn tray_own_row(&self, n: usize, row: &Row, now: u64) -> Line {
        let theme = self.theme;
        let time = named(
            div().flex_none().text_size(px(thread_card::FIGURE)).text_color(dim(theme)).child(SharedString::from(how_long(now, row.since))),
            move || format!("chat-tray-own-time-{n}"),
        );
        Line::new(("chat-tray-own-item", n))
            .sign(widgets::dot(theme.text_faint, DOT))
            .quiet()
            .name(row.label.clone())
            .name_mark(format!("chat-tray-own-label-{n}"))
            .figures(time)
            .mark(format!("chat-tray-own-row-{n}"))
    }

    /// One command: its dot, its name, how long it has been there and its Stop; under them the last line it printed, and what a Stop that was pressed has come to, where one was.
    fn tray_row(&self, n: usize, row: &Row, now: u64, cx: &mut Context<Self>) -> Line {
        let theme = self.theme;
        let (said, said_ink, button) = stop_words(&row.stop, theme);
        let key = row.key;
        let how_long_words = SharedString::from(how_long(now, row.since));
        // How long stands at the right edge, where the rows of the agent's own end and the ways of the other cards do; the Stop that shows under the pointer stands before it, in the room
        // it keeps (`pad` is the room a word at the end of a row brings for itself).
        let time = |pad: f32| {
            named(
                div().flex_none().pr(px(pad)).text_size(px(thread_card::FIGURE)).text_color(dim(theme)).child(how_long_words.clone()),
                move || format!("chat-tray-time-{n}"),
            )
        };
        let mut line = Line::new(("chat-tray-item", n))
            .sign(widgets::dot(theme.waiting, DOT))
            .quiet()
            .name(row.label.clone())
            .name_mark(format!("chat-tray-label-{n}"))
            .mark_whole(format!("chat-tray-row-{n}"));
        line = if let Some((label, button_ink)) = button {
            let stop = named(
                quiet(("chat-tray-stop-btn", n), label, button_ink).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.tray_stop(key, window, cx))),
                move || format!("chat-tray-stop-{n}"),
            )
            .into_any_element();
            // A program that did not end when it was asked keeps its button in view, at the end of the row after its time; the others show it where the pointer is on the row and where the
            // keyboard is among its words, before the time, and keep its room at rest.
            if row.shows_its_press() {
                line.figures(time(0.0)).shown([stop])
            } else {
                line.ways([stop], self.group_handle(&format!("chat-tray-ways-{n}"), cx)).shown([time(thread_card::SIDE).into_any_element()])
            }
        } else {
            line.figures(time(0.0))
        };
        // Under the name, quietly, what the command printed last, and where a Stop that was pressed has come to, what that says.
        let tail = row.tail.clone().map(|last| under_line(last, dim(theme), format!("chat-tray-tail-{n}")));
        let state = said.map(|words| under_line(words, said_ink, format!("chat-tray-state-{n}")));
        if tail.is_some() || state.is_some() {
            line = line.under(div().w_full().min_w_0().flex().flex_col().children(tail).children(state));
        }
        line
    }

    /// One background task of the agent: its dot, its name and what kind it is at the right, the agent's own Stop where its frame said it takes one, and a `Log` where it said the file that keeps what the
    /// task prints. What a Stop that was pressed has come to is said as a program's is (`stop_words`: the same words and inks), and there is no button while the agent has not answered. A task whose frame said
    /// nothing of a stop says so under its name, and where the agent's own screen lists its tasks (`door`) it says the word to type there and has `Open in Terminal` with the Log and the Stop, where the pointer is.
    fn tray_task_row(&self, n: usize, row: &TaskRow, door: Option<&'static str>, cx: &mut Context<Self>) -> Line {
        let theme = self.theme;
        let id = row.id.clone();
        let (said, said_ink, button) = stop_words(&if row.stopping { StopState::Asked } else { StopState::Running }, theme);
        let kind = SharedString::from(tray::kind_words(&row.kind));
        let figure = |pad: f32| {
            named(
                div().flex_none().pr(px(pad)).text_size(px(thread_card::FIGURE)).text_color(dim(theme)).child(kind.clone()),
                move || format!("chat-tray-task-kind-{n}"),
            )
        };
        let line = Line::new(("chat-tray-task", n))
            .sign(widgets::dot(theme.waiting, DOT))
            .quiet()
            .name(row.label.clone())
            .name_mark(format!("chat-tray-task-label-{n}"))
            .mark_whole(format!("chat-tray-task-row-{n}"));
        // What shows where the pointer is on the row: the file that keeps what the task prints, as a path that a row of a tool says is pressed, and the agent's own Stop.
        let mut ways: Vec<AnyElement> = Vec::new();
        if let Some(path) = row.log.clone() {
            ways.push(
                named(
                    quiet(("chat-tray-task-log-btn", n), tr!("Log"), dim(theme)).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open_said_path(&path, cx))),
                    move || format!("chat-tray-task-log-{n}"),
                )
                .into_any_element(),
            );
        }
        if let Some((label, ink)) = button.filter(|_| row.offers_a_press()) {
            ways.push(
                named(
                    quiet(("chat-tray-task-stop-btn", n), label, ink).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.tray_stop_task(id.clone(), window, cx))),
                    move || format!("chat-tray-task-stop-{n}"),
                )
                .into_any_element(),
            );
        }
        // The door of a task that nothing here can end: the pane goes to the agent's own screen, and nothing is typed into it, as a command of that screen in the `/` menu does. It is one of the
        // ways of the row, shown where the pointer is like the Log and the Stop, and the words under the name say what it is for.
        let door = door.filter(|_| !row.can_stop && !row.stopping);
        if door.is_some() {
            ways.push(
                named(
                    quiet(("chat-tray-task-door-btn", n), tr!("Open in Terminal"), dim(theme)).on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(ChatEvent::OpenTerminal))),
                    move || format!("chat-tray-task-door-{n}"),
                )
                .into_any_element(),
            );
        }
        let mut line = if ways.is_empty() {
            line.figures(figure(0.0))
        } else {
            line.ways(ways, self.group_handle(&format!("chat-tray-task-ways-{n}"), cx)).shown(vec![figure(thread_card::SIDE).into_any_element()])
        };
        let no_stop = door.map_or_else(|| tr!("The agent has no Stop for it").to_string(), |word| tr_f!("The agent has no Stop for it. Type {word} in its Terminal", word = word));
        let words = said.map(|words| (words, said_ink)).or_else(|| (!row.can_stop).then(|| (no_stop, dim(theme))));
        if let Some((words, ink)) = words {
            let body = div()
                .w_full()
                .min_w_0()
                .truncate()
                .pl(px(thread_card::SIDE + thread_card::SIGN + thread_card::GAP))
                .pb(px(S1))
                .text_size(px(thread_card::FIGURE))
                .text_color(ink)
                .child(SharedString::from(words));
            line = line.under(named(body, move || format!("chat-tray-task-state-{n}")));
        }
        line
    }

    /// A press on the Stop of a background task: the agent is asked by its own request, and only for a task that is in the Thread's list as it is now, that the agent said it can end and that no
    /// Stop is waiting for (`Input::StopTask`, which the program checks again): a task that ended since the row was drawn is not touched.
    pub(super) fn tray_stop_task(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        if !self.tray_tasks_now(false, cx).iter().any(|row| row.id == id && row.offers_a_press()) {
            return;
        }
        self.tell(&chat::Input::StopTask { id }, cx);
        if crate::controls::stop_here(window).is_some_and(|here| here.starts_with("chat-tray-task-stop-")) {
            window.focus(&self.focus, cx);
        }
    }

    /// A press on the Stop of a row: the program is told which one, and decides what it means (`running::Watch::stop`). The row is looked for in the
    /// Thread's list as it is now (`Tray::press`), so a program that ended or whose number is another program's since the row was drawn is not touched.
    pub(super) fn tray_stop(&mut self, key: tray::Key, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pid) = self.tray_now(false, cx).press(key) else { return };
        self.running_stop(pid, cx);
        // The row loses its button once it was asked: the keyboard goes back to the field it came from, and not to nowhere.
        if crate::controls::stop_here(window).is_some_and(|here| here.starts_with("chat-tray-stop-")) {
            window.focus(&self.focus, cx);
        }
    }
}

/// One line under the name of a row, in the words of the card: a step in from the dot as the name is, cut with an ellipsis at its end, and named so that a script can read it.
fn under_line(words: String, ink: gpui_kit::Hsla, name: String) -> impl IntoElement {
    let body = div()
        .w_full()
        .min_w_0()
        .truncate()
        .pl(px(thread_card::SIDE + thread_card::SIGN + thread_card::GAP))
        .pb(px(S1))
        .text_size(px(thread_card::FIGURE))
        .text_color(ink)
        .child(SharedString::from(words));
    named(body, move || name)
}
