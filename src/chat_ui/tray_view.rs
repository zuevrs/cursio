//! The tray's drawing (`b1422`, way A, built): ONE quiet block above the field, there only while the agent has left something running. A hairline on
//! top, then a row for each program: a small dot in the ink of `waiting`, its name in the quiet ink of the Thread's tool rows, how long it has been
//! there at the right, and at the far right a `Stop` that is a word and not a button's fill. At rest the Stop is not drawn (it keeps its room, so
//! nothing moves when the pointer comes); it shows where the pointer is on the row and where the keyboard is among the row's words. A program
//! that did not end when it was asked says so under its name and keeps its button in view, because that is the thing to look at then.
//!
//! Under the rows, when the agent has helpers of its own (b2648, his A1009: the runner of its scripts, the servers of its plugins), ONE shut line says
//! `The agent's own · 3`. It opens to a row for each, a dot, a name and how long, and has no Stop, since none of it is the person's to end. With nothing left
//! by a command there is no tray, and so no line.
//!
//! What a row is and which program a press is for is `tray.rs`; what a Stop has come to is the program's own word (`running_card::stop_words`,
//! the table of `words_running`), and the press only tells which program (`Input::StopRun`), never a signal.

use super::running_card::{how_long, now_secs, stop_words};
use super::tray::{self, Row, Tray};
use super::undo::quiet;
use super::*;
use crate::words_running::PROCESSES;

/// How large the dot at the start of a row is: a dot of a state, under eight points.
const DOT: f32 = 6.0;

impl ChatView {
    /// The programs that the tray lists now, or none where it may not stand (`tray::may_stand`).
    fn tray_now(&self, asking: bool, cx: &App) -> Tray {
        match self.terminal.read(cx).chat() {
            Some(log) if tray::may_stand(log.over, self.still, asking) => Tray::of(&log.running),
            _ => Tray::default(),
        }
    }

    /// The agent's own helpers that the line under the tray stands for (`ChatLog::own_running`), read as the tray reads its rows, or none where the tray may not
    /// stand.
    fn tray_own_now(&self, asking: bool, cx: &App) -> Tray {
        match self.terminal.read(cx).chat() {
            Some(log) if tray::may_stand(log.over, self.still, asking) => Tray::of(&log.own_running),
            _ => Tray::default(),
        }
    }

    /// The block over the field, or none where nothing is left running: it has no room then, not even a gap. `asking` is a question of the agent's
    /// that has the place over the field; `lift` is how far the row of chips rises over the top edge of the field, which the last row clears.
    pub(super) fn tray_strip(&mut self, asking: bool, lift: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        // What was named in the last frame and is not in this one is not there to be pressed.
        forget_named("chat-tray");
        let tray = if tray::stands() { self.tray_now(asking, cx) } else { Tray::default() };
        if tray.is_empty() {
            self.tray_own_open = false;
            return None;
        }
        // The agent's own stand under what a command left and never alone: with nothing left there is no tray, and no line for the helpers that every agent has.
        // The line comes back shut when the helpers were gone for a moment, so that it is open only for as long as there is something in it.
        let own = self.tray_own_now(asking, cx);
        if own.is_empty() {
            self.tray_own_open = false;
        }
        let theme = self.theme;
        let now = now_secs();
        let rows: Vec<AnyElement> = tray.rows.iter().enumerate().map(|(n, row)| self.tray_row(n, row, now, cx)).collect();
        let more = (tray.more > 0).then(|| {
            named(
                div()
                    .w_full()
                    .min_w_0()
                    .min_h(px(PILL))
                    .pl(px(S3 + DOT + S2))
                    .flex()
                    .items_center()
                    .text_size(px(THREAD_META))
                    .text_color(dim(theme))
                    .child(SharedString::from(PROCESSES.and_more(tray.more))),
                || "chat-tray-more".to_string(),
            )
        });
        let own = (!own.is_empty()).then(|| self.tray_own(&own, now, cx));
        let block = div()
            .w_full()
            .min_w_0()
            .pb(px(S2 + lift))
            .flex()
            .flex_col()
            .child(named(design::divider(&theme, Tone::Ground), || "chat-tray-rule".to_string()))
            .children(rows)
            .children(more)
            .children(own);
        Some(named(block, || "chat-tray".to_string()).into_any_element())
    }

    /// The agent's own, under what a command left (his A1009, way A): ONE line that says the group and how many are in it, with a chevron that points where the
    /// rows come, and while it is open a row for each helper with how long it has been there. No Stop is drawn for any of them: they are the agent's machinery and
    /// not the person's to end, and one that is ended is started again or breaks the agent.
    fn tray_own(&self, own: &Tray, now: u64, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let open = self.tray_own_open;
        let stop = self.stop_handle("chat-tray-own-btn-0", cx);
        // The line is as a row of a tool in the Thread is: the whole of it is pressed, by the pointer and by Enter and Space once the keyboard is on it.
        let line = div()
            .id(("chat-tray-own-btn", 0usize))
            .w_full()
            .min_w_0()
            .h(px(PILL))
            .px(px(S2))
            .flex()
            .items_center()
            .rounded(px(design::R_SMALL))
            .text_size(px(THREAD_META))
            .text_color(dim(theme))
            .cursor_pointer()
            .hover_tone(&theme, Tone::Raised)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.tray_own_open = !this.tray_own_open;
                cx.notify();
            }))
            // The chevron has the room of a row's dot and its gap, so that the words of the line stand where the names of the rows above do.
            .child(div().flex_none().w(px(DOT + S2)).flex().items_center().child(rich::chevron(open, None, ("chat-tray-own-chevron", 0), theme)))
            .child(div().flex_1().min_w_0().truncate().child(SharedString::from(tray::own_words(own.count()))));
        let line = crate::controls::key_stop(line, &stop, "chat-tray-own-btn-0", &theme);
        let inside: Vec<AnyElement> = if open { own.rows.iter().enumerate().map(|(n, row)| self.tray_own_row(n, row, now)).collect() } else { Vec::new() };
        let more = (open && own.more > 0).then(|| {
            named(
                div()
                    .w_full()
                    .min_w_0()
                    .min_h(px(PILL))
                    .pl(px(S3 + DOT + S2))
                    .flex()
                    .items_center()
                    .text_size(px(THREAD_META))
                    .text_color(dim(theme))
                    .child(SharedString::from(PROCESSES.and_more(own.more))),
                || "chat-tray-own-more".to_string(),
            )
        });
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .child(div().w_full().min_w_0().px(px(S3 - S2)).child(named(line, || "chat-tray-own-line".to_string())))
            .children(inside)
            .children(more)
            .into_any_element()
    }

    /// One of the agent's own: a quiet dot, its name and how long it has been there, as a row above says them and with nothing at its right end.
    fn tray_own_row(&self, n: usize, row: &Row, now: u64) -> AnyElement {
        let theme = self.theme;
        let first = div()
            .w_full()
            .min_h(px(PILL))
            .flex()
            .items_center()
            .gap(px(S2))
            .child(widgets::dot(theme.text_faint, DOT))
            .child(named(div().flex_1().min_w_0().truncate().child(SharedString::from(row.label.clone())), move || format!("chat-tray-own-label-{n}")))
            .child(named(div().flex_none().child(SharedString::from(how_long(now, row.since))), move || format!("chat-tray-own-time-{n}")));
        named(
            div().w_full().min_w_0().px(px(S3)).text_size(px(THREAD_META)).text_color(dim(theme)).child(first),
            move || format!("chat-tray-own-row-{n}"),
        )
        .into_any_element()
    }

    /// One program: its dot, its name, how long it has been there and its Stop; under them what a Stop that was pressed has come to, where one was.
    fn tray_row(&self, n: usize, row: &Row, now: u64, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let ink = dim(theme);
        let (said, said_ink, button) = stop_words(&row.stop, theme);
        let key = row.key;
        let group: SharedString = format!("chat-tray-group-{n}").into();
        let stop = button.map(|(label, button_ink)| {
            let button = named(
                quiet(("chat-tray-stop-btn", n), label, button_ink).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.tray_stop(key, window, cx))),
                move || format!("chat-tray-stop-{n}"),
            )
            .into_any_element();
            if row.shows_its_press() {
                return button;
            }
            // Shown where the pointer is on the row, and where the keyboard is among its words; it keeps its room at rest.
            let among = self.group_handle(&format!("chat-tray-ways-{n}"), cx);
            let ways = div().id(("chat-tray-ways", n)).track_focus(&among).opacity(0.0).group_hover(group.clone(), |style| style.opacity(1.0)).in_focus(|style| style.opacity(1.0)).child(button);
            named(ways, move || format!("chat-tray-ways-{n}")).into_any_element()
        });
        let first = div()
            .w_full()
            .min_h(px(PILL))
            .flex()
            .items_center()
            .gap(px(S2))
            .child(widgets::dot(theme.waiting, DOT))
            .child(named(div().flex_1().min_w_0().truncate().child(SharedString::from(row.label.clone())), move || format!("chat-tray-label-{n}")))
            .child(named(div().flex_none().child(SharedString::from(how_long(now, row.since))), move || format!("chat-tray-time-{n}")))
            .children(stop);
        let under = said.map(|words| {
            named(
                div().w_full().min_w_0().truncate().pl(px(DOT + S2)).pb(px(S1)).text_color(said_ink).child(SharedString::from(words)),
                move || format!("chat-tray-state-{n}"),
            )
        });
        named(
            div()
                .id(("chat-tray-item", n))
                .group(group)
                .w_full()
                .min_w_0()
                .px(px(S3))
                .flex()
                .flex_col()
                .text_size(px(THREAD_META))
                .text_color(ink)
                .child(first)
                .children(under),
            move || format!("chat-tray-row-{n}"),
        )
        .into_any_element()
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
