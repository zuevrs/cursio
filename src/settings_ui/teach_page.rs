//! The part of the Agents page that teaches the agents about Cursio, and the two caps on agents that start agents under it.
//!
//! Teaching links the built-in `cursio` skill (`library::builtin_skills`) in each ticked agent's skills folder, adds Cursio's
//! start-of-session hook entry to that agent's own settings (`install::change_in_folder`) so a session started inside Cursio is
//! told where it is and what it can do, and turns `tell_agents` on. A switch in the block turns just the start-of-session hint
//! (`tell_agents`) off and on without touching the skill; Remove takes away only what is Cursio's (the skill link and the hook
//! entry that runs Cursio's command), leaving everything else in the agent's settings untouched.
//! The caps are `[orchestration]` of the config, which the server reads at each start, so a change is in force at once.

use super::*;
use crate::install::Hooked;
use crate::library::{Agent as Who, Folders, Library, State as Has};
use crate::library_cmd::{self, Said};
use crate::library_skills;

/// The skill that is given: the one that is built into Cursio.
const SKILL: &str = "cursio";
/// What teaching is called, here and in the welcome, which asks it once: the title of the block's row for a search, the one that is lit
/// when the page is opened at it, and (in the palette's own capitals) the command that opens the page there.
pub(crate) const TEACH: &str = "Teach my agents about Cursio";
/// What the block says about the skill and the start-of-session hint.
pub(super) const TEACH_WORDS: &str = concat!(
    "A thin skill in each agent's skills folder tells it how to start and ask other agents with Cursio. ",
    "It also adds a small hook to each agent's own settings that tells the agent, when a session starts inside Cursio, where it is and what it can do. Turn it off here at any time; Remove takes both away.",
);
/// Title of the switch that toggles `tell_agents` without touching the skill: the second half of what teaching does, named for what
/// it is and not a second name for the whole.
const TELL_AGENTS: &str = "Note at the start of a session";
/// How far the steppers go: the levels down, and the agents each.
const LEVELS: (u32, u32) = (1, 3);
const EACH: (u32, u32) = (1, 12);

/// How one agent on this Mac stands with the `cursio` skill and the start-of-session hint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TeachRow {
    pub agent: Who,
    pub skill: Has,
    pub hooked: Option<Hooked>,
}

impl TeachRow {
    /// Whether this agent has anything of Cursio's that `Remove` can take away.
    fn has_anything(&self) -> bool {
        self.skill == Has::Installed
            || matches!(self.hooked, Some(Hooked::Yes | Hooked::Partly(..) | Hooked::Untrusted(..)))
    }
}

/// What the part remembers between frames.
#[derive(Default)]
pub(super) struct TeachPage {
    /// The agents that the person switched off. Those that are here and are not in this list are ticked: teaching all of them is one
    /// press, and an agent that turns up later is among them.
    pub(super) unticked: HashSet<Who>,
    /// What the last run said, a line each, and whether the line is a failure.
    pub(super) said: Vec<(String, bool)>,
    /// A run is going on: nothing else is started until it is over.
    pub(super) busy: bool,
    task: Option<Task<()>>,
    /// Test override for the library and agent folders so window tests never touch the user's home.
    pub(super) places: Option<(Library, Folders)>,
}

/// The agents of `here` that are ticked.
fn ticked(here: &[TeachRow], unticked: &HashSet<Who>) -> Vec<Who> {
    here.iter().map(|row| row.agent).filter(|agent| !unticked.contains(agent)).collect()
}

/// What `cursio library` is given to teach these agents, or to take the skill from them.
fn args(remove: bool, agents: &[Who]) -> Vec<String> {
    let mut args = vec![if remove { "uninstall" } else { "install" }.to_string(), SKILL.to_string()];
    for agent in agents {
        args.push("--agent".to_string());
        args.push(agent.word().to_string());
    }
    args
}

/// How an agent stands with the skill and the start-of-session hint, in the words of its row, and whether that is something to look at.
pub(crate) fn standing(row: &TeachRow) -> (String, bool) {
    if let Has::Different(why) = &row.skill {
        return (format!("Left alone: {why}"), true);
    }
    if let Some(Hooked::Unreadable(why)) = &row.hooked {
        return (format!("Left alone: {why}"), true);
    }
    match &row.skill {
        Has::Installed if !row.agent.can_take_hint() => {
            ("Taught: skill only (this agent cannot take a hint)".to_string(), false)
        }
        Has::Installed if row.hooked == Some(Hooked::Yes) => {
            ("Taught: skill and start-of-session hint".to_string(), false)
        }
        Has::Installed => ("Taught: skill only".to_string(), false),
        Has::Not => ("Not taught yet".to_string(), false),
        Has::Different(why) => (format!("Left alone: {why}"), true),
    }
}

/// The agents that are present in `folders` and read skills, and how the skill and start-of-session hint stand with each.
pub(crate) fn teach_here_in(library: &Library, folders: &Folders) -> Vec<TeachRow> {
    library_skills::chips(library, folders, SKILL)
        .into_iter()
        .map(|(agent, skill)| {
            let hooked = agent
                .can_take_hint()
                .then(|| crate::install::hooked_in_folder(agent.word(), folders.folder(agent)).0);
            TeachRow { agent, skill, hooked }
        })
        .collect()
}

/// Links (or removes) the `cursio` skill and installs (or removes) Cursio's session hooks in `folders` for `agents`.
pub(crate) fn teach_apply(
    library: &Library,
    folders: &Folders,
    remove: bool,
    agents: &[Who],
) -> Vec<(String, bool)> {
    if agents.is_empty() {
        return Vec::new();
    }
    let mut said = Said::default();
    library_cmd::run_with(library, folders, &args(remove, agents), &mut said);
    let mut lines = said_lines(&said);
    let verb = if remove { "uninstall" } else { "install" };
    let after_skills = library_skills::chips(library, folders, SKILL);
    for &agent in agents {
        if !agent.can_take_hint() {
            continue;
        }
        if !remove
            && matches!(
                after_skills.iter().find(|(who, _)| *who == agent),
                Some((_, Has::Different(_)))
            )
        {
            continue;
        }
        let (hook_lines, problem) = crate::install::change_in_folder(verb, agent.word(), folders.folder(agent));
        for line in hook_lines {
            lines.push((format!("{}: {line}", agent.title()), false));
        }
        if let Some(problem) = problem {
            lines.push((format!("{}: {problem}", agent.title()), true));
        }
    }
    lines
}

/// What a run said, a line each: what the command printed, and what it complained of (those are the failures).
fn said_lines(said: &Said) -> Vec<(String, bool)> {
    let mut lines: Vec<(String, bool)> = said
        .out
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| (line.trim_start_matches("! ").to_string(), line.starts_with("! ")))
        .collect();
    lines.extend(said.err.lines().map(|line| (line.trim_start_matches("cursio library: ").to_string(), true)));
    lines
}

/// A small number in words, as the caps are told: `six`; a large one as it is.
fn number_word(number: u32) -> String {
    const WORDS: [&str; 13] =
        ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    WORDS.get(number as usize).map_or_else(|| number.to_string(), |word| (*word).to_string())
}

/// The two caps in a line, as the row of the switch says them: `Each agent may start up to six agents, one level down`.
pub(super) fn caps_words(enabled: bool, levels: u32, each: u32) -> String {
    if !enabled {
        return "Agents may not start other agents".to_string();
    }
    let agents = if each == 1 { "one agent".to_string() } else { format!("{} agents", number_word(each)) };
    let level = if levels == 1 { "one level".to_string() } else { format!("{} levels", number_word(levels)) };
    format!("Each agent may start up to {agents}, {level} down")
}

/// What the row of the switch for bringing a tab to the front says of it: what an agent can do with a tab, with the switch on and off.
pub(super) fn focus_words(on: bool) -> &'static str {
    if on {
        "On: an agent can bring a tab to the front when it asks to."
    } else {
        "Off: an agent can open a tab, and you get a note with a Go button; it never moves you."
    }
}

impl SettingsView {
    fn teach_places(&self) -> (Library, Folders) {
        self.teach
            .places
            .clone()
            .unwrap_or_else(|| (Library::current(), Folders::current()))
    }

    /// The agents that are here and read skills, and how the skill and start-of-session hint stand with each.
    fn teach_here(&self) -> Vec<TeachRow> {
        let (library, folders) = self.teach_places();
        teach_here_in(&library, &folders)
    }

    /// The rows of the Agents page for this: the block that teaches, the three rows that say how far agents may go in starting
    /// agents of their own, and the one that says whether an agent may bring a tab to the front, each with its control.
    pub(super) fn teach_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        let orchestration = &self.config.orchestration;
        let (enabled, levels, each) = (orchestration.enabled, orchestration.max_depth, orchestration.max_children);
        let here = self.teach_here();
        let on = self.switch("agents-may-start", enabled, Pick::AgentsMayStartAgents, cx);
        let may_focus = self.config.agents_may_focus;
        let focus_switch = self.switch("agents-may-focus", may_focus, Pick::AgentsMayFocus, cx);
        let levels_stepper = self.stepper(
            "agent-levels",
            levels.to_string(),
            (levels > LEVELS.0).then(|| Pick::AgentLevels(levels - 1)),
            (levels < LEVELS.1).then(|| Pick::AgentLevels(levels + 1)),
            cx,
        );
        let each_stepper = self.stepper(
            "agent-each",
            each.to_string(),
            (each > EACH.0).then(|| Pick::AgentsEach(each - 1)),
            (each < EACH.1).then(|| Pick::AgentsEach(each + 1)),
            cx,
        );
        vec![
            Item::Block {
                label: TEACH,
                words: "teach skill skills cursio library install remove agents claude codex cursor opencode omp pi thin start ask subagents tell hint session",
                body: self.teach_block(&here, cx).into_any_element(),
            },
            Item::Heading("Agents that start agents"),
            self.row_told(
                "Agents may start agents",
                Some((SharedString::from(caps_words(enabled, levels, each)), theme.text_dim)),
                "teach orchestration subagents spawn start agents allow cap limit off on",
                on,
            ),
            self.row(
                "Levels down",
                "One is an agent and the agents it started",
                "teach orchestration depth levels nested grandchildren cap limit",
                levels_stepper,
            ),
            self.row(
                "Agents each",
                "How many an agent may have started at once",
                "teach orchestration children each at once cap limit",
                each_stepper,
            ),
            self.row_told(
                "Let agents bring a tab to the front",
                Some((SharedString::from(focus_words(may_focus)), theme.text_dim)),
                "teach tab tabs focus front go note move allow agents bring may_focus",
                focus_switch,
            ),
        ]
    }

    /// The block: what teaching is, a row for each agent that is here (ticked, and how the skill and hint stand with it),
    /// the two buttons, the switch for the start-of-session hint, and what the last run said.
    fn teach_block(&self, here: &[TeachRow], cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let agents = ticked(here, &self.teach.unticked);
        let taught = here.iter().filter(|row| agents.contains(&row.agent) && row.has_anything()).count();
        let rows: Vec<Div> = here
            .iter()
            .enumerate()
            .map(|(ix, row)| {
                let agent = row.agent;
                let on = !self.teach.unticked.contains(&agent);
                let (said, look_at) = standing(row);
                let name = agent.title();
                let face = match crate::mark::auto_logo(name) {
                    Some(path) => widgets::Face::Logo(path),
                    None => widgets::Face::Initials(crate::rail::monogram(name)),
                };
                let tick = div()
                    .size(px(16.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(design::R_SMALL))
                    .bg(if on { theme.accent } else { design::selected(&theme, Tone::Raised) })
                    .when(on, |this| this.child(glyph(assets::CHECK, controls::ICON_SMALL, theme.on_fill)));
                let words = div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(div().text_size(px(13.5)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(name))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.0))
                            .text_color(if look_at { theme.warn } else { theme.text_dim })
                            .child(SharedString::from(said)),
                    );
                let whole = div()
                    .id(("teach-agent", ix))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(controls::MD))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.teach_toggle(agent, cx)))
                    .child(tick)
                    .child(widgets::disc(28.0, crate::mark::auto_rgb(name), face, None, theme))
                    .child(words);
                self.list_row().child(named(whole, move || format!("teach-tick-{}", agent.word())))
            })
            .collect();
        let none = rows.is_empty();
        let busy = self.teach.busy;
        let teach = named(
            widgets::button("teach-run", "Teach", Kind::Primary, theme)
                .disabled(busy || agents.is_empty())
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.teach_run(false, cx))),
            || "teach-run".to_string(),
        );
        let remove = named(
            widgets::button("teach-remove", "Remove", Kind::Secondary, theme)
                .disabled(busy || taught == 0)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.teach_run(true, cx))),
            || "teach-remove".to_string(),
        );
        let tell_switch = self.switch("tell-agents", self.config.tell_agents, Pick::TellAgents, cx);
        let tell_flip = tell_switch.flip.clone();
        let tell_row = self.row_line(
            Row {
                title: TELL_AGENTS,
                detail: Some((
                    SharedString::from("Tells the agent where it is and what it can do. The skill stays when this is off"),
                    theme.text_dim,
                )),
                words: "tell agents hint session start cursio",
                control: tell_switch.into_any_element(),
                tall: false,
                flip: Some(tell_flip),
            },
            false,
        );
        let said: Vec<Div> = self
            .teach
            .said
            .iter()
            .map(|(line, bad)| {
                div()
                    .text_size(px(12.0))
                    .line_height(px(17.0))
                    .text_color(if *bad { theme.danger } else { theme.text_dim })
                    .child(SharedString::from(line.clone()))
            })
            .collect();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(controls::settings_section_header(
                TEACH,
                TEACH_WORDS,
                &theme,
            ))
            .when(none, |column| {
                column.child(self.list_card(vec![div().child(
                    controls::state_block(
                        controls::Phase::Empty,
                        controls::Room::Panel,
                        controls::no_agent_found(controls::AgentKind::ReadsSkills, controls::Host::ThisMac),
                        &theme,
                    )
                    .icon(assets::BOT)
                    .named("state-teach-none"),
                )]))
            })
            .when(!none, |column| column.child(self.list_card(rows)))
            .when(!none, |column| {
                column.child(div().px(px(controls::MD)).flex().items_center().gap(px(controls::SM)).child(teach).child(remove))
            })
            .child(tell_row)
            .when(!said.is_empty(), |column| {
                column.child(div().px(px(controls::MD)).flex().flex_col().gap(px(2.0)).children(said))
            })
    }

    /// A row was pressed: that agent is ticked, or not.
    fn teach_toggle(&mut self, agent: Who, cx: &mut Context<Self>) {
        if !self.teach.unticked.remove(&agent) {
            self.teach.unticked.insert(agent);
        }
        cx.notify();
    }

    /// Teach, or Remove: links/unlinks the `cursio` skill and installs/removes Cursio's session hooks for the ticked agents,
    /// away from the interface's thread; teaching also turns `tell_agents` on.
    pub(super) fn teach_run(&mut self, remove: bool, cx: &mut Context<Self>) {
        let agents = ticked(&self.teach_here(), &self.teach.unticked);
        if self.teach.busy || agents.is_empty() {
            return;
        }
        if !remove && !self.config.tell_agents {
            self.pick(Pick::TellAgents(true), cx);
        }
        let (library, folders) = self.teach_places();
        self.teach.busy = true;
        self.teach.said.clear();
        self.teach.task = Some(cx.spawn(async move |this, cx| {
            let lines = cx
                .background_executor()
                .spawn(async move { teach_apply(&library, &folders, remove, &agents) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.teach.said = lines;
                this.teach.busy = false;
                this.teach.task = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// What the Teach block says on the Agents page, for tests.
    pub(super) fn teach_describe(&self) -> String {
        if self.page != Page::Agents {
            return String::new();
        }
        let mut out = format!(
            "  tell agents: {}\n  agents may focus: {}\n  teach words: {TEACH_WORDS}\n",
            if self.config.tell_agents { "on" } else { "off" },
            if self.config.agents_may_focus { "on" } else { "off" },
        );
        let here = self.teach_here();
        if here.is_empty() {
            out.push_str("  teach agents: none\n");
        } else {
            let list: Vec<String> = here
                .iter()
                .map(|row| {
                    let ticked = if self.teach.unticked.contains(&row.agent) { "off" } else { "ticked" };
                    let (said, _) = standing(row);
                    format!("{} ({ticked}): {said}", row.agent.title())
                })
                .collect();
            out.push_str(&format!("  teach agents: {}\n", list.join("; ")));
        }
        for (line, bad) in &self.teach.said {
            out.push_str(&format!("  teach said{}: {line}\n", if *bad { " (trouble)" } else { "" }));
        }
        out
    }

    /// The Agents page at the block that teaches the agents, with the caps under it: what the palette's Teach My Agents About Cursio asks
    /// for, and what the note on a row that was refused a start points at. The page is scrolled to the block, which is lit a moment, as
    /// when a search is gone to it.
    pub fn show_teach(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Agents, window, cx);
        window.focus(&self.focus, cx);
        self.flash_epoch = self.flash_epoch.wrapping_add(1);
        let epoch = self.flash_epoch;
        self.flash = Some(Flash { page: Page::Agents, title: TEACH, epoch, scrolled: std::cell::Cell::new(0) });
        self._flash_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FLASH).await;
            let _ = this.update(cx, |this, cx| {
                this.flash = None;
                cx.notify();
            });
        }));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teaching_has_one_name_and_the_switch_beside_it_is_not_a_second_one() {
        assert_eq!(TEACH, "Teach my agents about Cursio");
        // The switch is the note at the start of a session, which is half of what teaching does: it names that, and not the whole.
        assert_ne!(TELL_AGENTS, TEACH);
        assert!(!TELL_AGENTS.contains("Cursio") && !TELL_AGENTS.to_lowercase().contains("teach"), "{TELL_AGENTS}");
    }

    #[test]
    fn the_agents_that_are_here_are_ticked_unless_the_person_switched_them_off() {
        let here = [
            TeachRow { agent: Who::Claude, skill: Has::Installed, hooked: Some(Hooked::Yes) },
            TeachRow { agent: Who::Codex, skill: Has::Not, hooked: Some(Hooked::No) },
            TeachRow { agent: Who::Pi, skill: Has::Not, hooked: None },
        ];
        let mut off = HashSet::new();
        assert_eq!(ticked(&here, &off), [Who::Claude, Who::Codex, Who::Pi]);
        off.insert(Who::Codex);
        // One that is not here is not ticked either way.
        off.insert(Who::Omp);
        assert_eq!(ticked(&here, &off), [Who::Claude, Who::Pi]);
        assert_eq!(ticked(&[], &off), []);
    }

    #[test]
    fn teaching_and_taking_back_are_the_library_commands_for_the_one_skill_and_each_agent() {
        assert_eq!(args(false, &[Who::Claude, Who::Codex]), ["install", "cursio", "--agent", "claude", "--agent", "codex"]);
        assert_eq!(args(true, &[Who::Pi]), ["uninstall", "cursio", "--agent", "pi"]);
        // The command line takes it as it is given: the skill is the built-in one, and it needs no `skill` word before it.
        assert!(crate::library::is_builtin_skill(SKILL));
    }

    #[test]
    fn a_row_says_how_the_skill_and_start_of_session_hint_stand_and_looks_at_what_is_in_the_way() {
        assert_eq!(
            standing(&TeachRow { agent: Who::Claude, skill: Has::Not, hooked: Some(Hooked::No) }),
            ("Not taught yet".to_string(), false)
        );
        assert_eq!(
            standing(&TeachRow { agent: Who::Claude, skill: Has::Installed, hooked: Some(Hooked::Yes) }),
            ("Taught: skill and start-of-session hint".to_string(), false)
        );
        assert_eq!(
            standing(&TeachRow { agent: Who::OpenCode, skill: Has::Installed, hooked: None }),
            ("Taught: skill only (this agent cannot take a hint)".to_string(), false)
        );
        assert_eq!(
            standing(&TeachRow { agent: Who::Omp, skill: Has::Installed, hooked: None }),
            ("Taught: skill only (this agent cannot take a hint)".to_string(), false)
        );
        assert_eq!(
            standing(&TeachRow { agent: Who::Pi, skill: Has::Installed, hooked: None }),
            ("Taught: skill only (this agent cannot take a hint)".to_string(), false)
        );
        let (said, look_at) = standing(&TeachRow {
            agent: Who::Claude,
            skill: Has::Different("~/.claude/skills/cursio is a folder of its own".to_string()),
            hooked: Some(Hooked::No),
        });
        assert!(look_at && said.contains("folder of its own") && said.starts_with("Left alone: "), "{said}");
        let (said, look_at) = standing(&TeachRow {
            agent: Who::Claude,
            skill: Has::Not,
            hooked: Some(Hooked::Unreadable("~/.claude/settings.json is not valid JSON".to_string())),
        });
        assert!(look_at && said.contains("not valid JSON") && said.starts_with("Left alone: "), "{said}");
    }

    #[test]
    fn the_caps_are_said_in_words_and_off_says_so() {
        assert_eq!(caps_words(true, 1, 6), "Each agent may start up to six agents, one level down");
        assert_eq!(caps_words(true, 2, 1), "Each agent may start up to one agent, two levels down");
        assert_eq!(caps_words(true, 3, 12), "Each agent may start up to twelve agents, three levels down");
        assert_eq!(caps_words(true, 1, 13), "Each agent may start up to 13 agents, one level down");
        assert_eq!(caps_words(false, 1, 6), "Agents may not start other agents");
        // The steppers stay inside what the server can be asked for.
        assert!(LEVELS.0 >= 1 && EACH.0 >= 1 && LEVELS.1 >= LEVELS.0 && EACH.1 >= EACH.0);
    }

    #[test]
    fn the_row_for_tabs_that_agents_bring_forward_says_what_each_state_lets_an_agent_do() {
        assert_eq!(focus_words(false), "Off: an agent can open a tab, and you get a note with a Go button; it never moves you.");
        assert_eq!(focus_words(true), "On: an agent can bring a tab to the front when it asks to.");
    }

    #[test]
    fn what_a_run_said_is_a_line_each_and_what_went_wrong_is_marked() {
        let said = Said {
            out: "Claude Code: linked ~/.claude/skills/cursio\n\n! Codex: cursio: it is a folder of its own\n".to_string(),
            err: "cursio library: unknown agent `x`\n".to_string(),
        };
        assert_eq!(
            said_lines(&said),
            [
                ("Claude Code: linked ~/.claude/skills/cursio".to_string(), false),
                ("Codex: cursio: it is a folder of its own".to_string(), true),
                ("unknown agent `x`".to_string(), true),
            ]
        );
    }

    #[test]
    fn teaching_links_the_skill_and_adds_the_session_hook_and_remove_takes_only_cursios_away() {
        let dir = std::env::temp_dir().join(format!("cursio-teach-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let folders = Folders::under(&dir);
        std::fs::create_dir_all(&folders.claude).unwrap();
        std::fs::create_dir_all(&folders.codex).unwrap();
        std::fs::create_dir_all(&folders.cursor).unwrap();
        std::fs::create_dir_all(&folders.opencode).unwrap();
        std::fs::create_dir_all(&folders.omp).unwrap();
        std::fs::create_dir_all(&folders.pi).unwrap();
        // Pre-populate a user hook in Claude's settings.json to verify Remove leaves it untouched.
        let claude_settings = folders.claude.join("settings.json");
        std::fs::write(
            &claude_settings,
            r#"{"hooks":{"SessionStart":[{"hooks":[{"type":"command","command":"echo custom-user-hook"}]}]}}"#,
        )
        .unwrap();

        let library = Library::at(dir.join("lib"));
        let all_six = [Who::Claude, Who::Codex, Who::Cursor, Who::OpenCode, Who::Omp, Who::Pi];
        let lines = teach_apply(&library, &folders, false, &all_six);
        assert!(lines.iter().all(|(_, bad)| !*bad), "{lines:?}");

        for who in all_six {
            let link = folders.skills_dir(who).unwrap().join(SKILL);
            assert!(
                std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink(),
                "{who:?}: expected symlink at {}",
                link.display()
            );
            assert!(link.join("SKILL.md").is_file(), "{who:?}: expected SKILL.md via symlink");
        }

        let rows = teach_here_in(&library, &folders);
        let row_of = |who: Who| rows.iter().find(|r| r.agent == who).unwrap().clone();
        assert_eq!(standing(&row_of(Who::Claude)).0, "Taught: skill and start-of-session hint");
        assert_eq!(standing(&row_of(Who::Codex)).0, "Taught: skill and start-of-session hint");
        assert_eq!(standing(&row_of(Who::Cursor)).0, "Taught: skill and start-of-session hint");
        assert_eq!(standing(&row_of(Who::OpenCode)).0, "Taught: skill only (this agent cannot take a hint)");
        assert_eq!(standing(&row_of(Who::Omp)).0, "Taught: skill only (this agent cannot take a hint)");
        assert_eq!(standing(&row_of(Who::Pi)).0, "Taught: skill only (this agent cannot take a hint)");

        // Backup was written when modifying existing Claude settings.json.
        assert!(folders.claude.join("settings.json.cursio-backup").is_file());

        // Remove on Claude, Cursor and OpenCode removes their skill links and Cursio's hooks, leaving the user's hook
        // intact and leaving Codex, omp and pi untouched.
        let remove_lines = teach_apply(&library, &folders, true, &[Who::Claude, Who::Cursor, Who::OpenCode]);
        assert!(remove_lines.iter().all(|(_, bad)| !*bad), "{remove_lines:?}");

        let rows = teach_here_in(&library, &folders);
        let row_of = |who: Who| rows.iter().find(|r| r.agent == who).unwrap().clone();
        assert_eq!(standing(&row_of(Who::Claude)).0, "Not taught yet");
        assert_eq!(standing(&row_of(Who::Cursor)).0, "Not taught yet");
        assert_eq!(standing(&row_of(Who::OpenCode)).0, "Not taught yet");
        assert_eq!(standing(&row_of(Who::Codex)).0, "Taught: skill and start-of-session hint");
        assert_eq!(standing(&row_of(Who::Omp)).0, "Taught: skill only (this agent cannot take a hint)");
        assert_eq!(standing(&row_of(Who::Pi)).0, "Taught: skill only (this agent cannot take a hint)");
        for removed in [Who::Claude, Who::Cursor, Who::OpenCode] {
            let link = folders.skills_dir(removed).unwrap().join(SKILL);
            assert!(std::fs::symlink_metadata(&link).is_err(), "{removed:?}: symlink should be gone");
        }
        for kept in [Who::Codex, Who::Omp, Who::Pi] {
            let link = folders.skills_dir(kept).unwrap().join(SKILL);
            assert!(link.join("SKILL.md").is_file(), "{kept:?}: symlink should remain intact");
        }

        let after_claude = std::fs::read_to_string(&claude_settings).unwrap();
        assert!(after_claude.contains("echo custom-user-hook"), "{after_claude}");
        assert!(!after_claude.contains("CURSIO_BIN"), "{after_claude}");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
