//! The live views of the Diagnostics page (b1708; Rex's Open Diagnostics is a window of its own with an API console, an event stream, the GPU share and the connections, and here they are four
//! cards of the page of the one window): the events that happened to this window, the share of the GPU each program used in the last second, the links to the session servers, and a
//! console that puts one request to the session server and shows what came back (`diag_live`).
//!
//! Each card is closed when the page is opened, and a closed card does no work: nothing is read for it, and nothing is drawn but its title and one line that says how it stands. A card that is
//! opened is read again once a second (`TICK`) for as long as the page is the one that is open; the reading of the GPU is made on a thread of its own, and so is a call of the console. What a card
//! shows is kept in memory only, and a test says what the readings found (`live_gpu_in`) as the page's own tick does in the background.

use super::diagnostics_page::Ink;
use super::*;
use crate::diag_live::{calls, events, gpu, links};
use gpui_kit::ClipboardItem;
use std::time::Duration;

const LIVE_HEADING: &str = tr_const!("Live");
const LIVE_ABOUT: &str = tr_const!("Kept in memory only.");
// Not `Events`: the Notifications page has a row of that name, and a search lists a title once, so the card would never be found.
const EVENTS_TITLE: &str = tr_const!("Event stream");
const GPU_TITLE: &str = tr_const!("GPU");
const LINKS_TITLE: &str = tr_const!("Connections");
const CONSOLE_TITLE: &str = tr_const!("Server console");

const EVENTS_WORDS: &str = "events event stream log live recent happened window link agent sleep wake errors warnings copy clear diagnostics";
const GPU_WORDS: &str = "gpu graphics share busy utilization percent programs apps metal load diagnostics";
const LINKS_WORDS: &str = "connections connection links link session server computers ssh up mending stuck panes latency answer diagnostics";
const CONSOLE_WORDS: &str = "console api request requests json server session send answer list explain runs plugins tools diagnostics";

/// How often an open card is read again.
const TICK: Duration = Duration::from_secs(1);

/// How many events the card lists, newest first: the rest are kept for `Copy`.
const EVENTS_SHOWN: usize = 12;

/// How many calls the console lists.
const CALLS_SHOWN: usize = 5;

/// How many lines of a reply the console shows, and a line says how many more there are: `Copy reply` has all of it.
pub(super) const REPLY_LINES: usize = 24;

/// The lines of a reply that the card shows and how many more there are.
pub(super) fn reply_lines(reply: &str) -> (Vec<String>, usize) {
    let left = reply.lines().count().saturating_sub(REPLY_LINES);
    (reply.lines().take(REPLY_LINES).map(str::to_string).collect(), left)
}

/// What the card of the connections says of how they stand: that none is open, that all are up, or how many of them need a look.
fn links_said(bad: usize, total: usize) -> (String, Ink) {
    if total == 0 {
        (tr!("No session server is open in this window").to_string(), Ink::Quiet)
    } else if bad == 0 {
        (tr_n!(total, "{n} connection, up", "{n} connections, all up"), Ink::Good)
    } else {
        (tr_n!(total, "{bad} of {n} connection needs a look", "{bad} of {n} connections need a look", bad = bad), Ink::Care)
    }
}

/// The width of the track that a share is drawn in.
const TRACK: f32 = 120.0;

/// The four cards, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LiveView {
    Events,
    Gpu,
    Links,
    Console,
}

impl LiveView {
    pub(super) const ALL: [LiveView; 4] = [LiveView::Events, LiveView::Gpu, LiveView::Links, LiveView::Console];

    fn index(self) -> usize {
        match self {
            LiveView::Events => 0,
            LiveView::Gpu => 1,
            LiveView::Links => 2,
            LiveView::Console => 3,
        }
    }

    pub(super) fn title(self) -> &'static str {
        tr!(match self {
            LiveView::Events => EVENTS_TITLE,
            LiveView::Gpu => GPU_TITLE,
            LiveView::Links => LINKS_TITLE,
            LiveView::Console => CONSOLE_TITLE,
        })
    }

    pub(super) fn words(self) -> &'static str {
        match self {
            LiveView::Events => EVENTS_WORDS,
            LiveView::Gpu => GPU_WORDS,
            LiveView::Links => LINKS_WORDS,
            LiveView::Console => CONSOLE_WORDS,
        }
    }

    /// The name of the card's button for the scripts and the tests.
    fn probe(self) -> &'static str {
        match self {
            LiveView::Events => "diagnostics-live-events",
            LiveView::Gpu => "diagnostics-live-gpu",
            LiveView::Links => "diagnostics-live-links",
            LiveView::Console => "diagnostics-live-console",
        }
    }

    /// The word of the card in the dump.
    fn key(self) -> &'static str {
        match self {
            LiveView::Events => "events",
            LiveView::Gpu => "gpu",
            LiveView::Links => "connections",
            LiveView::Console => "console",
        }
    }
}

/// What the console keeps.
#[derive(Default)]
struct Console {
    /// The line the request is typed in, made when the console is first opened (a field needs the window).
    field: Option<Entity<Field>>,
    book: calls::Book,
    /// The call whose reply is shown: the newest while a person has not pressed another.
    shown: Option<u64>,
    /// Why the last text was not sent, until the next try; the page says it in the person's words when it is drawn.
    refused: Option<calls::Refusal>,
    /// The call that is out, which the page keeps so that a call that is not wanted any more is dropped with the page.
    sending: Option<Task<()>>,
    /// Whether `Copy` put the reply on the clipboard since another was shown.
    copied: bool,
}

/// What the live cards keep: which are open, the reading that is out and the last readings of the GPU, and the console.
#[derive(Default)]
pub(super) struct Live {
    open: [bool; 4],
    /// The timer that reads the open cards, which ends when none is open or the page is left.
    ticker: Option<Task<()>>,
    /// The reading of the GPU that is out.
    reading: Option<Task<()>>,
    gpu: gpu::Trail,
    /// Whether `Copy` put the events on the clipboard since the list last changed.
    events_copied: bool,
    console: Console,
}

impl Live {
    pub(super) fn is_open(&self, view: LiveView) -> bool {
        self.open[view.index()]
    }

    fn any_open(&self) -> bool {
        self.open.iter().any(|open| *open)
    }
}

/// How a line is inked is the page's (`Ink`); the line a card says under its title and its ink.
type Summary = (String, Ink);

impl SettingsView {
    /// The page was opened: a card that stayed open when the page was left is read again.
    pub(super) fn live_resume(&mut self, cx: &mut Context<Self>) {
        self.live_sync(cx);
    }

    /// The button of a card: it opens, or it closes. A closed card is let go of: what it read is forgotten and nothing more is read for it.
    pub(super) fn live_toggle(&mut self, view: LiveView, window: &mut Window, cx: &mut Context<Self>) {
        let live = &mut self.diagnostics.live;
        live.open[view.index()] = !live.open[view.index()];
        let open = live.open[view.index()];
        if view == LiveView::Gpu && !open {
            live.gpu.forget();
            live.reading = None;
        }
        if view == LiveView::Events {
            live.events_copied = false;
        }
        if view == LiveView::Console && open && live.console.field.is_none() {
            let theme = self.theme;
            let field = cx.new(|cx| Field::new(tr!("A request as JSON, like \"List\""), theme, 13.0, window, cx));
            self.diagnostics.live.console.field = Some(field);
        }
        self.live_sync(cx);
        if open {
            self.live_tick(cx);
        }
        cx.notify();
    }

    /// The timer runs while a card is open and the page is the open one. A test is given no timer (it would read the real GPU and tick on the wall clock): it says what is found, and calls `live_tick`.
    fn live_sync(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Diagnostics || !self.diagnostics.live.any_open() {
            self.diagnostics.live.ticker = None;
            self.diagnostics.live.reading = None;
            return;
        }
        if cfg!(test) || self.diagnostics.live.ticker.is_some() {
            return;
        }
        self.diagnostics.live.ticker = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let keep_going = this.update(cx, |this, cx| {
                    if this.page != Page::Diagnostics || !this.diagnostics.live.any_open() {
                        this.diagnostics.live.ticker = None;
                        return false;
                    }
                    this.live_tick(cx);
                    true
                });
                if !keep_going.unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// One second of an open card: the GPU is read on a thread of its own where its card is open, and the page is drawn again.
    pub(super) fn live_tick(&mut self, cx: &mut Context<Self>) {
        if self.diagnostics.live.is_open(LiveView::Gpu) && self.diagnostics.live.reading.is_none() && !cfg!(test) {
            self.diagnostics.live.reading = Some(cx.spawn(async move |this, cx| {
                let now = cx.background_executor().spawn(async { gpu::read() }).await;
                let _ = this.update(cx, |this, cx| {
                    this.diagnostics.live.reading = None;
                    this.live_gpu_in(now);
                    cx.notify();
                });
            }));
        }
        cx.notify();
    }

    /// The registry said what it did (or nothing).
    pub(super) fn live_gpu_in(&mut self, now: Option<gpu::Reading>) {
        if self.diagnostics.live.is_open(LiveView::Gpu) {
            self.diagnostics.live.gpu.take(now);
        }
    }

    /// The line under the title of a card, and its ink. Only what is known without reading anything: a closed card says how to read it.
    pub(super) fn live_summary(&self, view: LiveView) -> Summary {
        let live = &self.diagnostics.live;
        match view {
            LiveView::Events => {
                let all = events::recent();
                match all.last() {
                    None => (tr!("Nothing has happened since the window started").to_string(), Ink::Quiet),
                    Some(newest) => {
                        let clock = events::clock(&crate::zone::Zone::local(), newest.unix);
                        (tr_n!(all.len(), "{n} event, the newest at {clock}", "{n} events, the newest at {clock}", clock = clock), Ink::Quiet)
                    }
                }
            }
            LiveView::Gpu => {
                if !gpu::available() {
                    return (tr!("This system does not say which programs use the GPU").to_string(), Ink::Quiet);
                }
                if !live.is_open(LiveView::Gpu) {
                    return (tr!("Not read. Open it to read the GPU once a second").to_string(), Ink::Quiet);
                }
                if live.gpu.silent() {
                    return (tr!("The system gave no reading of the GPU").to_string(), Ink::Care);
                }
                match live.gpu.latest().map(|sample| sample.busy) {
                    None => (tr!("Reading the GPU\u{2026}").to_string(), Ink::Quiet),
                    Some(None) => (tr!("The system does not say how busy the GPU is").to_string(), Ink::Quiet),
                    Some(Some(busy)) => (tr_f!("The GPU is {busy}% busy", busy = busy), if busy as f32 >= crate::loadmeter::WARN_FROM_PERCENT { Ink::Care } else { Ink::Quiet }),
                }
            }
            LiveView::Links => {
                let rows = crate::session::links_now();
                links_said(rows.iter().filter(|row| links::needs_a_look(row)).count(), rows.len())
            }
            LiveView::Console => {
                let book = &live.console.book;
                match book.list().first() {
                    None => (tr!("No request sent yet").to_string(), Ink::Quiet),
                    Some(last) => {
                        let (state, ink) = match &last.state {
                            calls::State::Pending => (tr!("is waiting for an answer"), Ink::Quiet),
                            calls::State::Answered { .. } => (tr!("was answered"), Ink::Good),
                            calls::State::Failed { .. } => (tr!("failed"), Ink::Care),
                        };
                        (tr_n!(book.len(), "{n} request sent, the last one {state}", "{n} requests sent, the last one {state}", state = state), ink)
                    }
                }
            }
        }
    }

    /// The card of a view: its row (the title, the line that says how it stands, and the button that opens it) and, where it is open, what it shows under the row.
    pub(super) fn live_card(&self, view: LiveView, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let open = self.diagnostics.live.is_open(view);
        let (said, ink) = self.live_summary(view);
        let button = named(
            widgets::button(view.probe(), if open { tr!("Hide") } else { tr!("Show") }, Kind::Secondary, theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.live_toggle(view, window, cx))),
            || view.probe().to_string(),
        );
        let head = match drawn(self.row_told(view.title(), Some((SharedString::from(said), self.diagnostics_ink(ink))), view.words(), button)) {
            Item::Row(row) => self.row_line(row, false),
            _ => div().into_any_element(),
        };
        let card = controls::settings_card(&theme).child(head);
        if !open {
            return card;
        }
        card.child(match view {
            LiveView::Events => self.live_events(cx),
            LiveView::Gpu => self.live_gpu(),
            LiveView::Links => self.live_links(),
            LiveView::Console => self.live_console(window, cx),
        })
    }

    /// A quiet line inside a card, where there is nothing else to say.
    fn live_note(&self, words: &'static str) -> Div {
        div().w_full().flex_none().px(px(controls::MD)).py(px(controls::MD)).text_size(px(12.0)).text_color(self.theme.text_dim).child(words)
    }

    fn live_mono(&self) -> SharedString {
        SharedString::from(self.config.font.family.clone())
    }

    // ---- the events ---------------------------------------------------------------

    fn live_events(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mono = self.live_mono();
        let all = events::recent();
        let zone = crate::zone::Zone::local();
        let mut body = div().w_full().flex().flex_col().pb(px(controls::SM));
        if all.is_empty() {
            return body.child(self.live_note(tr!("Nothing has happened since the window started")));
        }
        for event in all.iter().rev().take(EVENTS_SHOWN) {
            body = body.child(
                div()
                    .w_full()
                    .flex_none()
                    .px(px(controls::MD))
                    .py(px(2.0))
                    .flex()
                    .items_start()
                    .gap(px(controls::MD))
                    .child(div().flex_none().w(px(64.0)).font_family(mono.clone()).text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(events::clock(&zone, event.unix))))
                    .child(div().flex_none().w(px(52.0)).font_family(mono.clone()).text_size(px(11.5)).text_color(theme.text_dim).child(event.kind.key()))
                    .child(div().flex_1().min_w_0().text_size(px(12.0)).text_color(theme.text).child(SharedString::from(event.words.clone()))),
            );
        }
        let shown = all.len().min(EVENTS_SHOWN);
        let copied = self.diagnostics.live.events_copied;
        body.child(
            div()
                .w_full()
                .flex_none()
                .px(px(controls::MD))
                .pt(px(controls::SM))
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(12.0))
                        .text_color(theme.text_dim)
                        .child(SharedString::from(if all.len() > shown { tr_f!("The newest {shown} of {total}, newest first", shown = shown, total = all.len()) } else { tr!("Newest first").to_string() })),
                )
                .child(named(
                    widgets::button_of("diagnostics-events-copy", &[tr!("Copy"), tr!("Copied")], usize::from(copied), Kind::Secondary, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.live_events_copy(cx))),
                    || "diagnostics-events-copy".to_string(),
                ))
                .child(named(
                    widgets::button("diagnostics-events-clear", tr!("Clear"), Kind::Secondary, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.live_events_clear(cx))),
                    || "diagnostics-events-clear".to_string(),
                )),
        )
    }

    /// `Copy` on the events: every event kept (not only those the card lists), a line each and the oldest first, with the home folder written `~` and no key or token in it.
    pub(super) fn live_events_copy(&mut self, cx: &mut Context<Self>) {
        let home = crate::os_paths::home_dir().to_string_lossy().into_owned();
        cx.write_to_clipboard(ClipboardItem::new_string(events::text(&events::recent(), &home)));
        self.diagnostics.live.events_copied = true;
        cx.notify();
    }

    /// `Clear` on the events: the list is empty, for the person who is about to do what they want to see the events of.
    pub(super) fn live_events_clear(&mut self, cx: &mut Context<Self>) {
        events::clear();
        self.diagnostics.live.events_copied = false;
        cx.notify();
    }

    // ---- the GPU ------------------------------------------------------------------

    fn live_gpu(&self) -> Div {
        let theme = self.theme;
        let mono = self.live_mono();
        let trail = &self.diagnostics.live.gpu;
        if !gpu::available() {
            return div().child(self.live_note(tr!("This system does not say which programs use the GPU")));
        }
        if trail.silent() {
            return div().child(self.live_note(tr!("The system gave no reading of the GPU")));
        }
        let Some(sample) = trail.latest() else {
            return div().child(self.live_note(tr!("Reading the GPU\u{2026}")));
        };
        let percent = |share: f32| -> String {
            let whole = crate::figures::percent_shown(f64::from(share) * 100.0);
            if whole == 0 { "<1%".to_string() } else { format!("{whole}%") }
        };
        let bar = |share: f32| -> Div {
            let fill = if share * 100.0 >= crate::loadmeter::WARN_FROM_PERCENT { theme.warn } else { theme.text_dim };
            div()
                .flex_none()
                .w(px(TRACK))
                .h(px(6.0))
                .tone(&theme, Tone::Sunken)
                .child(div().h_full().w(px((TRACK * share.clamp(0.0, 1.0)).max(2.0))).bg(fill))
        };
        let line = |name: SharedString, bar: Div, said: String, ink: Hsla| -> Div {
            div()
                .w_full()
                .flex_none()
                .px(px(controls::MD))
                .py(px(4.0))
                .flex()
                .items_center()
                .gap(px(controls::MD))
                .child(div().flex_1().min_w_0().text_size(px(12.0)).text_color(theme.text).truncate().child(name))
                .child(bar)
                .child(div().flex_none().w(px(36.0)).flex().justify_end().font_family(mono.clone()).text_size(px(11.5)).text_color(ink).child(SharedString::from(said)))
        };
        let mut body = div().w_full().flex().flex_col().pb(px(controls::SM));
        if let Some(busy) = sample.busy {
            // The whole device: its last minute as the strip of bars the Computers page draws for a computer, and its number.
            let warm = busy as f32 >= crate::loadmeter::WARN_FROM_PERCENT;
            let history = trail.history();
            let pad = gpu::HISTORY.saturating_sub(history.len());
            let strip = div().flex_none().h(px(10.0)).flex().items_end().gap(px(1.5)).children(std::iter::repeat_n(None, pad).chain(history).map(|busy| {
                let height = busy.map_or(2.0, |busy: u32| (busy.min(100) as f32 / 100.0 * 10.0).max(2.0));
                let color = match busy {
                    Some(busy) if busy as f32 >= crate::loadmeter::WARN_FROM_PERCENT => theme.warn,
                    Some(_) => theme.text_dim,
                    None => theme.card_border,
                };
                div().w(px(2.5)).h(px(10.0)).tone(&theme, Tone::Sunken).flex().items_end().child(div().w_full().h(px(height)).bg(color))
            }));
            body = body.child(
                div()
                    .w_full()
                    .flex_none()
                    .px(px(controls::MD))
                    .py(px(4.0))
                    .flex()
                    .items_center()
                    .gap(px(controls::MD))
                    .child(div().flex_1().min_w_0().text_size(px(12.0)).text_color(theme.text).child(tr!("The whole GPU")))
                    .child(strip)
                    .child(div().flex_none().w(px(36.0)).flex().justify_end().font_family(mono.clone()).text_size(px(11.5)).text_color(if warm { theme.warn } else { theme.text_dim }).child(SharedString::from(format!("{busy}%")))),
            );
        }
        if sample.shares.is_empty() {
            return body.child(self.live_note(tr!("No program used the GPU in the last second")));
        }
        body = body.child(div().w_full().flex_none().px(px(controls::MD)).pt(px(controls::SM)).text_size(px(11.5)).text_color(theme.text_faint).child(tr!("Of the last second, by program")));
        for share in &sample.shares {
            body = body.child(line(SharedString::from(share.name.clone()), bar(share.share), percent(share.share), theme.text_dim));
        }
        body
    }

    // ---- the connections ----------------------------------------------------------

    fn live_links(&self) -> Div {
        let theme = self.theme;
        let rows = links::listed(crate::session::links_now());
        let mut body = div().w_full().flex().flex_col().pb(px(controls::SM));
        if rows.is_empty() {
            return body.child(self.live_note(tr!("No session server is open in this window")));
        }
        for row in &rows {
            let ink = if links::needs_a_look(row) { theme.warn } else { theme.ok };
            let detail = links::detail(row);
            body = body.child(
                div()
                    .w_full()
                    .flex_none()
                    .px(px(controls::MD))
                    .py(px(6.0))
                    .flex()
                    .items_start()
                    .gap(px(controls::XL))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(div().text_size(px(controls::SETTING_TITLE)).text_color(theme.text).child(SharedString::from(links::name(row))))
                            .children(detail.lines().map(|line| div().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(line.to_string())))),
                    )
                    .child(div().flex_none().text_size(px(13.0)).text_color(ink).child(SharedString::from(links::state_word(row)))),
            );
        }
        body
    }

    // ---- the console --------------------------------------------------------------

    /// The words of a refusal of the console, in the person's language.
    pub(super) fn console_refusal_words(refusal: &calls::Refusal) -> String {
        match refusal {
            calls::Refusal::Empty => tr!("Type a request first").to_string(),
            calls::Refusal::TooLong => tr_f!("A request is at most {most} letters", most = calls::MOST_REQUEST),
            calls::Refusal::NotARequest(said) => tr_f!("The server does not read that: {said}", said = said),
            calls::Refusal::NotAllowed(name) => tr_f!("{name} changes something, and the console only asks questions", name = name),
        }
    }

    /// `Send`: the text of the line is read as the server reads it and put to the session server on a thread of its own; the answer comes into the list when it is in. Only one call is out
    /// at a time. What is refused is told under the line, and nothing is sent.
    pub(super) fn console_send(&mut self, cx: &mut Context<Self>) {
        let console = &mut self.diagnostics.live.console;
        if console.book.pending() || console.sending.is_some() {
            return;
        }
        let Some(text) = console.field.as_ref().map(|field| field.read(cx).text().to_string()) else { return };
        let request = match calls::read(&text) {
            Ok(request) => request,
            Err(refusal) => {
                console.refused = Some(refusal);
                cx.notify();
                return;
            }
        };
        console.refused = None;
        console.copied = false;
        let name = calls::name_of(&request);
        let sent = serde_json::to_string(&request).unwrap_or(text);
        let id = console.book.start(events::unix_now(), name.clone(), &sent);
        console.shown = Some(id);
        events::record(events::Kind::Call, &calls::sent_line(&name));
        // A test is not given a call: it would ask the real session server, so it says what the server answered (`console_answered`).
        if cfg!(test) {
            cx.notify();
            return;
        }
        console.sending = Some(cx.spawn(async move |this, cx| {
            let started = std::time::Instant::now();
            let sent = cx.background_executor().spawn(async move { calls::send(&request) }).await;
            let took = started.elapsed();
            let _ = this.update(cx, |this, cx| {
                this.console_answered(id, &name, sent, took);
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// The server answered the call `id`, or could not be reached.
    pub(super) fn console_answered(&mut self, id: u64, name: &str, sent: Result<calls::Answer, String>, took: Duration) {
        let console = &mut self.diagnostics.live.console;
        console.sending = None;
        let (state, reply) = match sent {
            Ok(answer) if answer.ok => (calls::State::Answered { took }, answer.text),
            Ok(answer) => (calls::State::Failed { why: answer.why }, answer.text),
            Err(why) => (calls::State::Failed { why }, String::new()),
        };
        events::record(events::Kind::Call, &calls::over_line(name, &state));
        console.book.finish(id, state, reply);
    }

    /// A button of the templates: its request is put in the line.
    fn console_template(&mut self, which: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(template) = calls::TEMPLATES.get(which) else { return };
        let console = &mut self.diagnostics.live.console;
        console.refused = None;
        if let Some(field) = &console.field {
            field.update(cx, |field, cx| field.preset(&template.text(), window, cx));
        }
        cx.notify();
    }

    fn live_console(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mono = self.live_mono();
        let console = &self.diagnostics.live.console;
        let waiting = console.book.pending();
        let refused = console.refused.as_ref().map(|refusal| SharedString::from(Self::console_refusal_words(refusal)));
        let mut body = div().w_full().flex().flex_col().pb(px(controls::SM));
        // The line and what sends it.
        if let Some(field) = &console.field {
            let typed = !field.read(cx).text().trim().is_empty();
            let acts = vec![self.form_act(
                "diagnostics-console-send",
                if waiting { tr!("Sending\u{2026}") } else { tr!("Send") },
                form::Act::Use,
                typed && !waiting,
                |this, _, cx| this.console_send(cx),
                cx,
            )];
            let well = self.form_well("diagnostics-console-field", field, refused.is_some(), acts, window, cx);
            body = body.child(div().w_full().flex_none().px(px(controls::MD)).pt(px(controls::SM)).child(well));
        }
        body = body.child(
            div()
                .w_full()
                .flex_none()
                .px(px(controls::MD))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(controls::SM))
                .child(div().text_size(px(12.0)).text_color(theme.text_dim).child(tr!("Try")))
                .children(calls::TEMPLATES.iter().enumerate().map(|(which, template)| {
                    named(
                        widgets::button(template.probe, tr!(template.label), Kind::Secondary, theme)
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.console_template(which, window, cx))),
                        || template.probe.to_string(),
                    )
                })),
        );
        body = body.child(self.note_under_field(refused));
        let list = console.book.list();
        if list.is_empty() {
            return body;
        }
        let shown = console.shown.and_then(|id| console.book.get(id)).or(list.first());
        let zone = crate::zone::Zone::local();
        for record in list.iter().take(CALLS_SHOWN) {
            let (state, ink) = match &record.state {
                calls::State::Pending => (tr!("Waiting").to_string(), theme.text_dim),
                calls::State::Answered { took } => (calls::took_words(*took), theme.ok),
                calls::State::Failed { .. } => (tr!("Failed").to_string(), theme.warn),
            };
            let id = record.id;
            let current = shown.is_some_and(|shown| shown.id == record.id);
            let row = div()
                .id(SharedString::from(format!("diagnostics-console-call-{id}")))
                .w_full()
                .flex_none()
                .px(px(controls::MD))
                .py(px(4.0))
                .flex()
                .items_center()
                .gap(px(controls::MD))
                .cursor_pointer()
                .when(current, |row| row.tone(&theme, Tone::Sunken))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.diagnostics.live.console.shown = Some(id);
                    this.diagnostics.live.console.copied = false;
                    cx.notify();
                }))
                .child(div().flex_none().w(px(64.0)).font_family(mono.clone()).text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(events::clock(&zone, record.unix))))
                .child(div().flex_1().min_w_0().text_size(px(12.0)).text_color(theme.text).truncate().child(SharedString::from(record.name.clone())))
                .child(div().flex_none().font_family(mono.clone()).text_size(px(11.5)).text_color(ink).child(SharedString::from(state)));
            body = body.child(named(row, move || format!("diagnostics-console-call-{id}")));
        }
        if let Some(record) = shown {
            let reply = match &record.state {
                calls::State::Pending => tr!("Waiting for the server\u{2026}").to_string(),
                calls::State::Failed { why } if record.reply.is_empty() => why.clone(),
                _ => record.reply.clone(),
            };
            let (lines, left) = reply_lines(&reply);
            body = body.child(
                div()
                    .w_full()
                    .flex_none()
                    .px(px(controls::MD))
                    .pt(px(controls::SM))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(div().w_full().truncate().font_family(mono.clone()).text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(record.sent.clone())))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .children(lines.into_iter().map(|line| div().font_family(mono.clone()).text_size(px(11.5)).text_color(theme.text).child(SharedString::from(line))))
                            .when(left > 0, |lines| {
                                let said = tr_n!(left, "\u{2026} {n} more line", "\u{2026} {n} more lines");
                                lines.child(div().font_family(mono.clone()).text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(said)))
                            }),
                    ),
            );
            let id = record.id;
            let copied = console.copied;
            let ready = !matches!(record.state, calls::State::Pending);
            body = body.child(
                div()
                    .w_full()
                    .flex_none()
                    .px(px(controls::MD))
                    .pt(px(controls::SM))
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(controls::SM))
                    .when(ready, |row| {
                        row.child(named(
                            widgets::button_of("diagnostics-console-copy", &[tr!("Copy reply"), tr!("Copied")], usize::from(copied), Kind::Secondary, theme)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.console_copy(id, cx))),
                            || "diagnostics-console-copy".to_string(),
                        ))
                    })
                    .child(named(
                        widgets::button("diagnostics-console-clear", tr!("Clear"), Kind::Secondary, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.console_clear(cx))),
                        || "diagnostics-console-clear".to_string(),
                    )),
            );
        }
        body
    }

    /// `Copy reply`: what the server answered, as the console shows it (a key or a token is already taken out), on the clipboard.
    pub(super) fn console_copy(&mut self, id: u64, cx: &mut Context<Self>) {
        let console = &mut self.diagnostics.live.console;
        let Some(record) = console.book.get(id) else { return };
        let home = crate::os_paths::home_dir().to_string_lossy().into_owned();
        let text = crate::report::hide_home(&format!("{}\n{}\n", record.sent, record.reply), &home);
        console.copied = true;
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        cx.notify();
    }

    /// The line of the console is made when its card is first opened and kept, so the window tells it of a new scheme as it tells the fields of the other pages.
    pub(super) fn console_field(&self) -> Option<&Entity<Field>> {
        self.diagnostics.live.console.field.as_ref()
    }

    /// What the line of the console holds, for tests.
    #[cfg(test)]
    pub(super) fn console_text(&self, cx: &gpui_kit::App) -> Option<String> {
        self.diagnostics.live.console.field.as_ref().map(|field| field.read(cx).text().to_string())
    }

    /// What a person types into the line of the console, for tests and for the step `diagconsole` of a script: it is put in place of what was there.
    #[cfg(any(test, feature = "offscreen"))]
    pub fn console_put(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(field) = &self.diagnostics.live.console.field {
            field.update(cx, |field, cx| field.preset(text, window, cx));
        }
    }

    /// The number of the newest call, for tests.
    #[cfg(test)]
    pub(super) fn console_newest(&self, _cx: &gpui_kit::App) -> Option<u64> {
        self.diagnostics.live.console.book.list().first().map(|record| record.id)
    }

    /// Whether a timer or a reading is out, for tests.
    #[cfg(test)]
    pub(super) fn live_is_running(&self) -> bool {
        self.diagnostics.live.ticker.is_some() || self.diagnostics.live.reading.is_some()
    }

    /// `Clear` on the calls: the ones that are over go from the list; one that waits stays.
    pub(super) fn console_clear(&mut self, cx: &mut Context<Self>) {
        let console = &mut self.diagnostics.live.console;
        console.book.clear();
        console.shown = None;
        console.copied = false;
        cx.notify();
    }

    // ---- what the dump says ---------------------------------------------------------

    /// What the cards say, for tests and scripts: which are open, and what an open one shows.
    pub(super) fn live_describe(&self) -> String {
        let live = &self.diagnostics.live;
        let state = |view: LiveView| format!("{} {}", view.key(), if live.is_open(view) { "open" } else { "closed" });
        let mut out = format!("  diagnostics live: {}\n", LiveView::ALL.map(state).join(", "));
        let all = events::recent();
        out.push_str(&format!("  diagnostics events kept: {}\n", all.len()));
        if live.is_open(LiveView::Events) {
            for event in all.iter().rev().take(EVENTS_SHOWN) {
                out.push_str(&format!("  diagnostics event: {} {}\n", event.kind.key(), event.words));
            }
        }
        if live.is_open(LiveView::Gpu) {
            match live.gpu.latest() {
                _ if live.gpu.silent() => out.push_str("  diagnostics gpu: silent\n"),
                None => out.push_str("  diagnostics gpu: reading\n"),
                Some(sample) => {
                    out.push_str(&format!("  diagnostics gpu: busy {}\n", sample.busy.map_or("unknown".to_string(), |busy| format!("{busy}%"))));
                    for share in &sample.shares {
                        out.push_str(&format!("  diagnostics gpu program: {} {}%\n", share.name, crate::figures::percent_shown(f64::from(share.share) * 100.0)));
                    }
                }
            }
        }
        if live.is_open(LiveView::Links) {
            for row in links::listed(crate::session::links_now()) {
                out.push_str(&format!("  diagnostics connection: {}; {}; {} panes\n", links::name(&row), links::key(&row), row.panes));
            }
        }
        if live.is_open(LiveView::Console) {
            let kept = live.console.book.list();
            out.push_str(&format!("  diagnostics console: {} calls\n", kept.len()));
            match &live.console.refused {
                None => {}
                Some(calls::Refusal::Empty) => out.push_str("  diagnostics console refused: empty\n"),
                Some(calls::Refusal::TooLong) => out.push_str("  diagnostics console refused: too long\n"),
                Some(calls::Refusal::NotARequest(said)) => out.push_str(&format!("  diagnostics console refused: not a request: {said}\n")),
                Some(calls::Refusal::NotAllowed(name)) => out.push_str(&format!("  diagnostics console refused: not allowed: {name}\n")),
            }
            for record in kept {
                out.push_str(&match &record.state {
                    calls::State::Pending => format!("  diagnostics console call: {} waiting\n", record.name),
                    calls::State::Answered { .. } => format!("  diagnostics console call: {} answered\n", record.name),
                    calls::State::Failed { why } => format!("  diagnostics console call: {} failed: {why}\n", record.name),
                });
            }
        }
        out
    }

    /// The plan's part for the live cards: a heading, a line about it, and the four cards.
    pub(super) fn live_heading() -> (&'static str, &'static str) {
        (tr!(LIVE_HEADING), tr!(LIVE_ABOUT))
    }
}

#[cfg(test)]
mod links_said_tests {
    use super::*;

    #[test]
    fn the_card_of_the_connections_counts_them_in_the_form_of_their_number() {
        // One connection that needs a look is "1 of 1 connection", and the words for more are as they were.
        let _english = crate::testkit::i18n::forced::speak(crate::i18n::Lang::En);
        let one = links_said(1, 1).0;
        assert!(one.contains("1 connection ") && !one.contains("1 connections"), "{one}");
        assert!(links_said(1, 3).0.contains("3 connections"), "{}", links_said(1, 3).0);
        assert!(links_said(0, 3).0.contains("3 connections"), "{}", links_said(0, 3).0);
        // In Russian the noun after «из» has the form of the number: 1 соединения, 2 соединений, 5 соединений, 21 соединения.
        let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        for (total, noun) in [(1, "соединения"), (2, "соединений"), (5, "соединений"), (11, "соединений"), (21, "соединения"), (22, "соединений")] {
            let said = links_said(1, total).0;
            assert!(said.contains(&format!("{total} {noun}")), "{said}");
        }
    }
}
