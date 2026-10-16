use super::panes::Running;
use super::*;
use crate::design;

/// How much of a chip in the header of a pane is drawn when the pane is narrow:
/// its words in full, a word of it cut to an ellipsis, its icon alone with a
/// tooltip, or none of it (the pane's menu has it instead).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ChipFit {
    Hidden,
    Icon,
    Ellipsis,
    Full,
}

impl ChipFit {
    fn step_down(self) -> Option<Self> {
        match self {
            Self::Full => Some(Self::Ellipsis),
            Self::Ellipsis => Some(Self::Icon),
            Self::Icon => Some(Self::Hidden),
            Self::Hidden => None,
        }
    }
}

/// What chips a pane's header has to show, before the width of the pane is asked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct HeaderChips {
    /// How many letters the name of the pane has.
    pub heading_chars: usize,
    /// The pane is the zoomed one of a tab with more than one pane.
    pub zoomed: bool,
    /// The Chat / Terminal switch.
    pub form: bool,
    /// The one state chip, with how many letters its words have (none when it is a dot alone); `None` when the pane has no chip.
    pub state_chars: Option<usize>,
    /// Something runs in the pane: the chip has a second, small dot.
    pub running: bool,
    /// The agent does not report its state: `Some(true)` when it has a "Set up" button, `Some(false)` when it needs a restart.
    pub silence: Option<bool>,
    /// The program looks like an agent and offers to track it.
    pub suggestion: bool,
    /// The tab has more than one pane, so the header's right-hand controls include the zoom button.
    pub zoomable: bool,
}

/// How each chip of a pane's header is drawn at a given width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HeaderFit {
    pub zoomed: ChipFit,
    pub form: ChipFit,
    pub state: ChipFit,
    pub silence: ChipFit,
    pub suggestion: ChipFit,
    /// The most points the name of the pane may take before it cuts with an ellipsis, so that the close button never goes out.
    pub heading_max: f32,
}

/// What a line of the pane's menu does: the chips of the pane's header that had no room and went behind the menu, and what the
/// header does not carry at all (what runs in the pane, what its project can start).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum HeaderMenuDo {
    SwitchForm(Form),
    SetUp,
    Track(String),
    NotAnAgent(String),
    Info,
    /// Opens the services of the pane's project.
    Services,
    /// Opens the programs that run in the pane.
    Processes,
}

/// How a pane stands, as the dot of its state chip draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dot {
    Working,
    /// It waits for the person.
    Needs,
    Failed,
    Done,
}

/// How an agent stands, from the word the header keeps for it (`working`, `waiting`, `done`, `failed`, and `stopped`, which is how a chat
/// whose last turn was stopped stands: the agent is done, and the header says it was stopped: see `ended_says`).
fn state_of_word(word: &str) -> AgentState {
    match word {
        "working" => AgentState::Working,
        "waiting" => AgentState::Waiting,
        "failed" => AgentState::Error,
        _ => AgentState::Done,
    }
}

/// How the last turn of a chat ended, when it did not end well and nothing has been said since (a message that waits has not begun a
/// turn, and while the agent works there is no end to speak of). The end of a turn is its last footer: the window's own rows that follow
/// it (the checkpoint of the turn) are not another turn.
fn ended_badly(log: &crate::chat::ChatLog) -> Option<crate::chat::How> {
    use crate::chat::{How, Item};
    if log.working.is_some() {
        return None;
    }
    let ended = log.items[log.turn_start()..].iter().rev().find_map(|item| match item {
        Item::Footer { how, .. } => Some(*how),
        _ => None,
    })?;
    (ended != How::Fine).then_some(ended)
}

/// How the header of a chat takes the word of its agent when the last turn of the chat did not end well. The feed under the header says
/// how, in its own words (the error of the turn, the line that says `Stopped`), so the header keeps the chip and no line: the line would
/// say the same words twice. An agent that is done and was stopped is `stopped`, a word of the header's own (the agent says only that it is
/// done). A failure that the feed has no turn for keeps its line, which is all that tells it. Returns the word, and whether the line is kept.
fn ended_says(said: Option<&str>, ended: Option<crate::chat::How>) -> (Option<&str>, bool) {
    use crate::chat::How;
    match (said, ended) {
        (Some("done"), Some(How::Stopped)) => (Some("stopped"), false),
        (Some("failed"), Some(How::Failed)) => (Some("failed"), false),
        (said, _) => (said, true),
    }
}

/// What the one chip of a pane's header says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct StateChip {
    /// How the pane stands, as a dot; none when nothing is said of how it is.
    pub dot: Option<Dot>,
    /// The words after the dot.
    pub text: Option<String>,
}

/// The one chip of a pane's header: the dot says how the pane stands (what the agent says of itself, or that the pane ended), and the
/// words say where it is, the branch. A pane that waits for the person or failed says that in words instead, so that nothing
/// that needs a look is left to a colour alone: `chip` is the words every place has for it (`activity::View::chip`); so does a chat
/// whose last turn was stopped (`stopped`). `running` keeps the chip when the pane has no more to say: it holds a second dot.
pub(super) fn state_chip(said: Option<&str>, chip: &str, broken: bool, branch: Option<&str>, running: bool) -> Option<StateChip> {
    let dot = if broken {
        Some(Dot::Failed)
    } else {
        match said {
            Some("working") => Some(Dot::Working),
            Some("waiting") => Some(Dot::Needs),
            Some("failed") => Some(Dot::Failed),
            Some("done" | "stopped") => Some(Dot::Done),
            _ => None,
        }
    };
    let text = match (dot, said) {
        (Some(Dot::Needs | Dot::Failed), Some(_)) if !broken => Some(chip.to_string()),
        // A chat whose last turn was stopped says it in a word, as one that failed does: the feed has the rest.
        (Some(Dot::Done), Some("stopped")) if !broken => Some("Stopped".to_string()),
        _ => branch.map(str::to_string),
    };
    (dot.is_some() || text.is_some() || running).then_some(StateChip { dot, text })
}

/// What the chip folds away, in a line for its tooltip: how the pane stands and what the agent does (`activity::View::line`), the
/// branch, the subagents at work, what runs.
pub(super) fn state_words(said: Option<&str>, branch: Option<&str>, helpers: usize, running: Option<&str>) -> String {
    let helpers = (helpers > 0).then(|| format!("{helpers} subagent{}", if helpers == 1 { "" } else { "s" }));
    [said.map(str::to_string), branch.map(str::to_string), helpers, running.map(str::to_string)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

/// The colours of the primary button of a chip ("Set up", "Track"), in the pill's own words.
fn primary_colours(theme: &Theme) -> widgets::Colours {
    let primary = design::primary(theme);
    widgets::Colours { fill: primary.fill, text: primary.ink, hover: primary.hover, press: primary.pressed }
}

/// Cuts a word to at most `keep` letters and an ellipsis when it is longer.
fn ellipsised_word(word: &str, keep: usize) -> String {
    let chars: Vec<char> = word.chars().collect();
    if chars.len() <= keep {
        word.to_string()
    } else {
        format!("{}\u{2026}", chars[..keep.max(1)].iter().collect::<String>())
    }
}

/// How the chips of a pane's header give way as the pane narrows: the least needed
/// first (`state`, `silence`, `suggestion`, `zoomed`, `form`), each stepping from its
/// full words to an ellipsis, then to its icon with a tooltip, and then behind the
/// pane's menu, so nothing overlaps or pushes the close button out.
pub(super) fn header_fit(width: f32, chips: HeaderChips) -> HeaderFit {
    let present = |on: bool| if on { ChipFit::Full } else { ChipFit::Hidden };
    let mut fit = HeaderFit {
        zoomed: present(chips.zoomed),
        form: present(chips.form),
        state: present(chips.state_chars.is_some()),
        silence: present(chips.silence.is_some()),
        suggestion: present(chips.suggestion),
        heading_max: 340.0,
    };
    let controls_w = if chips.zoomable { 128.0 } else { 102.0 };
    let chrome_w = 22.0 + 8.0 + controls_w;
    let heading_w = (chips.heading_chars as f32 * 7.0 + 15.0).clamp(48.0, 96.0);
    let chips_width = |fit: &HeaderFit| -> f32 {
        // The dot of what runs in the pane sits inside the chip.
        let running_w = if chips.running { 14.0 } else { 0.0 };
        let words_w = chips.state_chars.unwrap_or(0) as f32 * 6.2;
        let state_w = match fit.state {
            ChipFit::Full => 28.0 + words_w.min(124.0) + running_w,
            ChipFit::Ellipsis => 28.0 + words_w.min(43.0) + running_w,
            ChipFit::Icon => 30.0 + running_w,
            ChipFit::Hidden => 0.0,
        };
        let silence_w = match fit.silence {
            ChipFit::Full => if chips.silence == Some(true) { 236.0 } else { 164.0 },
            ChipFit::Ellipsis => if chips.silence == Some(true) { 114.0 } else { 76.0 },
            ChipFit::Icon => 32.0,
            ChipFit::Hidden => 0.0,
        };
        let suggestion_w = match fit.suggestion {
            ChipFit::Full => 196.0,
            ChipFit::Ellipsis => 120.0,
            ChipFit::Icon => 32.0,
            ChipFit::Hidden => 0.0,
        };
        let zoomed_w = match fit.zoomed {
            ChipFit::Full => 64.0,
            ChipFit::Ellipsis => 52.0,
            ChipFit::Icon => 30.0,
            ChipFit::Hidden => 0.0,
        };
        let form_w = match fit.form {
            ChipFit::Full => 112.0,
            ChipFit::Ellipsis => 92.0,
            ChipFit::Icon => 60.0,
            ChipFit::Hidden => 0.0,
        };
        state_w + silence_w + suggestion_w + zoomed_w + form_w
    };
    while chrome_w + heading_w + chips_width(&fit) > width {
        let order = [&mut fit.state, &mut fit.silence, &mut fit.suggestion, &mut fit.zoomed, &mut fit.form];
        let Some(slot) = order.into_iter().find(|slot| **slot != ChipFit::Hidden) else {
            break;
        };
        if let Some(next) = slot.step_down() {
            *slot = next;
        }
    }
    fit.heading_max = (width - chrome_w - chips_width(&fit)).clamp(36.0, 340.0);
    fit
}

impl Workspace {
    /// The lines the pane's menu gets: what the header does not carry (the services of the project, what runs in the pane), and the
    /// chips of the header that had no room in a narrow pane.
    pub(super) fn header_menu_rows(&self, id: PaneId, cx: &gpui_kit::App) -> Vec<(String, String, HeaderMenuDo, bool)> {
        let Some(pane) = self.panes.get(&id) else {
            return Vec::new();
        };
        let Some(width) = self.layout.rect_of(id).map(|rect| rect.w) else {
            return Vec::new();
        };
        let shows_chat = pane.shows_chat();
        let has_chat = pane.chat.is_some();
        let switch_to = self.form_to_switch_to(id, cx);
        let (heading, exited, lost, status, process) = {
            let terminal = pane.terminal.read(cx);
            (
                terminal.heading(),
                terminal.exited,
                terminal.lost,
                terminal.status.clone(),
                terminal.process.clone(),
            )
        };
        let silence = self
            .silence_of(process.as_deref(), status.is_some(), pane.seen.is_some())
            .filter(|_| exited.is_none() && !lost);
        let said = match &status {
            Some(status) if status.state == AgentState::Working && pane.seen == Some(Seen::Asking) => Some("waiting"),
            Some(status) => Some(match status.state {
                AgentState::Working => "working",
                AgentState::Waiting => "waiting",
                AgentState::Done => "done",
                AgentState::Error => "failed",
            }),
            None => match pane.seen {
                Some(Seen::Working) => Some("working"),
                Some(Seen::Asking) => Some("waiting"),
                None => None,
            },
        }
        .filter(|_| exited.is_none() && !lost);
        let ended = if shows_chat { pane.terminal.read(cx).chat().and_then(ended_badly) } else { None };
        let said = ended_says(said, ended).0;
        let chip = self.pane_says(id, said.map(state_of_word), cx, |view| view.chip());
        let branch = pane.project.as_ref().and_then(|project| project.branch.clone()).filter(|_| exited.is_none() && !lost);
        let helpers = if exited.is_none() && !lost {
            status.as_ref().map_or(0, |status| status.subagents.iter().filter(|sub| !sub.done).count())
        } else {
            0
        };
        let suggestion = self.suggestion(id).filter(|_| exited.is_none() && !lost);
        let zoom = self.zoom_state(id);
        let dead = exited.is_some() || lost;
        // What runs in the pane, and what its project can start: the header has them as a dot at most, the menu has the lines.
        let running = self.pane_running(id, f32::INFINITY, shows_chat, dead, cx);
        let services = self.pane_has_services(id, shows_chat, dead, cx);
        // The dot is for what is heavy; the menu lists what runs however light it is.
        let dotted = running.as_ref().is_some_and(|running| running.loud);
        let state = state_chip(said, &chip, dead, branch.as_deref(), dotted);
        let fit = header_fit(
            width,
            HeaderChips {
                heading_chars: heading.chars().count(),
                zoomed: zoom == Some(true),
                form: has_chat || switch_to.is_some(),
                state_chars: state.as_ref().map(|chip| chip.text.as_deref().map_or(0, |text| text.chars().count())),
                running: dotted,
                silence: silence.map(|silence| matches!(silence, rail::Silence::SetUp(_))),
                suggestion: suggestion.is_some(),
                zoomable: zoom.is_some(),
            },
        );
        let mut rows = Vec::new();
        if services {
            rows.push(("Services\u{2026}".to_string(), "services".to_string(), HeaderMenuDo::Services, true));
        }
        if let Some(running) = &running {
            rows.push((format!("Processes \u{b7} {}", running.label), "processes".to_string(), HeaderMenuDo::Processes, true));
        }
        if fit.form == ChipFit::Hidden && (has_chat || switch_to.is_some()) {
            let (label, key, target) = if shows_chat {
                ("Show Terminal".to_string(), "form-screen".to_string(), Form::Terminal)
            } else {
                ("Show Chat".to_string(), "form-chat".to_string(), Form::Chat)
            };
            rows.push((label, key, HeaderMenuDo::SwitchForm(target), true));
        }
        if fit.silence == ChipFit::Hidden
            && let Some(silence) = silence
        {
            match silence {
                rail::Silence::SetUp(which) => {
                    rows.push((format!("Set up {}", which.title()), "set-up".to_string(), HeaderMenuDo::SetUp, true));
                }
                rail::Silence::Restart(_) => {
                    rows.push(("Restart it to see its state".to_string(), "restart-state".to_string(), HeaderMenuDo::Info, false));
                }
            }
        }
        if fit.suggestion == ChipFit::Hidden
            && let Some(program) = suggestion
        {
            rows.push(("Track as agent".to_string(), "track-agent".to_string(), HeaderMenuDo::Track(program.clone()), true));
            rows.push(("Not an agent".to_string(), "not-agent".to_string(), HeaderMenuDo::NotAnAgent(program), true));
        }
        if fit.state == ChipFit::Hidden
            && let Some(branch) = branch
        {
            rows.push((format!("Branch: {branch}"), "branch".to_string(), HeaderMenuDo::Info, false));
        }
        if fit.state == ChipFit::Hidden
            && let Some(word) = said
        {
            rows.push((format!("Status: {word}"), "status".to_string(), HeaderMenuDo::Info, false));
        }
        // The subagents are in no chip: the line says how many are at work.
        if helpers > 0 {
            rows.push((
                format!("{helpers} subagent{}", if helpers == 1 { "" } else { "s" }),
                "subagents".to_string(),
                HeaderMenuDo::Info,
                false,
            ));
        }
        rows
    }

    pub(super) fn header_menu_do(&mut self, what: HeaderMenuDo, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.pane_menu = None;
        self.focus_current(window, cx);
        match what {
            HeaderMenuDo::SwitchForm(want) => match self.form_to_switch_to(id, cx) {
                Some(to) if to == want => self.switch_form_with(id, false, window, cx),
                Some(_) => {}
                None => self.show_chat(id, want == Form::Chat, window, cx),
            },
            HeaderMenuDo::SetUp => self.set_up_pane(id, cx),
            HeaderMenuDo::Track(program) => self.teach(&program, id, cx),
            HeaderMenuDo::NotAnAgent(program) => self.not_an_agent(&program, cx),
            HeaderMenuDo::Info => {}
            HeaderMenuDo::Services => self.toggle_pane_services_popover(id, cx),
            HeaderMenuDo::Processes => self.toggle_pane_proc_popover(id, cx),
        }
        cx.notify();
    }

    /// The one chip of a pane's header: a dot for how the agent stands (the colour is all it says while it is well), the branch, or the
    /// word when it needs the person, and a second small dot while something runs in the pane. `words` is everything it folds away,
    /// for its tooltip.
    fn state_chip_view(
        &self,
        id: PaneId,
        chip: &StateChip,
        fit: ChipFit,
        running: Option<&Running>,
        words: String,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let quiet = design::quiet(&theme);
        let (dot, ink) = match chip.dot {
            Some(Dot::Working) => (Some(theme.accent), theme.text_dim),
            Some(Dot::Needs) => (Some(theme.warn), theme.warn),
            Some(Dot::Failed) => (Some(theme.danger), theme.danger),
            Some(Dot::Done) => (Some(theme.text_dim), theme.text_dim),
            None => (None, theme.text_dim),
        };
        let text = chip.text.as_deref().map(|text| match fit {
            ChipFit::Full => text.to_string(),
            ChipFit::Ellipsis => ellipsised_word(text, 7),
            ChipFit::Icon | ChipFit::Hidden => String::new(),
        });
        // A branch with no dot before it, in a chip that has no room for words, is still said by its picture.
        let picture = dot.is_none() && chip.text.is_some() && matches!(fit, ChipFit::Icon);
        let dot_view = dot.map(|color| div().size(px(6.0)).flex_none().rounded_full().bg(color));
        let text_view = text.filter(|text| !text.is_empty()).map(|text| div().min_w_0().truncate().child(SharedString::from(text)));
        probe::named(
            div()
                .id(("pane-state", id))
                .flex_none()
                .max_w(px(180.0))
                .h(px(20.0))
                .pl(px(8.0))
                .pr(px(if running.is_some() { 3.0 } else { 8.0 }))
                .flex()
                .items_center()
                .gap(px(5.0))
                .rounded_full()
                .bg(quiet.fill)
                .text_size(px(11.0))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(ink)
                .tooltip(widgets::tip_of(words, None, theme))
                .children(dot_view)
                .when(picture, |this| this.child(glyph(assets::GIT_BRANCH, controls::ICON_SMALL, theme.text_dim)))
                .children(text_view)
                .children(running.map(|running| self.running_dot(id, running, cx))),
            move || format!("pane-state-{id}"),
        )
        .into_any_element()
    }

    /// The second dot of the state chip: something runs in the pane (a dev server, a build). It opens the services of the project,
    /// or the programs themselves where the project has no services; the dot is `pane-services-N` in the first case and
    /// `pane-proc-N` in the second.
    fn running_dot(&self, id: PaneId, running: &Running, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let services = running.services;
        let (name, other) = if services {
            (format!("pane-services-{id}"), format!("pane-proc-{id}"))
        } else {
            (format!("pane-proc-{id}"), format!("pane-services-{id}"))
        };
        probe::forget_exact(&other);
        probe::named(
            div()
                .id(("pane-running", id))
                .size(px(14.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .tooltip(widgets::tip_of(running.label.clone(), Some(if services { "Services" } else { "Programs in this pane" }), theme))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        if services {
                            this.toggle_pane_services_popover(id, cx);
                        } else {
                            this.toggle_pane_proc_popover(id, cx);
                        }
                    }),
                )
                // Green while it runs, and the colour of a warning when it holds a gigabyte or more.
                .child(div().size(px(6.0)).rounded_full().bg(if running.hot { theme.warn } else { theme.done })),
            move || name,
        )
        .into_any_element()
    }

    /// Handles a mouse-down on a split divider between panes: a double-click (`click_count >= 2`)
    /// equalizes that split to `50/50` (`0.5`), whereas a single click begins dragging the divider.
    pub(super) fn divider_mouse_down(
        &mut self,
        path: Vec<bool>,
        axis: Axis,
        parent: Rect,
        click_count: usize,
        cx: &mut Context<Self>,
    ) {
        if click_count >= 2 {
            self.drag = None;
            if let Some(tab) = self.tabs.get_mut(self.active)
                && tab.root.reset_ratio(&path)
            {
                self.tmux_dragged(&path, axis, parent, 0.5, cx);
                self.touch(cx);
                cx.notify();
            }
            return;
        }
        self.drag = Some(Drag { path, axis, parent });
        cx.notify();
    }

    pub(super) fn render_pane(
        &self,
        id: PaneId,
        rect: Rect,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = self.theme;
        let pane = &self.panes[&id];
        let shows_chat = pane.shows_chat();
        let has_chat = pane.chat.is_some();
        // The form it would be switched to, when the agent in the pane has both.
        let switch_to = self.form_to_switch_to(id, cx);
        let (heading, dir, exited, lost, reconnecting, status, process, asking) = {
            let terminal = pane.terminal.read(cx);
            (
                terminal.heading(),
                terminal.short_dir(),
                terminal.exited,
                terminal.lost,
                terminal.reconnecting,
                terminal.status.clone(),
                terminal.process.clone(),
                // A card that asks, over the field of the chat, is the one place that says the agent waits for the person: the chip and
                // the line of the header leave it to the card (the tab and the rail still say it with their dots).
                shows_chat && terminal.chat().is_some_and(|log| log.asked().is_some()),
            )
        };
        // An agent that does not say how it is, and why.
        let silence = self
            .silence_of(process.as_deref(), status.is_some(), pane.seen.is_some())
            .filter(|_| exited.is_none() && !lost);
        // What an agent in the pane says of itself: a word, in a colour.
        let said = match &status {
            Some(status) if status.state == AgentState::Working && pane.seen == Some(Seen::Asking) => {
                Some(("waiting", theme.warn))
            }
            Some(status) => Some(match status.state {
                AgentState::Working => ("working", theme.accent),
                AgentState::Waiting => ("waiting", theme.warn),
                AgentState::Done => ("done", theme.text_dim),
                AgentState::Error => ("failed", theme.danger),
            }),
            // One that says nothing is as its screen shows it.
            None => match pane.seen {
                Some(Seen::Working) => Some(("working", theme.accent)),
                Some(Seen::Asking) => Some(("waiting", theme.warn)),
                None => None,
            },
        };
        let said = said.filter(|_| !asking);
        // A chat whose last turn did not end well says so in its chip and has no line: the feed under the header has the words.
        let ended = if shows_chat { pane.terminal.read(cx).chat().and_then(ended_badly) } else { None };
        let (word, keeps_line) = ended_says(said.map(|(word, _)| word), ended);
        let said = match word {
            Some("stopped") => Some(("stopped", theme.text_dim)),
            _ => said,
        };
        // What the agent said it ended with, in the words a person reads it with (a stop is `Stopped`).
        let said_message = status
            .as_ref()
            .and_then(|status| status.message.as_deref())
            .map(|message| crate::activity::said_words(message).into_owned())
            .filter(|_| !asking && keeps_line);
        // The branch of the project it is in.
        let branch = pane.project.as_ref().and_then(|project| project.branch.clone()).filter(|_| exited.is_none() && !lost);
        // The helpers it has at work (its subagents).
        let helpers = status.as_ref().map_or(0, |status| status.subagents.iter().filter(|sub| !sub.done).count());
        // A program that looks like an agent, and is not known to be one.
        let suggestion = self.suggestion(id).filter(|_| exited.is_none() && !lost);
        let group = SharedString::from(format!("pane-{id}"));
        let multiple = self.layout.panes.len() > 1;
        // Zoom: nothing for a pane that is alone in its tab, else whether this is the zoomed one.
        let zoom = self.zoom_state(id);
        let banner = self.link_banner(id, cx);
        let waits_for_a_person = matches!(self.session.condition(), crate::session::Condition::Stuck { .. });

        let controls = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.0))
            // What a pane can do shows while the pointer is on it: the buttons stay where they are, and only their pictures come.
            .when_some(zoom, |this, zoomed| this.child(self.zoom_button(id, zoomed, group.clone(), cx)))
            .child(probe::named(
                controls::icon_button(("pane-move", id), assets::MORE, theme)
                    .shown_with(group.clone())
                    .tooltip(widgets::tip("More", Some("Move, services, programs"), None, theme))
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_pane_menu(id, event.position(), window, cx);
                    })),
                move || format!("pane-move-{id}"),
            ))
            .child(probe::named(
                controls::icon_button(("pane-split-right", id), assets::SPLIT_RIGHT, theme)
                    .shown_with(group.clone())
                    .tooltip(widgets::tip("Split right", None, Some("\u{2318}D".to_string()), theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.focus_pane(id, window, cx);
                        this.split(Axis::Columns, window, cx);
                    })),
                move || format!("pane-split-right-{id}"),
            ))
            .child(probe::named(
                controls::icon_button(("pane-split-down", id), assets::SPLIT_DOWN, theme)
                    .shown_with(group.clone())
                    .tooltip(widgets::tip("Split down", None, Some("\u{21e7}\u{2318}D".to_string()), theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.focus_pane(id, window, cx);
                        this.split(Axis::Rows, window, cx);
                    })),
                move || format!("pane-split-down-{id}"),
            ))
            .child(probe::named(
                controls::icon_button(("pane-close", id), assets::CLOSE, theme)
                    .shown_with(group.clone()).on_click(cx.listener(
                    move |this, event: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.request_close_pane(id, event.click_count() > 1, window, cx);
                    },
                )),
                move || format!("pane-close-{id}"),
            ));

        let drag_label = SharedString::from(heading.clone());
        let active_said = said.filter(|_| exited.is_none() && !lost);
        let active_helpers = if exited.is_none() && !lost { helpers } else { 0 };
        let dead = exited.is_some() || lost;
        let quiet = design::quiet(&theme);
        // What runs in the pane besides its shell: the second dot of the state chip.
        let running = self.pane_running(id, rect.w, shows_chat, dead, cx);
        // The one chip of the header: how the pane stands, where it is, whether something heavy runs in it (the pane's menu lists
        // what runs however light it is).
        let dotted = running.as_ref().filter(|running| running.loud);
        if dotted.is_none() {
            // A dot that is not drawn is not where it was: a script that looks for it by its name finds nothing.
            probe::forget_exact(&format!("pane-services-{id}"));
            probe::forget_exact(&format!("pane-proc-{id}"));
        }
        let (chip, line) = self.pane_says(id, active_said.map(|(word, _)| state_of_word(word)), cx, |view| (view.chip(), view.line()));
        let state = state_chip(active_said.map(|(word, _)| word), &chip, dead, branch.as_deref(), dotted.is_some());
        let fit = header_fit(
            rect.w,
            HeaderChips {
                heading_chars: heading.chars().count(),
                zoomed: zoom == Some(true),
                form: has_chat || switch_to.is_some(),
                state_chars: state.as_ref().map(|chip| chip.text.as_deref().map_or(0, |text| text.chars().count())),
                running: dotted.is_some(),
                silence: silence.map(|silence| matches!(silence, rail::Silence::SetUp(_))),
                suggestion: suggestion.is_some(),
                zoomable: zoom.is_some(),
            },
        );
        // The chip of a chat that ended badly has no more to say of it than its word: the feed has the rest.
        let told = if keeps_line {
            line.clone()
        } else if word == Some("stopped") {
            "Stopped".to_string()
        } else {
            chip.clone()
        };
        let state_view = state.filter(|_| fit.state != ChipFit::Hidden).map(|chip| {
            let words = state_words(
                active_said.map(|_| told.as_str()),
                branch.as_deref(),
                active_helpers,
                dotted.map(|running| running.label.as_str()),
            );
            self.state_chip_view(id, &chip, fit.state, dotted, words, cx)
        });
        let header = div()
            .h(px(HEADER_HEIGHT))
            .flex_none()
            .overflow_hidden()
            .pl(px(14.0))
            .pr(px(8.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    this.focus_pane(id, window, cx);
                }),
            )
            // The header opens the menu of the pane as the screen does: it holds what the header does not show.
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_pane_menu(id, event.position, window, cx);
                }),
            )
            // What the pane is called is what it is picked up by: carried to another tab, or against another pane.
            .child(probe::named(
                div()
                    .id(("pane-drag", id))
                    .min_w_0()
                    .max_w(px(fit.heading_max))
                    .flex()
                    .items_center()
                    .cursor_grab()
                    .on_drag(DraggedPane { id, label: drag_label }, {
                        let this = cx.entity().downgrade();
                        move |carried, _, _, cx| {
                            let id = carried.id;
                            this.update(cx, |this, cx| {
                                this.carrying = Some(id);
                                cx.notify();
                            })
                            .ok();
                            cx.new(|_| TabGhost::new(carried.label.clone(), theme))
                        }
                    })
                    .child(
                        div()
                            .min_w_0()
                            .max_w(px((fit.heading_max - 7.0).max(20.0)))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(13.0))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(if focused { theme.text } else { theme.text_dim })
                            .child(SharedString::from(heading)),
                    ),
                move || format!("pane-drag-{id}"),
            ))
            // Said quietly, and a click puts the panes back.
            .when(zoom == Some(true) && fit.zoomed != ChipFit::Hidden, |this| {
                match fit.zoomed {
                    ChipFit::Full => this.child(self.zoomed_chip(id, cx)),
                    ChipFit::Ellipsis | ChipFit::Icon => this.child(probe::named(
                        div()
                            .id(("pane-zoomed", id))
                            .flex_none()
                            .h(px(18.0))
                            .px(px(if fit.zoomed == ChipFit::Icon { 5.0 } else { 7.0 }))
                            .flex()
                            .items_center()
                            .rounded_full()
                            .cursor_pointer()
                            .bg(quiet.fill)
                            .hover(move |style| style.bg(quiet.hover))
                            .text_size(px(11.0))
                            .text_color(theme.text_dim)
                            .tooltip(widgets::tip("Put the panes back", None, Some("\u{21e7}\u{2318}\u{21a9}".to_string()), theme))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.toggle_zoom(id, window, cx);
                            }))
                            .when(fit.zoomed == ChipFit::Ellipsis, |chip| chip.child("Zoom\u{2026}"))
                            .when(fit.zoomed == ChipFit::Icon, |chip| chip.child(glyph(assets::MINIMIZE, controls::ICON_SMALL, theme.text_dim))),
                        move || format!("pane-zoomed-{id}"),
                    )),
                    ChipFit::Hidden => this,
                }
            })
            .children(state_view)
            .when_some(silence.filter(|_| fit.silence != ChipFit::Hidden), |this, silence| {
                let which = silence.agent();
                let is_setup = matches!(silence, rail::Silence::SetUp(_));
                let full_note = match silence {
                    rail::Silence::SetUp(_) => "Can\u{2019}t see its state",
                    rail::Silence::Restart(_) => "Restart it to see its state",
                };
                if fit.silence == ChipFit::Icon {
                    this.child(
                        div()
                            .id(("pane-silent", id))
                            .flex_none()
                            .h(px(20.0))
                            .px(px(5.0))
                            .flex()
                            .items_center()
                            .rounded_full()
                            .bg(quiet.fill)
                            .when(is_setup, |chip| {
                                chip.cursor_pointer().on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.set_up_pane(id, cx);
                                }))
                            })
                            .when(is_setup, |chip| {
                                chip.tooltip(widgets::tip_with(full_note.to_string(), format!("Set up {}", which.title()), theme))
                            })
                            .when(!is_setup, |chip| chip.tooltip(widgets::tip(full_note, None, None, theme)))
                            .child(glyph(assets::ALERT, controls::ICON_SMALL, theme.warn)),
                    )
                } else {
                    let note = match (fit.silence, silence) {
                        (ChipFit::Ellipsis, rail::Silence::SetUp(_)) => "State\u{2026}",
                        (ChipFit::Ellipsis, rail::Silence::Restart(_)) => "Restart\u{2026}",
                        _ => full_note,
                    };
                    let button_label = if fit.silence == ChipFit::Ellipsis {
                        "Set up".to_string()
                    } else {
                        format!("Set up {}", which.title())
                    };
                    this.child(
                        div()
                            .id(("pane-silent", id))
                            .flex_none()
                            .h(px(20.0))
                            .pl(px(8.0))
                            .pr(px(if is_setup { 3.0 } else { 8.0 }))
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .rounded_full()
                            .bg(quiet.fill)
                            .text_size(px(11.0))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.warn)
                            .when(fit.silence == ChipFit::Ellipsis, |chip| chip.tooltip(widgets::tip(full_note, None, None, theme)))
                            .child(note)
                            .when(is_setup, |this| {
                                this.child(
                                    widgets::pill(
                                        ("pane-set-up", id),
                                        15.0,
                                        primary_colours(&theme),
                                    )
                                        .px(px(7.0))
                                        .text_size(px(11.0))
                                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                                        .child(SharedString::from(button_label))
                                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                            cx.stop_propagation();
                                            this.set_up_pane(id, cx);
                                        })),
                                )
                            }),
                    )
                }
            })
            .when_some(suggestion.filter(|_| fit.suggestion != ChipFit::Hidden), |this, program| {
                let track = program.clone();
                if fit.suggestion == ChipFit::Icon {
                    this.child(
                        div()
                            .id(("pane-looks", id))
                            .flex_none()
                            .h(px(20.0))
                            .px(px(5.0))
                            .flex()
                            .items_center()
                            .rounded_full()
                            .cursor_pointer()
                            .bg(quiet.fill)
                            .tooltip(widgets::tip("Looks like an agent", Some("Track it"), None, theme))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                this.teach(&track, id, cx);
                            }))
                            .child(glyph(assets::BOT, controls::ICON_SMALL, theme.text_dim)),
                    )
                } else {
                    let note = if fit.suggestion == ChipFit::Ellipsis { "Agent\u{2026}" } else { "Looks like an agent" };
                    this.child(
                        div()
                            .id(("pane-looks", id))
                            .flex_none()
                            .h(px(20.0))
                            .pl(px(8.0))
                            .pr(px(3.0))
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .rounded_full()
                            .bg(quiet.fill)
                            .text_size(px(11.0))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text_dim)
                            .when(fit.suggestion == ChipFit::Ellipsis, |chip| chip.tooltip(widgets::tip("Looks like an agent", None, None, theme)))
                            .child(note)
                            .child(
                                widgets::pill(
                                    ("pane-track", id),
                                    15.0,
                                    primary_colours(&theme),
                                )
                                    .px(px(7.0))
                                    .text_size(px(11.0))
                                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                                    .child("Track")
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        cx.stop_propagation();
                                        this.teach(&track, id, cx);
                                    })),
                            )
                            .child(
                                round_button(("pane-not-agent", id), assets::CLOSE, theme, 17.0).on_click(
                                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        cx.stop_propagation();
                                        this.not_an_agent(&program, cx);
                                    }),
                                ),
                            ),
                    )
                }
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.5))
                    // The path is the name's other half, as bright as the name is dim or bright: both follow the focus.
                    .text_color(if (said_message.is_some() && exited.is_none() && !lost) || focused {
                        theme.text_dim
                    } else {
                        theme.text_faint
                    })
                    .child(SharedString::from(match (exited, dir) {
                        _ if lost => "the session server went away".to_string(),
                        _ if reconnecting && waits_for_a_person => "cannot reach the session server".to_string(),
                        _ if reconnecting => "reconnecting to the session server…".to_string(),
                        (Some(code), _) => format!("exited with code {code}"),
                        // What the agent says matters more than where it is.
                        (None, _) if said_message.is_some() => said_message.clone().unwrap_or_default(),
                        (None, Some(dir)) => dir,
                        (None, None) => String::new(),
                    })),
            )
            // A conversation that the agent tells is shown in its own way; its screen is the other choice. An agent
            // that has both forms (Claude Code, Codex, omp) is in either at any time: the other one is put in the
            // place of this one, and goes on from the session.
            .when((has_chat || switch_to.is_some()) && fit.form != ChipFit::Hidden, |this| {
                // The two forms as one choice of two, raised where it is: the same control as the other choices of the app.
                let choose = |want: Form| {
                    cx.listener(move |this, event: &ClickEvent, window, cx| match this.form_to_switch_to(id, cx) {
                        Some(to) if to == want => this.switch_form_with(id, event.click_count() > 1, window, cx),
                        Some(_) => {}
                        None => this.show_chat(id, want == Form::Chat, window, cx),
                    })
                };
                let chat_seg = match fit.form {
                    ChipFit::Full | ChipFit::Ellipsis => controls::segment(("pane-view-chat", id), "Chat", shows_chat, theme),
                    ChipFit::Icon | ChipFit::Hidden => controls::segment(("pane-view-chat", id), "", shows_chat, theme)
                        .px(px(6.0))
                        .child(glyph(assets::CHAT, controls::ICON_SMALL, if shows_chat { theme.text } else { theme.text_dim }))
                        .tooltip(widgets::tip("Chat", None, None, theme)),
                };
                let screen_seg = match fit.form {
                    ChipFit::Full => controls::segment(("pane-view-screen", id), "Terminal", !shows_chat, theme),
                    ChipFit::Ellipsis => controls::segment(("pane-view-screen", id), "Term\u{2026}", !shows_chat, theme)
                        .tooltip(widgets::tip("Terminal", None, None, theme)),
                    ChipFit::Icon | ChipFit::Hidden => controls::segment(("pane-view-screen", id), "", !shows_chat, theme)
                        .px(px(6.0))
                        .child(glyph(assets::PROMPT, controls::ICON_SMALL, if !shows_chat { theme.text } else { theme.text_dim }))
                        .tooltip(widgets::tip("Terminal", None, None, theme)),
                };
                this.child(
                    controls::segmented(theme)
                        .child(probe::named(chat_seg.on_click(choose(Form::Chat)), move || format!("pane-chat-{id}")))
                        .child(probe::named(screen_seg.on_click(choose(Form::Terminal)), move || format!("pane-screen-{id}"))),
                )
            })
            .child(controls);

        div()
            .id(("pane", id))
            .group(group)
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .flex()
            .flex_col()
            .rounded(px(CARD_RADIUS))
            .bg(theme.card)
            .border_1()
            .border_color(if focused && multiple {
                theme.pane_focus
            } else {
                theme.card_border
            })
            .shadow(soft_shadow(theme.card_shadow, 18.0))
            .when_some(pane.flash, |this, flash| {
                let glow = div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .rounded(px(CARD_RADIUS))
                    .border_2()
                    .border_color(theme.accent)
                    .bg(theme.accent.opacity(0.07));
                if cx.reduce_motion() {
                    // A flash that moves is no use to someone who asked for
                    // less of that: it stays, still, for as long as it lasts.
                    this.child(glow.opacity(0.7))
                } else {
                    this.child(glow.with_animation(
                        ("bell", flash),
                        Animation::new(FLASH).with_easing(|delta| 1.0 - widgets::Motion::leave(delta)),
                        |glow, delta| glow.opacity(delta.clamp(0.0, 1.0)),
                    ))
                }
            })
            .child(header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .px(px(12.0))
                    .pb(px(10.0))
                    .when(!shows_chat, |this| this.child(pane.view.clone()))
                    // The document of a program that speaks the Tern Surface Protocol, over its screen while it has one open.
                    .when(!shows_chat && pane.tsp.read(cx).shows(cx), |this| this.child(pane.tsp.clone()))
                    .when_some(pane.chat.clone().filter(|_| shows_chat), |this, chat| this.child(chat))
                    // Outside the terminal's own view, so that its keys (paste,
                    // select all) are not the find field's.
                    .children(pane.view.read(cx).find.clone().filter(|_| !shows_chat))
                    .children(self.render_pane_hud_overlays(id, rect, focused, shows_chat, exited.is_some() || lost, cx))
                    .when_some(pane.note.as_ref(), |this, note| {
                        this.child(pane_note(note, theme, cx.reduce_motion()))
                    })
                    .when_some(banner, |this, (veil, banner)| this.child(veil).child(banner)),
            )
            .children(pane.view.read(cx).prompt_bar.clone().filter(|_| !shows_chat))
            // While a pane is carried: where it would go if it were dropped against an edge of this one.
            .children(self.drop_zones(id, rect, cx))
    }

    /// The veil and the banner over a pane of a computer that the window lost the connection to: never a screen that
    /// is simply frozen. The veil lets the pointer through (what is on the screen can still be read, and copied).
    fn link_banner(&self, id: PaneId, cx: &mut Context<Self>) -> Option<(gpui_kit::Div, gpui_kit::Div)> {
        let theme = self.theme;
        let machine = self.machine.as_deref()?;
        let Some((headline, rest, button)) = link_words(machine, &self.session.condition()) else {
            // The button of a computer that is back is not where it was.
            probe::forget_named(&format!("pane-reconnect-{id}"));
            return None;
        };
        let stuck = button == "Try again";
        // The server there was made by another build: a new Cursio put there is the way out (it is used by the next connection).
        let build_differs = matches!(self.session.condition(), crate::session::Condition::Stuck { short, .. } if short == crate::remote::Needs::Build.short());
        let color = if stuck { theme.danger } else { theme.warn };
        let veil = div().absolute().top_0().left_0().size_full().rounded(px(CARD_RADIUS)).bg(theme.card.opacity(0.55));
        let banner = div()
            .absolute()
            .left(px(12.0))
            .right(px(12.0))
            .bottom(px(12.0))
            .px(px(12.0))
            .py(px(8.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .rounded(px(8.0))
            .bg(theme.overlay)
            .border_1()
            .border_color(color.opacity(0.6))
            .child(glyph(assets::ALERT, 14.0, color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(SharedString::from(headline)),
                    )
                    .child(div().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(rest))),
            )
            .when(build_differs, |banner| {
                banner.child(probe::named(
                    crate::machines::again_button(("pane-update", id), format!("Update Cursio on {machine}"), color, 22.0, theme).on_click(cx.listener(
                        |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.computer_do(crate::settings_ui::Computing::Update, cx);
                        },
                    )),
                    move || format!("pane-update-{id}"),
                ))
            })
            .child(probe::named(
                crate::machines::again_button(("pane-reconnect", id), button, color, 22.0, theme).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.reconnect_now(cx);
                    },
                )),
                move || format!("pane-reconnect-{id}"),
            ));
        Some((veil, banner))
    }
}

/// What the banner over the panes of a computer says when the connection to it dropped: the headline, the rest, and the
/// word on the button. Nothing when it is up. Typing is not sent meanwhile (a key said minutes late, to a screen that has
/// moved on, does harm), and this is where that is said.
fn link_words(machine: &str, link: &crate::session::Condition) -> Option<(String, String, &'static str)> {
    use crate::session::Condition;
    match link {
        Condition::Up => None,
        Condition::Mending { tries } => Some((
            format!("Lost the connection to {machine}. Reconnecting (try {tries})."),
            "Typing is paused: nothing you type now is sent. What runs there is not stopped by this.".to_string(),
            "Reconnect now",
        )),
        Condition::Stuck { short, said } => {
            Some((format!("Cannot reconnect to {machine}: {short}."), said.clone(), "Try again"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Condition;

    #[test]
    fn a_connection_that_is_up_says_nothing_and_one_that_dropped_says_what_it_does() {
        assert_eq!(link_words("devbox", &Condition::Up), None);
        let (headline, rest, button) = link_words("devbox", &Condition::Mending { tries: 3 }).unwrap();
        assert_eq!(headline, "Lost the connection to devbox. Reconnecting (try 3).");
        assert!(rest.contains("nothing you type now is sent"), "{rest}");
        assert_eq!(button, "Reconnect now");
    }

    #[test]
    fn what_needs_a_person_says_what_and_offers_another_try() {
        let stuck = Condition::Stuck { short: "host key changed", said: "Find out first.".into() };
        let (headline, rest, button) = link_words("devbox", &stuck).unwrap();
        assert_eq!(headline, "Cannot reconnect to devbox: host key changed.");
        assert_eq!(rest, "Find out first.");
        assert_eq!(button, "Try again");
    }

    #[test]
    fn narrow_pane_header_steps_chips_down_in_order_and_keeps_close_inside() {
        let crowded = HeaderChips {
            heading_chars: 10,
            zoomed: true,
            form: true,
            state_chars: Some(18),
            running: true,
            silence: Some(true),
            suggestion: true,
            zoomable: true,
        };
        let wide = header_fit(1200.0, crowded);
        assert_eq!(wide.zoomed, ChipFit::Full);
        assert_eq!(wide.form, ChipFit::Full);
        assert_eq!(wide.state, ChipFit::Full);
        assert_eq!(wide.silence, ChipFit::Full);
        assert_eq!(wide.suggestion, ChipFit::Full);

        // At 140% scale, a 440..560 pt pane is 314..400 design pt wide.
        let narrow_140 = header_fit(314.0, crowded);
        assert_eq!(narrow_140.state, ChipFit::Hidden);
        assert_eq!(narrow_140.silence, ChipFit::Hidden);
        // The most important chip (`form`) stays on the bar in compact form,
        // while `heading_max` is capped so the right-hand controls (`pane-close`, `pane-move`) never overflow the pane.
        assert_ne!(narrow_140.form, ChipFit::Hidden);
        assert!(narrow_140.heading_max >= 36.0 && narrow_140.heading_max <= 180.0);

        // Stepping down across widths is monotonic: no chip grows more verbose as the pane narrows.
        let rank = |fit: ChipFit| match fit {
            ChipFit::Hidden => 0,
            ChipFit::Icon => 1,
            ChipFit::Ellipsis => 2,
            ChipFit::Full => 3,
        };
        let mut prev = wide;
        for w in (180..=1200).rev().step_by(10) {
            let cur = header_fit(w as f32, crowded);
            assert!(rank(cur.state) <= rank(prev.state));
            assert!(rank(cur.silence) <= rank(prev.silence));
            assert!(rank(cur.suggestion) <= rank(prev.suggestion));
            assert!(rank(cur.zoomed) <= rank(prev.zoomed));
            assert!(rank(cur.form) <= rank(prev.form));
            prev = cur;
        }
    }

    #[test]
    fn the_state_chip_is_one_dot_and_one_set_of_words_and_a_pane_at_rest_has_none() {
        // Nothing to say: no chip at all.
        assert_eq!(state_chip(None, "", false, None, false), None);
        // A shell in a repo: the branch, and no dot.
        assert_eq!(state_chip(None, "", false, Some("main"), false), Some(StateChip { dot: None, text: Some("main".into()) }));
        // An agent at work: the dot says it and the words say where; the word "working" is for the tooltip.
        assert_eq!(
            state_chip(Some("working"), "Reading lib.rs", false, Some("main"), false),
            Some(StateChip { dot: Some(Dot::Working), text: Some("main".into()) })
        );
        assert_eq!(state_chip(Some("done"), "Done", false, Some("main"), false).unwrap().dot, Some(Dot::Done));
        // What needs the person is said in words, whatever the branch is.
        assert_eq!(
            state_chip(Some("waiting"), "Needs you", false, Some("main"), false),
            Some(StateChip { dot: Some(Dot::Needs), text: Some("Needs you".into()) })
        );
        assert_eq!(state_chip(Some("failed"), "Failed", false, None, false).unwrap().text.as_deref(), Some("Failed"));
        // A pane that ended is a red dot, and the line after the chip says how.
        assert_eq!(state_chip(None, "", true, None, false), Some(StateChip { dot: Some(Dot::Failed), text: None }));
        // Something that runs keeps the chip alive with its second dot.
        assert_eq!(state_chip(None, "", false, None, true), Some(StateChip { dot: None, text: None }));
    }

    fn told_log(events: Vec<crate::chat::Event>) -> crate::chat::ChatLog {
        let mut log = crate::chat::ChatLog::default();
        for event in events {
            log.apply(event);
        }
        log
    }

    #[test]
    fn a_chat_that_ended_badly_has_its_word_in_the_chip_and_no_line_and_a_stop_is_stopped() {
        use crate::chat::{Event, How};
        let user = |text: &str, queued: bool| Event::User { text: text.into(), queued, files: Vec::new() };
        let done = |how| Event::Done { how, words: "cancelled".into(), secs: 1 };
        let said = Event::Said { text: "Looking.".into(), fresh: true };
        // The turn that the last row ends, when it did not end well: a stop and a failure, and not a turn that went well or that goes on.
        let stopped = told_log(vec![user("go", false), Event::Started, said.clone(), done(How::Stopped)]);
        assert_eq!(ended_badly(&stopped), Some(How::Stopped));
        let failed = told_log(vec![user("go", false), Event::Started, done(How::Failed)]);
        assert_eq!(ended_badly(&failed), Some(How::Failed));
        // The checkpoint of the turn is a row that follows the footer: it is not what the turn ended with.
        let checkpoint = Event::Checkpoint { turn: 1, scope: String::new(), root: String::new(), files: 0 };
        let failed_with_one = told_log(vec![user("go", false), Event::Started, done(How::Failed), checkpoint.clone()]);
        assert_eq!(ended_badly(&failed_with_one), Some(How::Failed));
        let stopped_with_one = told_log(vec![user("go", false), Event::Started, said.clone(), done(How::Stopped), checkpoint.clone()]);
        assert_eq!(ended_badly(&stopped_with_one), Some(How::Stopped));
        let fine_with_one = told_log(vec![user("go", false), Event::Started, said.clone(), done(How::Fine), checkpoint]);
        assert_eq!(ended_badly(&fine_with_one), None);
        let fine = told_log(vec![user("go", false), Event::Started, said.clone(), done(How::Fine)]);
        assert_eq!(ended_badly(&fine), None);
        let going = told_log(vec![user("go", false), Event::Started, said.clone()]);
        assert_eq!(ended_badly(&going), None);
        assert_eq!(ended_badly(&crate::chat::ChatLog::default()), None, "nothing was said");
        // What waits for its turn has begun none; a message that was said since is another turn, which is not over.
        let waiting = told_log(vec![user("go", false), Event::Started, done(How::Stopped), user("later", true)]);
        assert_eq!(ended_badly(&waiting), Some(How::Stopped));
        let again = told_log(vec![user("go", false), Event::Started, done(How::Stopped), user("again", false), Event::Started]);
        assert_eq!(ended_badly(&again), None);
        // The word and the line of the header, for each way the agent stands and the turn ended.
        assert_eq!(ended_says(Some("done"), Some(How::Stopped)), (Some("stopped"), false), "the agent is done, and it was stopped");
        assert_eq!(ended_says(Some("failed"), Some(How::Failed)), (Some("failed"), false));
        assert_eq!(ended_says(Some("failed"), None), (Some("failed"), true), "a failure that the feed has no turn for keeps the line that tells it");
        assert_eq!(ended_says(Some("done"), None), (Some("done"), true));
        assert_eq!(ended_says(Some("done"), Some(How::Fine)), (Some("done"), true));
        assert_eq!(ended_says(Some("working"), Some(How::Stopped)), (Some("working"), true));
        assert_eq!(ended_says(Some("waiting"), Some(How::Failed)), (Some("waiting"), true));
        assert_eq!(ended_says(None, Some(How::Stopped)), (None, true));
        // The chip: a dot that is as quiet as a pane that is done, and the one word. The branch is in its tooltip.
        assert_eq!(state_of_word("stopped"), AgentState::Done);
        assert_eq!(state_chip(Some("stopped"), "Done", false, Some("main"), false), Some(StateChip { dot: Some(Dot::Done), text: Some("Stopped".into()) }));
        assert_eq!(state_chip(Some("failed"), "Failed", false, Some("main"), false), Some(StateChip { dot: Some(Dot::Failed), text: Some("Failed".into()) }));
        assert_eq!(state_chip(Some("done"), "Done", false, Some("main"), false), Some(StateChip { dot: Some(Dot::Done), text: Some("main".into()) }));
        assert_eq!(state_chip(Some("stopped"), "Done", true, None, false), Some(StateChip { dot: Some(Dot::Failed), text: None }), "a pane that ended says how it ended");
        // The words of the chip and of the engine's stop are one: a stop is not `Cancelled` anywhere that a person reads.
        assert_eq!(crate::activity::said_words("Cancelled"), "Stopped");
    }

    #[test]
    fn the_tooltip_of_the_chip_says_what_it_folds_away_in_order() {
        assert_eq!(state_words(None, None, 0, None), "");
        assert_eq!(state_words(Some("working"), Some("main"), 0, None), "working \u{b7} main");
        assert_eq!(
            state_words(Some("working"), Some("main"), 2, Some("node \u{b7} 340 MB")),
            "working \u{b7} main \u{b7} 2 subagents \u{b7} node \u{b7} 340 MB"
        );
        assert_eq!(state_words(None, None, 1, None), "1 subagent");
    }

    #[test]
    fn a_pane_with_only_a_title_and_a_chip_keeps_both_down_to_a_narrow_pane() {
        let at_rest = HeaderChips { heading_chars: 12, form: true, state_chars: Some(6), zoomable: true, ..Default::default() };
        // At the width of two panes side by side in a window of nine hundred points the chip still has its words.
        assert_eq!(header_fit(440.0, at_rest).state, ChipFit::Full);
        assert_eq!(header_fit(440.0, at_rest).form, ChipFit::Full);
        // A little narrower, the chip is down to its dot first and the switch of the form keeps its words.
        assert_eq!(header_fit(420.0, at_rest).state, ChipFit::Icon);
        assert_eq!(header_fit(420.0, at_rest).form, ChipFit::Full);
    }

    #[test]
    fn ellipsised_word_shortens_only_when_longer_than_the_cap() {
        assert_eq!(ellipsised_word("main", 6), "main");
        assert_eq!(ellipsised_word("par/scale2-very-long-branch", 7), "par/sca\u{2026}");
    }
}
