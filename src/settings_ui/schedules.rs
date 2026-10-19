//! The Automations page of the settings (`Page::Schedules`): "New automation" at the top (the form is `schedule_form.rs`, and takes
//! the button's place while it is open), over a strip of three figures (what is on, how the runs went, what is due first), a row for
//! each automation of the config, with what the person can do to it (switch it, see how its runs went, and in one list run it now,
//! change it or delete it), the ones the config's reader refused with what is wrong with them, and, when there is none, a line
//! about what an automation is and four to start from. The file is still one click away: the form writes the keys it knows, and
//! the rest is said there.

use super::schedule_form::{ScheduleForm, TEMPLATES, Template, unread_time};
use super::*;
use crate::config::ScheduleConfig;
use crate::runs::{self, Run, Status};
use crate::schedule::Spec;
use crate::schedule_cmd::next_due;
use crate::schedule_words::{history_of, history_words, last_words, next_words, unix_now, what_words, when_words};
use crate::elapsed::span_fine;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use std::time::Duration;

/// How often the history is read again while the page is open.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// How many runs of a schedule its history shows.
const MOST_HISTORY: usize = 6;
/// How many characters of what an automation starts a row shows before they may be cut with an ellipsis: a longer one has its whole
/// words in the tooltip of the line.
const WHAT_SHOWN: usize = 44;
/// How wide the list at the end of a row is.
const MENU_WIDTH: f32 = 168.0;
/// How wide the button for the history is: room for Hide history as for Show history, which is wider by a few points.
const HISTORY_WIDTH: f32 = 112.0;

/// What the list at the end of a row offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowDo {
    Run,
    Edit,
    Delete,
}

/// What the search of the settings finds the strip and the templates by, besides their words over them.
const GLANCE_WORDS: &str = "schedules automations active runs ok failed next up due count";
const TEMPLATE_WORDS: &str = "automations schedules templates template start example morning triage nightly test sweep repo health check weekly changelog";

/// What Run now was answered, under the row of the automation.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Said {
    text: String,
    /// Whether it went wrong: it is red, and it stays until the next press.
    wrong: bool,
    /// The run that the server said it started, which is what the words are about.
    run: Option<u64>,
}

impl Said {
    /// Whether the words are still to be read. What was said of a run that began is told while it goes on: once the history has it
    /// ended, the row says how it went and the green line goes. A refusal stays until the next press.
    fn stands(&self, history: &[Run]) -> bool {
        match self.run {
            Some(id) => !history.iter().any(|run| run.id == id && run.status != Status::Running),
            None => true,
        }
    }
}

/// The number of the run that the server says it started: `run 3 of oops started` is the third.
fn run_told(text: &str) -> Option<u64> {
    text.strip_prefix("run ")?.split(' ').next()?.parse().ok()
}

/// A line of the history under a row. The newest run is what the row's "Last:" line is about, and when that line told what the run
/// said (the reason of a failure), the history does not tell it a second time: a failure is told once.
fn history_line(run: &Run, row_tells_it: bool, now: i64) -> String {
    let line = history_words(run, now);
    let told_above = row_tells_it && matches!(run.status, Status::Failed | Status::NeedsYou | Status::Skipped);
    let reason = run.note.as_deref().and_then(|note| note.lines().map(str::trim).find(|line| !line.is_empty()));
    let without = reason.and_then(|reason| line.strip_suffix(&format!(": {reason}"))).map(str::to_string);
    match without {
        Some(without) if told_above => without,
        _ => line,
    }
}

#[derive(Clone)]
struct CachedRow {
    standing: Standing,
    when_line: String,
    what: String,
    what_long: bool,
    last_line: String,
}

struct CachedSchedules {
    now: i64,
    schedules: Vec<ScheduleConfig>,
    refused_len: usize,
    glance: [Glance; 3],
    rows: Vec<Option<CachedRow>>,
}

/// What the page keeps besides the config.
pub(super) struct Extras {
    /// What the schedules of this computer did, as the history file had it when it was last read.
    history: Vec<Run>,
    /// The schedule whose history is shown under its row.
    open: Option<String>,
    /// What was said when a schedule was asked to run now.
    said: HashMap<String, Said>,
    /// The schedules that were asked to run and have not been answered.
    asking: HashSet<String>,
    /// Reads the history again now and then while the page is open.
    watching: Option<Task<()>>,
    /// The form that makes and changes a schedule.
    pub(super) form: ScheduleForm,
    /// Cached parsed schedule timing and glance cards for the current second and schedule list.
    cache: std::cell::RefCell<Option<CachedSchedules>>,
}

impl Extras {
    pub(super) fn new(theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Extras {
        Extras {
            history: Vec::new(),
            open: None,
            said: HashMap::new(),
            asking: HashSet::new(),
            watching: None,
            form: ScheduleForm::new(theme, window, cx),
            cache: std::cell::RefCell::new(None),
        }
    }
}

/// How the dot of a schedule looks: its last run says how it stands, and one that is off is a ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Standing {
    Off,
    Fine,
    Asks,
    Failed,
    Going,
}

fn standing_of(enabled: bool, history: &[Run], name: &str) -> Standing {
    if !enabled {
        return Standing::Off;
    }
    match history.iter().filter(|run| run.schedule == name).max_by_key(|run| run.id).map(|run| run.status) {
        Some(Status::Failed | Status::TimedOut) => Standing::Failed,
        Some(Status::NeedsYou) => Standing::Asks,
        Some(Status::Running) => Standing::Going,
        Some(Status::Done | Status::Skipped) | None => Standing::Fine,
    }
}

/// How a line under a figure of the strip is read: quietly, as it should be, or as something to look at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tone {
    Quiet,
    Good,
    Bad,
}

/// A card of the strip over the list: what is counted, the figure, and the lines that say more of it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Glance {
    /// What scripts know the card by: `schedule-glance-{id}`.
    id: &'static str,
    label: &'static str,
    value: String,
    under: Vec<(String, Tone)>,
}

/// The three cards of the strip: how many schedules are on, how many runs there have been and how they went, and what is due
/// first of the ones that are on. An event has no time, so a page that has only events has nothing due.
fn glance_of(schedules: &[ScheduleConfig], refused: usize, history: &[Run], now: i64) -> [Glance; 3] {
    let on = schedules.iter().filter(|schedule| schedule.enabled).count();
    let mut active = Vec::new();
    if on < schedules.len() {
        active.push((format!("{} off", schedules.len() - on), Tone::Quiet));
    }
    if refused > 0 {
        active.push((format!("{refused} refused"), Tone::Bad));
    }
    if active.is_empty() && !schedules.is_empty() {
        active.push(("all on".to_string(), Tone::Good));
    }

    // A run went well when it is done and badly when it failed or ran out of time; one that is going, waits for a person or was
    // skipped is neither, and is only in the total.
    let ok = history.iter().filter(|run| run.status == Status::Done).count();
    let failed = history.iter().filter(|run| matches!(run.status, Status::Failed | Status::TimedOut)).count();
    let tone = |count: usize, loud: Tone| if count > 0 { loud } else { Tone::Quiet };
    let ran = if history.is_empty() {
        vec![("no runs yet".to_string(), Tone::Quiet)]
    } else {
        vec![(format!("{ok} ok"), tone(ok, Tone::Good)), (format!("{failed} failed"), tone(failed, Tone::Bad))]
    };

    let first = schedules
        .iter()
        .filter(|schedule| schedule.enabled)
        .filter_map(|schedule| next_due(schedule, history, now).map(|at| (at, schedule.name.as_str())))
        .min_by_key(|(at, _)| *at);
    let (value, under) = match first {
        Some((at, name)) if at <= now => ("Due now".to_string(), name),
        Some((at, name)) => (format!("in {}", span_fine(at - now)), name),
        None if on > 0 => ("Nothing due".to_string(), "starts on events only"),
        None => ("Nothing due".to_string(), "nothing is on"),
    };

    [
        Glance { id: "active", label: "Active automations", value: format!("{on} of {}", schedules.len()), under: active },
        Glance { id: "runs", label: "Runs", value: history.len().to_string(), under: ran },
        Glance { id: "next", label: "Next up", value, under: vec![(under.to_string(), Tone::Quiet)] },
    ]
}

/// The line under the name of a row that says when the automation runs and when it runs next, in plain words: "Every day at 03:00
/// · next tomorrow 03:00". It is one short line: what the automation starts has a line of its own (`what_words`), and how long
/// it is to the next time is said by the strip over the list, so the line fits the width that the text of a row has. An event has no
/// next time, so its own words are all of it; one that is off, due at once or never due says that after the dot.
fn timing_line(schedule: &ScheduleConfig, history: &[Run], now: i64) -> String {
    let when = when_words(&schedule.when);
    if schedule.enabled && schedule.spec().is_ok_and(|spec| spec.is_event()) {
        return when;
    }
    let next = next_words(schedule, history, now);
    match next.split_once(" (in ") {
        Some((at, _)) => format!("{when} \u{b7} next {at}"),
        None => format!("{when} \u{b7} {}", next.to_lowercase()),
    }
}

/// What the page says of an automation that the reader of the config left out: a name for its row, and one sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Refused {
    /// What the row is called: the name in the file, or its place when it had none; nothing when the line did not say.
    name: String,
    /// What is wrong, from "Not read:" on.
    said: String,
}

/// The reader's line about an entry that it left out (`schedule "bad": when = "sometimes": column 1: ...`, `schedule number 2: has no
/// name`) as the row says it: the name over the row, and a sentence that begins with "Not read:". A time that cannot be read is told
/// as the form tells it (`unread_time`); the rest are the reader's words, with the word of the page (an automation) for its own, and
/// "it" before a verb that had the name before it. A line of a shape that is not known is kept as it was.
fn refused_words(problem: &str) -> Refused {
    let (name, why) = if let Some((name, why)) = problem.strip_prefix("schedule \"").and_then(|rest| rest.split_once("\": ")) {
        (name.to_string(), why)
    } else if let Some((place, why)) = problem.strip_prefix("schedule number ").and_then(|rest| rest.split_once(": ")) {
        (format!("Automation {place}"), why)
    } else {
        (String::new(), problem)
    };
    let time = why.strip_prefix("when = \"").and_then(|rest| rest.rsplit_once("\": column ")).and_then(|(when, _)| Some((when, Spec::parse(when).err()?)));
    let said = match time {
        Some((when, error)) => unread_time(when, &error),
        None => {
            let why = why.replace("is a second schedule of that name", "is a second automation of that name");
            let sentence = if ["says ", "starts ", "has ", "is "].iter().any(|verb| why.starts_with(verb)) { format!("it {why}") } else { why };
            if sentence.ends_with('.') { sentence } else { format!("{sentence}.") }
        }
    };
    Refused { name, said: format!("Not read: {said}") }
}

/// The strip as a line, for tests and scripts: "Active automations 2 of 3 (1 off) | Runs 5 (2 ok, 1 failed) | Next up in 30m (often)".
fn glance_line(cards: &[Glance]) -> String {
    let card = |card: &Glance| {
        let under: Vec<&str> = card.under.iter().map(|(text, _)| text.as_str()).collect();
        match under.is_empty() {
            true => format!("{} {}", card.label, card.value),
            false => format!("{} {} ({})", card.label, card.value, under.join(", ")),
        }
    };
    cards.iter().map(card).collect::<Vec<_>>().join(" | ")
}

impl SettingsView {
    /// The page is open: the history is read, and again every few seconds for as long as the page stays open.
    pub(super) fn look_at_schedules(&mut self, cx: &mut Context<Self>) {
        self.schedules.history = runs::load(&runs::path());
        self.schedules.cache.borrow_mut().take();
        if self.schedules.watching.is_some() {
            return;
        }
        self.schedules.watching = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK_EVERY).await;
                let history = cx.background_executor().spawn(async { runs::load(&runs::path()) }).await;
                let open = this.update(cx, |this, cx| {
                    if this.page != Page::Schedules {
                        this.schedules.watching = None;
                        return false;
                    }
                    if this.schedules.history != history {
                        this.schedules.history = history;
                        this.schedules.cache.borrow_mut().take();
                        cx.notify();
                    }
                    true
                });
                if !open.unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// "Run now": the session server is asked to start a run of the schedule, and what it says is shown under the row.
    fn run_schedule_now(&mut self, name: &str, cx: &mut Context<Self>) {
        if !self.schedules.asking.insert(name.to_string()) {
            return;
        }
        self.schedules.said.insert(name.to_string(), Said { text: "Asking Cursio's background server".to_string(), wrong: false, run: None });
        cx.notify();
        let asked = name.to_string();
        cx.spawn(async move |this, cx| {
            let name = asked.clone();
            let answer = cx.background_executor().spawn(async move { crate::schedule_cmd::ask_to_run(&asked) }).await;
            let _ = this.update(cx, |this, cx| {
                this.schedules.asking.remove(&name);
                let said = match answer {
                    Ok(text) => Said { run: run_told(&text), text, wrong: false },
                    Err(why) => Said { text: why, wrong: true, run: None },
                };
                this.schedules.said.insert(name, said);
                this.schedules.history = runs::load(&runs::path());
                this.schedules.cache.borrow_mut().take();
                cx.notify();
            });
        })
        .detach();
    }

    /// "Show history": the last runs of the schedule are listed under its row, or put away again.
    fn show_schedule_history(&mut self, name: &str, cx: &mut Context<Self>) {
        self.schedules.open = if self.schedules.open.as_deref() == Some(name) { None } else { Some(name.to_string()) };
        cx.notify();
    }

    pub(super) fn schedules_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let words = "automations automation schedules schedule run runs every daily weekly cron when time timer automatic repeat history job inbox new add edit delete";
        let schedules = &self.config.schedules;
        if schedules.list.is_empty() && schedules.problems.is_empty() {
            if self.schedules.form.open {
                return vec![
                    ("New automation", String::new(), words, None),
                    ("More options are in the config file", String::new(), words, None),
                ];
            }
            return vec![
                ("New automation", String::new(), words, None),
                ("No automations yet", String::new(), words, None),
                ("Start from a template", String::new(), TEMPLATE_WORDS, None),
            ];
        }
        vec![
            ("New automation", String::new(), words, None),
            ("Automations at a glance", String::new(), GLANCE_WORDS, None),
            ("Your automations", String::new(), words, None),
            ("More options are in the config file", String::new(), words, None),
        ]
    }

    fn ensure_schedule_cache(&self, now: i64) {
        let schedules = &self.config.schedules.list;
        let refused_len = self.config.schedules.problems.len();
        let mut cache = self.schedules.cache.borrow_mut();
        let valid = cache.as_ref().is_some_and(|cached| {
            cached.now == now && cached.refused_len == refused_len && cached.schedules == *schedules
        });
        if !valid {
            let glance = glance_of(schedules, refused_len, &self.schedules.history, now);
            *cache = Some(CachedSchedules {
                now,
                schedules: schedules.clone(),
                refused_len,
                glance,
                rows: vec![None; schedules.len()],
            });
        }
    }

    fn cached_schedule_row(&self, ix: usize, schedule: &ScheduleConfig, now: i64) -> CachedRow {
        self.ensure_schedule_cache(now);
        let mut cache = self.schedules.cache.borrow_mut();
        let cached = cache.as_mut().expect("cache populated");
        if let Some(Some(row)) = cached.rows.get(ix) {
            return row.clone();
        }
        let history = &self.schedules.history;
        let what = what_words(schedule);
        let row = CachedRow {
            standing: standing_of(schedule.enabled, history, &schedule.name),
            when_line: timing_line(schedule, history, now),
            what_long: what.chars().count() > WHAT_SHOWN,
            what,
            last_line: format!("Last: {}", last_words(history, &schedule.name, now)),
        };
        if let Some(slot) = cached.rows.get_mut(ix) {
            *slot = Some(row.clone());
        }
        row
    }

    /// What is on the page: the button that makes a schedule (and its form), then the strip of figures and the list, or what a
    /// schedule is and the templates to start from.
    pub(super) fn schedule_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let words = "automations automation schedules schedule run runs every daily weekly cron when time timer automatic repeat history job inbox new add edit delete";
        let schedules = &self.config.schedules;
        let top = Item::Block { label: "New automation", words, body: self.schedule_top(window, cx).into_any_element() };
        if schedules.list.is_empty() && schedules.problems.is_empty() {
            // With the form open it is the page: "No automations yet" and the templates are under it again once it is put away
            // (a card opens the form, so there is nothing left to pick from), and the way to the file stays.
            if self.schedules.form.open {
                let file = Item::Block { label: "More options are in the config file", words, body: self.schedule_file_line(cx).into_any_element() };
                return vec![top, file];
            }
            let body = self.schedule_templates(cx).into_any_element();
            let empty = named(self.no_schedules(cx), || "schedules-empty".to_string());
            return vec![
                top,
                Item::Block { label: "No automations yet", words, body: empty.into_any_element() },
                Item::Block { label: "Start from a template", words: TEMPLATE_WORDS, body },
            ];
        }
        // The strip is under the form and not over it: the form is what a person came to the page for, and stays where it was.
        vec![
            top,
            Item::Block { label: "Automations at a glance", words: GLANCE_WORDS, body: self.schedule_glance().into_any_element() },
            Item::Block { label: "Your automations", words, body: self.schedule_list(cx).into_any_element() },
            Item::Block { label: "More options are in the config file", words, body: self.schedule_file_line(cx).into_any_element() },
        ]
    }

    /// The strip over the list: three cards of one width, side by side, whatever their words come to.
    fn schedule_glance(&self) -> Div {
        let theme = self.theme;
        let now = unix_now();
        self.ensure_schedule_cache(now);
        let cards = self.schedules.cache.borrow().as_ref().expect("cache populated").glance.clone();
        let ink = move |tone: Tone| match tone {
            Tone::Quiet => theme.text_dim,
            Tone::Good => theme.ok,
            Tone::Bad => theme.danger,
        };
        let under = move |(text, tone): (String, Tone)| div().whitespace_nowrap().text_color(ink(tone)).child(SharedString::from(text));
        div().flex_none().flex().gap(px(10.0)).children(cards.into_iter().map(|card| {
            let id = card.id;
            named(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .px(px(controls::MD))
                    .py(px(controls::MD))
                    .rounded(px(controls::RADIUS_CARD))
                    .tone(&theme, design::Tone::Sunken)
                    .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(card.label))
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(18.0))
                            .line_height(px(24.0))
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(SharedString::from(card.value)),
                    )
                    .child(div().flex().flex_wrap().gap_x(px(8.0)).text_size(px(12.0)).line_height(px(17.0)).children(card.under.into_iter().map(under))),
                move || format!("schedule-glance-{id}"),
            )
        }))
    }

    /// What a page with no schedule offers to start from: the templates, two and two.
    fn schedule_templates(&self, cx: &mut Context<Self>) -> Div {
        let rows = TEMPLATES.chunks(2).enumerate().map(|(row, pair)| {
            let cards = pair.iter().enumerate().map(|(column, template)| self.template_card(row * 2 + column, template, cx));
            div().flex().gap(px(10.0)).children(cards)
        });
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(self.block_title("Start from a template", ""))
            .children(rows)
    }

    /// A card of the templates: what it is, when it runs, and what that is for; what it starts is in its tooltip, since a command is
    /// not a word to read beside a time. A click opens the form with it.
    fn template_card(&self, ix: usize, template: &Template, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let id = template.id;
        let line = |color: Hsla| div().text_size(px(12.0)).line_height(px(17.0)).text_color(color);
        let meta = when_words(template.when);
        named(
            div()
                .id(("schedule-template", ix))
                .tooltip(widgets::tip_of(template.aim.starts(), None, theme))
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(controls::XS))
                .p(px(controls::MD))
                .rounded(px(controls::RADIUS_CARD))
                .tone(&theme, design::Tone::Sunken)
                .cursor_pointer()
                .hover_tone(&theme, design::Tone::Sunken)
                .pressed_tone(&theme, design::Tone::Sunken)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.schedule_from_template(ix, window, cx)))
                .child(
                    div()
                        .text_size(px(13.0))
                        .line_height(px(18.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(template.title),
                )
                .child(line(theme.text_dim).child(SharedString::from(meta)))
                .child(line(theme.text_faint).child(template.about)),
            move || format!("schedule-tpl-{id}"),
        )
    }

    /// A page with no schedule says what one is, in a line, and where it is written.
    fn no_schedules(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(self.caption("No automations yet"))
            .child(
                div()
                    .px(px(controls::MD))
                    .text_size(px(13.0))
                    .line_height(px(19.0))
                    .text_color(self.theme.text)
                    .child("Each run lands in the inbox."),
            )
            // In a row of its own, so that it is the size of its words and not the width of the page.
            .child(div().flex().px(px(controls::MD)).child(self.open_file_button(cx)))
    }

    /// Under the list: where the schedules are written, and a way to the file.
    fn schedule_file_line(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(12.0))
            .px(px(controls::MD))
            .child(div().flex_1().min_w_0().text_size(px(12.0)).line_height(px(17.0)).text_color(self.theme.text_dim).child("More options are in the config file"))
            .child(self.open_file_button(cx))
    }

    /// The way to the file is the same link the list of pages ends with (`config_link`), a second choice here: the page's first
    /// is "New automation".
    fn open_file_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        self.config_link("schedules-open-config", crate::design::Tone::Raised, cx)
    }

    /// A row for each schedule the config has, and one for each that its reader refused.
    fn schedule_list(&self, cx: &mut Context<Self>) -> Div {
        let now = unix_now();
        let list = &self.config.schedules.list;
        let len = list.len();
        let mut rows: Vec<Div> = Vec::new();
        if len <= 16 {
            for (ix, schedule) in list.iter().enumerate() {
                rows.push(self.schedule_row(ix, schedule, now, cx));
            }
        } else {
            let row_h = 94.0;
            let rows_y = 210.0;
            let scroll_y = (-f32::from(self.scroll.offset().y)).max(0.0);
            let win_top = (scroll_y - 350.0).max(0.0);
            let win_bottom = scroll_y + 680.0 + 350.0;
            let first = ((win_top - rows_y) / row_h).floor().max(0.0) as usize;
            let first = first.min(len);
            let last = ((win_bottom - rows_y) / row_h).ceil().max(0.0) as usize;
            let last = last.clamp(first, len);
            if first > 0 {
                rows.push(div().w_full().flex_none().h(px(first as f32 * row_h)));
            }
            for (ix, schedule) in list.iter().enumerate().take(last).skip(first) {
                rows.push(self.schedule_row(ix, schedule, now, cx));
            }
            if last < len {
                rows.push(div().w_full().flex_none().h(px((len - last) as f32 * row_h)));
            }
        }
        // What the reader of the config refused: each one with what is wrong with it, so that it is not lost without a word.
        for (ix, problem) in self.config.schedules.problems.iter().enumerate() {
            rows.push(self.refused_row(ix, problem));
        }
        div().flex_none().flex().flex_col().gap(px(8.0)).child(self.caption("Your automations")).child(self.list_card(rows))
    }

    /// The row of one automation: a dot that says how it stands, its name with three lines under it (when it runs, what it starts, how
    /// it last went) and, at the end, what can be done to it: its history, the list of the rest (`schedule_more`) and its switch.
    /// Under the row come what a person asked of it (a run, a delete) and, while it is open, its history.
    fn schedule_row(&self, ix: usize, schedule: &ScheduleConfig, now: i64, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let history = &self.schedules.history;
        let n = ix + 1;
        let name = schedule.name.clone();
        let asking = self.schedules.asking.contains(&name);
        let open = self.schedules.open.as_deref() == Some(name.as_str());
        let said = self.schedules.said.get(&name).filter(|said| said.stands(history)).cloned();
        let sure = self.schedules.form.sure.as_deref() == Some(name.as_str());
        let (history_name, switch_name) = (name.clone(), name.clone());
        let cached = self.cached_schedule_row(ix, schedule, now);
        let dot = match cached.standing {
            Standing::Off => widgets::dot(theme.text_faint, 8.0),
            Standing::Fine => widgets::dot(theme.ok, 8.0),
            Standing::Asks => widgets::dot(theme.waiting, 8.0),
            Standing::Failed => widgets::dot(theme.danger, 8.0),
            Standing::Going => widgets::dot(theme.working(), 8.0),
        };
        // The words under the name have the width that the controls leave them and wrap in it: none of them is cut.
        let line = |text: String, color: Hsla| div().text_size(px(12.0)).line_height(px(17.0)).text_color(color).child(SharedString::from(text));
        let what = cached.what;
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(13.5))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(SharedString::from(name.clone())),
            )
            .child(named(line(cached.when_line, theme.text_dim), move || format!("schedule-when-{n}")))
            // What it starts has a line of its own and a dimmer ink; one that is longer than the row is cut, and the tooltip says it whole.
            .child(
                div()
                    .id(("schedule-what", ix))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.0))
                    .line_height(px(17.0))
                    .text_color(theme.text_faint)
                    .when(cached.what_long, |line| line.tooltip(widgets::tip_of(what.clone(), None, theme)))
                    .child(SharedString::from(what)),
            )
            // How it last went is what a person looks for, and a reason is long: it wraps, it is not cut.
            .child(line(cached.last_line, theme.text_dim));
        div()
            .flex_none()
            .px(px(controls::MD))
            .py(px(controls::MD))
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .min_h(px(32.0))
                    // The dot is at the name, whatever the lines under it come to.
                    .child(div().self_start().mt(px(6.0)).child(dot))
                    .child(named(words, move || format!("schedule-text-{n}")))
                    // The same room for both words, so that nothing beside it moves when the history opens.
                    .child(named(
                        widgets::button(("schedule-history", ix), if open { "Hide history" } else { "Show history" }, Kind::Quiet, theme)
                            .w(px(HISTORY_WIDTH))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.show_schedule_history(&history_name, cx))),
                        move || format!("schedule-history-{n}"),
                    ))
                    .child(self.schedule_more(ix, &name, asking, cx))
                    .child(self.switch_for(
                        ("schedule-on", ix),
                        format!("schedule-switch-{n}"),
                        schedule.enabled,
                        move |on| Pick::ScheduleEnabled(switch_name.clone(), on),
                        cx,
                    )),
            )
            .when_some(said, |column, said| {
                column.child(
                    div()
                        .pl(px(18.0))
                        .text_size(px(12.0))
                        .line_height(px(17.0))
                        .text_color(if said.wrong { theme.danger } else { theme.ok })
                        .child(SharedString::from(said.text)),
                )
            })
            .when(sure, |column| column.child(self.schedule_confirm(ix, &name, cx)))
            .when(open, |column| {
                let runs_shown = history_of(history, &name, MOST_HISTORY);
                column.child(
                    div()
                        .pl(px(18.0))
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .text_size(px(12.0))
                        .line_height(px(17.0))
                        .text_color(theme.text_dim)
                        .when(runs_shown.is_empty(), |lines| lines.child("No runs yet"))
                        .children(runs_shown.iter().enumerate().map(|(at, run)| div().child(SharedString::from(history_line(run, at == 0, now))))),
                )
            })
    }

    /// The dots at the end of a row: Run now, Edit and Delete in one list. A row that held each of them as a button had no room left
    /// for the words that say when it runs. The items keep the probe names that the buttons had, and exist while the list is open.
    fn schedule_more(&self, ix: usize, name: &str, asking: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let n = ix + 1;
        let this = cx.entity().downgrade();
        let menu = {
            let name = name.to_string();
            move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
                let mut menu = menu.min_w(px(MENU_WIDTH));
                for (label, what) in [("Run now", RowDo::Run), ("Edit", RowDo::Edit), ("Delete", RowDo::Delete)] {
                    // What throws something away sits apart from what does not.
                    if what == RowDo::Delete {
                        menu = menu.separator();
                    }
                    let enabled = !(what == RowDo::Run && asking);
                    let probe = match what {
                        RowDo::Run => format!("schedule-run-{n}"),
                        RowDo::Edit => format!("schedule-edit-{name}"),
                        RowDo::Delete => format!("schedule-delete-{name}"),
                    };
                    let (this, name) = (this.clone(), name.clone());
                    menu = menu.item(
                        PopupMenuItem::element(move |_, _| {
                            let look = controls::MenuLook { destructive: what == RowDo::Delete, ..controls::MenuLook::default() };
                            let probe = probe.clone();
                            named(controls::menu_line(label, look, enabled, theme), move || probe)
                        })
                        .disabled(!enabled)
                        .on_click(move |_, window, cx| {
                            this.update(cx, |this, cx| match what {
                                RowDo::Run => this.run_schedule_now(&name, cx),
                                RowDo::Edit => this.schedule_edit(&name, window, cx),
                                RowDo::Delete => this.schedule_delete(&name, cx),
                            })
                            .ok();
                        }),
                    );
                }
                menu
            }
        };
        let look = ButtonCustomVariant::new(cx)
            .color(gpui_kit::transparent_black())
            .foreground(theme.text_dim)
            .hover(design::hover(&theme, design::Tone::Raised))
            .active(design::pressed(&theme, design::Tone::Raised));
        let button = Button::new(("schedule-more-menu", ix))
            .custom(look)
            .compact()
            .with_size(Size::XSmall)
            .size(px(controls::CONTROL))
            .px(px(0.0))
            .rounded(px(controls::RADIUS))
            .tab_stop(false)
            .child(glyph(assets::MORE, 16.0, theme.text_dim));
        let list = widgets::list_button(("schedule-more-list", ix), button, gpui_kit::Anchor::TopRight, menu, widgets::tip_for_icon("More", None, theme));
        named(list, move || format!("schedule-more-{n}")).into_any_element()
    }

    /// The question under a row whose Delete was chosen. A list closes when an item is chosen, so the second press that a delete has
    /// always needed is on a line of its own, with the way back.
    fn schedule_confirm(&self, ix: usize, name: &str, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let n = name.to_string();
        let delete_name = name.to_string();
        div()
            .pl(px(18.0))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(12.5))
                    .line_height(px(18.0))
                    .text_color(theme.text)
                    .child(SharedString::from(format!("Delete {name}? It is taken out of the config file."))),
            )
            .child(named(
                controls::destructive_button(("schedule-delete", ix), "Delete", true, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.schedule_delete(&delete_name, cx))),
                move || format!("schedule-delete-sure-{n}"),
            ))
            .child(named(
                widgets::button(("schedule-keep", ix), "Keep", Kind::Quiet, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.schedule_keep(cx))),
                move || format!("schedule-keep-{}", ix + 1),
            ))
    }

    /// The row of an automation that the reader of the config refused: its name, what is wrong with it, and that it will not run.
    fn refused_row(&self, ix: usize, problem: &str) -> Div {
        let theme = self.theme;
        let n = ix + 1;
        let refused = refused_words(problem);
        div()
            .flex_none()
            .px(px(controls::MD))
            .py(px(controls::MD))
            .flex()
            .items_start()
            .gap(px(10.0))
            .child(div().mt(px(6.0)).child(widgets::dot(theme.danger, 8.0)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .when(!refused.name.is_empty(), |column| {
                        column.child(
                            div()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(13.5))
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .text_color(theme.text)
                                .child(SharedString::from(refused.name.clone())),
                        )
                    })
                    .child(
                        named(
                            div().id(("schedule-refused", ix)).text_size(px(12.0)).line_height(px(17.0)).text_color(theme.danger),
                            move || format!("schedule-refused-{n}"),
                        )
                        .child(SharedString::from(refused.said)),
                    )
                    .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child("It will not run until this is fixed in the config file")),
            )
    }

    /// The schedules, for tests: one line each, what is said of the ones that were refused, what Run now answered, and the form.
    pub(super) fn describe_schedules(&self, cx: &gpui_kit::App) -> String {
        let now = unix_now();
        let history = &self.schedules.history;
        let mut out = format!("  schedules: {}, refused {}\n", self.config.schedules.list.len(), self.config.schedules.problems.len());
        if self.config.schedules.list.is_empty() && self.config.schedules.problems.is_empty() {
            if !self.schedules.form.open {
                let titles: Vec<&str> = TEMPLATES.iter().map(|template| template.title).collect();
                out.push_str(&format!("    templates: {}\n", titles.join(", ")));
            }
        } else {
            let cards = glance_of(&self.config.schedules.list, self.config.schedules.problems.len(), history, now);
            out.push_str(&format!("    glance: {}\n", glance_line(&cards)));
        }
        for (ix, schedule) in self.config.schedules.list.iter().enumerate() {
            out.push_str(&format!(
                "    {}: {} | {} | {} | next {} | last {}{}{}\n",
                ix + 1,
                schedule.name,
                if schedule.enabled { "on" } else { "off" },
                when_words(&schedule.when),
                next_words(schedule, history, now),
                last_words(history, &schedule.name, now),
                if self.schedules.open.as_deref() == Some(schedule.name.as_str()) { " | history shown" } else { "" },
                self.schedules
                    .said
                    .get(&schedule.name)
                    .filter(|said| said.stands(history))
                    .map_or(String::new(), |said| format!(" | said {:?}{}", said.text, if said.wrong { " (wrong)" } else { "" })),
            ));
        }
        for problem in &self.config.schedules.problems {
            let refused = refused_words(problem);
            let name = if refused.name.is_empty() { String::new() } else { format!("{} | ", refused.name) };
            out.push_str(&format!("    refused: {name}{}\n", refused.said));
        }
        if let Some(name) = &self.schedules.form.sure {
            out.push_str(&format!("    delete asked once: {name}\n"));
        }
        out.push_str(&self.schedules.form.describe(cx));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(id: u64, schedule: &str, status: Status) -> Run {
        Run { id, schedule: schedule.to_string(), started: 1, finished: Some(2), status, why: "manual".into(), seats: Vec::new(), note: None, read: false }
    }

    #[test]
    fn the_dot_of_a_schedule_follows_its_last_run_and_a_schedule_that_is_off_is_a_ring() {
        let history = [run(1, "a", Status::Failed), run(2, "a", Status::Done), run(3, "b", Status::Failed), run(4, "c", Status::NeedsYou)];
        assert_eq!(standing_of(true, &history, "a"), Standing::Fine, "its last run, not its worst");
        assert_eq!(standing_of(true, &history, "b"), Standing::Failed);
        assert_eq!(standing_of(true, &history, "c"), Standing::Asks);
        assert_eq!(standing_of(true, &history, "new"), Standing::Fine, "one that has not run is not in trouble");
        assert_eq!(standing_of(false, &history, "b"), Standing::Off, "off is off, whatever it did");
    }

    const NOW: i64 = 1_760_000_000;

    fn entries(toml: &str) -> Vec<ScheduleConfig> {
        Config::parse(toml).unwrap().schedules.list
    }

    /// A run that the scheduler started on its own, at this time.
    fn on_time(id: u64, schedule: &str, started: i64) -> Run {
        Run { why: "schedule".into(), started, finished: Some(started + 1), ..run(id, schedule, Status::Done) }
    }

    /// Three schedules that run a command and never an agent: two are on, and one of those is every half hour.
    fn three() -> Vec<ScheduleConfig> {
        entries(
            r#"
            [[schedule]]
            name = "nightly"
            when = "every 2h"
            command = "true"
            [[schedule]]
            name = "often"
            when = "every 30m"
            command = "true"
            [[schedule]]
            name = "later"
            when = "every 1h"
            command = "true"
            enabled = false
            "#,
        )
    }

    fn said(under: &[(String, Tone)]) -> Vec<(&str, Tone)> {
        under.iter().map(|(text, tone)| (text.as_str(), *tone)).collect()
    }

    /// A command that runs every day at 03:00 on UTC, a clock that is the same on every computer.
    fn daily() -> ScheduleConfig {
        entries("[[schedule]]\nname = \"oops\"\nwhen = \"daily 03:00\"\ntz = \"UTC\"\ncommand = \"cargo test\"\nproject = \"~/proj\"\n").remove(0)
    }

    #[test]
    fn the_line_of_when_it_runs_is_the_time_and_the_next_one_and_never_what_it_starts() {
        // NOW is 08:53 on UTC, so the next 03:00 is tomorrow's.
        let line = timing_line(&daily(), &[], NOW);
        assert_eq!(line, "Every day at 03:00 \u{b7} next tomorrow 03:00");
        assert!(!line.contains("cargo test") && !line.contains("Runs "), "what it starts has a line of its own: {line}");
        assert!(!line.contains("(in "), "how long it is to the next time is told by the strip, and is not what makes the line long: {line}");
        let every = entries("[[schedule]]\nname = \"s\"\nwhen = \"every 2h\"\ncommand = \"git status -sb\"\n").remove(0);
        let line = timing_line(&every, &[], NOW);
        assert!(line.starts_with("Every 2 hours \u{b7} next ") && !line.contains("git status"), "{line}");
    }

    #[test]
    fn the_line_of_when_it_runs_says_off_and_due_now_after_the_dot_and_an_event_by_its_own_words() {
        let off = ScheduleConfig { enabled: false, ..daily() };
        assert_eq!(timing_line(&off, &[], NOW), "Every day at 03:00 \u{b7} off");
        // It ran on its own two days ago and nothing ran it since: it is overdue.
        let missed = [on_time(1, "oops", NOW - 2 * 86_400)];
        assert_eq!(timing_line(&daily(), &missed, NOW), "Every day at 03:00 \u{b7} due now");
        // An event has no next time to add to the words that say when it comes.
        let event = entries("[[schedule]]\nname = \"watch\"\nwhen = 'on file_changed \"src/**\"'\ncommand = \"true\"\n").remove(0);
        assert_eq!(timing_line(&event, &[], NOW), "When files that match src/** change and are quiet for 30 seconds");
        let off_event = ScheduleConfig { enabled: false, ..event };
        assert!(timing_line(&off_event, &[], NOW).ends_with(" \u{b7} off"), "an event that is off says so");
    }

    /// The failure of a run was in the row ("Last: Failed 3s ago: oops-3/run ended with code 3") and again in the first line under it
    /// when the history was opened.
    #[test]
    fn a_failure_is_told_once_in_the_row_and_not_again_in_the_first_line_of_the_history() {
        let failed = Run { note: Some("oops-3/run ended with code 3\nmore of it".into()), ..run(3, "oops", Status::Failed) };
        let row = last_words(std::slice::from_ref(&failed), "oops", NOW);
        assert!(row.starts_with("Failed ") && row.ends_with(": oops-3/run ended with code 3"), "{row}");
        let first = history_line(&failed, true, NOW);
        assert!(first.starts_with("Failed, ") && first.ends_with(", by hand") && !first.contains("ended with code 3"), "the row has the reason: {first}");
        // An older run is told in the history alone, so its line keeps what it said.
        let older = history_line(&failed, false, NOW);
        assert!(older.ends_with(": oops-3/run ended with code 3"), "{older}");
        // The row does not tell what a run that went well said, so the history does.
        let done = Run { note: Some("all 12 passed".into()), ..run(4, "oops", Status::Done) };
        assert!(!last_words(std::slice::from_ref(&done), "oops", NOW).contains("all 12 passed"));
        assert!(history_line(&done, true, NOW).ends_with(": all 12 passed"));
        // A run that said nothing has nothing to cut.
        let silent = run(5, "oops", Status::Failed);
        assert_eq!(history_line(&silent, true, NOW), history_words(&silent, NOW));
    }

    /// "run 3 of oops started" stayed in green under a row that already showed the run, failed, in red.
    #[test]
    fn the_green_line_of_a_run_that_began_goes_when_that_run_is_over_and_a_refusal_stays() {
        assert_eq!(run_told("run 3 of oops started"), Some(3));
        assert_eq!(run_told("Cursio's background server is not running"), None);
        assert_eq!(run_told("run x of oops started"), None);
        let said = Said { text: "run 3 of oops started".into(), wrong: false, run: run_told("run 3 of oops started") };
        assert!(said.stands(&[]), "the history does not have the run yet");
        assert!(said.stands(&[run(3, "oops", Status::Running)]), "it is going");
        for over in [Status::Done, Status::Failed, Status::TimedOut, Status::Skipped, Status::NeedsYou] {
            assert!(!said.stands(&[run(3, "oops", over)]), "{over:?}: the run is over, and the row says how it went");
        }
        assert!(said.stands(&[run(2, "oops", Status::Failed)]), "an older run that ended is not this one");
        let asking = Said { text: "Asking Cursio's background server".into(), wrong: false, run: None };
        let refused = Said { text: "Cursio's background server is not running".into(), wrong: true, run: None };
        assert!(asking.stands(&[run(3, "oops", Status::Failed)]) && refused.stands(&[run(3, "oops", Status::Failed)]), "these are told until the next press");
    }

    /// The lines that the reader of the config really writes for what it leaves out, one for each way an entry is wrong.
    fn refused(toml: &str) -> Refused {
        let problems = Config::parse(toml).unwrap().schedules.problems;
        assert_eq!(problems.len(), 1, "one entry is left out: {problems:?}");
        refused_words(&problems[0])
    }

    #[test]
    fn what_the_reader_left_out_is_a_name_and_a_sentence_that_begins_with_not_read_and_says_what_to_try() {
        let entry = |name: &str, when: &str, rest: &str| format!("[[schedule]]\nname = \"{name}\"\nwhen = \"{when}\"\n{rest}");
        for (toml, name, said) in [
            // The line of the page that was: `schedule "bad": when = "sometimes": column 1: `sometimes` does not start a schedule: every, daily, ...`
            (entry("bad", "sometimes", "command = \"true\"\n"), "bad", "Not read: \"sometimes\" is not a time. Try every 30m or weekdays 09:00."),
            (
                entry("slow", "every 30", "command = \"true\"\n"),
                "slow",
                "Not read: \"every 30\": a unit is missing: m for minutes, h for hours, d for days.",
            ),
            (entry("both", "every 1h", "command = \"true\"\nagent = \"claude\"\n"), "both", "Not read: it says a command and an agent: it starts the one or the other."),
            (
                entry("idle", "every 1h", ""),
                "idle",
                "Not read: it starts nothing: say `agent = \"claude\"`, or `command = \"...\"`.",
            ),
            (
                entry("far", "every 1h", "rig = \"duo\"\n"),
                "far",
                "Not read: this rule starts a rig, and rigs are gone: choose an agent or a command.",
            ),
            ("[[schedule]]\nwhen = \"every 1h\"\ncommand = \"true\"\n".to_string(), "Automation 1", "Not read: missing field `name`."),
            (
                format!("{}{}", entry("twin", "every 1h", "command = \"true\"\n"), entry("twin", "every 2h", "command = \"true\"\n")),
                "twin",
                "Not read: it is a second automation of that name.",
            ),
        ] {
            let told = refused(&toml);
            assert_eq!((told.name.as_str(), told.said.as_str()), (name, said), "{toml}");
            assert!(!told.said.contains("column") && !told.said.contains("schedule"), "the page has neither the reader's column nor its word: {}", told.said);
        }
        // A line of a shape that is not known is kept as it was, with the sentence's start before it.
        let odd = refused_words("`schedule` is not a list of [[schedule]] tables");
        assert_eq!((odd.name.as_str(), odd.said.as_str()), ("", "Not read: `schedule` is not a list of [[schedule]] tables."));
    }

    #[test]
    fn the_strip_counts_what_is_on_how_the_runs_went_and_which_is_due_first() {
        let history = [
            run(1, "nightly", Status::Done),
            run(2, "nightly", Status::Done),
            run(3, "often", Status::Failed),
            run(4, "often", Status::TimedOut),
            run(5, "often", Status::NeedsYou),
            run(6, "often", Status::Skipped),
        ];
        let [active, runs, next] = glance_of(&three(), 1, &history, NOW);
        assert_eq!((active.id, active.label, active.value.as_str()), ("active", "Active automations", "2 of 3"));
        assert_eq!(said(&active.under), [("1 off", Tone::Quiet), ("1 refused", Tone::Bad)]);
        assert_eq!((runs.id, runs.label, runs.value.as_str()), ("runs", "Runs", "6"));
        assert_eq!(said(&runs.under), [("2 ok", Tone::Good), ("2 failed", Tone::Bad)], "one that waits or was skipped is only in the total");
        // Nothing has been run on its own, so each is due its own time after now: the half hour is first, and the one that is off is not asked.
        assert_eq!((next.id, next.label, next.value.as_str()), ("next", "Next up", "in 30m"));
        assert_eq!(said(&next.under), [("often", Tone::Quiet)]);
        assert_eq!(
            glance_line(&[active, runs, next]),
            "Active automations 2 of 3 (1 off, 1 refused) | Runs 6 (2 ok, 2 failed) | Next up in 30m (often)"
        );
    }

    #[test]
    fn what_is_missed_is_due_now_and_one_that_is_off_is_not_next() {
        let missed = [on_time(1, "often", NOW - 7200)];
        let [.., next] = glance_of(&three(), 0, &missed, NOW);
        assert_eq!((next.value.as_str(), said(&next.under)), ("Due now", vec![("often", Tone::Quiet)]), "its half hour went by two hours ago");
        // Turned off, it is not asked, and what is left is not due for two hours.
        let off = entries("[[schedule]]\nname = \"often\"\nwhen = \"every 30m\"\ncommand = \"true\"\nenabled = false\n[[schedule]]\nname = \"rare\"\nwhen = \"every 2h\"\ncommand = \"true\"\n");
        let [.., next] = glance_of(&off, 0, &missed, NOW);
        assert_eq!((next.value.as_str(), said(&next.under)), ("in 2h", vec![("rare", Tone::Quiet)]));
    }

    #[test]
    fn a_page_of_events_or_of_schedules_that_are_off_has_nothing_next_and_says_why() {
        let events = entries("[[schedule]]\nname = \"watch\"\nwhen = 'on file_changed \"src/**\"'\ncommand = \"true\"\n");
        let [active, _, next] = glance_of(&events, 0, &[], NOW);
        assert_eq!((active.value.as_str(), said(&active.under)), ("1 of 1", vec![("all on", Tone::Good)]));
        assert_eq!((next.value.as_str(), said(&next.under)), ("Nothing due", vec![("starts on events only", Tone::Quiet)]));
        let off = entries("[[schedule]]\nname = \"often\"\nwhen = \"every 30m\"\ncommand = \"true\"\nenabled = false\n");
        let [active, _, next] = glance_of(&off, 0, &[], NOW);
        assert_eq!((active.value.as_str(), said(&active.under)), ("0 of 1", vec![("1 off", Tone::Quiet)]));
        assert_eq!((next.value.as_str(), said(&next.under)), ("Nothing due", vec![("nothing is on", Tone::Quiet)]));
    }

    #[test]
    fn a_page_with_nothing_on_it_yet_counts_zero_and_says_no_run_has_been() {
        let [active, runs, next] = glance_of(&[], 0, &[], NOW);
        assert_eq!((active.value.as_str(), runs.value.as_str(), next.value.as_str()), ("0 of 0", "0", "Nothing due"));
        assert!(active.under.is_empty(), "nothing is on, and nothing is off");
        assert_eq!(said(&runs.under), [("no runs yet", Tone::Quiet)]);
        // A run that went one way only does not paint the other way in a loud colour.
        let [_, runs, _] = glance_of(&three(), 0, &[run(1, "often", Status::Done)], NOW);
        assert_eq!(said(&runs.under), [("1 ok", Tone::Good), ("0 failed", Tone::Quiet)]);
    }
}
