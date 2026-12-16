//! What a fork takes from the Thread it was made from (`fix180_thread_quality` t1, b703).
//!
//! A fork is a new session of the same agent. It begins with the agent's own defaults and is named after what it is first told, so a fork of a Thread
//! that was at the second model and effort Low came up at the first model and the top effort, and its head said the first words of the brief
//! (`You are continuing work that was started in Codex, i...`). The fork is the person's own Thread going on in another tab: it keeps the title the
//! parent has (the tab keeps `(fork)` in its name, which says that it is one), and it is asked for the options that the person had chosen, once the
//! agent is up. Nothing is asked for what the fork already has.

use super::*;
use crate::chat::{self, Setting};
use crate::vendors::session_picks::{self, Kind, Look as ScreenLook, choice_for};

/// How long a fork's agent is waited for, in looks (one look each `LOOK`): a minute and a half, as the first message of a hand-off is
/// (`handoff::UP_WITHIN`).
const MOST_LOOKS: u32 = 1800;

/// How often the fork is looked at. A look is a few reads of memory; the options are asked for in the frame after the agent said it is up.
const LOOK: Duration = Duration::from_millis(50);

/// How many looks go by with nothing left to ask, after the agent is up or after the last option that was asked for, before the fork is let
/// go of: a model that was changed can bring other levels of effort, which are asked for when they are there.
const SETTLED_AFTER: u32 = 60;

/// How many looks at an agent that is up (one each `LOOK`) the words that a person said wait for the options to be asked: a second, whatever is left to ask. A link that
/// cannot be told anything is no reason to keep a message from the strip for the minute and a half that the looks go on (`MOST_LOOKS`).
const WORDS_WAIT_LOOKS: u32 = 20;

/// What a fork is given by its parent.
#[derive(Clone, Debug, Default)]
pub(super) struct Inheritance {
    /// The title that the head, the tab and the rail say of the parent, when it has one.
    pub title: Option<String>,
    /// The options of the parent as they stand now.
    pub settings: Vec<Setting>,
}

/// What a pane that is switched to the other form of its agent takes with it (`Workspace::picks_to_carry`): the options that the person had picked in the Thread, and
/// the agent they were picked in, so that they are never given to another one.
#[derive(Clone, Debug)]
pub(super) struct Picks {
    /// The agent's key (`Product::key`).
    pub agent: String,
    pub settings: Vec<Setting>,
}

/// Whether an option is the model: the one that has to be chosen first, since the levels of the others may be those of that model.
fn is_model(setting: &Setting) -> bool {
    setting.id == "model" || setting.category == "model"
}

/// The option of the fork that `setting` of the parent is: the one with its id, and for an option that a reading of the agent's own files made (it has no id: the Thread that comes
/// back was not up yet to say them, `vendors::session_picks`) the fork's option of its kind.
fn own_of<'a>(setting: &Setting, fork: &'a [Setting]) -> Option<&'a Setting> {
    if !setting.id.is_empty() {
        return fork.iter().find(|own| own.id == setting.id);
    }
    [Kind::Model, Kind::Effort, Kind::Mode].into_iter().find(|kind| kind.is(setting)).and_then(|kind| fork.iter().find(|own| kind.is(own)))
}

/// The next option of `parent` that the fork is to be asked for: the fork has it, its own value is another, the parent's value is one that the fork may
/// take, and it was not asked for yet (`asked`). The model comes first. None when nothing is left, or when what is left cannot be asked for
/// (the fork's agent does not offer the value, which a later answer may change). An option that a reading of the agent's files made (it has no id) holds the agent's own word, a
/// model by its concrete id: the fork's choice that the word names is asked for (`session_picks::choice_for`); an option the pane held is matched by its exact value, as it always was.
pub(super) fn to_repeat(parent: &[Setting], fork: &[Setting], asked: &[String]) -> Option<(String, String)> {
    let first = parent.iter().filter(|setting| is_model(setting));
    let rest = parent.iter().filter(|setting| !is_model(setting));
    first.chain(rest).find_map(|setting| {
        if setting.current.is_empty() {
            return None;
        }
        let own = own_of(setting, fork)?;
        if asked.contains(&own.id) {
            return None;
        }
        let takes = if setting.id.is_empty() {
            choice_for(&setting.current, &own.choices, is_model(own))?
        } else {
            own.choices.iter().find(|choice| choice.value == setting.current)?
        };
        (own.current != takes.value).then(|| (own.id.clone(), takes.value.clone()))
    })
}

/// What a look at a Thread leaves alone: what was asked for already, what the person set in it themselves (`by_hand`: a value that differs from the one before it is then their
/// pick and not the Thread's lag, and asking the old value over it undid the person's chip a moment after the press), and the level that the agent's own settings force
/// (`chat_options::footer_in`, `build176_switch_keeps_the_picks` s3), which the agent would take no notice of. Those files are read only where the agent runs on this computer (`here`).
fn left_alone(asked: &[String], by_hand: &[String], log: &chat::ChatLog, here: bool) -> Vec<String> {
    let forced = crate::chat_options::footer_in(&log.who, &log.settings, log.folder_text_here(here).as_deref()).model.and_then(|model| model.forced).map(|forced| forced.id);
    asked.iter().chain(by_hand).cloned().chain(forced).collect()
}

/// What one look at a fork decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    /// The agent is not up yet.
    Waiting,
    /// An option was asked for.
    Asked,
    /// The agent is up and there is nothing to ask for now.
    Nothing,
    /// The conversation ended, or the pane is gone: no more looks.
    Over,
}

/// Whether another look is wanted after `looks` of them, `quiet` of which in a row found nothing to ask. A fork whose agent never comes up is
/// let go of at the end of `MOST_LOOKS`, and so is one that cannot be told (an option that is asked for at every look and never goes).
fn goes_on(looks: u32, quiet: u32, step: Look) -> bool {
    looks < MOST_LOOKS
        && match step {
            Look::Over => false,
            Look::Waiting | Look::Asked => true,
            Look::Nothing => quiet < SETTLED_AFTER,
        }
}

#[cfg(test)]
thread_local! {
    /// What a fork was asked for, in order, as a window test reads it: nothing runs an agent there, and nothing else shows what the window said.
    static ASKED_IN_TEST: std::cell::RefCell<Vec<(PaneId, String, String)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What forks were asked for since the last call, for a window test.
#[cfg(test)]
pub(super) fn asked_in_test() -> Vec<(PaneId, String, String)> {
    ASKED_IN_TEST.with(|asked| std::mem::take(&mut *asked.borrow_mut()))
}

impl Workspace {
    /// What the Thread in `parent` gives a fork of it.
    pub(super) fn inheritance_of(&self, parent: PaneId, cx: &gpui_kit::App) -> Inheritance {
        let Some(pane) = self.panes.get(&parent) else { return Inheritance::default() };
        let terminal = pane.terminal.read(cx);
        Inheritance {
            title: terminal.title.clone().filter(|title| !title.trim().is_empty()),
            settings: terminal.chat().map(|log| log.settings.clone()).unwrap_or_default(),
        }
    }

    /// What the person has picked in the pane `id` that a switch to the other form of its agent is to keep (`build176_switch_keeps_the_picks`): what a Thread has now
    /// (a fork is given the same: nothing is asked for what the next Thread already has), or what a screen holds from its Thread (`Terminal::carries_picks`), and none of it
    /// for a screen whose agent is not the one the picks were made in (the person ran another one there). A pane that is still opening has no agent that can be read, and is
    /// the one it was made for.
    pub(super) fn picks_to_carry(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Picks> {
        let terminal = self.panes.get(&id)?.terminal.read(cx);
        let in_front = self.switch_of(id, cx).map(|switch| switch.product.key().to_string());
        if let Some(log) = terminal.chat().filter(|log| !log.settings.is_empty()) {
            let agent = in_front.or_else(|| crate::sessions::Product::named(&log.who).map(|product| product.key().to_string()))?;
            return Some(Picks { agent, settings: log.settings.clone() });
        }
        let (agent, settings) = terminal.picks()?;
        in_front.as_deref().is_none_or(|key| key == agent).then(|| Picks { agent: agent.to_string(), settings: settings.to_vec() })
    }

    /// `held` (what `picks_to_carry` gave for the pane `id`) with what the person did on the agent's own screen laid over it, for a screen that goes to a Thread of `session` in `cwd`: the
    /// model, the level and the mode that the agent's own files say were set after the screen began (`vendors::session_picks`). What the screen did not touch stays what the Thread had,
    /// and a screen that began as a screen, with nothing held, gets what it did. The files are read only for a screen on this computer that goes to a Thread of a session, by an agent whose card
    /// has a reader. A screen that has sent nothing has no session and no file yet, and what the person chose on it is on its own rows, which are read from the pane's grid (here wherever the agent
    /// runs) and are a hint that is never above a file. For Claude Code and Codex the rows say the level (Claude Code's also the mode) and fill the kinds that no file named
    /// (`vendors::session_picks_screen`). Cursor Agent makes its chat's store, and OpenCode its session in the database, with the FIRST message, so a mode that was chosen with Shift+Tab or Tab before
    /// it is in no file at all, and the foot line of the screen, or the prompt box, is all that says it (`session_picks::mode_on_screen`, read where no file says a mode). Where no word is found, or
    /// a reading fails: `held` as it was.
    pub(super) fn picks_seen_on_screen(&self, id: PaneId, held: Option<Picks>, session: Option<&str>, cwd: Option<&Path>, cx: &gpui_kit::App) -> Option<Picks> {
        let Some(switch) = self.switch_of(id, cx).filter(|switch| switch.from == Form::Terminal) else { return held };
        let Some(terminal) = self.panes.get(&id).map(|pane| pane.terminal.read(cx)) else { return held };
        let files = match (session, cwd.or(switch.cwd.as_deref()), self.machine.is_none()) {
            (Some(session), Some(cwd), true) => {
                // The two agents that keep the model that was picked last in one file for the whole machine are read through it only for a screen that stands alone (`Look::alone`).
                let alone = !self.another_screen_of(id, switch.product, cx);
                session_picks::read(&ScreenLook { product: switch.product, cwd, session, since: terminal.program_began(), alone })
            }
            _ => session_picks::Found::default(),
        };
        // Two readers of the screen's rows, for different agents: `fill` for Claude Code and Codex, `mode_on_screen` for Cursor Agent and OpenCode (it says nothing for the others). A kind that a file
        // or the first reader named is not looked for again.
        let mut found = crate::vendors::session_picks_screen::fill(files, switch.product, || terminal.screen_and_cursor_at_rest().map(|(screen, _)| screen));
        if found.mode.is_none() {
            found.mode = terminal.screen_and_cursor_at_rest().and_then(|(screen, _)| session_picks::mode_on_screen(switch.product, &screen));
        }
        if found.is_empty() {
            return held;
        }
        let settings = found.over(held.as_ref().map(|picks| picks.settings.as_slice()).unwrap_or_default());
        Some(Picks { agent: switch.product.key().to_string(), settings })
    }

    /// The pane `new` took the place of a pane whose picks were `picks`: the pane holds them (a screen has no options that the window reads, and a Thread that is still
    /// coming up has none yet, so a second switch goes on with them), and a Thread (`to_thread`) is asked for them once its agent is up.
    pub(super) fn keep_picks(&mut self, new: PaneId, picks: Picks, to_thread: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(terminal) = self.panes.get(&new).map(|pane| pane.terminal.clone()) {
            terminal.update(cx, |terminal, _| terminal.carries_picks(&picks.agent, picks.settings.clone()));
        }
        if to_thread {
            self.carry_options_into(new, picks.settings, window, cx);
        }
    }

    /// The brief of a fork waits for the first words of the person (`prelude` is `handoff::quiet_prelude` of its first message): the card of the pointer
    /// is in the Thread now, and the pointer goes in front of the message that is sent next. It is what a switch of agent does where the last turn ended
    /// well (`replace_chat_in_pane`), and it costs no turn of the agent that answers a brief and nothing else (`noted`).
    pub(super) fn keep_brief_for_first_words(&mut self, pane: PaneId, prelude: String, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(terminal) = self.panes.get(&pane).map(|pane| pane.terminal.clone()) {
            terminal.update(cx, |terminal, cx| terminal.waits_with_pointer(&prelude, cx));
        }
        self.chat_changed(pane, window, cx);
        if let Some(chat) = self.panes.get(&pane).and_then(|pane| pane.chat.clone()) {
            chat.update(cx, |chat, cx| chat.restore_after_restart(Default::default(), Some(prelude), window, cx));
        }
    }

    /// The pane `fork` of a new tab is the Thread of `parent` going on: it has the title, and it is asked for the options when its agent is up.
    pub(super) fn give_fork_its_parent(&mut self, fork: PaneId, parent: Inheritance, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(terminal) = self.panes.get(&fork).map(|pane| pane.terminal.clone()) {
            terminal.update(cx, |terminal, _| terminal.carries_title(parent.title.clone()));
        }
        self.carry_options_into(fork, parent.settings, window, cx);
    }

    /// The Thread in `pane` is asked for the options in `wanted`, one at a time and the model first, once its agent is up (`to_repeat`: nothing is asked
    /// for what the Thread has already). A fork is given its parent's this way, and so is a Thread that comes back from the agent's own screen
    /// (`keep_picks`, `build176_switch_keeps_the_picks`): a new Thread on an old session begins at what the agent gives a session, and the person's picks
    /// are not its.
    pub(super) fn carry_options_into(&mut self, pane: PaneId, wanted: Vec<Setting>, window: &mut Window, cx: &mut Context<Self>) {
        if wanted.is_empty() {
            return;
        }
        // What the person says before they are asked waits for them: the agent's first turn is to run as the person set the Thread up (`Terminal::picks_wait`).
        if let Some(terminal) = self.panes.get(&pane).map(|pane| pane.terminal.clone()) {
            terminal.update(cx, |terminal, _| terminal.picks_wait = true);
        }
        cx.spawn_in(window, async move |this, cx| {
            let (mut looks, mut quiet, mut up_looks) = (0u32, 0u32, 0u32);
            let mut asked: Vec<String> = Vec::new();
            loop {
                let step = this.update_in(cx, |this, _, cx| {
                    let Some(terminal) = this.panes.get(&pane).map(|pane| pane.terminal.clone()) else { return Look::Over };
                    let terminal = terminal.read(cx);
                    match terminal.chat() {
                        Some(log) if log.over => Look::Over,
                        Some(log) if log.ready => match to_repeat(&wanted, &log.settings, &left_alone(&asked, terminal.picks_by_hand(), log, this.machine.is_none())) {
                            Some((id, value)) => {
                                // No agent runs in a window test and nothing is sent there: what would have been is written down.
                                #[cfg(test)]
                                ASKED_IN_TEST.with(|seen| seen.borrow_mut().push((pane, id.clone(), value.clone())));
                                // Not sent now (the agent's sign-in goes on): it is asked for again at the next look. A window test sends nothing, ever, and
                                // the option counts as asked there, so that the next one is looked at.
                                if terminal.send_chat(&chat::Input::Set { id: id.clone(), value }) || cfg!(test) {
                                    asked.push(id);
                                }
                                Look::Asked
                            }
                            None => Look::Nothing,
                        },
                        _ => Look::Waiting,
                    }
                });
                let Ok(step) = step else { return };
                looks += 1;
                quiet = if step == Look::Asked || step == Look::Waiting { 0 } else { quiet + 1 };
                up_looks += u32::from(step == Look::Asked || step == Look::Nothing);
                let again = goes_on(looks, quiet, step);
                // Nothing is left to ask, or no more looks will be taken, or the words have waited long enough: what was said while the options were asked for goes now.
                if !again || step == Look::Nothing || up_looks >= WORDS_WAIT_LOOKS {
                    this.update_in(cx, |this, _, cx| {
                        if let Some(terminal) = this.panes.get(&pane).map(|pane| pane.terminal.clone()) {
                            terminal.update(cx, |terminal, cx| {
                                if std::mem::take(&mut terminal.picks_wait) {
                                    cx.notify();
                                }
                            });
                        }
                    })
                    .ok();
                }
                if !again {
                    return;
                }
                cx.background_executor().timer(LOOK).await;
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::Choose;

    fn setting(id: &str, category: &str, current: &str, values: &[&str]) -> Setting {
        let choices = values.iter().map(|value| Choose { value: value.to_string(), name: value.to_string(), note: String::new(), group: String::new() }).collect();
        Setting { id: id.into(), name: id.into(), category: category.into(), current: current.into(), choices, note: String::new() }
    }

    /// The parent has the second model at the lowest effort, the fork has what the agent gives a new session.
    fn parent_and_fork() -> (Vec<Setting>, Vec<Setting>) {
        (
            vec![setting("effort", "thought_level", "low", &["low", "high"]), setting("model", "model", "sol", &["sol", "ultra"]), setting("mode", "mode", "plan", &["default", "plan"])],
            vec![setting("effort", "thought_level", "high", &["low", "high"]), setting("model", "model", "ultra", &["sol", "ultra"]), setting("mode", "mode", "default", &["default", "plan"])],
        )
    }

    #[test]
    fn the_model_is_asked_for_first_and_then_each_option_that_differs_in_the_order_the_parent_lists_them() {
        let (parent, fork) = parent_and_fork();
        let mut asked = Vec::new();
        let mut order = Vec::new();
        while let Some((id, value)) = to_repeat(&parent, &fork, &asked) {
            order.push((id.clone(), value));
            asked.push(id);
        }
        let words = |id: &str, value: &str| (id.to_string(), value.to_string());
        assert_eq!(order, [words("model", "sol"), words("effort", "low"), words("mode", "plan")]);
    }

    #[test]
    fn what_the_fork_has_already_is_not_asked_for() {
        let (parent, _) = parent_and_fork();
        assert_eq!(to_repeat(&parent, &parent, &[]), None, "the same options: nothing");
    }

    #[test]
    fn a_value_that_the_fork_cannot_take_and_an_option_that_it_has_not_are_left_alone() {
        let (parent, mut fork) = parent_and_fork();
        // The fork's agent does not offer `sol` and has no `mode`: only the effort can be asked for.
        fork[1].choices.retain(|choice| choice.value != "sol");
        fork.retain(|setting| setting.id != "mode");
        assert_eq!(to_repeat(&parent, &fork, &[]), Some(("effort".to_string(), "low".to_string())));
        // A parent that says no value (an agent that was never told its own) asks for none.
        let mut empty = parent.clone();
        for setting in &mut empty {
            setting.current.clear();
        }
        assert_eq!(to_repeat(&empty, &fork, &[]), None);
    }

    #[test]
    fn an_option_that_was_asked_for_is_never_asked_for_again_whatever_the_agent_answered() {
        let (parent, fork) = parent_and_fork();
        let asked = vec!["model".to_string(), "effort".to_string(), "mode".to_string()];
        assert_eq!(to_repeat(&parent, &fork, &asked), None, "an agent that refused the model is not asked again, at every look, for ever");
    }

    /// An option as a reading of the agent's own files makes it: no id, its category, the agent's word.
    fn made(category: &str, current: &str) -> Setting {
        Setting { id: String::new(), name: String::new(), category: category.into(), current: current.into(), choices: Vec::new(), note: String::new() }
    }

    #[test]
    fn an_option_that_a_reading_made_is_matched_to_the_forks_by_its_kind_and_its_word_to_one_of_its_choices() {
        let fork = vec![setting("mode", "mode", "build", &["build", "plan"]), setting("model", "model", "sonnet", &["sonnet", "opus"]), setting("effort", "thought_level", "high", &["low", "high", "max"])];
        let parent = vec![made("mode", "plan"), made("model", "claude-opus-4-5-20251101"), made("thought_level", "max")];
        let mut asked = Vec::new();
        let mut order = Vec::new();
        while let Some((id, value)) = to_repeat(&parent, &fork, &asked) {
            order.push((id.clone(), value));
            asked.push(id);
        }
        let words = |id: &str, value: &str| (id.to_string(), value.to_string());
        assert_eq!(order, [words("model", "opus"), words("mode", "plan"), words("effort", "max")], "the model first, the others as the parent lists them, each under the fork's own id");
        let unknown = vec![made("model", "claude-fable-1"), made("mode", "plan")];
        let only_model: Vec<Setting> = fork.iter().filter(|setting| setting.id == "model").cloned().collect();
        assert_eq!(to_repeat(&unknown, &only_model, &[]), None, "a word that names no choice, and a kind that the fork has no option of, are not asked for");
        assert_eq!(to_repeat(&[made("model", "claude-sonnet-4-5")], &fork, &[]), None, "the fork is at that choice already: nothing to ask");
    }

    /// dsh and Devin: the level that a person picked for one is asked of a Thread of the other only where that Thread lists the very word, and the word that each has for no thinking
    /// (`off`, `none`) is never taken for the other's.
    #[test]
    fn a_level_of_dsh_is_asked_of_a_thread_of_devin_only_where_it_lists_the_word_and_never_as_another() {
        let devin_without = vec![setting("mode", "mode", "accept-edits", &["accept-edits", "plan"]), setting("model", "model", "swe-2", &["swe-2"])];
        let mut devin_with = devin_without.clone();
        devin_with.push(setting("thought_level", "thought_level", "high", &["none", "high", "max"]));
        let dsh = vec![setting("model", "model", "m", &["m"]), setting("reasoning_effort", "thought_level", "high", &["off", "low", "high", "max"])];
        let asks = |picked: &str, thread: &[Setting]| to_repeat(&[made("thought_level", picked)], thread, &[]);
        let words = |id: &str, value: &str| Some((id.to_string(), value.to_string()));
        assert_eq!(asks("max", &devin_without), None, "a Thread of Devin that lists no levels is asked for none");
        assert_eq!(asks("off", &devin_with), None, "`off` is dsh's word for no thinking, and Devin's is `none`");
        assert_eq!(asks("max", &devin_with), words("thought_level", "max"), "a word that both list is asked, under the id that the Thread has");
        assert_eq!(asks("none", &dsh), None, "`none` is Devin's word, and dsh's is `off`");
        assert_eq!(asks("medium", &dsh), None, "a level that dsh does not list is not asked of it");
        assert_eq!(asks("low", &dsh), words("reasoning_effort", "low"));
    }

    #[test]
    fn an_option_the_pane_held_is_matched_by_its_exact_value_as_it_always_was() {
        let fork = vec![setting("model", "model", "sonnet", &["sonnet", "opus"])];
        let held = vec![setting("model", "model", "claude-opus-4-5", &["claude-opus-4-5"])];
        assert_eq!(to_repeat(&held, &fork, &[]), None, "a held model that the fork's list does not hold is not guessed at from a part of its name");
    }

    #[test]
    fn the_looks_end_when_the_agent_is_over_when_nothing_is_left_for_a_while_and_when_it_never_comes_up() {
        assert!(goes_on(1, 0, Look::Waiting) && goes_on(1, 0, Look::Asked));
        assert!(!goes_on(1, 0, Look::Over));
        assert!(goes_on(5, SETTLED_AFTER - 1, Look::Nothing) && !goes_on(5, SETTLED_AFTER, Look::Nothing), "a while after the agent is up with nothing to ask");
        assert!(!goes_on(MOST_LOOKS, 0, Look::Waiting), "an agent that does not come up in a minute and a half is let go of");
        assert!(!goes_on(MOST_LOOKS, 0, Look::Asked), "so is an option that cannot be told");
    }
}
