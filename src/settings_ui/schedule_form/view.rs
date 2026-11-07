//! What the form of an Automation draws (`build171_automation_form_calm`): the card in the order a person thinks it (Name, What, Agent, When, Where and then
//! More options) and the foot that does not scroll away. The rules and what the form keeps are in `schedule_form.rs`; this only draws a `Draft` and hands what
//! is pressed back to it. Every control keeps the name a script knows it by (`schedule-form-*`).

use super::schedule_agents::{self, AgentChip};
use super::*;
use gpui_kit::component::Selectable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};

/// How many of the known projects are chips under Where: the rest are reached by `Choose…` and by typing.
const PROJECT_CHIPS: usize = 6;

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
                    .child(schedules::NOTHING_RUNS),
                || "schedules-empty".to_string(),
            )
        } else {
            div().flex_1().min_w_0().child(self.block_title("Your automations", ""))
        };
        // The button ends where the switches of the rows do: the room of one row at the right of it, as the title has at the left.
        top.child(named(
            div().flex().items_center().gap(px(12.0)).child(left).child(named(
                div().flex_none().pr(px(controls::MD)).child(named(
                    widgets::button("schedule-new", "New automation", Kind::Primary, theme)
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
        let tabs = words.iter().map(|&(label, probe)| named(Tab::new().label(label), move || probe.to_string()));
        let count = words.len();
        let (pressed, keyed) = (set.clone(), set);
        let (glass, rim) = (self.theme.glass, self.theme.glass_fills.rim);
        let bar = TabBar::new(id)
            .segmented()
            .with_size(Size::Small)
            .when(glass, |bar| bar.border_1().border_color(rim))
            .selected_index(chosen)
            .on_click(cx.listener(move |this, ix: &usize, _, cx| {
                this.schedules.form.note = None;
                pressed(this, *ix);
                cx.notify();
            }))
            .children(tabs);
        div()
            .flex_none()
            .child(self.stop_of(
                id,
                controls::RADIUS_CARD,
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
        let mark = widgets::brand_tile(tile, widgets::tile_corner(tile), crate::mark::auto_rgb(&chip.name), crate::chat_ui::agent_list::face_of(&chip.name), None, theme);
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

    /// A group of the form with what it is called over it: the label stays when the group is filled, which the hint inside a field cannot do. The label is lined up with
    /// the words in the field, and scripts know it as `schedule-form-label-{key}`.
    fn schedule_label(&self, key: &'static str, label: &'static str) -> impl IntoElement {
        named(
            div().flex_none().px(px(controls::MD)).text_size(px(12.0)).line_height(px(17.0)).text_color(self.theme.text_dim).child(label),
            move || format!("schedule-form-label-{key}"),
        )
    }

    /// One field with its label over it.
    fn schedule_labelled(&self, key: &'static str, label: &'static str, field: impl IntoElement) -> Div {
        div().flex().flex_col().gap(px(4.0)).min_w_0().child(self.schedule_label(key, label)).child(field)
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
                .px(px(controls::MD))
                .text_size(px(12.0))
                .line_height(px(17.0))
                .text_color(color)
                .when_some(said, |line, said| line.child(SharedString::from(said))),
            move || probe.to_string(),
        )
    }

    /// Name.
    fn schedule_name_group(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let form = &self.schedules.form;
        self.schedule_labelled("name", "Name", self.text_box("schedule-form-name", &form.name, false, window, cx)).flex_none().w(px(FORM_NAME))
    }

    /// What it starts: an agent or a command as the kit's track, and under it the one field of that kind (what an agent is asked first, or the command), with
    /// the examples of commands under a command's field.
    fn schedule_what_group(&self, draft: &Draft, window: &Window, cx: &mut Context<Self>) -> Div {
        let form = &self.schedules.form;
        let words = [("An agent", "schedule-form-starts-agent"), ("A command", "schedule-form-starts-command")];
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
            Starts::Command => self.text_box("schedule-form-command", &form.command, false, window, cx),
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::XS))
            .child(self.schedule_label("what", "What"))
            .child(div().flex().items_center().child(track))
            .child(asked)
            .when(has_aims, |group| group.child(aims))
    }

    /// Which agent: the chips of the agents that are here. Where no agent is here the start line is what there is, in the place of the chips, with the line under
    /// it that says what no card names.
    fn schedule_agent_group(&self, draft: &Draft, chips: &[AgentChip], window: &Window, cx: &mut Context<Self>) -> Div {
        let form = &self.schedules.form;
        let group = div().flex_none().flex().flex_col().gap(px(controls::XS));
        if chips.is_empty() {
            return group
                .child(self.schedule_labelled("agent", "Agent", self.text_box("schedule-form-agent", &form.agent, false, window, cx)).flex_none().w(px(FORM_NAME)))
                .child(self.unknown_agent_line(draft));
        }
        let chosen = |chip: &AgentChip| schedule_agents::is_chosen(draft.agent_line(), chip);
        group
            .child(self.schedule_label("agent", "Agent"))
            .child(div().flex().flex_wrap().items_center().gap(px(6.0)).children(chips.iter().enumerate().map(|(ix, chip)| self.schedule_agent_chip(ix, chip, chosen(chip), cx))))
    }

    /// The one line under the start line that keeps its room: it says something only of a word that no card names, and that the word is run as a command.
    fn unknown_agent_line(&self, draft: &Draft) -> Div {
        let theme = self.theme;
        div().flex_none().min_h(px(NOTE_HEIGHT)).when_some(agent_note(draft.agent_line()), |line, said| {
            line.child(named(
                div().id("schedule-form-agent-note").min_w_0().px(px(controls::MD)).text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(said),
                || "schedule-form-agent-note".to_string(),
            ))
        })
    }

    /// When: the field for the time, the times that one click writes under it, and one line (when it comes next, what an event is, or what is wrong).
    fn schedule_when_group(&self, draft: &Draft, window: &Window, cx: &mut Context<Self>) -> Div {
        let (theme, form) = (self.theme, &self.schedules.form);
        let check = check_when(&draft.when, &form.zone, unix_now());
        let times = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.0))
            .children(QUICK_TIMES.iter().enumerate().map(|(ix, &(id, label, when))| {
                let (name, chosen) = (format!("schedule-form-time-{id}"), draft.when.trim() == when);
                self.schedule_pill(("schedule-form-time", ix), name, label, chosen, move |draft| draft.at(when), cx)
            }))
            // One moment, once: tomorrow at nine to begin with, written as the words the person changes (the date is the one thing that no
            // fixed pill can hold).
            .child({
                let once = once_when(&form.zone, unix_now());
                self.schedule_pill(("schedule-form-time", QUICK_TIMES.len()), "schedule-form-time-once".to_string(), "Once", is_a_moment(&draft.when), move |draft| draft.at(&once), cx)
            });
        // Under the time: one line. It says when it comes next, what an event is, or what is wrong with it, and nothing while nothing is typed (the field's own hint
        // and the pills are the examples).
        let (said, color) = match &check {
            WhenCheck::Empty => (None, theme.text_faint),
            WhenCheck::Wrong(why) => (Some(why.clone()), theme.danger),
            WhenCheck::Event(words) => (Some(words.clone()), theme.ok),
            WhenCheck::Times(times) => (times.first().map(|first| format!("Next: {first}")), theme.ok),
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::XS))
            .child(self.schedule_label("when", "When"))
            .child(self.text_box("schedule-form-when", &form.when, matches!(check, WhenCheck::Wrong(_)), window, cx))
            .child(times)
            .child(self.schedule_line("schedule-form-when-check", said, color))
    }

    /// The projects that the window knows: the one in front, and the ones that were found in the folders that the settings name (the Projects page), each once, as
    /// the name that a chip says and the folder as it is typed.
    fn schedule_projects(&self) -> Vec<(String, String)> {
        let home = crate::procinfo::home();
        let mut all: Vec<std::path::PathBuf> = Vec::new();
        if let Some(front) = &self.front {
            all.push(front.root.clone());
        }
        for found in self.roots_found.iter().flatten() {
            if !all.contains(found) {
                all.push(found.clone());
            }
        }
        all.truncate(PROJECT_CHIPS);
        all.into_iter().map(|root| (projects::name_of(&root), projects::shown(&root, home.as_deref()))).collect()
    }

    /// Where: the projects that are known as chips, `Choose…`, and the folder as it is typed under them.
    fn schedule_where_group(&self, window: &Window, cx: &mut Context<Self>) -> Div {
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
            widgets::button("schedule-form-project-choose", "Choose\u{2026}", Kind::Quiet, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.schedule_choose_folder(window, cx))),
            || "schedule-form-project-choose".to_string(),
        );
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::XS))
            .child(self.schedule_label("where", "Where"))
            .child(div().flex().flex_wrap().items_center().gap(px(6.0)).children(chips).child(choose))
            .child(self.text_box("schedule-form-project", &form.project, false, window, cx))
    }

    /// The card of the form: what it asks, in the order a person thinks it, and, under "More options", the rest. The foot is not here: it does not scroll
    /// (`schedule_foot`).
    fn schedule_form(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let form = &self.schedules.form;
        let draft = form.draft(cx);
        let title = match &form.editing {
            Some(name) => format!("Change {name}"),
            None => "New automation".to_string(),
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
                .child(div().text_size(px(12.5)).text_color(theme.text_dim).child("More options"))
                .child(glyph(if more_open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, controls::ICON, theme.text_faint)),
            || "schedule-form-more".to_string(),
        );
        let mono = SharedString::from(self.config.font.family.clone());
        let times = match check_when(&draft.when, &form.zone, unix_now()) {
            WhenCheck::Times(times) => Some(times),
            _ => None,
        };
        let options = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            // The start line, for flags (`claude --model opus`), is here where chips choose the agent; where none is here it is in the place of the chips.
            .when(form.starts == Starts::Agent && !chips.is_empty(), |options| {
                options
                    .child(self.schedule_labelled("start-line", "Start line", self.text_box("schedule-form-agent", &form.agent, false, window, cx)))
                    .child(self.unknown_agent_line(&draft))
            })
            .when_some(times, |options, times| {
                options.child(named(
                    div()
                        .id("schedule-form-next")
                        .flex_none()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .px(px(controls::MD))
                        .text_size(px(12.0))
                        .line_height(px(17.0))
                        .child(div().text_color(theme.text_dim).child(SharedString::from(format!("Next runs, on the clock of {}:", form.zone.name()))))
                        .children(times.into_iter().map(|time| div().text_color(theme.ok).font_family(mono.clone()).child(SharedString::from(time)))),
                    || "schedule-form-next".to_string(),
                ))
            })
            .child(named(
                div()
                    .id("schedule-form-overlap")
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .px(px(controls::MD))
                    .child(div().text_size(px(12.0)).text_color(theme.text_dim).child(OVERLAP_ASK))
                    .child(self.schedule_track(
                        "schedule-form-overlap-track",
                        &[("Skip", "schedule-form-overlap-skip"), ("Wait", "schedule-form-overlap-queue")],
                        usize::from(form.queue),
                        |this, at| this.schedules.form.queue = at == 1,
                        cx,
                    )),
                || "schedule-form-overlap".to_string(),
            ));

        named(
            div()
                .id("schedule-form")
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(controls::MD))
                .child(controls::settings_section_header(title, "", &theme))
                .child(self.schedule_name_group(window, cx))
                .child(self.schedule_what_group(&draft, window, cx))
                .when(form.starts == Starts::Agent, |card| card.child(self.schedule_agent_group(&draft, &chips, window, cx)))
                .child(self.schedule_when_group(&draft, window, cx))
                .child(self.schedule_where_group(window, cx))
                .child(more)
                .when(more_open, |card| card.child(options)),
            || "schedule-form".to_string(),
        )
    }

    /// The foot of the form: Save and Cancel, and what was wrong. It is under the page and not in it, so it stays where it is however far the form is scrolled, and with
    /// More options open or the window at 410 points it is still the last thing a person sees. Nothing while the form is shut.
    pub(in crate::settings_ui) fn schedule_foot(&self, cx: &mut Context<Self>) -> Option<Div> {
        let form = &self.schedules.form;
        if !form.open {
            return None;
        }
        let theme = self.theme;
        let problem = form.draft(cx).problem_as_of(&self.other_schedules(), &form.zone, unix_now());
        let (said, shown) = match (&form.note, &problem) {
            (Some(note), _) => (Some(note.clone()), theme.danger),
            (None, Some(problem)) => (Some(problem.clone()), theme.text_faint),
            (None, None) => (None, theme.text_faint),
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
                        .items_center()
                        .gap(px(8.0))
                        .px(px(controls::XL))
                        .py(px(controls::MD))
                        .child(named(
                            widgets::button("schedule-form-save", "Save automation", if problem.is_none() { Kind::Primary } else { Kind::Secondary }, theme)
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.schedule_submit(window, cx))),
                            || "schedule-form-save".to_string(),
                        ))
                        .child(named(
                            widgets::button("schedule-form-cancel", "Cancel", Kind::Quiet, theme)
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.schedule_close_form(window, cx))),
                            || "schedule-form-cancel".to_string(),
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .min_h(px(NOTE_HEIGHT))
                                .px(px(2.0))
                                .text_size(px(12.0))
                                .text_color(shown)
                                .when_some(said, |line, said| line.child(SharedString::from(said))),
                        ),
                ),
        )
    }
}
