//! The record of failed requests, as the window holds it (`crate::browser::native::capture` says what is kept and what never is). The person asks for it from the `...` menu, for the tab in front; the page's
//! script (put in by the host, `Host::record`) tells the window of each request as it begins and ends, and the record ends by itself when the attempt is over, or when the person stops it, the page is
//! left, another tab or the agent's browser comes to the front, or the tab is closed. What it found is a sheet in the page's place, with a row for each failed request and nothing ticked: the person
//! chooses the rows that go to the prompt of this tab's Thread (`native_record_add`), and nothing else goes there, nowhere else, and nothing is sent.
//!
//! ONE RECORD, ONE TAB. The window holds one record at most (`Native::recording`): asking for another, in this tab or another, ends the first and lets go of it. A record of a tab that is closed is
//! let go of with it. Where the host cannot see requests (`Host::sees`) the menu line is grey and says why, and nothing is asked of the host.

use super::*;
use crate::browser::native::capture::{self, Capture, Outcome, Sees, State, Stop, Summary, Why};
use gpui_kit::component::Disableable as _;

/// What the window keeps of a record that was asked for.
pub(super) struct Recording {
    pub(super) tab: TabId,
    /// The window keeps one Browser across workspace tabs. A late press must not use the Thread of the tab that replaced the one that asked.
    workspace_tab: u64,
    pub(super) capture: Capture,
    /// The page the record was asked on, as an address made small (`capture::minimize`), for the message that the rows go in.
    page: String,
    /// The page's own address without its query and fragment, as it stood when the record was asked: the page is left when the tab's is not this any more.
    armed_at: String,
    started: Instant,
    /// The rows that the person ticked, in the order of `Capture::rows`. None is ticked until they do it.
    pub(super) chosen: Vec<bool>,
    /// The clock that ends the record where the requests have gone quiet. Let go of when the record ends.
    clock: Option<Task<()>>,
}

/// An address without what comes after `?` and `#`, which is what tells a page from another.
fn without_tail(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or(url)
}

impl Recording {
    /// Whether `url`, which is where the tab's page is now, is still the page that the record was asked on.
    fn is_on(&self, url: &str) -> bool {
        same_address(without_tail(url), &self.armed_at)
    }
}

/// How a row ended, for the sheet: the status of the answer, or the few words of a request that had none.
fn outcome_shown(outcome: Outcome) -> String {
    match outcome {
        Outcome::Status(status) => status.to_string(),
        Outcome::Failed(Why::Network) => tr!("no answer").to_string(),
        Outcome::Failed(Why::Timeout) => tr!("timed out").to_string(),
    }
}

/// What the sheet says first: what the record found, or that it could not say.
fn summary_words(summary: Option<Summary>) -> String {
    match summary {
        None => tr!("Recording…").to_string(),
        Some(Summary::Failed { failed, seen }) => tr_n!(seen, "Failed: {failed} of {n} request", "Failed: {failed} of {n} requests", failed = failed),
        Some(Summary::NoFailures { seen }) => tr_n!(seen, "{n} request seen, none failed", "{n} requests seen, none failed"),
        Some(Summary::NothingSeen) => tr!("The page made no requests while recording").to_string(),
        Some(Summary::CouldNotBegin) => tr!("The record could not get into this page, so nothing can be said of its requests").to_string(),
    }
}

/// Why the record ended, where it was not just the attempt being over.
fn stop_words(stop: Stop) -> Option<&'static str> {
    match stop {
        Stop::Done | Stop::Unhooked => None,
        Stop::Stopped => Some(tr!("You stopped the record")),
        Stop::Expired => Some(tr!("The record ended: it ran out of time")),
        Stop::Full => Some(tr!("The record ended: the page made more requests than it keeps")),
        Stop::Left => Some(tr!("The record ended when the page was left")),
    }
}

impl Workspace {
    /// What the person's pages can see of the requests of a page: nothing where the host has no way to look, and nothing of the agent's browser, which is pictures.
    pub(super) fn native_sees(&self) -> Sees {
        self.browser.native.as_ref().filter(|native| native.source == Source::Person).map_or(Sees::Nothing, |native| native.host.sees())
    }

    /// The record that is for the tab in front, if there is one: the lines of the menu and the sheet are of it, and of no other tab's.
    fn native_recording_here(&self) -> Option<&Recording> {
        let native = self.browser.native.as_ref()?;
        let owner = self.tabs.get(self.active)?.id;
        native.recording.as_ref().filter(|recording| {
            recording.tab == native.current && recording.workspace_tab == owner && native.source == Source::Person
        })
    }

    /// The same record, to be changed: what the person does with the rows (ticking them, adding them to the prompt) is done to the record of the page in front and to no other page's, so that a press
    /// that reaches the model while another page is in front cannot tick, or send to a Thread, the rows of a page that is not the one being looked at.
    fn native_recording_here_mut(&mut self) -> Option<&mut Recording> {
        self.native_recording_here()?;
        self.browser.native.as_mut()?.recording.as_mut()
    }

    /// The Browser is shared by several tabs of the window, each with its own Threads. Neither a late press nor
    /// a second menu on another tab can replace a record while the first tab still has its Browser.
    fn native_record_elsewhere(&self) -> bool {
        let Some(recording) = self.browser.native.as_ref().and_then(|native| native.recording.as_ref()) else { return false };
        self.tabs.get(self.active).is_none_or(|tab| tab.id != recording.workspace_tab)
    }

    /// The lines of the head's `...` for the record, of the person's own pages (the agent's pictures have none): ask for one, stop the one that goes on, or look at what it found and ask again.
    /// Where the host cannot see requests the line is there and grey with its reason, so that "cannot" is told and is never mistaken for "nothing failed".
    pub(in crate::workspace) fn record_lines(&self) -> Vec<MenuLine> {
        if self.native_record_elsewhere() { return Vec::new() }
        let line = |what: PageDo, key: &str, label: &str, enabled: bool, why: Option<&'static str>| MenuLine {
            enabled,
            why_not: why.filter(|_| !enabled),
            ..MenuLine::new(label, key, "", LineDo::Page(what))
        };
        let sees = self.native_sees();
        let may = sees != Sees::Nothing && self.native_page_ready();
        let why = Some(if sees == Sees::Nothing { tr!("This page view cannot record requests") } else { tr!("Open a page first") });
        match self.native_recording_here().map(|recording| (recording.capture.state(), recording.capture.rows().len())) {
            Some((State::Armed, _)) => vec![line(PageDo::RecordStop, "page-record-stop", tr!("Stop recording requests"), true, None)],
            Some((State::Ended(_), failed)) => vec![
                line(PageDo::RecordShow, "page-record-show", &tr_f!("Failed requests ({n})", n = failed), true, None),
                line(PageDo::Record, "page-record", tr!("Record failed requests again"), may, why),
            ],
            None => vec![line(PageDo::Record, "page-record", tr!("Record failed requests"), may, why)],
        }
    }

    // ---- asking for it and ending it ---------------------------------------------------------------------------------------------

    /// The person asked for a record of the page in front. One that was held is let go of; the host puts the script in; the clock that ends it by itself starts. A page that is not a page of the web,
    /// a host that cannot see, and a host that could not put the script in are each said, and no record is made.
    pub(super) fn native_record_arm(&mut self, cx: &mut Context<Self>) {
        if self.native_record_elsewhere() { return }
        let Some(workspace_tab) = self.tabs.get(self.active).map(|tab| tab.id) else { return };
        if self.native_sees() == Sees::Nothing {
            self.browser_say(tr!("This page view cannot record requests").to_string(), Notice::Info, cx);
            return;
        }
        let Some((tab, url)) = self.native_tab().filter(|_| self.native_page_ready()).map(|tab| (tab.id, tab.page.url.clone())) else {
            self.browser_say(tr!("Open a page first").to_string(), Notice::Info, cx);
            return;
        };
        self.native_record_drop();
        let nonce = fresh_nonce();
        let script = capture::shim(&nonce);
        let Some(native) = self.browser.native.as_mut() else { return };
        if script.is_empty() || !native.host.record(tab, Some(&script)) {
            self.browser_say(tr!("The record could not begin on this page").to_string(), Notice::Trouble, cx);
            return;
        }
        let clock = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(500)).await;
                if this.update(cx, |ws, cx| ws.native_record_tick(cx)).is_err() {
                    break;
                }
            }
        });
        native.recording = Some(Recording {
            tab,
            workspace_tab,
            capture: Capture::new(nonce),
            page: capture::minimize(&url),
            armed_at: without_tail(&url).to_string(),
            started: Instant::now(),
            chosen: Vec::new(),
            clock: Some(clock),
        });
        // What the sheet of an earlier record showed is not what this one will.
        if native.sheet == Some(Sheet::Requests) {
            native.sheet = None;
        }
        self.browser_say(tr!("Recording failed requests on this tab. Reproduce the problem: it stops by itself.").to_string(), Notice::Info, cx);
    }

    /// The record is let go of with what it found, and the page is told to stop reporting if it still was.
    fn native_record_drop(&mut self) {
        let Some(native) = self.browser.native.as_mut() else { return };
        if let Some(recording) = native.recording.take()
            && recording.capture.state() == State::Armed
        {
            native.host.record(recording.tab, None);
        }
    }

    /// The clock went on: the record ends where its attempt is over (`Capture::tick`).
    fn native_record_tick(&mut self, cx: &mut Context<Self>) {
        let now = self.browser.native.as_ref().and_then(|native| native.recording.as_ref()).map(|recording| recording.started.elapsed().as_millis() as u64);
        if let Some(now) = now {
            self.native_record_tick_at(now, cx);
        }
    }

    /// The same at a time that is told (a window test's way in).
    pub(super) fn native_record_tick_at(&mut self, now: u64, cx: &mut Context<Self>) {
        let Some(recording) = self.browser.native.as_mut().and_then(|native| native.recording.as_mut()) else { return };
        if let Some(stop) = recording.capture.tick(now) {
            self.native_record_ended(stop, cx);
        }
    }

    /// Something other than the clock ends the record: the person, or the page that was left.
    pub(super) fn native_record_stop(&mut self, why: Stop, cx: &mut Context<Self>) {
        let Some(recording) = self.browser.native.as_mut().and_then(|native| native.recording.as_mut()) else { return };
        if let Some(stop) = recording.capture.stop(why) {
            self.native_record_ended(stop, cx);
        }
    }

    /// The record ended, for the reason `stop`: the page stops reporting, the clock is let go of, and what it found is shown where the person is looking, but not where they have left (a page
    /// that was left only says so in the foot, and its rows stay for the menu to show).
    fn native_record_ended(&mut self, stop: Stop, cx: &mut Context<Self>) {
        let Some(native) = self.browser.native.as_mut() else { return };
        let Some(recording) = native.recording.as_mut() else { return };
        recording.clock = None;
        recording.chosen = vec![false; recording.capture.rows().len()];
        let tab = recording.tab;
        native.host.record(tab, None);
        if stop == Stop::Left {
            self.browser_say(tr!("Stopped recording requests: the page was left").to_string(), Notice::Info, cx);
        } else if native.current == tab && native.source == Source::Person {
            native.sheet = Some(Sheet::Requests);
            native.clear_asked = false;
        }
        cx.notify();
    }

    /// Asked with every frame: a record that is on ends where the person has left what it was asked for (another page in the tab, another tab, the agent's browser), and a record whose tab is
    /// gone is let go of. A frame that changes nothing costs one look.
    pub(super) fn native_record_follow(&mut self, cx: &mut Context<Self>) {
        let Some(native) = self.browser.native.as_ref() else { return };
        let Some(recording) = native.recording.as_ref() else { return };
        let owner = self.tabs.iter().find(|tab| tab.id == recording.workspace_tab);
        if owner.is_none_or(|tab| !self.float.panes(tab).into_iter().any(|id| self.is_browser_pane(id))) {
            self.native_record_drop();
            cx.notify();
            return;
        }
        let Some(tab) = native.tabs.iter().find(|tab| tab.id == recording.tab) else {
            self.native_record_drop();
            cx.notify();
            return;
        };
        if recording.capture.state() != State::Armed {
            return;
        }
        let away = self.native_record_elsewhere() || native.current != recording.tab || native.source != Source::Person || !recording.is_on(&tab.page.url);
        if away {
            self.native_record_stop(Stop::Left, cx);
        }
    }

    /// The host says that the record that it put in a tab's page went with the page (`Event::RecordLost`: the page was made again after the browser process of the web view ended, or the web view would not keep the script for
    /// the documents to come). The record ends as it does for a page that was left, and what it had seen stays for the menu to show: the new page was not asked about, and says nothing, so a record that went on would say
    /// that the page made no requests. The record of another tab, and none at all, are not this page's business.
    #[cfg(any(all(windows, feature = "native-browser"), all(test, feature = "offscreen")))]
    pub(super) fn native_record_lost(&mut self, tab: TabId, cx: &mut Context<Self>) {
        if self.browser.native.as_ref().and_then(|native| native.recording.as_ref()).is_some_and(|recording| recording.tab == tab) {
            self.native_record_stop(Stop::Left, cx);
        }
    }

    /// The page's script said something. True when it was for the record (and so is not the pick's): it carries the record's own word, from the tab that the record is for. The system hands
    /// over the move of a page and the words of the page it moved to together, before a frame has seen the page go (`native_record_follow`): a record that is on does not take a word once the tab's
    /// page is not the one that it was asked on, and ends as it does for a page that was left, so that nothing another page did is in the attempt.
    #[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), test))]
    pub(super) fn native_record_hears(&mut self, tab: TabId, json: &str, cx: &mut Context<Self>) -> bool {
        let away = self.native_recording_here().is_none();
        let Some(native) = self.browser.native.as_mut() else { return false };
        let Some(recording) = native.recording.as_mut().filter(|recording| recording.tab == tab) else { return false };
        let Some(seen) = capture::decode(json, recording.capture.nonce()) else { return false };
        let moved = recording.capture.state() == State::Armed && (away || native.tabs.iter().any(|entry| entry.id == tab && !recording.is_on(&entry.page.url)));
        if moved {
            self.native_record_stop(Stop::Left, cx);
            return true;
        }
        let now = recording.started.elapsed().as_millis() as u64;
        if let Some(stop) = recording.capture.observe(now, seen) {
            self.native_record_ended(stop, cx);
        }
        cx.notify();
        true
    }

    // ---- what the person does with what it found -----------------------------------------------------------------------------------

    /// A row is ticked, or not.
    pub(super) fn native_record_toggle(&mut self, row: usize, cx: &mut Context<Self>) {
        if let Some(on) = self.native_recording_here_mut().and_then(|recording| recording.chosen.get_mut(row)) {
            *on = !*on;
        }
        cx.notify();
    }

    /// Every row is ticked, or none.
    pub(super) fn native_record_choose_all(&mut self, on: bool, cx: &mut Context<Self>) {
        if let Some(recording) = self.native_recording_here_mut() {
            recording.chosen.iter_mut().for_each(|chosen| *chosen = on);
        }
        cx.notify();
    }

    /// The rows that were ticked go to the prompt of this tab's Thread, as words, and nothing is sent: where the tab has no Thread nothing goes anywhere (nothing is put on the clipboard either) and
    /// the foot says so. Another tab's Thread is never the place for them.
    pub(super) fn native_record_add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A queued press can outlive the page. Only a live selection can need a destination.
        let Some(native) = self.browser.native.as_ref() else { return };
        if native.source != Source::Person || !native.recording.as_ref().is_some_and(|r| r.tab == native.current && r.chosen.contains(&true)) {
            return;
        }
        let Some((pane, chat)) = self.annotate_thread() else {
            self.browser_say(tr!("There is no Thread in this tab to add them to").to_string(), Notice::Trouble, cx);
            return;
        };
        let Some(recording) = self.native_recording_here() else { return };
        let rows: Vec<&capture::Row> = recording.capture.rows().iter().zip(&recording.chosen).filter(|(_, on)| **on).map(|(row, _)| row).collect();
        if rows.is_empty() {
            return;
        }
        let (added, text) = (rows.len(), capture::report(&rows, &recording.page, recording.capture.seen()));
        self.reveal(pane, window, cx);
        chat.update(cx, |chat, cx| chat.add_text(&text, window, cx));
        self.browser_say(tr_n!(added, "Added {n} failed request to the prompt", "Added {n} failed requests to the prompt"), Notice::Info, cx);
    }

    /// The record and what it found are let go of, and the sheet closes.
    pub(super) fn native_record_discard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.native_recording_here().is_none() { return }
        self.native_record_drop();
        self.native_close_sheet(window, cx);
    }

    // ---- the sheet -------------------------------------------------------------------------------------------------------------------

    /// What a scripted run is told of the record.
    pub(super) fn record_describe(&self, out: &mut String) {
        let Some(recording) = self.browser.native.as_ref().and_then(|native| native.recording.as_ref()) else { return };
        out.push_str(&format!(
            "  native record: tab {}, {:?}, rows {}, chosen {}, seen {}\n",
            recording.tab,
            recording.capture.state(),
            recording.capture.rows().len(),
            recording.chosen.iter().filter(|on| **on).count(),
            recording.capture.seen(),
        ));
    }

    /// The body of the sheet of failed requests: what the record found (or that it could not say), a row for each failed request that is ticked by pressing it, and the three things that can be done:
    /// add the ticked rows to the prompt, tick all or none, and discard the record.
    pub(super) fn record_body(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(recording) = self.native_recording_here() else {
            return div().id("native-requests").flex_1().px(px(design::MD)).text_size(px(12.5)).text_color(theme.text_faint).child(SharedString::from(tr!("Nothing recorded"))).into_any_element();
        };
        let capture = &recording.capture;
        let note = |words: String| div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(words));
        let summary = div().flex_none().text_size(px(13.0)).text_color(theme.text).child(SharedString::from(summary_words(capture.summary())));
        let mut notes = Vec::new();
        if let State::Ended(stop) = capture.state() {
            notes.extend(stop_words(stop).map(|words| note(words.to_string())));
        }
        if capture.unfinished() > 0 {
            notes.push(note(tr_n!(capture.unfinished(), "{n} request had not ended", "{n} requests had not ended")));
        }
        if capture.left_out() > 0 {
            notes.push(note(tr_n!(capture.left_out(), "{n} more failed request is not listed", "{n} more failed requests are not listed")));
        }
        notes.push(note(tr!("Only requests made by the page’s own scripts are recorded (fetch and XMLHttpRequest): images, styles, scripts and frames are not.").to_string()));
        let page = note(recording.page.clone());
        let chosen = recording.chosen.iter().filter(|on| **on).count();
        let all = !recording.chosen.is_empty() && chosen == recording.chosen.len();
        let rows = capture.rows().iter().enumerate().map(|(n, row)| {
            let on = recording.chosen.get(n).copied().unwrap_or(false);
            let address = match &row.to {
                Some(to) => format!("{} \u{2192} {to}", row.address),
                None => row.address.clone(),
            };
            probe::named(
                div()
                    .id(("native-request", n))
                    .flex_none()
                    .h(px(28.0))
                    .px(px(design::SM))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .lit(&theme, Lit::Menu)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.native_record_toggle(n, cx)))
                    .child(div().flex_none().w(px(44.0)).text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(row.method.clone())))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(address)))
                    .child(div().flex_none().text_size(px(12.0)).text_color(theme.warn).child(SharedString::from(outcome_shown(row.outcome))))
                    .child(div().flex_none().w(px(56.0)).flex().justify_end().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(crate::elapsed::millis(row.took_ms))))
                    .child(div().flex_none().w(px(controls::ICON)).children(on.then(|| svg().path(assets::CHECK).size(px(controls::ICON)).text_color(theme.text)))),
                move || format!("native-request-{n}"),
            )
        });
        let button = |id: &'static str, label: &'static str, kind: widgets::Kind| widgets::button(id, label, kind, theme);
        let actions = div()
            .flex_none()
            .h(px(44.0))
            .px(px(design::MD))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .child(probe::named(
                div().flex_none().child(
                    button("native-requests-add", tr!("Add selected to the prompt"), widgets::Kind::Primary)
                        .disabled(chosen == 0)
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.native_record_add(window, cx))),
                ),
                || "native-requests-add".to_string(),
            ))
            .children((!recording.chosen.is_empty()).then(|| {
                probe::named(
                    div().flex_none().child(
                        button("native-requests-all", if all { tr!("Select none") } else { tr!("Select all") }, widgets::Kind::Quiet)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.native_record_choose_all(!all, cx))),
                    ),
                    || "native-requests-all".to_string(),
                )
            }))
            .child(div().flex_1())
            .child(probe::named(
                div().flex_none().child(
                    button("native-requests-discard", tr!("Discard"), widgets::Kind::Quiet).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.native_record_discard(window, cx))),
                ),
                || "native-requests-discard".to_string(),
            ));
        div()
            .id("native-requests")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(div().flex_none().px(px(design::MD)).pb(px(design::SM)).flex().flex_col().gap(px(2.0)).child(summary).child(page).children(notes))
            .child(div().id("native-requests-rows").flex_1().min_h_0().overflow_y_scroll().px(px(design::SM)).flex().flex_col().children(rows))
            .child(actions)
            .into_any_element()
    }
}
