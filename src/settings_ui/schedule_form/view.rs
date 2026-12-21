//! What the form of an Automation draws (`build171_automation_form_calm`): the card in the order a person thinks it (Name, What, Agent, When, Where and then
//! More options) and the foot that does not scroll away. The rules and what the form keeps are in `schedule_form.rs` (and the kinds of a time in
//! `schedule_when.rs`); this only draws a `Draft` and hands what is pressed back to it. Every control keeps the name a script knows it by (`schedule-form-*`).
//! What is wrong is a sentence under the field that it is about (`said_at`), and never a line beside the buttons.

use super::schedule_agents::{self, AgentChip};
use super::schedule_when::{Asked, DAYS, KINDS, WhenKind};
use super::*;
use gpui_kit::component::Selectable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};

/// How many of the known projects are chips under Where: the rest are reached by `Choose…` and by typing.
const PROJECT_CHIPS: usize = 6;
/// How wide the small fields of the time are: minutes, the time of day, a date and the files.
const MINUTES_WIDTH: f32 = 56.0;
const TIME_WIDTH: f32 = 76.0;
const DATE_WIDTH: f32 = 112.0;
const GLOB_WIDTH: f32 = 200.0;

impl SettingsView {
    /// The top of the page: the line that has the button that makes a schedule at its right, or the form once it is open. The form
    /// has a title of its own (New automation, or Change and the name), so the button that opened it is not drawn over it: that was the
    /// same words twice. At the left of the line is the one sentence of a page that has none ("Nothing runs on its own yet."), or the
    /// word over the list that is under it.
    pub(in crate::settings_ui) fn schedule_top(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let top = div().flex_none().flex().flex_col().gap(px(12.0));
        if self.schedules.form.open {
            return top.child(self.schedule_form(window, cx));
        }
        let empty = self.config.schedules.list.is_empty() && self.config.schedules.problems.is_empty();
        let left = if empty {
            named(
                div()
                    .flex_1()
                    .min_w_0()
                    .px(px(controls::MD))
                    .text_size(px(13.0))
                    .line_height(px(18.0))
                    .text_color(theme.text_dim)
                    .child(tr!(schedules::NOTHING_RUNS)),
                || "schedules-empty".to_string(),
            )
        } else {
            div().flex_1().min_w_0().child(super::super::rhythm::group_label(tr!("Your automations"), "", &theme))
        };
        // The button ends where the switches of the rows do: the room of one row at the right of it, as the title has at the left.
        top.child(named(
            div().flex().items_center().gap(px(12.0)).child(left).child(named(
                div().flex_none().pr(px(controls::MD)).child(named(
                    widgets::button("schedule-new", tr!("New automation"), Kind::Primary, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.schedule_new(window, cx))),
                    || "schedule-new".to_string(),
                )),
                || "schedule-head-end".to_string(),
            )),
            || "schedule-head".to_string(),
        ))
    }

    /// A chip of the form, one of a row of them: the projects of Where. A press does `press` and the chip of what is chosen is lit.
    fn schedule_chip(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        chosen: bool,
        name: String,
        press: impl Fn(&mut SettingsView, &mut Window, &mut Context<SettingsView>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        named(
            widgets::chip(id, label, chosen, self.theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.schedules.form.note = None;
                press(this, window, cx);
                cx.notify();
            })),
            move || name,
        )
        .into_any_element()
    }

    /// A choice of two words as the kit's track, as a setting of a page draws it (`choices`), for a form that holds the choice itself: `words` are what each word
    /// says and what a script calls it, a press or an arrow calls `set` with the place of the word, and the track is ONE stop of the Tab key.
    fn schedule_track(
        &self,
        id: &'static str,
        words: &[(&'static str, &'static str)],
        chosen: usize,
        set: impl Fn(&mut SettingsView, usize) + Clone + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let count = words.len();
        let said = words.iter().map(|&(label, probe)| controls::Word { label: SharedString::from(label), probe: probe.to_string(), tip: None }).collect();
        let (pressed, keyed) = (set.clone(), set);
        let this = cx.entity();
        let bar = controls::words_track(id, said, Some(chosen), theme, move |ix, _, cx| {
            this.update(cx, |this, cx| {
                this.schedules.form.note = None;
                pressed(this, ix);
                cx.notify();
            })
        });
        div()
            .flex_none()
            .child(self.stop_of(
                id,
                Form::Control.corner(),
                move |this, event, _, cx| {
                    let Some(to) = keys::choice_key(event.keystroke.key.as_str(), chosen, count, event.is_held) else {
                        return false;
                    };
                    if to != chosen {
                        this.schedules.form.note = None;
                        keyed(this, to);
                        cx.notify();
                    }
                    true
                },
                bar,
                cx,
            ))
            .into_any_element()
    }

    /// A pill under a field of the form, drawn as a button (a tone behind its words, which a chip does not have at rest). A click
    /// changes what is typed, by `change`, and puts the result in the fields; the pill of what is typed already is drawn as picked.
    fn schedule_pill(
        &self,
        id: (&'static str, usize),
        name: String,
        label: &'static str,
        chosen: bool,
        change: impl Fn(Draft) -> Draft + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        named(
            Button::new(id)
                .label(label)
                .with_size(Size::Small)
                .h(px(26.0))
                .px(px(10.0))
                .flex_none()
                .text_size(px(12.5))
                .secondary()
                .selected(chosen)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    let draft = change(this.schedules.form.draft(cx));
                    this.schedules.form.note = None;
                    this.schedules.form.fill(&draft, window, cx);
                    cx.notify();
                })),
            move || name,
        )
        .into_any_element()
    }

    /// The agents that are here, as the form offers them in its Agent: the list of the `+` menu (`catalogue::picking_order`, read as the Agents page
    /// has it), each with the program its card says starts it. Nothing for a form that runs a command, and nothing where no agent is here: the start
    /// line is all there is then, as it was.
    pub(in crate::settings_ui) fn schedule_agent_list(&self, draft: &Draft) -> Vec<AgentChip> {
        if draft.starts != Starts::Agent {
            return Vec::new();
        }
        let named = self.shown().default_chat_agent;
        schedule_agents::chips(self.catalogue_entries(), named.as_deref(), &|entry| self.catalogue_state(&entry.id))
    }

    /// One agent that is here, as a chip: its mark, its name and, fainter, where it stands (the words of the `+` menu). A press chooses the agent and writes NO
    /// field (`Draft::picking`): a start line that was typed for another agent is taken away, and the chip of the agent that runs is lit.
    fn schedule_agent_chip(&self, ix: usize, chip: &AgentChip, chosen: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let word = chip.word;
        let tile = 18.0;
        let mark = widgets::brand_tile(tile, crate::mark::auto_rgb(&chip.name), crate::chat_ui::agent_list::face_of(&chip.name), None, theme);
        named(
            Button::new(("schedule-form-agent-chip", ix))
                .with_size(Size::Small)
                .h(px(26.0))
                .pl(px(4.0))
                .pr(px(10.0))
                .gap(px(6.0))
                .flex_none()
                .text_size(px(12.5))
                .secondary()
                .selected(chosen)
                .child(mark)
                .child(div().max_w(px(150.0)).truncate().child(SharedString::from(chip.name.clone())))
                .child(div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(chip.state))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    let draft = this.schedules.form.draft(cx).picking(word);
                    this.schedules.form.note = None;
                    this.schedules.form.fill(&draft, window, cx);
                    cx.notify();
                })),
            move || format!("schedule-form-agent-chip-{word}"),
        )
        .into_any_element()
    }

    /// The chips of the open form, for tests and scripts: `agent chips: Claude Code (claude, Ready) | Codex (codex, Sign in, lit)`, the lit one being the
    /// agent that runs. Nothing while the form is shut, runs a command or has no agent to offer.
    pub(in crate::settings_ui) fn describe_agent_chips(&self, cx: &gpui_kit::App) -> String {
        let form = &self.schedules.form;
        if !form.open {
            return String::new();
        }
        let draft = form.draft(cx);
        let chips = self.schedule_agent_list(&draft);
        if chips.is_empty() {
            return String::new();
        }
        let told: Vec<String> = chips
            .iter()
            .map(|chip| format!("{} ({}, {}{})", chip.name, chip.word, chip.state, if schedule_agents::is_chosen(draft.agent_line(), chip) { ", lit" } else { "" }))
            .collect();
        format!("    agent chips: {}\n", told.join(" | "))
    }

    /// A group of the form with what it is called over it: the label stays when the group is filled, which the hint inside a field cannot do. The label stands on the
    /// left edge of the field's box (the form gives the groups their room, `schedule_form`), and scripts know it as `schedule-form-label-{key}`.
    fn schedule_label(&self, key: &'static str, label: &'static str) -> impl IntoElement {
        named(
            div().flex_none().text_size(px(13.0)).line_height(px(17.0)).font_weight(crate::theme::medium()).text_color(self.theme.text).child(label),
            move || format!("schedule-form-label-{key}"),
        )
    }

    /// One field with its label over it.
    fn schedule_labelled(&self, key: &'static str, label: &'static str, field: impl IntoElement) -> Div {
        div().flex().flex_col().gap(px(4.0)).min_w_0().child(self.schedule_label(key, label)).child(field)
    }

    /// A sentence under a field of the form (what a press on Save found wrong with it): red, in the room it has, and named for a script. Nothing is drawn
    /// where there is nothing to say.
    fn schedule_said(&self, probe: &'static str, at: Place) -> Option<AnyElement> {
        let said = self.schedules.form.said_at(at)?;
        Some(
            named(
                div()
                    .id(probe)
                    .flex_none()
                    .min_w_0()
                    .text_size(px(12.0))
                    .line_height(px(17.0))
                    .text_color(self.theme.danger)
                    .child(SharedString::from(said)),
                move || probe.to_string(),
            )
            .into_any_element(),
        )
    }

    /// The row that is under a group and keeps its height when it has nothing to say, so that the card does not jump as one types: a sentence of the
    /// group, in the colour of what it says.
    fn schedule_line(&self, probe: &'static str, said: Option<String>, color: Hsla) -> impl IntoElement {
        named(
            div()
                .id(probe)
                .flex_none()
                .flex()
                .items_center()
                .min_h(px(NOTE_HEIGHT))
                .text_size(px(12.0))
                .line_height(px(17.0))
                .text_color(color)
                .when_some(said, |line, said| line.child(SharedString::from(said))),
            move || probe.to_string(),
        )
    }

    /// Name, and under it what the Automation is for.
    fn schedule_name_group(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let form = &self.schedules.form;
        let refused = form.said_at(Place::Name).is_some();
        // The two fields are two groups: a label has the room of a group over it and the room of its own field under it, so that it is read as the head of the field under it and never as the foot of the one over it.
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::MD))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(controls::XS))
                    .child(self.schedule_labelled("name", tr!("Name"), self.text_box("schedule-form-name", &form.name, refused, window, cx)))
                    .children(self.schedule_said("schedule-form-name-note", Place::Name)),
            )
            // One line of what it is for, in the person's own words: nothing starts from it, and it is shown on the open row.
            .child(self.schedule_labelled("about", tr!("What it is for"), self.text_box("schedule-form-about", &form.about, false, window, cx)))
    }

    /// What it starts: an agent or a command as the kit's track, and under it the one field of that kind (what an agent is asked first, or the command), with
    /// the examples of commands under a command's field.
    fn schedule_what_group(&self, draft: &Draft, window: &Window, cx: &mut Context<Self>) -> Div {
        let form = &self.schedules.form;
        let words = [(tr!("An agent"), "schedule-form-starts-agent"), (tr!("A command"), "schedule-form-starts-command")];
        let track = self.schedule_track(
            "schedule-form-starts",
            &words,
            usize::from(form.starts == Starts::Command),
            |this, at| this.schedules.form.starts = if at == 0 { Starts::Agent } else { Starts::Command },
            cx,
        );
        let has_aims = QUICK_AIMS.iter().any(|(_, aim)| aim.is_for(&form.starts));
        let aims = div().flex().flex_wrap().items_center().gap(px(6.0)).children(
            QUICK_AIMS.iter().enumerate().filter(|(_, (_, aim))| aim.is_for(&form.starts)).map(|(ix, &(id, aim))| {
                let (name, chosen) = (format!("schedule-form-aim-{id}"), draft.aims_at(aim));
                self.schedule_pill(("schedule-form-aim", ix), name, aim.words(), chosen, move |draft| draft.aiming(aim), cx)
            }),
        );
        let asked = match form.starts {
            Starts::Agent => self.text_box("schedule-form-prompt", &form.prompt, false, window, cx),
            Starts::Command => self.text_box("schedule-form-command", &form.command, form.said_at(Place::Command).is_some(), window, cx),
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::XS))
            .child(self.schedule_label("what", tr!("What")))
            .child(div().flex().items_center().child(track))
            .child(asked)
            .children(self.schedule_said("schedule-form-command-note", Place::Command))
            .when(has_aims, |group| group.child(aims))
    }

    /// Which agent: the chips of the agents that are here. Where no agent is here the start line is what there is, in the place of the chips, with the line under
    /// it that says what no card names.
    fn schedule_agent_group(&self, draft: &Draft, chips: &[AgentChip], window: &Window, cx: &mut Context<Self>) -> Div {
        let form = &self.schedules.form;
        let group = div().flex_none().flex().flex_col().gap(px(controls::XS));
        if chips.is_empty() {
            let refused = form.said_at(Place::Agent).is_some();
            return group
                .child(self.schedule_labelled("agent", tr!("Agent"), self.text_box("schedule-form-agent", &form.agent, refused, window, cx)))
                .child(self.unknown_agent_line(draft))
                .children(self.schedule_said("schedule-form-agent-refusal", Place::Agent));
        }
        let chosen = |chip: &AgentChip| schedule_agents::is_chosen(draft.agent_line(), chip);
        group
            .child(self.schedule_label("agent", tr!("Agent")))
            .child(div().flex().flex_wrap().items_center().gap(px(6.0)).children(chips.iter().enumerate().map(|(ix, chip)| self.schedule_agent_chip(ix, chip, chosen(chip), cx))))
            .children(self.schedule_said("schedule-form-agent-refusal", Place::Agent))
    }

    /// The one line under the start line that keeps its room: it says something only of a word that no card names, and that the word is run as a command.
    fn unknown_agent_line(&self, draft: &Draft) -> Div {
        let theme = self.theme;
        div().flex_none().min_h(px(NOTE_HEIGHT)).when_some(agent_note(draft.agent_line()), |line, said| {
            line.child(named(
                div().id("schedule-form-agent-note").min_w_0().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(said),
                || "schedule-form-agent-note".to_string(),
            ))
        })
    }

    /// A field of the time, as wide as what goes in it, with a word before it: a number of minutes, the time of day, a date, the files. Its well is red while
    /// what is in it cannot be read.
    #[allow(clippy::too_many_arguments)]
    fn schedule_part(&self, before: &'static str, probe: &'static str, field: &Entity<Field>, width: f32, refused: bool, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.0))
            .when(!before.is_empty(), |part| part.child(div().text_size(px(12.5)).text_color(theme.text_dim).child(before)))
            .child(div().flex_none().w(px(width)).child(self.text_box(probe, field, refused, window, cx)))
    }

    /// When: the kind of time as a select, and beside it only the fields that kind needs (`schedule_when`), with one line under them: when it comes next in words
    /// (`Next: Mon 9 Nov, 09:00 (Moscow time)`), what an event is, or what is wrong, said at the part it is about.
    fn schedule_when_group(&self, draft: &Draft, card: &preview::Card, window: &Window, cx: &mut Context<Self>) -> Div {
        let (theme, form) = (self.theme, &self.schedules.form);
        let this = cx.entity();
        let options: Vec<SharedString> = KINDS.iter().map(|kind| SharedString::from(kind.words())).collect();
        let pick = move |at: usize, window: &mut Window, cx: &mut gpui_kit::App| {
            if let Some(kind) = KINDS.get(at).copied() {
                this.update(cx, |this, cx| this.schedule_pick_kind(kind, window, cx));
            }
        };
        let kind = controls::select("schedule-form-when-kind", options, Some(form.kind.index()), theme, pick)
            .within(self.scroll.bounds())
            .stop(self.stop("schedule-form-when-kind", cx));
        let line = form.when_line(draft, unix_now());
        let wrong_at = |asked: Asked| matches!(&line, WhenLine::Wrong(wrong) if wrong.at == asked);
        let word = |text: &'static str| div().flex_none().text_size(px(12.5)).text_color(theme.text_dim).child(text);
        let days = div().flex_none().flex().flex_wrap().items_center().gap(px(4.0)).children(DAYS.iter().enumerate().map(|(ix, &(slug, label))| {
            let chosen = form.days & (1 << ix) != 0;
            self.schedule_chip(("schedule-form-day", ix), tr!(label), chosen, format!("schedule-form-day-{slug}"), move |this, window, cx| this.schedule_toggle_day(ix, window, cx), cx)
        }));
        let parts = div().flex().flex_wrap().items_center().gap(px(8.0)).child(div().flex_none().child(kind));
        let parts = match form.kind {
            WhenKind::Minutes => parts
                .child(self.schedule_part("", "schedule-form-minutes", &form.minutes, MINUTES_WIDTH, wrong_at(Asked::Minutes), window, cx))
                .child(word(tr!("minutes"))),
            WhenKind::Hourly | WhenKind::Typed => parts,
            WhenKind::Daily | WhenKind::Weekdays => parts.child(self.schedule_part(tr!("at"), "schedule-form-time", &form.time, TIME_WIDTH, wrong_at(Asked::Time), window, cx)),
            WhenKind::SomeDays => parts.child(days).child(self.schedule_part(tr!("at"), "schedule-form-time", &form.time, TIME_WIDTH, wrong_at(Asked::Time), window, cx)),
            WhenKind::Once => parts
                .child(self.schedule_part(tr!("on"), "schedule-form-date", &form.date, DATE_WIDTH, wrong_at(Asked::Date), window, cx))
                .child(self.schedule_part(tr!("at"), "schedule-form-time", &form.time, TIME_WIDTH, wrong_at(Asked::Time), window, cx)),
            WhenKind::FileChange => parts.child(self.schedule_part("", "schedule-form-glob", &form.glob, GLOB_WIDTH, wrong_at(Asked::Glob), window, cx)),
        };
        // Under the parts: one line, which keeps its height so that the form does not jump as one types.
        let (said, color) = match line {
            WhenLine::Nothing => (None, theme.text_faint),
            WhenLine::Wrong(wrong) => (Some(wrong.text), theme.danger),
            // The runs under it tell the same moment first, with the clock that they are on: the line does not say it twice, and keeps its height.
            WhenLine::Next(_) if !card.times.is_empty() => (None, theme.ok),
            WhenLine::Next(said) | WhenLine::Event(said) => (Some(said), theme.ok),
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::XS))
            .child(self.schedule_label("when", tr!("When")))
            .child(parts)
            .child(self.schedule_line("schedule-form-when-check", said, color))
            .child(self.schedule_next_runs(card, form.kind))
            .children(self.schedule_drafted_rows(cx))
    }

    /// What a form that a message drafted asks under the runs to come, and holds besides its fields (`Drafted`): that the message gave no time that could be read, until a part of When is chosen; the clock that the times
    /// are on, as chips (this computer's, UTC, and the zone that the message named), with the words of the message where they named a zone that cannot be read; and, where the Thread is on another Computer, where the
    /// Automation runs. The change of an Automation that a message left a time unsettled in says so in the same line, and has no clock or Computer to choose: it keeps the ones it has. Nothing for a form that began
    /// any other way.
    fn schedule_drafted_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (theme, form) = (self.theme, &self.schedules.form);
        let mut rows: Vec<AnyElement> = Vec::new();
        if let Some(left) = form.time_left {
            rows.push(self.schedule_line("schedule-form-when-asks", Some(left.words()), theme.warn).into_any_element());
        }
        let Some(drafted) = &form.drafted else { return rows };
        let word = |text: &'static str| div().flex_none().text_size(px(12.5)).text_color(theme.text_dim).child(text);
        let is_utc = |name: &str| name.eq_ignore_ascii_case("utc");
        if drafted.time_asked {
            rows.push(self.schedule_line("schedule-form-when-asks", Some(tr!(TIME_ASKED).to_string()), theme.warn).into_any_element());
        }
        let mut clocks: Vec<AnyElement> = vec![
            self.schedule_chip(
                "schedule-form-clock-local",
                tr!("This computer"),
                drafted.tz.is_none() && drafted.unclear.is_none(),
                "schedule-form-clock-local".to_string(),
                |this, _, _| this.schedules.form.choose_clock(None),
                cx,
            ),
            self.schedule_chip(
                "schedule-form-clock-utc",
                tr!("UTC"),
                drafted.tz.as_deref().is_some_and(is_utc),
                "schedule-form-clock-utc".to_string(),
                |this, _, _| this.schedules.form.choose_clock(Some(crate::zone::Zone::utc().name().to_string())),
                cx,
            ),
        ];
        // The zone that the message named, where it is not one of the two that are always there.
        if let Some(name) = drafted.offered.clone().filter(|name| !is_utc(name)) {
            let chosen = drafted.tz.as_deref() == Some(name.as_str());
            let pressed = name.clone();
            clocks.push(self.schedule_chip(
                "schedule-form-clock-named",
                name,
                chosen,
                "schedule-form-clock-named".to_string(),
                move |this, _, _| this.schedules.form.choose_clock(Some(pressed.clone())),
                cx,
            ));
        }
        rows.push(div().flex().flex_wrap().items_center().gap(px(6.0)).child(word(tr!("Clock"))).children(clocks).into_any_element());
        if let Some(words) = &drafted.unclear {
            rows.push(self.schedule_line("schedule-form-clock-asks", Some(tr_f!("Choose the clock the times are on: the message says {words}", words = words)), theme.warn).into_any_element());
        }
        if let Some(thread) = drafted.thread_computer.clone() {
            let (here, there) = (drafted.computer.is_none(), drafted.computer.as_deref() == Some(thread.as_str()));
            let pressed = thread.clone();
            let chips = vec![
                self.schedule_chip(
                    "schedule-form-computer-local",
                    tr!("This computer"),
                    here,
                    "schedule-form-computer-local".to_string(),
                    |this, _, _| this.schedules.form.choose_computer(None),
                    cx,
                ),
                self.schedule_chip(
                    "schedule-form-computer-thread",
                    thread,
                    there,
                    "schedule-form-computer-thread".to_string(),
                    move |this, _, _| this.schedules.form.choose_computer(Some(pressed.clone())),
                    cx,
                ),
            ];
            rows.push(div().flex().flex_wrap().items_center().gap(px(6.0)).child(word(tr!("Computer"))).children(chips).into_any_element());
        }
        rows
    }

    /// What a form that a message drafted says before Save, apart from the runs to come and what a run starts (under When and Where): the exact words that every run gives the agent, whole up to a long cut, and what
    /// those words are and are not. The words are the person's message and are only ever asked of the agent: they are no command, and they choose neither the folder, the agent nor the Computer.
    fn schedule_review_group(&self, draft: &Draft) -> Option<Div> {
        let (theme, form) = (self.theme, &self.schedules.form);
        let drafted = form.drafted.as_ref()?;
        let mono = SharedString::from(self.config.font.family.clone());
        let fields = draft.fields();
        let (heading, text) = match draft.starts {
            Starts::Agent => (tr!("Every run asks the agent exactly this:"), fields.prompt),
            Starts::Command => (tr!("Every run runs exactly this command:"), fields.command),
        };
        let line = |probe: &'static str, said: String, color: Hsla| {
            named(
                div().id(probe).flex_none().min_w_0().text_size(px(12.0)).line_height(px(17.0)).text_color(color).child(SharedString::from(said)),
                move || probe.to_string(),
            )
        };
        let mut group = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::XS))
            .child(self.schedule_label("review", tr!("Before you save")))
            .child(line("schedule-form-review-head", heading.to_string(), theme.text_dim));
        match text {
            Some(text) => {
                let total = text.chars().count();
                let shown = if total > REVIEW_CHARS { format!("{}\u{2026}", crate::graphemes::head(&text, REVIEW_CHARS).trim_end()) } else { text };
                group = group.child(named(
                    div()
                        .id("schedule-form-review-text")
                        .flex_none()
                        .min_w_0()
                        .text_size(px(12.5))
                        .line_height(px(18.0))
                        .font_family(mono)
                        .text_color(theme.text)
                        .child(SharedString::from(shown)),
                    || "schedule-form-review-text".to_string(),
                ));
                if total > REVIEW_CHARS {
                    group = group.child(line("schedule-form-review-more", tr_n!(total - REVIEW_CHARS, "{n} more character is not shown here", "{n} more characters are not shown here"), theme.text_dim));
                }
            }
            None => group = group.child(line("schedule-form-review-text", tr!("Nothing: the agent is only started").to_string(), theme.text_dim)),
        }
        group = group.child(line("schedule-form-review-nobody", tr!("It will start by itself, with nobody at the keys").to_string(), theme.text_dim));
        group = group.child(line("schedule-form-review-untrusted", tr!(UNTRUSTED_WORDS).to_string(), theme.text_dim));
        if drafted.altered {
            group = group.child(line("schedule-form-review-altered", tr!(ALTERED_WORDS).to_string(), theme.warn));
        }
        Some(group)
    }

    /// What a Save found changed in the Automation after the form opened on it (`Meanwhile`), over what Save would change now: a line for each thing that the other change did, in the words of the lines of what changes, and that
    /// the form shows it as it is now with what the person typed on it, to be read before the next Save writes; or that it was taken out. The page is taken here when it is told (`bring_into_sight`). Nothing is drawn
    /// where no Save found it so.
    fn schedule_meanwhile_group(&self) -> Option<Div> {
        let (theme, meanwhile) = (self.theme, self.schedules.form.meanwhile.as_ref()?);
        let said = |color: Hsla, text: String| div().flex_none().min_w_0().text_size(px(12.0)).line_height(px(17.0)).text_color(color).child(SharedString::from(text));
        let mut group =
            div().relative().flex_none().flex().flex_col().gap(px(controls::XS)).child(self.schedule_label("meanwhile", tr!("Changed since you opened it")));
        match meanwhile {
            Meanwhile::Changed(lines) => {
                for (ix, line) in lines.iter().enumerate() {
                    group = group.child(named(said(theme.text, line.clone()).id(("schedule-form-meanwhile-line", ix)), move || format!("schedule-form-meanwhile-{ix}")));
                }
                let check = tr!("The form shows it as it is now, with what you typed on it. Check it, then save again.");
                group = group.child(named(said(theme.warn, check.to_string()).id("schedule-form-meanwhile-check"), || "schedule-form-meanwhile-check".to_string()));
            }
            Meanwhile::Gone => {
                let gone = tr!("It was taken out after this form was opened");
                group = group.child(named(said(theme.warn, gone.to_string()).id("schedule-form-meanwhile-gone"), || "schedule-form-meanwhile-gone".to_string()));
            }
        }
        Some(named(group, || MEANWHILE_ID.to_string()).children(self.bring_mark(MEANWHILE_ID)))
    }

    /// What Save would change in the Automation that the form was opened on, a line for each thing, against what the config has: `When: Every day at 09:00 → On weekdays at 07:30`. Nothing is drawn where nothing
    /// changes, and for an Automation that is new.
    fn schedule_changes_group(&self, card: &preview::Card) -> Option<Div> {
        if card.changes.is_empty() {
            return None;
        }
        let theme = self.theme;
        Some(
            div().flex_none().flex().flex_col().gap(px(controls::XS)).child(self.schedule_label("changes", tr!("What changes"))).children(card.changes.iter().enumerate().map(|(ix, change)| {
                named(
                    div().id(("schedule-form-change", ix)).flex_none().min_w_0().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text).child(SharedString::from(change.clone())),
                    move || format!("schedule-form-change-{ix}"),
                )
            })),
        )
    }

    /// The runs that are to come, as the scheduler will arm them (`schedule_form/preview.rs`): up to three times, each with the offset of its clock, under the name of that clock; or, where there
    /// are none, why. It keeps the height of the most that its kind of time can say (an event says one line, a moment one more), so that the form does not jump as one types and leaves no hole
    /// where a time can have no more than that. Words of a time that cannot be read have nothing to list and no room: the line under the time says what is wrong, and the room comes back with the
    /// runs once the time is put right.
    fn schedule_next_runs(&self, card: &preview::Card, kind: WhenKind) -> impl IntoElement {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let lines = match (card.why, kind) {
            (preview::Why::Unread, _) => 0,
            (_, WhenKind::FileChange) => 1,
            (_, WhenKind::Once) => 2,
            _ => 1 + preview::MOST,
        };
        named(
            div()
                .id("schedule-form-next")
                .flex_none()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .min_h(px((lines as f32 * (NOTE_HEIGHT + 1.0) - 1.0).max(0.0)))
                .text_size(px(12.0))
                .line_height(px(NOTE_HEIGHT))
                .when(!card.head.is_empty(), |next| {
                    next.child(div().text_color(if card.care { theme.warn } else { theme.text_dim }).child(SharedString::from(card.head.clone())))
                })
                .children(card.times.iter().map(|time| div().text_color(theme.ok).font_family(mono.clone()).child(SharedString::from(time.clone())))),
            || "schedule-form-next".to_string(),
        )
    }

    /// What a run would start, where and on which Computer, as the scheduler would read it: the agent or the command, the Computer (this one unless the entry names another) and the Folder.
    fn schedule_effective(&self, card: &preview::Card) -> impl IntoElement {
        let theme = self.theme;
        named(
            div()
                .id("schedule-form-effective")
                .flex_none()
                .min_w_0()
                .text_size(px(12.0))
                .line_height(px(NOTE_HEIGHT))
                .text_color(if card.trouble.is_some() { theme.warn } else { theme.text_dim })
                .child(SharedString::from(card.starts.join("  \u{b7}  "))),
            || "schedule-form-effective".to_string(),
        )
    }

    /// The projects that the window knows: the one in front, and the ones that were found in the folders that the settings name (the Projects page), each once, as
    /// the name that a chip says and the folder as it is typed. Two folders called alike are told apart by the folder above them, as in the choice of a Project at the top of a page.
    pub(in crate::settings_ui) fn schedule_projects(&self) -> Vec<(String, String)> {
        let home = crate::procinfo::home();
        let mut all: Vec<std::path::PathBuf> = Vec::new();
        if let Some(front) = &self.front {
            all.push(front.root.clone());
        }
        // A folder is once among the chips however it is spelled: the front tab has it as git says it (`C:/work/app`), and the folders that were found have it as the disk does (`C:\Work\App`).
        for found in self.roots_found.iter().flatten() {
            if !all.iter().any(|one| crate::os_fs::same_place(one, found)) {
                all.push(found.clone());
            }
        }
        all.truncate(PROJECT_CHIPS);
        let named: Vec<(String, String)> = all.into_iter().map(|root| (self.config.project_label(&root), projects::shown(&root, home.as_deref()))).collect();
        named
            .iter()
            .enumerate()
            .map(|(ix, (label, shown))| {
                let others: Vec<String> = named.iter().enumerate().filter(|(at, other)| *at != ix && other.0 == *label).map(|(_, other)| other.1.clone()).collect();
                if others.is_empty() {
                    (label.clone(), shown.clone())
                } else {
                    (format!("{label} \u{b7} {}", crate::settings_ui::project_scope::told_apart(shown, &others)), shown.clone())
                }
            })
            .collect()
    }

    /// Where: the projects that are known as chips, `Choose…`, and the folder as it is typed under them.
    fn schedule_where_group(&self, card: &preview::Card, window: &Window, cx: &mut Context<Self>) -> Div {
        let (theme, form) = (self.theme, &self.schedules.form);
        let typed = form.project.read(cx).text().trim().to_string();
        let chips: Vec<AnyElement> = self
            .schedule_projects()
            .into_iter()
            .enumerate()
            .map(|(ix, (label, shown))| {
                let chosen = !typed.is_empty() && typed == shown;
                let probe = format!("schedule-form-project-chip-{ix}");
                self.schedule_chip(("schedule-form-project-chip", ix), label, chosen, probe, move |this, window, cx| this.schedule_pick_project(&shown, window, cx), cx)
            })
            .collect();
        let choose = named(
            widgets::button("schedule-form-project-choose", tr!("Choose\u{2026}"), Kind::Quiet, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.schedule_choose_folder(window, cx))),
            || "schedule-form-project-choose".to_string(),
        );
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::XS))
            .child(self.schedule_label("where", tr!("Where")))
            .child(div().flex().flex_wrap().items_center().gap(px(6.0)).children(chips).child(choose))
            .child(self.text_box("schedule-form-project", &form.project, false, window, cx))
            .child(self.schedule_effective(card))
    }

    /// The card of the form: what it asks, in the order a person thinks it, and, under "More options", the rest. The foot is not here: it does not scroll
    /// (`schedule_foot`).
    fn schedule_form(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let form = &self.schedules.form;
        let draft = form.draft(cx);
        let title = match &form.editing {
            Some(name) => tr_f!("Change {name}", name = name),
            None => tr!("New automation").to_string(),
        };
        let chips = self.schedule_agent_list(&draft);

        // "More options": what a person leaves as it is until there is a reason. A press opens it under itself.
        let more_open = form.more;
        let more = named(
            div()
                .id("schedule-form-more")
                .flex_none()
                .flex()
                .items_center()
                .gap(px(controls::XS))
                .px(px(controls::MD))
                .h(px(controls::ROW))
                .cursor_pointer()
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.schedule_toggle_more(window, cx)))
                .child(div().text_size(px(12.5)).text_color(theme.text_dim).child(tr!("More options")))
                .child(glyph(if more_open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, controls::ICON, theme.text_faint)),
            || "schedule-form-more".to_string(),
        );
        let card = self.schedule_card(&draft, unix_now());
        let typed_wrong = matches!(form.when_line(&draft, unix_now()), WhenLine::Wrong(wrong) if wrong.at == Asked::Typed);
        let options = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .px(px(controls::MD))
            // The start line, for flags (`claude --model opus`), is here where chips choose the agent; where none is here it is in the place of the chips.
            .when(form.starts == Starts::Agent && !chips.is_empty(), |options| {
                options
                    .child(self.schedule_labelled("start-line", tr!("Start line"), self.text_box("schedule-form-agent", &form.agent, false, window, cx)))
                    .child(self.unknown_agent_line(&draft))
            })
            // The words of the time as the language says them: what a kind writes is here, and what is typed here is read back into a kind, or stays as it
            // was typed (`every 2h`, two times a day, a cron line).
            .child(self.schedule_labelled("typed-when", tr!("Type it yourself"), self.text_box("schedule-form-when", &form.when, typed_wrong, window, cx)))
            .child(named(
                div()
                    .id("schedule-form-overlap")
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .child(div().text_size(px(12.0)).text_color(theme.text_dim).child(tr!(OVERLAP_ASK)))
                    .child(self.schedule_track(
                        "schedule-form-overlap-track",
                        &[(tr!("Skip"), "schedule-form-overlap-skip"), (tr!("Wait"), "schedule-form-overlap-queue")],
                        usize::from(form.queue),
                        |this, at| this.schedules.form.queue = at == 1,
                        cx,
                    )),
                || "schedule-form-overlap".to_string(),
            ))
            // The free check: a program that is asked before each run that starts by itself, and the run goes on only if it prints something.
            .child(self.schedule_labelled("check", tr!("Check first"), self.text_box("schedule-form-check", &form.check, false, window, cx)))
            .child(named(
                div().id("schedule-form-check-note").flex_none().min_w_0().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(tr!(CHECK_NOTE)),
                || "schedule-form-check-note".to_string(),
            ));

        named(
            div()
                .id("schedule-form")
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(controls::MD))
                .child(controls::settings_section_header(title, "", &theme))
                // The groups have ONE room at each side, the heading's own: the labels, the notes and the boxes all begin on the left edge of the heading's words, as the controls of the other pages
                // begin where their text does.
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_col()
                        .gap(px(controls::MD))
                        .px(px(controls::MD))
                        .child(self.schedule_name_group(window, cx))
                        .child(self.schedule_what_group(&draft, window, cx))
                        .when(form.starts == Starts::Agent, |groups| groups.child(self.schedule_agent_group(&draft, &chips, window, cx)))
                        .child(self.schedule_when_group(&draft, &card, window, cx))
                        .child(self.schedule_where_group(&card, window, cx))
                        .children(self.schedule_review_group(&draft))
                        .children(self.schedule_meanwhile_group())
                        .children(self.schedule_changes_group(&card)),
                )
                .child(more)
                .when(more_open, |card| card.child(options)),
            || "schedule-form".to_string(),
        )
    }

    /// The foot of the form: Save and Cancel. It is under the page and not in it, so it stays where it is however far the form is scrolled, and with More
    /// options open or the window at 410 points it is still the last thing a person sees. What was wrong is under its field, never beside these. Nothing while
    /// the form is shut. It stands outside the scroller, so it takes the side room that the rows have in a window wider than the column (`extra`, `calm::side_room`).
    pub(in crate::settings_ui) fn schedule_foot(&self, extra: f32, cx: &mut Context<Self>) -> Option<Div> {
        let form = &self.schedules.form;
        if !form.open {
            return None;
        }
        let theme = self.theme;
        let ready = form.draft(cx).refusal_as_of(&self.other_schedules(), &form.zone, unix_now()).is_none() && form.still_asked().is_none();
        // Save and Cancel; or, after a way out was pressed while words were in the form that no Save has kept, the question and its two answers (the sheet of the theme asks the same way).
        let buttons: Vec<AnyElement> = if form.leaving {
            vec![
                div()
                    .text_size(px(12.5))
                    .line_height(px(18.0))
                    .text_color(theme.text)
                    .child(SharedString::from(tr!("Discard what you typed?")))
                    .into_any_element(),
                named(
                    controls::destructive_button("schedule-form-discard", tr!("Discard"), false, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.schedule_close_form(window, cx))),
                    || "schedule-form-discard".to_string(),
                )
                .into_any_element(),
                named(
                    widgets::button("schedule-form-keep", tr!("Keep editing"), Kind::Primary, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.schedule_keep_editing(cx))),
                    || "schedule-form-keep".to_string(),
                )
                .into_any_element(),
            ]
        } else {
            vec![
                named(
                    widgets::button("schedule-form-save", tr!("Save automation"), if ready { Kind::Primary } else { Kind::Secondary }, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.schedule_submit(window, cx))),
                    || "schedule-form-save".to_string(),
                )
                .into_any_element(),
                named(
                    widgets::button("schedule-form-cancel", tr!("Cancel"), Kind::Quiet, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.schedule_cancel(window, cx))),
                    || "schedule-form-cancel".to_string(),
                )
                .into_any_element(),
            ]
        };
        Some(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .child(design::divider(&theme, Tone::Raised))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.0))
                        // The edge of the form's own text and boxes (the page's side room, the room that a window wider than the column leaves, and the room of a card's inside), so that Save stands
                        // under the boxes it saves.
                        .px(px(controls::XL + controls::MD + extra))
                        .py(px(controls::MD))
                        .children(buttons),
                ),
        )
    }
}
