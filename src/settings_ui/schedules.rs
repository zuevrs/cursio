//! The Schedules page of the settings: "New schedule" at the top (the form is `schedule_form.rs`), over a strip of three
//! figures (what is on, how the runs went, what is due first), a row for each schedule of the config, with what the person can
//! do to it (switch it, run it now, see how its runs went, change it, delete it), the ones the config's reader refused with
//! what is wrong with them, and, when there is none, a line about what a schedule is and four to start from. The file is still
//! one click away: the form writes the keys it knows, and the rest is said there.

use super::schedule_form::{ScheduleForm, TEMPLATES, Template};
use super::*;
use crate::config::ScheduleConfig;
use crate::runs::{self, Run, Status};
use crate::schedule_cmd::next_due;
use crate::schedule_words::{history_of, history_words, last_words, next_words, unix_now, what_words, when_words};
use crate::scheduler::span;
use std::time::Duration;

/// How often the history is read again while the page is open.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// How many runs of a schedule its history shows.
const MOST_HISTORY: usize = 6;

/// What the search of the settings finds the strip and the templates by, besides their words over them.
const GLANCE_WORDS: &str = "schedules automations active runs ok failed next up due count";
const TEMPLATE_WORDS: &str = "schedules templates template start example morning triage nightly test sweep repo health check weekly changelog";

/// What the page keeps besides the config.
pub(super) struct Extras {
    /// What the schedules of this computer did, as the history file had it when it was last read.
    history: Vec<Run>,
    /// The schedule whose history is shown under its row.
    open: Option<String>,
    /// What was said when a schedule was asked to run now: the words, and whether it went wrong.
    said: HashMap<String, (String, bool)>,
    /// The schedules that were asked to run and have not been answered.
    asking: HashSet<String>,
    /// Reads the history again now and then while the page is open.
    watching: Option<Task<()>>,
    /// The form that makes and changes a schedule.
    pub(super) form: ScheduleForm,
}

impl Extras {
    pub(super) fn new(theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Extras {
        Extras {
            history: runs::load(&runs::path()),
            open: None,
            said: HashMap::new(),
            asking: HashSet::new(),
            watching: None,
            form: ScheduleForm::new(theme, window, cx),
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
        Some((at, name)) => (format!("in {}", span(at - now)), name),
        None if on > 0 => ("None scheduled".to_string(), "starts on events only"),
        None => ("None scheduled".to_string(), "nothing is on"),
    };

    [
        Glance { id: "active", label: "Active Automations", value: format!("{on} of {}", schedules.len()), under: active },
        Glance { id: "runs", label: "Runs", value: history.len().to_string(), under: ran },
        Glance { id: "next", label: "Next Up", value, under: vec![(under.to_string(), Tone::Quiet)] },
    ]
}

/// The strip as a line, for tests and scripts: "Active Automations 2 of 3 (1 off) | Runs 5 (2 ok, 1 failed) | Next Up in 30m (often)".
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
        self.schedules.said.insert(name.to_string(), ("Asking the session server".to_string(), false));
        cx.notify();
        let asked = name.to_string();
        cx.spawn(async move |this, cx| {
            let name = asked.clone();
            let answer = cx.background_executor().spawn(async move { crate::schedule_cmd::ask_to_run(&asked) }).await;
            let _ = this.update(cx, |this, cx| {
                this.schedules.asking.remove(&name);
                let said = match answer {
                    Ok(text) => (text, false),
                    Err(why) => (why, true),
                };
                this.schedules.said.insert(name, said);
                this.schedules.history = runs::load(&runs::path());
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

    /// What is on the page: the button that makes a schedule (and its form), then the strip of figures and the list, or what a
    /// schedule is and the templates to start from.
    pub(super) fn schedule_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let words = "schedules schedule run runs every daily weekly cron when time timer automatic repeat history job inbox new add edit delete";
        let schedules = &self.config.schedules;
        let top = Item::Block { label: "New schedule", words, body: self.schedule_top(window, cx).into_any_element() };
        if schedules.list.is_empty() && schedules.problems.is_empty() {
            let mut items = vec![top, Item::Block { label: "No schedules yet", words, body: self.no_schedules(cx).into_any_element() }];
            // A card opens the form, so with the form open there is nothing left to pick from.
            if !self.schedules.form.open {
                let body = self.schedule_templates(cx).into_any_element();
                items.push(Item::Block { label: "Start from a template", words: TEMPLATE_WORDS, body });
            }
            return items;
        }
        // The strip is under the form and not over it: the form is what a person came to the page for, and stays where it was.
        vec![
            top,
            Item::Block { label: "Schedules at a glance", words: GLANCE_WORDS, body: self.schedule_glance().into_any_element() },
            Item::Block { label: "Your schedules", words, body: self.schedule_list(cx).into_any_element() },
            Item::Block { label: "Schedules are written in the config file", words, body: self.schedule_file_line(cx).into_any_element() },
        ]
    }

    /// The strip over the list: three cards of one width, side by side, whatever their words come to.
    fn schedule_glance(&self) -> Div {
        let theme = self.theme;
        let cards = glance_of(&self.config.schedules.list, self.config.schedules.problems.len(), &self.schedules.history, unix_now());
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
                    .px(px(controls::CARD_PAD))
                    .py(px(controls::MD))
                    .rounded(px(controls::RADIUS_CARD))
                    .border_1()
                    .border_color(theme.card_border)
                    .bg(theme.card)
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
            .child(self.block_title("Start from a template", "Pick one to fill in the form with it. Nothing is saved until you save it."))
            .children(rows)
    }

    /// A card of the templates: what it is, when it runs and what it starts, and what that is for. A click opens the form with it.
    fn template_card(&self, ix: usize, template: &Template, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let id = template.id;
        let line = |color: Hsla| div().text_size(px(12.0)).line_height(px(17.0)).text_color(color);
        let meta = format!("{} \u{b7} {}", when_words(template.when), template.aim.words());
        named(
            div()
                .id(("schedule-template", ix))
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(controls::XS))
                .p(px(controls::MD))
                .rounded(px(controls::RADIUS_CARD))
                .border_1()
                .border_color(theme.card_border)
                .bg(theme.card)
                .cursor_pointer()
                .hover(move |style| style.bg(controls::hover_fill(&theme)))
                .active(move |style| style.bg(controls::pressed_fill(&theme)))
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
            .child(self.caption("No schedules yet"))
            .child(
                div()
                    .text_size(px(13.0))
                    .line_height(px(19.0))
                    .text_color(self.theme.text)
                    .child("A schedule starts a rig, an agent or a command by itself, at a time or when something happens, and the inbox tells you how it went."),
            )
            // In a row of its own, so that it is the size of its words and not the width of the page.
            .child(div().flex().child(self.open_file_button(cx)))
    }

    /// Under the list: where the schedules are written, and a way to the file.
    fn schedule_file_line(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(div().flex_1().min_w_0().text_size(px(12.0)).line_height(px(17.0)).text_color(self.theme.text_dim).child(
                "A schedule is a [[schedule]] in the config file. The form writes the keys it knows; a time zone, a rig and how long a run may take are said in the file, and stay as they are when a schedule is changed here.",
            ))
            .child(self.open_file_button(cx))
    }

    /// The way to the file is a second choice now: the page's first is "New schedule".
    fn open_file_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        named(
            widgets::button("schedules-open-config", "Open the config file", Kind::Secondary, self.theme)
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::OpenFile))),
            || "schedules-open-config".to_string(),
        )
    }

    /// A row for each schedule the config has, and one for each that its reader refused.
    fn schedule_list(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let now = unix_now();
        let history = &self.schedules.history;
        let mut rows: Vec<Div> = Vec::new();
        for (ix, schedule) in self.config.schedules.list.iter().enumerate() {
            let n = ix + 1;
            let name = schedule.name.clone();
            let standing = standing_of(schedule.enabled, history, &name);
            let asking = self.schedules.asking.contains(&name);
            let open = self.schedules.open.as_deref() == Some(name.as_str());
            let said = self.schedules.said.get(&name).cloned();
            let (run_name, history_name, switch_name) = (name.clone(), name.clone(), name.clone());
            let (edit, delete) = self.schedule_row_buttons(ix, &name, cx);
            let dot = match standing {
                Standing::Off => div().size(px(8.0)).flex_none().rounded_full().border_1().border_color(theme.text_faint),
                Standing::Fine => widgets::dot(theme.ok, 8.0),
                Standing::Asks => widgets::dot(theme.waiting, 8.0),
                Standing::Failed => widgets::dot(theme.danger, 8.0),
                Standing::Going => widgets::dot(theme.accent, 8.0),
            };
            let line = |text: String, color: Hsla| {
                div().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(12.0)).line_height(px(17.0)).text_color(color).child(SharedString::from(text))
            };
            let when = format!("{} \u{b7} {}", when_words(&schedule.when), what_words(schedule));
            let next = format!("Next: {}", next_words(schedule, history, now));
            let last = format!("Last: {}", last_words(history, &name, now));
            let runs_shown = history_of(history, &name, MOST_HISTORY);
            rows.push(
                div()
                    .flex_none()
                    .px(px(14.0))
                    .py(px(10.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .min_h(px(32.0))
                            // The dot is at the name, whatever the lines under it come to.
                            .child(div().self_start().mt(px(6.0)).child(dot))
                            .child(
                                div()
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
                                    .child(line(when, theme.text_dim))
                                    .child(line(next, theme.text_dim))
                                    // How it last went is what a person looks for, and a reason is long: it wraps, it is not cut.
                                    .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(last))),
                            )
                            .child(named(
                                widgets::button(("schedule-run", ix), "Run now", Kind::Secondary, theme)
                                    .when(asking, |button| button.opacity(0.5))
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.run_schedule_now(&run_name, cx))),
                                move || format!("schedule-run-{n}"),
                            ))
                            .child(named(
                                widgets::button(
                                    ("schedule-history", ix),
                                    if open { "Hide history" } else { "Show history" },
                                    if open { Kind::Primary } else { Kind::Secondary },
                                    theme,
                                )
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.show_schedule_history(&history_name, cx))),
                                move || format!("schedule-history-{n}"),
                            ))
                            .child(edit)
                            .child(delete)
                            .child(self.switch_for(
                                ("schedule-on", ix),
                                format!("schedule-switch-{n}"),
                                schedule.enabled,
                                move |on| Pick::ScheduleEnabled(switch_name.clone(), on),
                                cx,
                            )),
                    )
                    .when_some(said, |column, (text, wrong)| {
                        column.child(
                            div()
                                .pl(px(18.0))
                                .text_size(px(12.0))
                                .line_height(px(17.0))
                                .text_color(if wrong { theme.danger } else { theme.ok })
                                .child(SharedString::from(text)),
                        )
                    })
                    .when(open, |column| {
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
                                .children(runs_shown.iter().map(|run| div().child(SharedString::from(history_words(run, now))))),
                        )
                    }),
            );
        }
        // What the reader of the config refused: each one with what is wrong with it, so that it is not lost without a word.
        for (ix, problem) in self.config.schedules.problems.iter().enumerate() {
            let n = ix + 1;
            rows.push(
                div()
                    .flex_none()
                    .px(px(14.0))
                    .py(px(10.0))
                    .flex()
                    .items_start()
                    .gap(px(10.0))
                    .child(div().mt(px(5.0)).child(widgets::dot(theme.danger, 8.0)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                named(
                                    div().id(("schedule-refused", ix)).text_size(px(13.0)).line_height(px(18.0)).text_color(theme.danger),
                                    move || format!("schedule-refused-{n}"),
                                )
                                .child(SharedString::from(problem.clone())),
                            )
                            .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child("It is not run until the file is mended")),
                    ),
            );
        }
        div().flex_none().flex().flex_col().gap(px(8.0)).child(self.caption("Your schedules")).child(self.list_card(rows))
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
                self.schedules.said.get(&schedule.name).map_or(String::new(), |(text, wrong)| format!(" | said {text:?}{}", if *wrong { " (wrong)" } else { "" })),
            ));
        }
        for problem in &self.config.schedules.problems {
            out.push_str(&format!("    refused: {problem}\n"));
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
        assert_eq!((active.id, active.label, active.value.as_str()), ("active", "Active Automations", "2 of 3"));
        assert_eq!(said(&active.under), [("1 off", Tone::Quiet), ("1 refused", Tone::Bad)]);
        assert_eq!((runs.id, runs.label, runs.value.as_str()), ("runs", "Runs", "6"));
        assert_eq!(said(&runs.under), [("2 ok", Tone::Good), ("2 failed", Tone::Bad)], "one that waits or was skipped is only in the total");
        // Nothing has been run on its own, so each is due its own time after now: the half hour is first, and the one that is off is not asked.
        assert_eq!((next.id, next.label, next.value.as_str()), ("next", "Next Up", "in 30m"));
        assert_eq!(said(&next.under), [("often", Tone::Quiet)]);
        assert_eq!(
            glance_line(&[active, runs, next]),
            "Active Automations 2 of 3 (1 off, 1 refused) | Runs 6 (2 ok, 2 failed) | Next Up in 30m (often)"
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
        assert_eq!((next.value.as_str(), said(&next.under)), ("None scheduled", vec![("starts on events only", Tone::Quiet)]));
        let off = entries("[[schedule]]\nname = \"often\"\nwhen = \"every 30m\"\ncommand = \"true\"\nenabled = false\n");
        let [active, _, next] = glance_of(&off, 0, &[], NOW);
        assert_eq!((active.value.as_str(), said(&active.under)), ("0 of 1", vec![("1 off", Tone::Quiet)]));
        assert_eq!((next.value.as_str(), said(&next.under)), ("None scheduled", vec![("nothing is on", Tone::Quiet)]));
    }

    #[test]
    fn a_page_with_nothing_on_it_yet_counts_zero_and_says_no_run_has_been() {
        let [active, runs, next] = glance_of(&[], 0, &[], NOW);
        assert_eq!((active.value.as_str(), runs.value.as_str(), next.value.as_str()), ("0 of 0", "0", "None scheduled"));
        assert!(active.under.is_empty(), "nothing is on, and nothing is off");
        assert_eq!(said(&runs.under), [("no runs yet", Tone::Quiet)]);
        // A run that went one way only does not paint the other way in a loud colour.
        let [_, runs, _] = glance_of(&three(), 0, &[run(1, "often", Status::Done)], NOW);
        assert_eq!(said(&runs.under), [("1 ok", Tone::Good), ("0 failed", Tone::Quiet)]);
    }
}
