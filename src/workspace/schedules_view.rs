//! The schedules at a glance, in a popover that hangs from the bar: what comes next, how the last runs went, a button to run one now,
//! and the way to the page of the settings where they are changed. When there are none it says so and has one button, "New automation",
//! which opens the page with the empty form (the templates are behind the form).
//!
//! What a schedule says in words is `schedule_words` and what a run is, is `runs`; this only lays them out. The session server is
//! asked through `Asks`, so that a test never starts anything: "Run now" is a request to the real server in the window.

use super::*;
use crate::config::ScheduleConfig;
use crate::runs::{self, Run, Status};
use crate::schedule_cmd::next_due;
use crate::schedule_words::{history_words, next_words, unix_now, what_words};
use gpui_kit::AnyElement;

/// How wide the popover is.
const WIDTH: f32 = 440.0;
/// How many runs the popover lists, whichever schedule they were of.
const MOST_RECENT: usize = 6;
/// How often the history is read again while the popover is open.
const LOOK_EVERY: Duration = Duration::from_secs(2);

/// What the popover asks of the computer. Plain functions, so that a test gives it others that start nothing.
#[derive(Clone, Copy)]
struct Asks {
    /// The history of the runs, as the file has it.
    load: fn() -> Vec<Run>,
    /// A run of a schedule is to be started now: what the session server says of it, or why it did not.
    run: fn(&str) -> Result<String, String>,
}

impl Asks {
    const REAL: Asks = Asks { load: load_runs, run: crate::schedule_cmd::ask_to_run };
}

fn load_runs() -> Vec<Run> {
    runs::load(&runs::path())
}

/// How the dot of a schedule looks: its last run says how it stands, and one that is off is a ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stand {
    Off,
    Fine,
    Asks,
    Failed,
    Going,
}

fn stand_of(enabled: bool, history: &[Run], name: &str) -> Stand {
    if !enabled {
        return Stand::Off;
    }
    match runs::last_run(history, name).map(|run| run.status) {
        Some(Status::Failed | Status::TimedOut) => Stand::Failed,
        Some(Status::NeedsYou) => Stand::Asks,
        Some(Status::Running) => Stand::Going,
        Some(Status::Done | Status::Skipped | Status::Quiet) | None => Stand::Fine,
    }
}

/// A schedule in the list of what is coming.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Coming {
    name: String,
    /// When it comes next, in words: "today 14:30 (in 25m)", "Due now", "When it happens", "Off".
    when: String,
    /// What it starts, in words.
    what: String,
    stand: Stand,
}

/// The schedules by what comes first: the ones that are due, soonest first; then the ones that start on an event, which have no time;
/// the ones that are off last. Those of the same kind stay in the order of the config.
fn coming(schedules: &[ScheduleConfig], history: &[Run], now: i64) -> Vec<Coming> {
    let rank = |schedule: &ScheduleConfig| -> (u8, i64) {
        if !schedule.enabled {
            return (2, 0);
        }
        if schedule.spec().is_ok_and(|spec| spec.is_event()) {
            return (1, 0);
        }
        match next_due(schedule, history, now) {
            Some(at) => (0, at),
            None => (1, 1),
        }
    };
    let mut found: Vec<((u8, i64), Coming)> = schedules
        .iter()
        .map(|schedule| {
            let one = Coming {
                name: schedule.name.clone(),
                when: next_words(schedule, history, now),
                what: what_words(schedule),
                stand: stand_of(schedule.enabled, history, &schedule.name),
            };
            (rank(schedule), one)
        })
        .collect();
    found.sort_by_key(|(rank, _)| *rank);
    found.into_iter().map(|(_, one)| one).collect()
}

/// How a run went, as far as the colour of its line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Went {
    Well,
    Badly,
    Asks,
    Going,
    Quiet,
}

fn went_of(status: Status) -> Went {
    match status {
        Status::Done => Went::Well,
        Status::Failed | Status::TimedOut => Went::Badly,
        Status::NeedsYou => Went::Asks,
        Status::Running => Went::Going,
        Status::Skipped | Status::Quiet => Went::Quiet,
    }
}

/// A run in the list of what happened.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Recent {
    id: u64,
    name: String,
    /// How it ended, then when, how long it took, what started it and what it said: `schedule_words::history_words`.
    words: String,
    went: Went,
}

/// The newest runs, whichever schedule they were of, newest first.
fn recent(history: &[Run], now: i64, most: usize) -> Vec<Recent> {
    let mut all: Vec<&Run> = history.iter().collect();
    all.sort_by_key(|run| std::cmp::Reverse(run.id));
    // A run whose check said nothing is listed once for its Automation, while it is the newest of its runs: a dozen of them in an hour would push out of a list of a few
    // everything that happened. The page of the Automation in the settings keeps every one of them.
    let mut had_one: HashSet<String> = HashSet::new();
    all.retain(|run| run.is_guard() || had_one.insert(run.schedule.clone()) || run.status != Status::Quiet);
    all.into_iter()
        .take(most)
        .map(|run| Recent { id: run.id, name: run.schedule.clone(), words: history_words(run, now), went: went_of(run.status) })
        .collect()
}

/// A line for the tooltip of the bar's button: how many schedules there are, and what the person has not seen of their runs.
pub(super) fn bar_words(schedules: usize, news: &[Run]) -> String {
    let count = match schedules {
        0 => tr!(crate::settings_ui::NOTHING_RUNS).to_string(),
        count => tr_n!(count, "{n} automation", "{n} automations"),
    };
    let failed = news.iter().filter(|run| went_of(run.status) == Went::Badly).count();
    let asking = news.iter().filter(|run| run.status == Status::NeedsYou).count();
    let mut said = vec![count];
    if failed > 0 {
        said.push(tr_n!(failed, "{n} failed", "{n} failed"));
    }
    if asking > 0 {
        said.push(crate::manager::needs_you_words(asking));
    }
    if failed == 0 && asking == 0 && !news.is_empty() {
        said.push(tr_n!(news.len(), "{n} new", "{n} new"));
    }
    said.join(" \u{b7} ")
}

/// The colour of the number over the schedules' button: what asks for the person is the colour of a wait, a failure is red, and news
/// that is only good is the accent's.
pub(super) fn news_fill(theme: Theme, news: &[Run]) -> Hsla {
    if news.iter().any(|run| run.status == Status::NeedsYou) {
        theme.waiting
    } else if news.iter().any(|run| went_of(run.status) == Went::Badly) {
        theme.danger
    } else {
        // accent: press — the number badge over the schedules button when the news is good
        theme.accent
    }
}

/// What the popover tells the window.
pub(super) enum SchedulesEvent {
    /// Put it away.
    Close,
    /// Go to the page of the schedules in the settings, with the empty form open (`settings_ui::NEW_FORM`), or the form of a template
    /// (its place in the settings' list), or none.
    Settings(Option<usize>),
}

impl EventEmitter<SchedulesEvent> for SchedulesView {}

pub(super) struct SchedulesView {
    theme: Theme,
    /// Where the popover hangs: the bar's height, and a little more.
    top: f32,
    /// How far over the window's foot the card rises from, where the whole bar stands at the foot (`card_rises_from`); none where it hangs under the bar along the top.
    rise: Option<f32>,
    schedules: Vec<ScheduleConfig>,
    /// How many the config's reader left out.
    refused: usize,
    history: Vec<Run>,
    /// What was said when a schedule was asked to run now: the words, and whether it went wrong.
    said: HashMap<String, (String, bool)>,
    /// The schedules that were asked to run and have not been answered.
    asking: HashSet<String>,
    asks: Asks,
    focus: FocusHandle,
    scroll: ScrollHandle,
    /// Reads the history again now and then.
    watching: Option<Task<()>>,
}

impl SchedulesView {
    pub(super) fn new(schedules: Vec<ScheduleConfig>, refused: usize, top: f32, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut view = Self::with(schedules, refused, Vec::new(), top, theme, Asks::REAL, cx);
        view.look(cx);
        window.focus(&view.focus, cx);
        view
    }

    fn with(schedules: Vec<ScheduleConfig>, refused: usize, history: Vec<Run>, top: f32, theme: Theme, asks: Asks, cx: &mut Context<Self>) -> Self {
        SchedulesView {
            theme,
            top,
            rise: None,
            schedules,
            refused,
            history,
            said: HashMap::new(),
            asking: HashSet::new(),
            asks,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            watching: None,
        }
    }

    /// Reads the history away from the window, now and every few seconds for as long as the popover is open.
    fn look(&mut self, cx: &mut Context<Self>) {
        let load = self.asks.load;
        self.watching = Some(cx.spawn(async move |this, cx| {
            loop {
                let history = cx.background_executor().spawn(async move { load() }).await;
                let open = this.update(cx, |this, cx| {
                    if this.history != history {
                        this.history = history;
                        cx.notify();
                    }
                });
                if open.is_err() {
                    break;
                }
                cx.background_executor().timer(LOOK_EVERY).await;
            }
        }));
    }

    /// The list under the popover changed (an Automation was made, changed or taken out, by a yes on a card or by a hand on the file): the popover shows the list as it is now, and not as it was when it
    /// was opened, so that a person who looks here after a yes sees what the yes made.
    pub(super) fn set_schedules(&mut self, schedules: Vec<ScheduleConfig>, refused: usize, cx: &mut Context<Self>) {
        if self.schedules == schedules && self.refused == refused {
            return;
        }
        self.schedules = schedules;
        self.refused = refused;
        cx.notify();
    }

    /// "Run now": the session server is asked to start a run of the schedule, and what it says is shown under the row.
    fn run_now(&mut self, name: String, cx: &mut Context<Self>) {
        if !self.asking.insert(name.clone()) {
            return;
        }
        self.said.insert(name.clone(), ("Asking Cursio's background server".to_string(), false));
        cx.notify();
        let (run, load) = (self.asks.run, self.asks.load);
        cx.spawn(async move |this, cx| {
            let asked = name.clone();
            let answer = cx.background_executor().spawn(async move { run(&asked) }).await;
            let history = cx.background_executor().spawn(async move { load() }).await;
            let _ = this.update(cx, |this, cx| {
                this.asking.remove(&name);
                let said = match answer {
                    Ok(text) => (text, false),
                    Err(why) => (why, true),
                };
                this.said.insert(name, said);
                this.history = history;
                cx.notify();
            });
        })
        .detach();
    }

    /// What the popover shows, in words, for a test and for a script (`Workspace::describe` has it while the popover is open).
    pub(super) fn describe(&self, now: i64) -> String {
        let mut said = String::new();
        for one in coming(&self.schedules, &self.history, now) {
            said.push_str(&format!("coming: {} | {} | {:?}\n", one.name, one.when, one.stand));
        }
        for one in recent(&self.history, now, MOST_RECENT) {
            said.push_str(&format!("recent: #{} {} | {} | {:?}\n", one.id, one.name, one.words, one.went));
        }
        let mut told: Vec<_> = self.said.iter().collect();
        told.sort();
        for (name, (text, bad)) in told {
            said.push_str(&format!("said: {name} | {text} | {}\n", if *bad { "bad" } else { "fine" }));
        }
        said
    }
}

// ---- what is drawn ----------------------------------------------------------------------------------------------------

impl SchedulesView {
    fn color_of(&self, stand: Stand) -> Hsla {
        let theme = self.theme;
        match stand {
            Stand::Off => theme.text_faint,
            Stand::Fine => theme.ok,
            Stand::Asks => theme.waiting,
            Stand::Failed => theme.danger,
            Stand::Going => theme.working(),
        }
    }

    fn title(&self, text: &'static str) -> AnyElement {
        div().px(px(8.0)).pt(px(10.0)).pb(px(2.0)).text_size(px(11.0)).font_weight(crate::theme::medium()).text_color(self.theme.text_faint).child(text).into_any_element()
    }

    fn head(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        div()
            .h(px(36.0))
            .px(px(8.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(glyph(assets::CALENDAR_CLOCK, controls::ICON, theme.text_dim))
            .child(div().flex_1().min_w_0().text_size(px(13.0)).font_weight(crate::theme::medium()).text_color(theme.text).child(tr!("Automations")))
            .child(probe::named(
                widgets::button("schedules-pop-settings", tr!("Open in Settings"), widgets::Kind::Quiet, theme)
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SchedulesEvent::Settings(None)))),
                || "schedules-pop-settings".to_string(),
            ))
            .child(probe::named(
                widgets::round_button("schedules-pop-close", assets::CLOSE, theme, 22.0)
                    .tooltip(widgets::tip(tr!("Close"), None, Some(tr!("Esc").to_string()), theme))
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SchedulesEvent::Close))),
                || "schedules-pop-close".to_string(),
            ))
            .into_any_element()
    }

    /// What the popover has when there is no schedule: the empty state of every other list, with the one button that starts the first.
    /// The templates are behind the form that the button opens (the Settings page has them), not on this small card.
    fn starting(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let new = cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SchedulesEvent::Settings(Some(crate::settings_ui::NEW_FORM))));
        vec![
            crate::controls::state_block(crate::controls::Phase::Empty, crate::controls::Room::Panel, tr!(crate::settings_ui::NOTHING_RUNS), &self.theme)
                .icon(assets::CALENDAR_CLOCK)
                .action("schedules-pop-new", tr!("New automation"), new)
                .named("state-schedules-empty")
                .into_any_element(),
        ]
    }

    fn coming_row(&self, ix: usize, one: &Coming, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let color = self.color_of(one.stand);
        let asking = self.asking.contains(&one.name);
        let marker = if one.stand == Stand::Off {
            // A ring: it does not run.
            widgets::dot(gpui_kit::transparent_black(), 8.0).border_1().border_color(color)
        } else {
            widgets::dot(color, 8.0)
        };
        let name = one.name.clone();
        let button = widgets::chip(("schedules-pop-run", ix), if asking { tr!("Asking\u{2026}") } else { tr!("Run now") }, false, theme)
            .when(asking, |button| button.opacity(controls::DISABLED))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.run_now(name.clone(), cx)));
        let slug = probe::slug(&one.name, || ix.to_string());
        let said = self.said.get(&one.name).map(|(text, bad)| {
            div()
                .pl(px(24.0))
                .pr(px(8.0))
                .pb(px(4.0))
                .text_size(px(11.5))
                .text_color(if *bad { theme.danger } else { theme.text_dim })
                .child(SharedString::from(text.clone()))
        });
        div()
            .w_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .w_full()
                    .px(px(8.0))
                    .py(px(5.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(marker)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(div().truncate().text_size(px(12.5)).font_weight(crate::theme::medium()).text_color(theme.text).child(SharedString::from(one.name.clone())))
                            .child(div().truncate().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(one.when.clone())))
                            .child(div().truncate().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(one.what.clone()))),
                    )
                    .child(probe::named(button, move || format!("schedules-pop-run-{slug}"))),
            )
            .children(said)
            .into_any_element()
    }

    fn recent_row(&self, one: &Recent) -> AnyElement {
        let theme = self.theme;
        let (icon, color) = match one.went {
            Went::Well => (assets::CHECK, theme.ok),
            Went::Badly => (assets::ALERT, theme.danger),
            Went::Asks => (assets::ALERT, theme.waiting),
            Went::Going => (assets::PLAY, theme.working()),
            Went::Quiet => (assets::MINUS, theme.text_faint),
        };
        let id = one.id;
        probe::named(
            div()
                .id(("schedules-pop-result", one.id as usize))
                .w_full()
                .px(px(8.0))
                .py(px(5.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().w(px(14.0)).flex_none().flex().justify_center().child(glyph(icon, controls::ICON, color)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(div().truncate().text_size(px(12.5)).font_weight(crate::theme::medium()).text_color(theme.text).child(SharedString::from(one.name.clone())))
                        .child(div().truncate().text_size(px(11.5)).text_color(match one.went { Went::Badly => color, Went::Quiet => theme.text_faint, _ => theme.text_dim }).child(SharedString::from(one.words.clone()))),
                ),
            move || format!("schedules-pop-result-{id}"),
        )
        .into_any_element()
    }

    fn body(&self, now: i64, room: f32, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let mut content: Vec<AnyElement> = Vec::new();
        if self.schedules.is_empty() {
            content.extend(self.starting(cx));
        } else {
            content.push(self.title(tr!("Coming up")));
            for (ix, one) in coming(&self.schedules, &self.history, now).iter().enumerate() {
                content.push(self.coming_row(ix, one, cx));
            }
            content.push(self.title(tr!("Recent runs")));
            let runs = recent(&self.history, now, MOST_RECENT);
            if runs.is_empty() {
                content.push(div().px(px(8.0)).py(px(5.0)).text_size(px(12.0)).text_color(theme.text_faint).child(tr!("No runs yet")).into_any_element());
            }
            content.extend(runs.iter().map(|one| self.recent_row(one)));
        }
        if self.refused > 0 {
            let words = tr_n!(self.refused, "{n} automation in the settings file was refused: Open in Settings says why.", "{n} automations in the settings file were refused: Open in Settings says why.");
            content.push(div().px(px(8.0)).pt(px(8.0)).pb(px(4.0)).text_size(px(11.5)).text_color(theme.warn).child(SharedString::from(words)).into_any_element());
        }
        div()
            .id("schedules-pop-body")
            .max_h(px(room))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .flex()
            .flex_col()
            .pb(px(6.0))
            .children(content)
            .into_any_element()
    }
}

impl Render for SchedulesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let viewport = crate::scale::viewport(window);
        let size = (f32::from(viewport.width), f32::from(viewport.height));
        let room = (size.1 - self.rise.unwrap_or(self.top) - 60.0 - 24.0).clamp(120.0, 480.0);
        let rows = vec![self.head(cx), self.body(unix_now(), room, cx)];
        let this = cx.entity();
        let dismiss: widgets::MenuDismiss = Rc::new(move |_, cx| this.update(cx, |_, cx| cx.emit(SchedulesEvent::Close)));
        match self.rise {
            Some(rise) => popover_kit::overlay_at("schedules", &self.focus, (size.0 - WIDTH - 10.0).max(8.0), popover_kit::MenuPlace::Rise(rise), WIDTH, rows, None, None, dismiss, theme),
            None => popover_kit::overlay("schedules", &self.focus, (size.0 - WIDTH - 10.0, self.top), size, WIDTH, room + 60.0, rows, None, None, dismiss, theme),
        }
    }
}

// ---- the window's side -----------------------------------------------------------------------------------------------

/// The popover while it is open, and what listens to it.
pub(super) struct Open {
    view: Entity<SchedulesView>,
    _events: Subscription,
}

impl Open {
    pub(super) fn view(&self) -> &Entity<SchedulesView> {
        &self.view
    }
}

impl Workspace {
    /// The bar's button: the schedules are shown, or put away when they are shown.
    pub(super) fn toggle_schedules(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.schedules_open.is_some() {
            self.close_schedules(window, cx);
        } else {
            self.open_glance(window, cx);
        }
    }

    /// The schedules are those of this Mac's config, which every window of Cursio has, whichever computer its tabs are on.
    pub(super) fn open_glance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let theme = self.theme;
        let top = self.bar_menu_top();
        let (schedules, refused) = (self.config.schedules.list.clone(), self.config.schedules.problems.len());
        let rise = self.card_rises_from();
        let view = cx.new(|cx| {
            let mut view = SchedulesView::new(schedules, refused, top, theme, window, cx);
            view.rise = rise;
            view
        });
        let events = cx.subscribe_in(&view, window, |this, _, event: &SchedulesEvent, window, cx| match event {
            SchedulesEvent::Close => this.close_schedules(window, cx),
            SchedulesEvent::Settings(template) => {
                this.close_schedules(window, cx);
                cx.emit(WorkspaceEvent::Schedules(*template));
            }
        });
        self.schedules_open = Some(Open { view, _events: events });
        cx.notify();
    }

    pub(super) fn close_schedules(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.schedules_open.take().is_some() {
            self.focus_current(window, cx);
            cx.notify();
        }
    }
}

#[cfg(test)]
mod quiet_tests;

#[cfg(all(test, feature = "offscreen"))]
mod refresh_tests;

#[cfg(all(test, feature = "offscreen"))]
mod answer_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn run(id: u64, schedule: &str, status: Status, started: i64, finished: Option<i64>, note: Option<&str>) -> Run {
        Run { id, schedule: schedule.to_string(), started, finished, status, why: "schedule".to_string(), seats: Vec::new(), note: note.map(str::to_string), read: false, finding: None, spent: None }
    }

    /// The schedules of a config that has these, as `(name, when, enabled)`: each runs `true`, which nothing here ever starts.
    fn schedules(of: &[(&str, &str, bool)]) -> Vec<ScheduleConfig> {
        let text: String =
            of.iter().map(|(name, when, on)| format!("[[schedule]]\nname = \"{name}\"\nwhen = '{when}'\ncommand = \"true\"\nenabled = {on}\n")).collect();
        crate::config::Config::parse(&text).unwrap().schedules.list
    }

    #[test]
    fn what_comes_first_is_what_is_due_first_then_the_events_and_the_ones_that_are_off_last() {
        let list = schedules(&[
            ("off-one", "every 5m", false),
            ("event", "on file_changed \"src/**\"", true),
            ("later", "every 2h", true),
            ("soon", "every 5m", true),
        ]);
        let now = 1_000_000;
        let names: Vec<String> = coming(&list, &[], now).into_iter().map(|one| one.name).collect();
        assert_eq!(names, ["soon", "later", "event", "off-one"]);
        let words: Vec<(String, Stand)> = coming(&list, &[], now).into_iter().map(|one| (one.when, one.stand)).collect();
        assert!(words[0].0.ends_with("(in 5m)"), "{words:?}");
        assert_eq!(words[2], ("When it happens".to_string(), Stand::Fine));
        assert_eq!(words[3], ("Off".to_string(), Stand::Off));
    }

    #[test]
    fn the_dot_of_a_schedule_is_how_its_last_run_went() {
        let history = vec![
            run(1, "a", Status::Failed, 10, Some(11), None),
            run(2, "a", Status::Done, 20, Some(21), None),
            run(3, "b", Status::Failed, 10, Some(11), None),
            run(4, "c", Status::NeedsYou, 10, None, Some("Allow?")),
            run(5, "d", Status::Running, 10, None, None),
            run(6, "e", Status::TimedOut, 10, Some(99), None),
        ];
        let stand = |name: &str, on: bool| stand_of(on, &history, name);
        assert_eq!(stand("a", true), Stand::Fine, "the last run is the one that counts");
        assert_eq!(stand("b", true), Stand::Failed);
        assert_eq!(stand("c", true), Stand::Asks);
        assert_eq!(stand("d", true), Stand::Going);
        assert_eq!(stand("e", true), Stand::Failed);
        assert_eq!(stand("never", true), Stand::Fine);
        assert_eq!(stand("b", false), Stand::Off, "a schedule that is off is a ring, whatever it did");
    }

    #[test]
    fn the_recent_runs_are_the_newest_whichever_schedule_they_were_of_and_say_how_each_went() {
        let now = 10_000;
        let history = vec![
            run(1, "a", Status::Done, now - 4000, Some(now - 3990), None),
            run(2, "b", Status::Failed, now - 3001, Some(now - 3000), Some("exit 3")),
            run(3, "a", Status::Done, now - 602, Some(now - 600), None),
            run(4, "b", Status::NeedsYou, now - 100, None, Some("Allow edits?")),
        ];
        let seen = recent(&history, now, 3);
        let ids: Vec<u64> = seen.iter().map(|one| one.id).collect();
        assert_eq!(ids, [4, 3, 2], "newest first, and no more than were asked for");
        assert_eq!(seen.iter().map(|one| one.went).collect::<Vec<_>>(), [Went::Asks, Went::Well, Went::Badly]);
        assert!(seen[1].words.starts_with(&format!("{}, 10m ago, took 2s", crate::schedule_words::word_of(&history[2]))), "{}", seen[1].words);
        assert!(seen[2].words.starts_with("Failed, 50m ago") && seen[2].words.ends_with("exit 3"), "{}", seen[2].words);
        assert!(recent(&[], now, 6).is_empty());
    }

    #[test]
    fn the_tooltip_of_the_bar_says_how_many_there_are_and_what_has_not_been_seen() {
        let news = |statuses: &[Status]| -> Vec<Run> { statuses.iter().enumerate().map(|(ix, status)| run(ix as u64, "a", *status, 1, Some(2), None)).collect() };
        assert_eq!(bar_words(0, &[]), "No automations yet");
        assert_eq!(bar_words(1, &[]), "1 automation");
        assert_eq!(bar_words(3, &news(&[Status::Done, Status::Done])), "3 automations \u{b7} 2 new");
        assert_eq!(bar_words(3, &news(&[Status::Done, Status::Failed, Status::TimedOut])), "3 automations \u{b7} 2 failed");
        assert_eq!(bar_words(2, &news(&[Status::NeedsYou])), "2 automations \u{b7} 1 needs you");
        assert_eq!(bar_words(2, &news(&[Status::NeedsYou, Status::NeedsYou, Status::Failed])), "2 automations \u{b7} 1 failed \u{b7} 2 need you");
    }
    /// The popover in a window of GPUI's test platform, over stand-ins for the history file and for the session server: nothing of this
    /// Mac is read, and no run is started (a real "Run now" asks the standing server of the person's own).
    #[cfg(feature = "offscreen")]
    mod windows {
        use super::*;
        use crate::workspace::popover_kit as kit;
        use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
        use std::cell::RefCell;

        std::thread_local! {
            /// What the stand-in for the session server was asked, in order.
            static ASKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        }

        fn asked() -> Vec<String> {
            ASKED.with(|slot| slot.borrow().clone())
        }

        /// The history: "nightly" ran well and then failed a few minutes ago, "old" ran well long ago.
        fn stand_load() -> Vec<Run> {
            let now = unix_now();
            vec![
                run(1, "nightly", Status::Done, now - 4000, Some(now - 3990), None),
                run(2, "nightly", Status::Failed, now - 301, Some(now - 300), Some("exit 3")),
                run(3, "old", Status::Done, now - 9000, Some(now - 8990), None),
            ]
        }

        fn stand_run(name: &str) -> Result<String, String> {
            ASKED.with(|slot| slot.borrow_mut().push(format!("run {name}")));
            if name == "nightly" { Ok("run 4 of nightly started".to_string()) } else { Err(format!("{name} is running already (run 9)")) }
        }

        fn stand_in() -> Asks {
            Asks { load: stand_load, run: stand_run }
        }

        fn glance(
            cx: &mut TestAppContext,
            of: &[(&str, &str, bool)],
            refused: usize,
        ) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<SchedulesView>) {
            let list = schedules(of);
            // The history is dated when the window is had and not before: a test waits its turn at the one window, which is minutes on a loaded machine, and a run that failed five minutes before the test
            // began would be ten by the time it is read.
            let (guard, handle, view) = kit::window(cx, |_, cx| {
                let history = if of.is_empty() { Vec::new() } else { stand_load() };
                SchedulesView::with(list, refused, history, 40.0, kit::theme(), stand_in(), cx)
            });
            ASKED.with(|slot| slot.borrow_mut().clear());
            (guard, handle, view)
        }

        const THREE: [(&str, &str, bool); 3] = [("nightly", "daily 02:00", true), ("watch", "on file_changed \"src/**\"", true), ("old", "every 1h", false)];

        fn listen(cx: &mut TestAppContext, view: &Entity<SchedulesView>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
            let heard = Rc::new(RefCell::new(Vec::new()));
            let told = heard.clone();
            let listening = cx.update(|cx| {
                cx.subscribe(view, move |_, event: &SchedulesEvent, _| {
                    told.borrow_mut().push(match event {
                        SchedulesEvent::Close => "close".to_string(),
                        SchedulesEvent::Settings(None) => "settings".to_string(),
                        SchedulesEvent::Settings(Some(ix)) if *ix == crate::settings_ui::NEW_FORM => "settings new form".to_string(),
                        SchedulesEvent::Settings(Some(ix)) => format!("settings template {ix}"),
                    })
                })
            });
            (heard, listening)
        }

        fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
            kit::click(cx, handle, "schedules-pop-", name);
        }

        fn drawn_all(cx: &mut TestAppContext, handle: AnyWindowHandle, wanted: &[&str]) {
            let drawn = kit::drawn(cx, handle, "schedules-pop-");
            for name in wanted {
                assert!(drawn.iter().any(|one| one == name), "{name} is not drawn; what is: {drawn:?}");
            }
        }

        fn said(cx: &mut TestAppContext, view: &Entity<SchedulesView>) -> String {
            cx.update(|cx| view.read(cx).describe(unix_now()))
        }

        #[gpui_kit::test]
        fn what_is_coming_is_listed_by_what_is_due_first_with_how_the_last_runs_went(cx: &mut TestAppContext) {
            let (_guard, handle, view) = glance(cx, &THREE, 0);
            let said = said(cx, &view);
            let coming: Vec<&str> = said.lines().filter(|line| line.starts_with("coming: ")).collect();
            assert_eq!(coming.len(), 3, "{said}");
            assert!(coming[0].starts_with("coming: nightly | ") && coming[0].ends_with("| Failed"), "its last run failed: {}", coming[0]);
            assert_eq!(coming[1], "coming: watch | When it happens | Fine");
            assert_eq!(coming[2], "coming: old | Off | Off");
            let recent: Vec<&str> = said.lines().filter(|line| line.starts_with("recent: ")).collect();
            assert_eq!(recent.len(), 3, "{said}");
            assert!(recent[0].starts_with("recent: #3 old | ") && recent[0].ends_with("| Well"), "{}", recent[0]);
            assert!(recent[1].starts_with("recent: #2 nightly | Failed, 5m ago") && recent[1].contains("exit 3") && recent[1].ends_with("| Badly"), "{}", recent[1]);
            assert!(recent[2].starts_with("recent: #1 nightly | ") && recent[2].ends_with("| Well"), "{}", recent[2]);
            drawn_all(
                cx,
                handle,
                &[
                    "schedules-pop-settings",
                    "schedules-pop-close",
                    "schedules-pop-run-nightly",
                    "schedules-pop-run-watch",
                    "schedules-pop-run-old",
                    "schedules-pop-result-1",
                    "schedules-pop-result-2",
                    "schedules-pop-result-3",
                ],
            );
            assert!(asked().is_empty(), "drawing it asks the server nothing");
        }

        #[gpui_kit::test]
        fn run_now_asks_the_server_once_and_shows_what_it_said_under_the_row_whether_it_went_well_or_not(cx: &mut TestAppContext) {
            let (_guard, handle, view) = glance(cx, &THREE, 0);
            click(cx, handle, "schedules-pop-run-nightly");
            assert_eq!(asked(), ["run nightly"]);
            let told = said(cx, &view);
            assert!(told.contains("said: nightly | run 4 of nightly started | fine\n"), "{told}");

            click(cx, handle, "schedules-pop-run-watch");
            assert_eq!(asked(), ["run nightly", "run watch"]);
            let told = said(cx, &view);
            assert!(told.contains("said: watch | watch is running already (run 9) | bad\n"), "{told}");

            // Asked twice before it was answered: the server hears it once.
            cx.update_window(handle, |_, _, cx| {
                view.update(cx, |view, cx| {
                    view.run_now("nightly".to_string(), cx);
                    view.run_now("nightly".to_string(), cx);
                })
            })
            .expect("the window is open");
            cx.run_until_parked();
            assert_eq!(asked().iter().filter(|one| *one == "run nightly").count(), 2, "once more, not twice more: {:?}", asked());
        }

        #[gpui_kit::test]
        fn with_no_schedules_it_says_so_in_one_line_and_has_one_button_that_opens_the_empty_form(cx: &mut TestAppContext) {
            let (_guard, handle, view) = glance(cx, &[], 0);
            let (heard, _listening) = listen(cx, &view);
            drawn_all(cx, handle, &["schedules-pop-new", "schedules-pop-settings"]);
            let drawn = kit::drawn(cx, handle, "schedules-pop-");
            assert!(
                !drawn.iter().any(|name| name.starts_with("schedules-pop-template-") || name.starts_with("schedules-pop-run-")),
                "no template card and nothing to run: {drawn:?}"
            );
            // The sentence and the button are the shape of every empty list (`controls::state_block`), and the words are the page's own.
            let state = kit::drawn(cx, handle, "state-schedules-empty");
            assert!(state.iter().any(|name| name == "state-schedules-empty-title"), "the one shape's sentence: {state:?}");
            assert!(!state.iter().any(|name| name == "state-schedules-empty-hint"), "and nothing is said twice under it: {state:?}");
            click(cx, handle, "schedules-pop-new");
            // The form that opens is empty: the templates are on the page behind it.
            assert_eq!(*heard.borrow(), ["settings new form"]);
        }

        #[gpui_kit::test]
        fn a_list_that_changes_while_the_popover_is_open_is_shown_as_it_is_now(cx: &mut TestAppContext) {
            let (_guard, handle, view) = glance(cx, &[], 0);
            drawn_all(cx, handle, &["schedules-pop-new"]);
            assert!(!said(cx, &view).contains("coming: "), "nothing is made yet");
            // A yes on a card wrote the file and the window took it up: the popover that was open on the empty list shows what was made.
            let made = schedules(&THREE);
            cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_schedules(made, 1, cx))).expect("the window is open");
            cx.run_until_parked();
            let told = said(cx, &view);
            assert_eq!(told.lines().filter(|line| line.starts_with("coming: ")).count(), 3, "{told}");
            drawn_all(cx, handle, &["schedules-pop-run-nightly", "schedules-pop-run-watch", "schedules-pop-run-old"]);
            // And one that is taken out again leaves the empty list.
            cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_schedules(Vec::new(), 0, cx))).expect("the window is open");
            cx.run_until_parked();
            assert!(!said(cx, &view).contains("coming: "));
            drawn_all(cx, handle, &["schedules-pop-new"]);
        }

        #[gpui_kit::test]
        fn the_settings_and_the_close_are_told_to_the_window(cx: &mut TestAppContext) {
            let (_guard, handle, view) = glance(cx, &THREE, 2);
            let (heard, _listening) = listen(cx, &view);
            click(cx, handle, "schedules-pop-settings");
            click(cx, handle, "schedules-pop-close");
            assert_eq!(*heard.borrow(), ["settings", "close"]);
            // A click anywhere else puts it away too.
            kit::click_at(cx, handle, 4.0, 4.0);
            assert_eq!(heard.borrow().len(), 3);
            assert!(asked().is_empty());
        }
    }
}
