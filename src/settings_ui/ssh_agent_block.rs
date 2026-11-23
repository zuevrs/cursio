//! The block of the Computers page about the agent that ssh asks for keys (A1065, the Rex Beta survey). What each choice does to an ssh that Cursio starts is `crate::ssh_agent`; this is the
//! page of it: the choice (`System`, `On this Mac`, `Custom`) and, under `Custom`, the socket of the agent, typed and looked at as it is typed (b3513, b3514).
//! A line says what the agent answers when it is asked which keys it holds, with a button that asks again (b3515).
//! A note says that `~/.ssh/config` sets an `IdentityAgent` for some computers, where ssh follows that one and not this choice (b3516).
//! A button opens that file (b3581).
//! The block stands once the list has a computer, as the switch `Only online` does (`computers_items`): a page with none is as short as it was.

use super::*;
use crate::ssh_agent::{self, Choice, Place, Standing};

/// What the search of Settings is matched against for the block, beside its title.
pub(super) const SSH_AGENT_WORDS: &str =
    "ssh agent keys key address custom path system mac keychain authentication sock ssh-add check again passphrase identity identityagent config file open";

/// What the block keeps: the field for the socket of a custom agent, and what the agent said when it was asked.
pub(super) struct Agent {
    /// Where the socket of a custom agent is typed.
    pub(super) path: Entity<Field>,
    /// What the agent said when it was last asked: nothing until it has been (a scripted run never asks).
    standing: Option<Standing>,
    /// The computers for which `~/.ssh/config` names an agent of its own, as last read.
    named: Vec<String>,
    /// A question is on its way, so the line says so and the button waits.
    asking: bool,
    /// The question on its way; a new one takes its place.
    task: Option<Task<()>>,
}

impl Agent {
    pub(super) fn new(theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Agent {
        let path = cx.new(|cx| Field::new(tr!("A path, like ~/.ssh/agent.sock"), theme, 13.0, window, cx));
        Agent { path, standing: None, named: Vec::new(), asking: false, task: None }
    }

    /// The field says what the file has.
    pub(super) fn preset(&self, text: &str, window: &mut Window, cx: &mut Context<SettingsView>) {
        self.path.update(cx, |field, cx| field.preset(text, window, cx));
    }

    /// What was last said is no longer so (the page was left, or the choice changed): the next time the page is open it asks again.
    pub(super) fn forget_answer(&mut self) {
        self.standing = None;
        self.named.clear();
        self.asking = false;
        self.task = None;
    }
}

/// What a choice is called.
fn choice_words(choice: Choice) -> &'static str {
    match choice {
        Choice::System => tr!("System"),
        Choice::Mac => tr!("On this Mac"),
        Choice::Custom => tr!("Custom"),
    }
}

/// What stands under the field for the socket, about what is at the place that was typed: a refusal, in the colour of one, and nothing where the place is a socket or nothing is typed yet.
pub(super) fn place_words(place: Place) -> Option<&'static str> {
    match place {
        Place::Nothing => Some(tr!("No file at that path")),
        Place::NotASocket => Some(tr!("No agent listens at that path")),
        Place::Blank | Place::Socket => None,
    }
}

/// What the line of the agent says of what it answered, and the colour of the words: one sentence, with no full stop.
pub(super) fn standing_words(standing: Option<&Standing>, theme: &Theme) -> (String, Hsla) {
    match standing {
        None => (tr!("Asking the agent\u{2026}").to_string(), theme.text_dim),
        Some(Standing::Keys(n)) => (tr_n!(*n, "The agent holds {n} key", "The agent holds {n} keys"), theme.ok),
        Some(Standing::NoKeys) => (tr!("The agent holds no keys; ssh-add puts one in").to_string(), theme.warn),
        Some(Standing::NotRunning) => (tr!("The agent isn\u{2019}t running").to_string(), theme.danger),
    }
}

/// The note under the line of the agent when `~/.ssh/config` names an agent for `count` of the computers: ssh follows that one there, so the choice above does not reach them.
pub(super) fn identity_words(count: usize) -> Option<String> {
    (count > 0).then(|| {
        tr_n!(
            count,
            "~/.ssh/config sets an IdentityAgent for {n} computer: ssh uses it there and not this choice",
            "~/.ssh/config sets an IdentityAgent for {n} computers: ssh uses them there and not this choice"
        )
    })
}

impl SettingsView {
    /// The block: its title, the choice of where ssh finds its keys, and under `Custom` the field for the socket.
    pub(super) fn ssh_agent_block(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let choice = self.config.ssh_agent;
        let words: Vec<(SharedString, Choice)> = Choice::offered().iter().map(|one| (SharedString::from(choice_words(*one)), *one)).collect();
        let choices = self.choices("ssh-agent", words, choice, Pick::SshAgent, cx);
        let mut rows = vec![self.list_row().child(choices)];
        if choice == Choice::Custom {
            // What is at the typed place is looked at on every frame while the field is on the page: one look at one path.
            let place = ssh_agent::place_of(self.computers.agent.path.read(cx).text());
            let field = self.text_box("ssh-agent-path", &self.computers.agent.path, place_words(place).is_some(), window, cx).flex_1();
            rows.push(
                self.list_row()
                    .flex_col()
                    .items_stretch()
                    .gap(px(controls::XS))
                    .child(div().flex().items_center().gap(px(controls::SM)).child(field).child(named(
                        widgets::button("ssh-agent-use", tr!("Use"), Kind::Secondary, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.use_ssh_path(window, cx))),
                        || "ssh-agent-use".to_string(),
                    )))
                    .child(named(self.note_under_field(place_words(place).map(SharedString::from)), || "ssh-agent-path-note".to_string())),
            );
        }
        // What the agent said: nothing before it was asked (a scripted run never asks), and "Asking" while a question is on its way.
        let asking = self.computers.agent.asking;
        if asking || self.computers.agent.standing.is_some() {
            let (sentence, color) = standing_words(self.computers.agent.standing.as_ref().filter(|_| !asking), &theme);
            rows.push(
                self.list_row()
                    .child(widgets::dot(color, 8.0))
                    .child(named(
                        div().flex_1().min_w_0().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(sentence)),
                        || "ssh-agent-status".to_string(),
                    ))
                    .child(named(
                        widgets::button("ssh-agent-check", tr!("Check again"), Kind::Secondary, theme)
                            .disabled(asking)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.ask_the_agent(cx))),
                        || "ssh-agent-check".to_string(),
                    )),
            );
        }
        if let Some(note) = identity_words(self.computers.agent.named.len()) {
            rows.push(self.list_row().child(named(
                div().flex_1().min_w_0().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(note)),
                || "ssh-agent-note".to_string(),
            )));
        }
        rows.push(
            self.list_row()
                .child(div().flex_1().min_w_0().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from("~/.ssh/config")))
                .child(named(
                    widgets::button("ssh-config-open", tr!("Open SSH config"), Kind::Secondary, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_ssh_config(cx))),
                    || "ssh-config-open".to_string(),
                )),
        );
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(self.block_title(tr!("SSH agent"), tr!("Where ssh finds the keys that it offers to your computers")))
            .child(named(self.list_card(rows), || "ssh-agent-card".to_string()))
    }

    /// What was typed is the socket of the custom agent: it is written as it is, trimmed.
    pub(super) fn use_ssh_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.computers.agent.path.read(cx).text().trim().to_string();
        window.focus(&self.focus, cx);
        self.pick(Pick::SshAgentPath(typed), cx);
    }

    /// Enter in the field of the socket uses it; Escape there leaves the field with what was typed (a second Escape closes the settings). What else is typed is the field's own.
    pub(super) fn ssh_fields_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.computers.agent.path.read(cx).focus.is_focused(window) {
            return false;
        }
        match event.keystroke.key.as_str() {
            "enter" => {
                self.use_ssh_path(window, cx);
                true
            }
            "escape" => {
                window.focus(&self.focus, cx);
                true
            }
            _ => false,
        }
    }

    /// The page was opened: the agent is asked once (the line stays what it said until the choice or the list of computers changes, or the button is pressed).
    pub(super) fn ask_the_agent_once(&mut self, cx: &mut Context<Self>) {
        if self.computers.agent.standing.is_none() && !self.computers.agent.asking && !self.config.machines.is_empty() {
            self.ask_the_agent(cx);
        }
    }

    /// Asks the agent which keys it holds and the ssh configuration which computers name an agent of their own, off the window's thread (a program is started for each).
    pub(super) fn ask_the_agent(&mut self, cx: &mut Context<Self>) {
        // A test that was not told what the questions say asks nothing, and a scripted run, which draws the same picture every time, asks nothing either.
        #[cfg(test)]
        if !ssh_agent::is_said_in_test() {
            return;
        }
        #[cfg(all(feature = "offscreen", not(test)))]
        if crate::widgets::deterministic_clock() {
            return;
        }
        let (choice, path, machines) = (self.config.ssh_agent, self.config.ssh_agent_path.clone(), self.config.machines.clone());
        self.computers.agent.asking = true;
        cx.notify();
        // A test answers on the spot, from what it said the questions say; the window's own thread is never held for a program.
        #[cfg(test)]
        {
            let standing = ssh_agent::check_choice(choice, &path, ssh_agent::mac_socket().as_deref());
            let named = ssh_agent::computers_with_an_agent(&machines);
            self.the_agent_answered(standing, named, cx);
        }
        #[cfg(not(test))]
        {
            self.computers.agent.task = Some(cx.spawn(async move |this, cx| {
                let (standing, named) = cx
                    .background_executor()
                    .spawn(async move { (ssh_agent::check_choice(choice, &path, ssh_agent::mac_socket().as_deref()), ssh_agent::computers_with_an_agent(&machines)) })
                    .await;
                let _ = this.update(cx, |this, cx| this.the_agent_answered(standing, named, cx));
            }));
        }
    }

    fn the_agent_answered(&mut self, standing: Standing, named: Vec<String>, cx: &mut Context<Self>) {
        let agent = &mut self.computers.agent;
        (agent.standing, agent.named, agent.asking, agent.task) = (Some(standing), named, false, None);
        cx.notify();
    }

    /// The file has changed: what was said of the agent is asked again where the page is open, and where it is not the next opening asks.
    pub(super) fn the_agent_may_have_changed(&mut self, cx: &mut Context<Self>) {
        self.computers.agent.forget_answer();
        if self.page == Page::Computers {
            self.ask_the_agent_once(cx);
        }
    }

    /// The door to the file of ssh, which is made empty (and private) where there is none yet.
    pub(super) fn open_ssh_config(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = ssh_agent::open_config() {
            self.fail(tr_f!("The ssh configuration could not be opened: {}", crate::io_words::why(&error)), cx);
        }
    }

    /// The line of the dump that scripts and tests read: the choice, and under `Custom` the path that is typed and what is at it
    /// and what the agent said
    /// (the program's own words, never the window's). Nothing where the page has no block.
    pub(super) fn describe_ssh_agent(&self, cx: &gpui_kit::App) -> Option<String> {
        if self.config.machines.is_empty() {
            return None;
        }
        let typed = (self.config.ssh_agent == Choice::Custom).then(|| self.computers.agent.path.read(cx).text().to_string());
        let place = typed.as_deref().map(ssh_agent::place_of);
        let agent = &self.computers.agent;
        Some(format!(
            "  ssh agent: {} path {:?} place {:?} standing {:?} asking {} named {:?}\n",
            self.config.ssh_agent.word(),
            typed,
            place,
            agent.standing,
            agent.asking,
            agent.named
        ))
    }

    /// Types into the field of the socket, in place of what was there. Only the window tests type into it: no script step names this field, so it is not built into the app.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn type_ssh_path(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.computers.agent.path.update(cx, |field, cx| {
            field.clear(window, cx);
            field.type_text(text, window, cx);
        });
    }
}
