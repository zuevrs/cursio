//! The commands of the window's own that a message can begin with (`/model`, `/plan`, `/new` ...). What an agent's screen does under them
//! is done here, by what the footer and the panes already have, and is never said to a model as words, which cannot do it. What the `/`
//! menu offers, and what a message that begins with a slash is, is `chat_offer`'s and has no window; what is done about it is here.

use super::slash_doors::{self, Door};
use super::*;
use crate::chat_offer::{Away, Builtin, Pick, Said, Talk, Tier3Action};

/// What the window says when a command that lets go of the Thread is asked while the agent is at work (`/new`, and the button of the instruction note).
pub(super) const AT_WORK: &str = tr_const!("The agent is at work: stop it first");

impl ChatView {
    /// The parts of the thread that the commands read, where there is a thread that a command could be run in.
    pub(super) fn talk(&self, cx: &App) -> Option<Talk> {
        self.terminal
            .read(cx)
            .chat()
            .filter(|log| !log.over && log.asked().is_none())
            .map(|log| Talk { git: self.git_view_now(cx).known, side: self.side_in_reach(cx), ..Talk::of(log, self.local) })
    }

    /// A word of the window's own in the thread: in the tone of a note, which is quiet, and not of an error, which is red.
    pub(super) fn quiet(&mut self, words: &str, cx: &mut Context<Self>) {
        self.terminal.update(cx, |terminal, cx| terminal.chat_put(Item::Note { text: words.to_string(), bad: false }, cx));
        self.sync(cx);
        self.list.update(cx, |list, cx| list.scroll_to_end(cx));
    }

    /// A command that was run here leaves the field as a message that was sent does, and the arrow up brings it back.
    pub(super) fn spent(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.recall.push(text, &[]);
        self.clear_field(window, cx);
        self.empty = true;
        self.offering = None;
        cx.notify();
    }

    /// Enter on a message that begins with a `/`, or with a `!` and a command: whether a command took it, of the window's own or of the agent's screen (it is run, or
    /// the thread says why it cannot be), so that it is not for the agent. What is the agent's goes on as it was typed.
    pub(super) fn run_typed(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // A line that begins with `!` is a shell line where `/shell` is the window's (`run_bang`).
        if self.run_bang(text, window, cx) {
            return true;
        }
        if !text.starts_with('/') {
            return false;
        }
        let Some(talk) = self.talk(cx) else { return false };
        let skills = self.mentions.skills.clone().unwrap_or_default();
        // A command that only the window has is run here wherever the agent's screen has one too, unless the agent advertises one of that name (`slash_doors`).
        if let Some(door) = slash_doors::typed(&talk, &skills, text) {
            self.spent(text, window, cx);
            self.run_door(door, cx);
            return true;
        }
        match chat_offer::said(&talk, &skills, text) {
            Said::Agent => false,
            Said::Own(which, words) => {
                self.run_own(which, &words, text, &talk, window, cx);
                true
            }
            // Nothing was done with the words, so they stay in the field, and the Thread says why once while that note stands: Return pressed again over them, and a Return held down (about thirty
            // presses a second, each note filed with the Thread, 200 at most), is the same refusal and not another line.
            Said::Cannot(why) => {
                self.quiet_once(&why, cx);
                true
            }
            Said::Away(name) => {
                self.quiet(&chat_offer::away_words_by(&talk.who, name, talk.screen, self.screen_way(cx)), cx);
                self.spent(text, window, cx);
                true
            }
            Said::Held(name) => {
                self.say_where_it_is(name, &talk, cx);
                true
            }
            // A window of the agent's own screen that the Thread draws itself: it comes over the Thread, and the words after its name are what it is
            // searched for.
            Said::Sheet(sheet, words) => {
                self.spent(text, window, cx);
                self.open_sheet(sheet, &words, window, cx);
                true
            }
        }
    }

    /// Whether what is written is a message that begins with `/` and that no command of the window's own takes: a command of the agent's screen, which goes to the agent as it was typed
    /// (`run_typed` leaves it as it is). The agent runs it as its next prompt and not as words that are put into the turn that is at work, so it waits for the end of the turn whatever key sends it
    /// (`send_ways`).
    pub(super) fn agent_command(&self, cx: &App) -> bool {
        let value = self.composer.read(cx).value();
        let text = value.trim();
        if !text.starts_with('/') {
            return false;
        }
        // Where there is no Thread to run a command in, the window runs none, and the words are the agent's.
        let Some(talk) = self.talk(cx) else { return true };
        let skills = self.mentions.skills.clone().unwrap_or_default();
        slash_doors::typed(&talk, &skills, text).is_none() && chat_offer::said(&talk, &skills, text) == Said::Agent
    }

    /// A command of the agent's own screen that is typed with files in the message: the files are no reason for the model to be told it in
    /// words. The Thread says where it is, and the field keeps the words and the files, which nothing was done with. Whether it was one.
    pub(super) fn hold_screen_command(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !text.starts_with('/') {
            return false;
        }
        let Some(talk) = self.talk(cx) else { return false };
        let skills = self.mentions.skills.clone().unwrap_or_default();
        // A command that only the window has needs no words for the model either: it is run, the words leave the field as they do for a command that was run, and the files stay.
        if let Some(door) = slash_doors::typed(&talk, &skills, text) {
            self.spent(text, window, cx);
            self.run_door(door, cx);
            return true;
        }
        match chat_offer::said(&talk, &skills, text) {
            Said::Away(name) | Said::Held(name) => {
                self.say_where_it_is(name, &talk, cx);
                true
            }
            // The window opens over the Thread, and the words and the files stay in the field, which nothing was done with.
            Said::Sheet(sheet, words) => {
                self.open_sheet(sheet, &words, window, cx);
                true
            }
            // The side takes words and no files: it is not asked, and the words and the files stay in the field.
            Said::Own(Builtin::Side, _) => {
                self.quiet_once(tr!("Ask on the side: it takes words, not files."), cx);
                true
            }
            // A command of the window's that this Thread cannot run says why with files in the message as without them, and is no words for the model: the words and the files stay.
            Said::Cannot(why) => {
                self.quiet_once(&why, cx);
                true
            }
            _ => false,
        }
    }

    /// The words that say where a command of the agent's screen is, as a quiet note; not twice in a row for the same command, so that
    /// Return pressed again over the words that stayed in the field does not fill the Thread with the same line.
    fn say_where_it_is(&mut self, name: &str, talk: &Talk, cx: &mut Context<Self>) {
        let words = chat_offer::away_words_by(&talk.who, name, talk.screen, self.screen_way(cx));
        self.quiet_once(&words, cx);
    }

    /// A quiet word of the window's own, not twice in a row: Return pressed again over words that stayed in the field does not fill the Thread with the same line.
    pub(super) fn quiet_once(&mut self, words: &str, cx: &mut Context<Self>) {
        let again = self.terminal.read(cx).chat().and_then(|log| log.items.last()).is_some_and(|last| matches!(last, Item::Note { text, bad: false } if text == words));
        if !again {
            self.quiet(words, cx);
        }
    }

    /// The chosen row of the `/` menu, where it is one that is run and not written into the field: whether it was taken.
    pub(super) fn accept_slash(&mut self, offer: &Offer, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let text = self.composer.read(cx).value().trim().to_string();
        let to_the_side = matches!(offer, Offer::Builtin(own) if own.which == Builtin::Side);
        let taken = match offer {
            Offer::Pick(pick) => {
                self.choose(pick, &text, window, cx);
                true
            }
            // What the agent is told in words is written into the field, as a command of the agent's is.
            Offer::Builtin(own) if !own.which.is_said() => {
                if let Some(talk) = self.talk(cx) {
                    self.run_own(own.which, "", &format!("/{}", own.name), &talk, window, cx);
                }
                true
            }
            Offer::TerminalOnly(away) => {
                if let Some(talk) = self.talk(cx) {
                    self.run_away(away, &text, &talk, window, cx);
                }
                true
            }
            Offer::Window(sheet) => {
                self.spent(&text, window, cx);
                self.open_sheet(*sheet, "", window, cx);
                true
            }
            // A command that this Thread cannot run says why, as the same line sent does (`run_typed`), and no other row is run in its place. The words stay in the field, so the row taken again says
            // it once while the note stands, as the line sent again does.
            Offer::Cannot(refusal) => {
                self.quiet_once(&refusal.why, cx);
                true
            }
            _ => false,
        };
        // A row that opened a window over the Thread (omp's models, its sessions, its settings) gave the keyboard to the window's search, and it
        // stays there: Escape, Return, Tab and the letters are the window's. Taking it back to the field left them with the field under the scrim
        // (found by the e2e of r105: a person who took the `/model` row could type nothing into the window and not close it with Escape).
        // The row of the side is another: the card that it opened has the keyboard, which is what a person who asked a question there types the question into.
        if taken && !self.a_sheet_is_up() && !(to_the_side && self.side_is_open()) {
            window.focus(&self.focus, cx);
        }
        taken
    }

    /// The chosen row of the `/` menu that is one of the commands that only the window has (`slash_doors`): it is run as the typed word is, and the word that was begun leaves the field as a
    /// command that was run does. The field keeps the keyboard, unless the command opened a window over the Thread that has it.
    pub(super) fn accept_door(&mut self, door: Door, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.composer.read(cx).value().trim().to_string();
        self.spent(&text, window, cx);
        self.run_door(door, cx);
        if !self.a_sheet_is_up() {
            window.focus(&self.focus, cx);
        }
    }

    /// A command that only the window has, run: what the agent's screen does under its name is done by what the window already holds.
    fn run_door(&mut self, door: Door, cx: &mut Context<Self>) {
        match door {
            Door::Copy => self.copy_last_answer(cx),
            Door::Skills => self.open_skills(cx),
            Door::Servers => self.open_servers(cx),
            Door::Help => self.put_help(cx),
            Door::Exit | Door::Quit => cx.emit(ChatEvent::CloseThread),
            Door::Upgrade => self.upgrade_agent(cx),
        }
    }

    /// `/upgrade`: the window runs the update that `Update` on the Agents page runs for this Thread's agent, by the line its card has (`ChatEvent::UpdateAgent`, `Workspace::agent_update_from_thread`), and
    /// says in the Thread how it went. The line is the card's and never one that the model wrote. An agent whose card has no line says so in one line and names the way to its own screen, where its
    /// own update may be; a Thread whose agent is none of the cards' has nothing to update here and says that `/upgrade` is not there.
    fn upgrade_agent(&mut self, cx: &mut Context<Self>) {
        self.offering = None;
        let who = self.terminal.read(cx).chat().map(|chat| chat.who.clone()).unwrap_or_default();
        let Some(vendor) = crate::vendors::by_name(&who) else {
            let words = chat_offer::away_words_by(&who, "upgrade", false, self.screen_way(cx));
            self.quiet(&words, cx);
            return;
        };
        let spec = vendor.spec();
        if spec.update_line.is_none() {
            let words = chat_offer::no_update_words(spec.display_name, self.screen_way(cx));
            self.quiet(&words, cx);
            return;
        }
        cx.emit(ChatEvent::UpdateAgent(spec.key));
    }

    /// `/help`: a card at the end of the Thread lists the commands of this Thread, in the two parts that the `/` menu has: the window's own, and the agent's. It is made of the rows that a bare slash lists
    /// (`command_rows`), so it says what the menu says, with every command and not the eight that the menu shows at once. The card is the window's own words, no message of the person's and none for
    /// the agent. Asked again over the very same card, it is not put twice.
    fn put_help(&mut self, cx: &mut Context<Self>) {
        let Some(talk) = self.talk(cx) else { return };
        let skills = self.mentions.skills.clone().unwrap_or_default();
        let (rows, doors) = self.command_rows(&talk, &skills, "", slash_doors::HELP_MOST, cx);
        let card = slash_doors::help_of(&talk.who, &rows, &doors);
        let again = self.terminal.read(cx).chat().and_then(|log| log.items.last()).is_some_and(|last| matches!(last, Item::Help(was) if **was == card));
        if !again {
            self.terminal.update(cx, |terminal, cx| terminal.chat_put(Item::Help(Box::new(card)), cx));
            self.sync(cx);
        }
        self.list.update(cx, |list, cx| list.scroll_to_end(cx));
    }

    /// The sheet of Customize on its Skills pill, narrowed to the agent of the Thread where the cards know it: what `Manage skills...` at the foot of the `/` menu opens, and `/skills` too (b2400).
    pub(super) fn open_skills(&mut self, cx: &mut Context<Self>) {
        self.open_customize(crate::vendors::customize::Kind::Skills, cx);
    }

    /// `/mcp`, `/mcps` and `/connectors`: the same sheet on its Servers pill, narrowed to the agent of the Thread, which lists the MCP servers that Cursio reads for it and, where the sheet has the
    /// control, turns one on or off. Signing in to a server and reconnecting one are not done here: they stay on the agent's own screen.
    fn open_servers(&mut self, cx: &mut Context<Self>) {
        self.open_customize(crate::vendors::customize::Kind::Servers, cx);
    }

    /// The sheet of Customize on one kind's pill, narrowed to the agent of the Thread where the cards know it, and the list of the `/` menu shut.
    fn open_customize(&mut self, kind: crate::vendors::customize::Kind, cx: &mut Context<Self>) {
        let agent = self.terminal.read(cx).chat().and_then(|chat| crate::vendors::by_name(&chat.who));
        self.offering = None;
        cx.emit(ChatEvent::Customize(Some(kind), agent));
        cx.notify();
    }

    /// `/copy`: the last answer goes to the clipboard as the button under it puts it there (the words it shows, as far as they have come into view), and a quiet line says so, since that button
    /// may be out of sight from where the field is. A Thread with no answer yet says that.
    fn copy_last_answer(&mut self, cx: &mut Context<Self>) {
        let last = self.terminal.read(cx).chat().and_then(|log| log.items.iter().rposition(|item| matches!(item, Item::Said(text) if !text.trim().is_empty())));
        let Some(ix) = last else {
            self.quiet(tr!("There is no answer to copy yet."), cx);
            return;
        };
        self.copy_message(ix, cx);
        if self.copied.is_some_and(|(copied, _)| copied == ix) {
            self.quiet(tr!("Copied the last answer."), cx);
        }
    }

    /// `Restart agent`, from `/restart`, the palette and the pill of a Thread that lost its server: the one way. A Thread whose server is gone, or whose conversation is over, is begun again in the pane's place and goes back
    /// to its session (`ChatEvent::ResumeThread`, which a new server is started for), as the press of `Resume Thread` does it; any other has the engine begin its agent again where it is
    /// (`chat::Input::RestartAgent`), which says in words where the agent cannot go back to its conversation.
    pub fn restart_agent(&mut self, cx: &mut Context<Self>) {
        let (lost, over) = {
            let terminal = self.terminal.read(cx);
            (terminal.lost, terminal.chat().is_some_and(|log| log.over))
        };
        if lost || over {
            cx.emit(ChatEvent::ResumeThread(None));
        } else {
            self.tell(&chat::Input::RestartAgent, cx);
        }
    }

    /// The quiet head over a part of the `/` list: its name in small words, standing where the picture of a row stands (the room that a row has at its side).
    pub(super) fn offer_head(&self, section: chat_offer::Section) -> AnyElement {
        div().flex_none().px(px(S2)).pt(px(S1)).pb(px(1.0)).text_size(px(META)).text_color(dim(self.theme)).child(section.words()).into_any_element()
    }

    /// A command of the window's own, run. `words` is what followed its name, `text` the message as it was typed.
    fn run_own(&mut self, which: Builtin, words: &str, text: &str, talk: &Talk, window: &mut Window, cx: &mut Context<Self>) {
        match which {
            Builtin::Model | Builtin::Thinking | Builtin::Mode => self.run_listed(which, words, text, talk, window, cx),
            Builtin::Plan => {
                let Some(switch) = chat_offer::plan_switch(&talk.footer()) else { return };
                self.run_switch(&switch, [tr!("Plan mode on."), tr!("Plan mode off.")], words, text, window, cx);
            }
            Builtin::Ask => {
                let Some(switch) = chat_offer::ask_switch(&talk.footer()) else { return };
                self.run_switch(&switch, [tr!("Ask mode on."), tr!("Ask mode off.")], words, text, window, cx);
            }
            Builtin::Side => self.run_side(words, text, window, cx),
            Builtin::Shell => self.run_shell(words, text, talk, window, cx),
            Builtin::Fireworks => self.run_fireworks(words, text, window, cx),
            Builtin::Restart => {
                self.spent(text, window, cx);
                self.restart_agent(cx);
            }
            Builtin::Fast => {
                let Some(switch) = chat_offer::fast_switch(&talk.footer()) else { return };
                let on = match words.to_lowercase().as_str() {
                    "" => !switch.on,
                    "on" => true,
                    "off" => false,
                    _ => {
                        self.quiet_once(tr!("Say /fast on or /fast off."), cx);
                        return;
                    }
                };
                let value = if on { switch.on_value.clone() } else { switch.off_value.clone() };
                if self.tell(&chat::Input::Set { id: switch.id.clone(), value }, cx) {
                    self.quiet(if on { tr!("Fast mode on.") } else { tr!("Fast mode off.") }, cx);
                    self.spent(text, window, cx);
                }
            }
            Builtin::New => {
                // A new thread lets go of the one that runs: not while the agent is at work, where a typed word would end the turn.
                if talk.working {
                    self.quiet_once(tr!(AT_WORK), cx);
                    return;
                }
                self.spent(text, window, cx);
                cx.emit(ChatEvent::NewChat);
            }
            Builtin::Fork => {
                let Some(at) = talk.last_user else { return };
                self.spent(text, window, cx);
                cx.emit(ChatEvent::ForkFrom(at));
            }
            Builtin::Undo => {
                let Some(at) = talk.last_user else { return };
                // The field is emptied first: taking the message back puts his words in it, and what stood there goes to the undo history.
                self.spent(text, window, cx);
                self.begin_revert(at, window, cx);
            }
            Builtin::Diff => {
                self.spent(text, window, cx);
                cx.emit(ChatEvent::Review);
            }
            // A step of git for the folder of the Thread: the window does it (`git_bar`, `git_slash`) and says what it did in a note of the Thread.
            Builtin::Stage => {
                self.spent(text, window, cx);
                cx.emit(ChatEvent::GitAsk(GitAsk::Stage));
            }
            Builtin::Commit => {
                self.spent(text, window, cx);
                cx.emit(ChatEvent::GitAsk(GitAsk::Commit(words.to_string())));
            }
            // The agent is told it in words: nothing is run here.
            Builtin::Compact => {}
        }
    }

    /// A mode that its word switches on and off (`/plan`, `/ask`), with the notes that say which it is, `[on, off]`. `/plan add a retry` goes to plan mode and leaves the words in
    /// the field, to be sent as the message that they are. Where the agent could not be told, the field keeps what it had (`tell` has said why).
    fn run_switch(&mut self, switch: &chat_offer::ModeSwitch, notes: [&str; 2], words: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let on = !words.is_empty() || !switch.on;
        if on != switch.on {
            let value = if on { switch.to.clone() } else { switch.back.clone() };
            if !self.tell(&chat::Input::Set { id: switch.id.clone(), value }, cx) {
                return;
            }
        }
        self.quiet(notes[usize::from(!on)], cx);
        self.spent(text, window, cx);
        self.add_text(words, window, cx);
    }

    /// `/btw question` and `/side question` (b2426): the card of the side opens with the words as its question (`ask_beside`), and the field is spent as a message that was sent
    /// spends it. Where no side can be asked of this Thread the Thread says why in one quiet line (the key says the same words in the window's line), and the words stay in the
    /// field, since nothing was done with them.
    ///
    /// In a Thread of omp the side is omp's own side question (b2395, b2428): its panel opens (`ask_btw`) and omp answers from the session as it stands, for both words, as
    /// it does for the key and the menu of the pane. Every other agent's Thread has the card of a side that is a fork.
    fn run_side(&mut self, words: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        match self.ask_beside(words, window, cx) {
            Ok(()) => self.spent(text, window, cx),
            Err(line) => self.quiet_once(&line, cx),
        }
    }

    /// `/model opus`, `/thinking high`, `/mode plan`: the row that the words name is chosen. Where they name none alone, the rows that they
    /// fit are listed under the field, to choose from, and the field keeps what was typed.
    fn run_listed(&mut self, which: Builtin, words: &str, text: &str, talk: &Talk, window: &mut Window, cx: &mut Context<Self>) {
        let found = chat_offer::picks(talk, which, words);
        if let Some(pick) = chat_offer::pick_one(&found, words).cloned() {
            self.choose(&pick, text, window, cx);
            return;
        }
        // omp has a window for its models, with what its catalog says of each: where the words name no one model, it opens, with them in its search.
        if which == Builtin::Model && self.is_omp_thread(cx) && (!found.is_empty() || words.trim_start().starts_with('@')) {
            self.spent(text, window, cx);
            self.open_model_sheet(words, window, cx);
            return;
        }
        if found.is_empty() {
            let said = match which {
                Builtin::Model => tr!("No model has these words."),
                Builtin::Thinking => tr!("No level has these words."),
                _ => tr!("No mode has these words."),
            };
            self.quiet_once(said, cx);
            return;
        }
        // The word that was typed stays where it is the agent's own for the command (`/agents` of OpenCode), as the person wrote it.
        let typed = text.trim_start().strip_prefix('/').and_then(|rest| rest.split_whitespace().next()).unwrap_or_default();
        let name = which.alias_in(talk).filter(|alias| alias.eq_ignore_ascii_case(typed)).unwrap_or(which.names()[0]);
        let said = format!("/{name} {words}");
        self.composer.update(cx, |input, cx| {
            input.set_value(said.clone(), window, cx);
            input.set_cursor_position(end_of(&said), window, cx);
        });
        self.empty = false;
        window.focus(&self.focus, cx);
        self.offer(cx);
    }

    /// A value was chosen, by its words or in the list: the setting is changed as the menu of its chip does, and the thread says so. Where
    /// it could not be told to the agent the field keeps what it had (`tell` has said why).
    fn choose(&mut self, pick: &Pick, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let called = chat::setting_notes::Called { what: pick.what, title: pick.title.clone() };
        if !self.change(&pick.id, &pick.value, Some(&called), true, cx) {
            return;
        }
        self.spent(text, window, cx);
    }

    /// A command of the agent's own screen was chosen in the list: where the agent has a terminal it goes there, and where it has none the
    /// thread says that it is not to be had here. What the row does lives in `chat_offer::tier3_action`.
    fn run_away(&mut self, away: &Away, text: &str, talk: &Talk, window: &mut Window, cx: &mut Context<Self>) {
        self.spent(text, window, cx);
        match chat_offer::tier3_action(talk.terminal(), away.name) {
            Tier3Action::OpenTerminal if away.terminal => cx.emit(ChatEvent::OpenTerminal),
            Tier3Action::OpenTerminal => self.quiet(&chat_offer::away_words(&talk.who, away.name, false), cx),
            Tier3Action::Sheet(sheet) => self.open_sheet(sheet, "", window, cx),
        }
    }
}
