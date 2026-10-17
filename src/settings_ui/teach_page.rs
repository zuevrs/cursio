//! The part of the Agents page that teaches the agents about Cursio, and the two caps on agents that start agents under it.
//!
//! Teaching is what `cursio library install cursio --agent NAME` does for each agent that is ticked: a link in the agent's skills folder
//! to the one thin skill that Cursio keeps (`library::builtin_skills`), which says how to start, ask and wait for other agents with
//! `cursio agent`. It is the same function as the command line's (`library_cmd::run_with`), run off the interface's thread. Nothing is
//! typed into any agent, no file of an agent's is written but that link, and Remove takes away only a link that is Cursio's.
//! The caps are `[orchestration]` of the config, which the server reads at each start, so a change is in force at once.

use super::*;
use crate::library::{Agent as Who, Folders, Library, State as Has};
use crate::library_cmd::{self, Said};
use crate::library_skills;

/// The skill that is given: the one that is built into Cursio.
const SKILL: &str = "cursio";
/// What the block is called: the title of its row for a search, and the one that is lit when the page is opened at it.
const TEACH: &str = "Teach my agents about Cursio";
/// How far the steppers go: the levels down, and the agents each.
const LEVELS: (u32, u32) = (1, 3);
const EACH: (u32, u32) = (1, 12);

/// What the part remembers between frames.
#[derive(Default)]
pub(super) struct TeachPage {
    /// The agents that the person switched off. Those that are here and are not in this list are ticked: teaching all of them is one
    /// press, and an agent that turns up later is among them.
    unticked: HashSet<Who>,
    /// What the last run said, a line each, and whether the line is a failure.
    said: Vec<(String, bool)>,
    /// A run is going on: nothing else is started until it is over.
    busy: bool,
    task: Option<Task<()>>,
}

/// The agents of `here` that are ticked.
fn ticked(here: &[(Who, Has)], unticked: &HashSet<Who>) -> Vec<Who> {
    here.iter().map(|(agent, _)| *agent).filter(|agent| !unticked.contains(agent)).collect()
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

/// How the skill stands with an agent, in the words of its row, and whether that is something to look at.
fn standing(has: &Has) -> (String, bool) {
    match has {
        Has::Installed => ("Taught: the skill is in its skills folder".to_string(), false),
        Has::Not => ("Not taught yet".to_string(), false),
        Has::Different(why) => (format!("Left alone: {why}"), true),
    }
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

impl SettingsView {
    /// The agents that are here and read skills, and how the skill stands with each.
    fn teach_here(&self) -> Vec<(Who, Has)> {
        library_skills::chips(&Library::current(), &Folders::current(), SKILL)
    }

    /// The rows of the Agents page for this: the block that teaches, and the three rows that say how far agents may go in starting
    /// agents of their own, each with its control.
    pub(super) fn teach_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        let orchestration = &self.config.orchestration;
        let (enabled, levels, each) = (orchestration.enabled, orchestration.max_depth, orchestration.max_children);
        let here = self.teach_here();
        let on = self.switch("agents-may-start", enabled, Pick::AgentsMayStartAgents, cx);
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
                words: "teach skill skills cursio library install remove agents claude codex cursor omp pi thin start ask subagents",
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
        ]
    }

    /// The block: what teaching is in two lines, a row for each agent that is here (ticked, and how the skill stands with it), the two
    /// buttons, and what the last run said.
    fn teach_block(&self, here: &[(Who, Has)], cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let agents = ticked(here, &self.teach.unticked);
        let taught = here.iter().filter(|(agent, has)| agents.contains(agent) && *has == Has::Installed).count();
        let rows: Vec<Div> = here
            .iter()
            .enumerate()
            .map(|(ix, (agent, has))| {
                let agent = *agent;
                let on = !self.teach.unticked.contains(&agent);
                let (said, look_at) = standing(has);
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
                "A thin skill in each agent's skills folder tells it how to start and ask other agents with Cursio.\n\
                 Nothing is typed into any agent; Remove takes the skill away again.",
                &theme,
            ))
            .when(none, |column| {
                column.child(self.list_card(vec![div().child(
                    controls::state_block(controls::Phase::Empty, controls::Room::Panel, "No agent that reads skills was found on This Mac", &theme)
                        .icon(assets::BOT)
                        .named("state-teach-none"),
                )]))
            })
            .when(!none, |column| column.child(self.list_card(rows)))
            .when(!none, |column| {
                column.child(div().px(px(controls::MD)).flex().items_center().gap(px(controls::SM)).child(teach).child(remove))
            })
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

    /// Teach, or Remove: the command line's own function, for the agents that are ticked, away from the interface's thread; what it says
    /// is kept for the block, which then looks at the folders again.
    fn teach_run(&mut self, remove: bool, cx: &mut Context<Self>) {
        let agents = ticked(&self.teach_here(), &self.teach.unticked);
        if self.teach.busy || agents.is_empty() {
            return;
        }
        let args = args(remove, &agents);
        self.teach.busy = true;
        self.teach.said.clear();
        self.teach.task = Some(cx.spawn(async move |this, cx| {
            let said = cx
                .background_executor()
                .spawn(async move {
                    let mut said = Said::default();
                    library_cmd::run_with(&Library::current(), &Folders::current(), &args, &mut said);
                    said
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.teach.said = said_lines(&said);
                this.teach.busy = false;
                this.teach.task = None;
                cx.notify();
            });
        }));
        cx.notify();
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
    fn the_agents_that_are_here_are_ticked_unless_the_person_switched_them_off() {
        let here = [(Who::Claude, Has::Installed), (Who::Codex, Has::Not), (Who::Pi, Has::Not)];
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
    fn a_row_says_how_the_skill_stands_and_looks_at_what_is_in_the_way() {
        assert_eq!(standing(&Has::Not), ("Not taught yet".to_string(), false));
        assert!(standing(&Has::Installed).0.starts_with("Taught"));
        let (said, look_at) = standing(&Has::Different("~/.claude/skills/cursio is a folder of its own".to_string()));
        assert!(look_at && said.contains("folder of its own") && said.starts_with("Left alone"), "{said}");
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
    fn teaching_links_the_skill_into_the_agents_that_are_ticked_and_remove_takes_only_those_links_away() {
        let dir = std::env::temp_dir().join(format!("cursio-teach-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let folders = Folders::under(&dir);
        std::fs::create_dir_all(&folders.claude).unwrap();
        std::fs::create_dir_all(&folders.codex).unwrap();
        let library = Library::at(dir.join("lib"));
        let mut said = Said::default();
        assert_eq!(library_cmd::run_with(&library, &folders, &args(false, &[Who::Claude, Who::Codex]), &mut said), 0, "{}", said.err);
        let stands = |agent: Who| library_skills::chips(&library, &folders, SKILL).into_iter().find(|(who, _)| *who == agent).map(|(_, has)| has);
        assert_eq!(stands(Who::Claude), Some(Has::Installed));
        assert_eq!(stands(Who::Codex), Some(Has::Installed));
        // Nothing but the link is made in an agent's folder; and an agent that is not here is not asked.
        assert!(folders.claude.join("skills").join(SKILL).symlink_metadata().unwrap().file_type().is_symlink());
        assert_eq!(stands(Who::Pi), None);
        let mut said = Said::default();
        assert_eq!(library_cmd::run_with(&library, &folders, &args(true, &[Who::Claude]), &mut said), 0, "{}", said.err);
        assert_eq!(stands(Who::Claude), Some(Has::Not));
        assert_eq!(stands(Who::Codex), Some(Has::Installed), "the one that was not ticked keeps what it was given");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
