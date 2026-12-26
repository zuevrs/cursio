//! What a press on a button of a banner asks of the window. The system tells the app which banner was pressed and which button
//! (`notify::Notifier::respond` checks it is one of ours and still on show) and this turns it into a `Command` that the shell does:
//! the pure half, with no window in it, so that what a button may ask is a table that tests read.
//!
//! `Open` is what a click on the banner does. `Allow` and `Deny` are the Thread's own `Allow` and `Reject` (`ChatView::answer_from_banner`
//! calls what the buttons of its card call, so the card goes as if it were pressed in the window), and only for what a banner can say
//! whole: a permission whose command and path are one short line (`allows_line`), and only for THAT ask: the yes carries the ask's number
//! and the line the banner said, and the Thread compares both with what it asks now before it says anything to the agent.
//!
//! The banners themselves are told by `shell/asking.rs`; a script cannot press a banner of the system, so it calls the same function the
//! system's callback calls (`Shell::banner_pressed`, the script step `banner`).

use super::*;
use crate::chat::Detail;
use crate::notify::{self, Action, Response};
use gpui_kit::App;

/// What the window is asked to do for a press.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    /// The pane that the banner is about comes to the front, and the window with it: what a click on the banner does (`Shell::reveal_pane_as`). `anchor` is what the
    /// banner was about, so that the Thread is found again where its pane is now (`Workspace::reveal_banner`).
    Open { machine: Option<String>, pane: u32, anchor: Option<notify::address::Anchor> },
    /// A yes or a no for the ask that the banner was told for (`ask_id` is the queue's name for it), which said `said` of what it would allow.
    Answer { ask_id: String, said: String, allow: bool },
    /// `Continue` on the banner of a limit's reset: the word `continue` to the Thread of `pane`, if it still holds the conversation `thread`.
    Continue { machine: Option<String>, pane: u32, thread: String },
    /// `Continue all` on the same banner: the word `continue` to every Thread that was stopped by the same limit as the one of `pane`, which held
    /// the conversation `thread` when the banner was told, and still stands there (`workspace/continue_all.rs`).
    ContinueAll { machine: Option<String>, pane: u32, thread: String },
}

impl Command {
    /// The command for a response. None for a banner whose name is no pane's, and for a yes or a no that does not say which ask it is for
    /// and what the banner said of it: such a press cannot be checked, so it is not given.
    pub(crate) fn of(response: &Response) -> Option<Command> {
        let (machine, pane) = notify::untag(&response.tag)?;
        match response.action {
            Action::Open => Some(Command::Open { machine, pane, anchor: response.anchor.clone() }),
            Action::Allow | Action::Deny => Some(Command::Answer {
                ask_id: response.ask_id.clone().filter(|id| !id.is_empty())?,
                said: response.said.clone().filter(|said| !said.is_empty())?,
                allow: response.action == Action::Allow,
            }),
            Action::Continue => Some(Command::Continue { machine, pane, thread: response.thread.clone().filter(|thread| !thread.is_empty())? }),
            Action::ContinueAll => Some(Command::ContinueAll { machine, pane, thread: response.thread.clone().filter(|thread| !thread.is_empty())? }),
        }
    }
}

/// Why a yes or a no from a banner, or a press on a choice of a card of the rail, was not given to the Thread. It is said in a line of its own
/// (`words`), and nothing was said to the agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Declined {
    /// The Thread asks nothing now, or asks another ask: this one was answered here, or the agent let it go.
    Gone,
    /// It is the same ask in other words than the banner said, or no longer one that a banner can be answered for: a yes would be for what
    /// the person did not see.
    Changed,
    /// An answer went a moment ago and the agent has not taken it yet: a second one is not sent.
    Answered,
    /// The answer could not go (the agent's computer is being reached again, a sign-in goes on): the card says why, and it is still asked.
    NotSent(&'static str),
    /// The Thread that a banner of a limit's reset was told for has gone on since, or holds another conversation now: `continue` is not said.
    Moved,
    /// A `Continue all` is going on and has these Threads still to tell: a second press does not tell them twice.
    Going,
    /// The person has begun an answer in the Thread's own card (words, the row for words, files): a press on the rail is not made over it.
    Begun,
}

impl Declined {
    pub(crate) fn words(self) -> &'static str {
        match self {
            Declined::Gone => tr!("That is not asked any more"),
            Declined::Changed => tr!("That ask changed. Open it to see"),
            Declined::Answered => tr!("Already answered"),
            Declined::NotSent(why) => why,
            Declined::Moved => tr!("That Thread has gone on since"),
            Declined::Going => tr!("Already going on"),
            Declined::Begun => tr!("An answer is begun in its Thread"),
        }
    }
}

/// A permission as a banner has to see it: the card's own words for it, and what the card shows under them.
pub(crate) struct Permission<'a> {
    /// What the card asks, as it says it: `Run `cargo test`?`, `Edit src/main.rs?`, `cargo test?`.
    pub question: &'a str,
    /// What the card shows in its block under the question.
    pub details: &'a [Detail],
    /// How many pictures go with the call (the card has a well for them; a banner has none).
    pub pictures: usize,
    /// The card is the buttons of a permission, with the agent's own yes and no (a permission and not the select of an extension, nor a list
    /// of offers that could not be told as buttons).
    pub buttons: bool,
}

/// The one line that a banner says of what a yes would allow, when it can say all of it: the card's question without its question mark, with
/// the command and the files of the card's block added where the question does not already say them. None when there is more to it than a
/// line (a change to read, a command of several lines or past the bound, pictures, words that the card itself cut) or when there is no yes and
/// no no to press: a yes is never pressed for what the banner does not show.
pub(crate) fn allows_line(permission: &Permission<'_>) -> Option<String> {
    if !permission.buttons || permission.pictures > 0 {
        return None;
    }
    let question = permission.question.trim();
    let said = question.strip_suffix('?').unwrap_or(question).trim();
    // The card keeps a question to one line and cuts it with an ellipsis: what is cut is not what was asked.
    if said.is_empty() || said.contains('\u{2026}') || said.contains(['\n', '\r']) {
        return None;
    }
    let mut command = None;
    let mut files: Vec<&str> = Vec::new();
    for (at, detail) in permission.details.iter().enumerate() {
        match detail {
            // The first line of the block is the command, and a command of two lines is more than a line.
            Detail::Output(line) if at == 0 => command = Some(line.strip_prefix("$ ")?.trim()),
            Detail::File(path) => files.push(path.trim()),
            // A change to read, lines the agent printed, lines left out: the card shows what a banner cannot.
            _ => return None,
        }
    }
    let command = command.filter(|command| !command.is_empty());
    // A question that says nothing of what is asked, over a block that says nothing either, has nothing to say yes to.
    if command.is_none() && files.is_empty() && said == tr!(crate::chat_ui::UNNAMED_CALL).trim_end_matches('?') {
        return None;
    }
    let mut more: Vec<String> = Vec::new();
    if let Some(command) = command.filter(|command| !said.contains(command)) {
        more.push(format!("`{command}`"));
    }
    more.extend(files.into_iter().filter(|path| !path.is_empty() && !said.contains(path)).map(str::to_string));
    let line = if more.is_empty() { said.to_string() } else { format!("{said}: {}", more.join(", ")) };
    notify::fits_a_banner(&line).then_some(line)
}

impl Workspace {
    /// What a banner may say whole of the permission that the Thread of `pane` waits on, when it is ask `ask`: none when the pane has no
    /// Thread, when it asks something else now, or when it asks something that a banner cannot be answered for (`ChatView::banner_line`).
    pub(crate) fn banner_line(&self, pane: PaneId, ask: u64, cx: &App) -> Option<String> {
        let chat = self.panes.get(&pane)?.chat.clone()?;
        chat.read(cx).banner_line(ask, cx)
    }

    /// A yes or a no that was pressed on a banner, for ask `ask` of the Thread of `pane`, which said `said` of what it would allow. It is the
    /// Thread's own answer, given only if the Thread asks that very ask in those very words. A press that is not given is said in a line of
    /// the window, except for a pane that is gone, which has nothing to say it to.
    pub(crate) fn answer_from_banner(&mut self, pane: PaneId, ask: u64, said: &str, allow: bool, window: &mut Window, cx: &mut Context<Self>) -> Result<(), Declined> {
        let Some(chat) = self.panes.get(&pane).and_then(|pane| pane.chat.clone()) else {
            return Err(Declined::Gone);
        };
        let outcome = chat.update(cx, |view, cx| view.answer_from_banner(ask, said, allow, window, cx));
        if let Err(declined) = outcome {
            self.notice(declined.words(), true, cx);
        }
        outcome
    }

    /// What a card of the rail draws of the question that the Thread of `pane` asks, when it is ask `ask`: the choices of the Thread's own card
    /// (`ChatView::rail_offers`). None for a pane with no Thread, and for an ask that no press can answer whole.
    pub(crate) fn rail_offers(&self, pane: PaneId, ask: u64, cx: &App) -> Option<crate::chat_ui::RailOffers> {
        let chat = self.panes.get(&pane)?.chat.clone()?;
        chat.read(cx).rail_offers(ask, cx)
    }

    /// A press on the row at `at` of that card, for ask `ask` of the Thread of `pane`, which said `label` when the card was drawn. It is the Thread's own answer,
    /// given only if the Thread asks that very ask with that very row (`ChatView::answer_from_rail`); what comes back is the offer that was told, or why not.
    /// The window says nothing of a press that is declined: it was made on the rail, and the rail says why.
    pub(crate) fn answer_from_rail(&mut self, pane: PaneId, ask: u64, at: usize, label: &str, cx: &mut Context<Self>) -> Result<usize, Declined> {
        let Some(chat) = self.panes.get(&pane).and_then(|pane| pane.chat.clone()) else {
            return Err(Declined::Gone);
        };
        chat.update(cx, |view, cx| view.answer_from_rail(ask, at, label, cx))
    }

    /// `Continue` that was pressed on the banner of a limit's reset, for the Thread of `pane`, which held the conversation `thread` when the
    /// banner was told: the Thread says `continue` to its agent if it holds it still and has nothing else to do (`ChatView::continue_from_banner`).
    /// A press that is not given is said in a line of the window, except for a pane that is gone, which has nothing to say it to. The window
    /// is not brought forward and nothing takes the keyboard.
    pub(crate) fn continue_from_banner(&mut self, pane: PaneId, thread: &str, cx: &mut Context<Self>) -> Result<(), Declined> {
        let Some(chat) = self.panes.get(&pane).and_then(|pane| pane.chat.clone()) else {
            return Err(Declined::Gone);
        };
        let outcome = chat.update(cx, |view, cx| view.continue_from_banner(thread, cx));
        if let Err(declined) = outcome {
            self.notice(declined.words(), true, cx);
        }
        outcome
    }
}

/// What the tests of the shell need of a window, which only a test of the window can reach (`shell/banner_buttons_tests.rs`).
#[cfg(all(test, feature = "offscreen"))]
impl Workspace {
    /// A stand-in pane `id` in a tab of its own, which no server knows (`door_tests::tab_of`), whose program has told what an agent tells.
    pub(crate) fn thread_for_test(&mut self, id: PaneId, events: &[crate::chat::Event], window: &mut Window, cx: &mut Context<Self>) {
        super::door_tests::tab_of(self, &[id], "thread", window, cx);
        let terminal = self.panes[&id].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(events, cx);
            cx.notify();
        });
    }

    /// Keeps the tab of pane `id` with the project at `root`, where the window groups it whatever the folder of its program says: two Threads that are called alike.
    pub(crate) fn keep_with_for_test(&mut self, id: PaneId, root: &str) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.root.leaves().contains(&id)) {
            tab.kept_with = Some(PathBuf::from(root));
        }
    }

    /// A finish in pane `id`, told as the window tells one that nobody watches (`attend`): the banner, when the window is away.
    pub(crate) fn finished_for_test(&mut self, id: PaneId, window: &Window, cx: &mut Context<Self>) {
        self.attend(id, notify::Kind::Finished, None, Some("Finished after 4 min".to_string()), window, cx);
    }

    /// The pane that has the keyboard in the tab in front.
    pub(crate) fn front_pane_for_test(&self) -> Option<PaneId> {
        self.tabs.get(self.active).map(|tab| tab.focused)
    }

    /// The line at the foot of the window, if one is up.
    pub(crate) fn notice_text_for_test(&self) -> Option<String> {
        self.notices.shown().map(|notice| notice.text.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pressed(tag: &str, action: Action) -> Response {
        Response { tag: tag.to_string(), action, ask_id: None, said: None, thread: None, anchor: None }
    }

    fn out(text: &str) -> Detail {
        Detail::Output(text.to_string())
    }

    fn line(question: &str, details: &[Detail]) -> Option<String> {
        allows_line(&Permission { question, details, pictures: 0, buttons: true })
    }

    #[test]
    fn a_press_of_open_brings_the_pane_that_the_name_of_the_banner_is_about() {
        assert_eq!(Command::of(&pressed("cursio::7#1790000000123", Action::Open)), Some(Command::Open { machine: None, pane: 7, anchor: None }));
        assert_eq!(
            Command::of(&pressed("cursio:devbox:12#5", Action::Open)),
            Some(Command::Open { machine: Some("devbox".to_string()), pane: 12, anchor: None })
        );
        // The name of an ask is the queue's id after `cursio:`, and says the same.
        assert_eq!(
            Command::of(&pressed("cursio:devbox:3#9", Action::Open)),
            Some(Command::Open { machine: Some("devbox".to_string()), pane: 3, anchor: None })
        );
    }

    #[test]
    fn a_press_of_open_carries_what_the_banner_was_about_to_the_window() {
        let anchor = crate::notify::address::Anchor { project: Some("/w/api".into()), thread: Some("s-1".to_string()), recipient: None };
        let response = Response { anchor: Some(anchor.clone()), ..pressed("cursio:devbox:12#5", Action::Open) };
        assert_eq!(Command::of(&response), Some(Command::Open { machine: Some("devbox".to_string()), pane: 12, anchor: Some(anchor) }));
    }

    #[test]
    fn a_banner_that_is_no_pane_s_asks_nothing() {
        for action in [Action::Open, Action::Allow, Action::Deny, Action::Continue, Action::ContinueAll] {
            let full = |tag: &str| Response { ask_id: Some(":1#1".into()), said: Some("Run `ls`".into()), thread: Some("s-1".into()), ..pressed(tag, action) };
            assert_eq!(Command::of(&full("other:1")), None);
            assert_eq!(Command::of(&full("cursio:x:y")), None);
            assert_eq!(Command::of(&full("")), None);
        }
    }

    #[test]
    fn continue_is_for_the_conversation_the_banner_was_told_for_and_never_without_it() {
        let with = |thread: Option<&str>| {
            Command::of(&Response { tag: "cursio:devbox:12#5".to_string(), thread: thread.map(str::to_string), ..pressed("", Action::Continue) })
        };
        assert_eq!(
            with(Some("s-1")),
            Some(Command::Continue { machine: Some("devbox".to_string()), pane: 12, thread: "s-1".to_string() })
        );
        // A press that does not say which conversation it is for cannot be checked against the pane, so it is not given.
        assert_eq!(with(None), None);
        assert_eq!(with(Some("")), None);
        // The words that the window says when a Thread has gone on are one line, and a plain one.
        assert_eq!(Declined::Moved.words(), "That Thread has gone on since");
    }

    #[test]
    fn continue_all_is_for_the_conversation_the_banner_was_told_for_and_never_without_it() {
        let with = |thread: Option<&str>| {
            Command::of(&Response { tag: "cursio:devbox:12#5".to_string(), thread: thread.map(str::to_string), ..pressed("", Action::ContinueAll) })
        };
        assert_eq!(
            with(Some("s-1")),
            Some(Command::ContinueAll { machine: Some("devbox".to_string()), pane: 12, thread: "s-1".to_string() })
        );
        // The group is the one of that conversation's limit: a press that does not say which conversation it is for has no group.
        assert_eq!(with(None), None);
        assert_eq!(with(Some("")), None);
        assert_eq!(Declined::Going.words(), "Already going on");
    }

    #[test]
    fn a_yes_and_a_no_are_for_the_ask_and_the_words_the_banner_had_and_never_without_them() {
        let with = |action, ask_id: Option<&str>, said: Option<&str>| {
            Command::of(&Response { tag: "cursio::3#9".to_string(), action, ask_id: ask_id.map(str::to_string), said: said.map(str::to_string), thread: None, anchor: None })
        };
        let answer = |allow| Command::Answer { ask_id: ":3#7".to_string(), said: "Run `ls`".to_string(), allow };
        assert_eq!(with(Action::Allow, Some(":3#7"), Some("Run `ls`")), Some(answer(true)));
        assert_eq!(with(Action::Deny, Some(":3#7"), Some("Run `ls`")), Some(answer(false)));
        // What cannot be checked is not given.
        for (ask_id, said) in [(None, Some("Run `ls`")), (Some(":3#7"), None), (None, None), (Some(""), Some("Run `ls`")), (Some(":3#7"), Some(""))] {
            assert_eq!(with(Action::Allow, ask_id, said), None, "{ask_id:?} {said:?}");
            assert_eq!(with(Action::Deny, ask_id, said), None, "{ask_id:?} {said:?}");
        }
        // The way to the pane needs neither.
        assert_eq!(with(Action::Open, None, None), Some(Command::Open { machine: None, pane: 3, anchor: None }));
    }

    #[test]
    fn a_command_is_said_as_the_card_says_it_and_added_where_the_card_says_it_only_in_its_block() {
        // The agent titled the call with the command: the card's question is the command.
        assert_eq!(line("Run `cargo test`?", &[out("$ cargo test")]).as_deref(), Some("Run `cargo test`"));
        // Its own words that already say the command are not said twice.
        assert_eq!(line("Run cargo test?", &[out("$ cargo test")]).as_deref(), Some("Run cargo test"));
        // Words that do not say it: the command is added, so that a yes is never for what the banner does not show.
        assert_eq!(line("Bash?", &[out("$ cargo test --release")]).as_deref(), Some("Bash: `cargo test --release`"));
        assert_eq!(line("cargo test?", &[out("$ cargo test --release")]).as_deref(), Some("cargo test: `cargo test --release`"));
        // A call with a command and nothing else to read is what a banner says whole.
        assert_eq!(line("Run `ls`", &[out("$ ls")]).as_deref(), Some("Run `ls`"));
    }

    #[test]
    fn a_path_is_said_where_the_card_says_it_only_in_its_block_and_a_change_to_read_is_not_a_line() {
        assert_eq!(line("Edit src/main.rs?", &[Detail::File("src/main.rs".into())]).as_deref(), Some("Edit src/main.rs"));
        assert_eq!(line("Read?", &[Detail::File("src/main.rs".into())]).as_deref(), Some("Read: src/main.rs"));
        assert_eq!(line("Read?", &[Detail::File("a.rs".into()), Detail::File("b.rs".into())]).as_deref(), Some("Read: a.rs, b.rs"));
        // A change: the card shows the lines; the banner would say yes to what it does not show.
        for lines in [
            vec![Detail::File("src/main.rs".into()), Detail::Removed("old".into()), Detail::Added("new".into())],
            vec![Detail::File("src/main.rs".into()), Detail::Same("same".into())],
            vec![Detail::File("src/main.rs".into()), Detail::Skip(4)],
            vec![Detail::File("src/main.rs".into()), Detail::More(2)],
            vec![Detail::File("src/main.rs".into()), Detail::Left(2)],
            vec![Detail::File("src/main.rs".into()), Detail::Exit(1)],
        ] {
            assert_eq!(line("Edit src/main.rs?", &lines), None, "{lines:?}");
        }
    }

    #[test]
    fn more_than_one_line_of_command_or_words_of_the_agent_under_the_command_is_not_a_line() {
        assert_eq!(line("Run `a`?", &[out("$ a"), out("b")]), None, "a command of two lines");
        assert_eq!(line("Run `a`?", &[out("$ a"), out("Runs a to see")]), None, "words of the agent under the command");
        assert_eq!(line("Run `a`?", &[out("not a command")]), None, "lines that are not a command");
        assert_eq!(line("Run `a`?", &[Detail::File("x".into()), out("$ a")]), None, "a command that is not the first line of the block");
        // Nothing to say yes to: the card asks in no words and its block is empty.
        assert_eq!(line("Allow this action?", &[]), None);
        assert_eq!(line("", &[out("$ ls")]).as_deref(), None);
        // The card's own question that was cut, with its ellipsis, is not what was asked.
        assert_eq!(line("Run `a very long command\u{2026}`?", &[out("$ a very long command that goes on")]), None);
    }

    #[test]
    fn a_question_that_says_nothing_is_known_by_the_words_of_the_window_in_every_language() {
        // The card asks it in the words of the window (`permission_question`), so the banner has to tell it by those words and not by the English of the code.
        let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        let question = crate::chat_ui::UNNAMED_CALL;
        assert_ne!(crate::i18n::text(question), question, "the table has the words of the window for it");
        assert_eq!(line(crate::i18n::text(question), &[]), None);
    }

    #[test]
    fn a_line_that_is_longer_than_eighty_characters_is_not_one_and_eighty_is() {
        let command = |count: usize| "x".repeat(count);
        let ask = |count: usize| {
            let said = format!("Run `{}`?", command(count));
            let block = [out(&format!("$ {}", command(count)))];
            line(&said, &block)
        };
        // `Run `` and the closing backtick are 6 characters.
        assert_eq!(ask(74).map(|line| line.chars().count()), Some(80));
        assert_eq!(ask(75), None);
        // The bound holds for the line with the command added, not for the command alone: `Bash: ` and the two backticks are 8.
        let added = |count: usize| line("Bash?", &[out(&format!("$ {}", command(count)))]);
        assert_eq!(added(72).map(|line| line.chars().count()), Some(80));
        assert_eq!(added(73), None);
        // A command that would not do alone is not made to by what is said round it, and one that does is not undone by being short.
        assert_eq!(added(200), None);
    }

    #[test]
    fn pictures_and_a_card_that_is_not_the_buttons_of_a_permission_are_not_a_line() {
        let block = [out("$ ls")];
        assert_eq!(allows_line(&Permission { question: "Run `ls`?", details: &block, pictures: 1, buttons: true }), None);
        assert_eq!(allows_line(&Permission { question: "Run `ls`?", details: &block, pictures: 0, buttons: false }), None);
        assert_eq!(allows_line(&Permission { question: "Run `ls`?", details: &block, pictures: 0, buttons: true }).as_deref(), Some("Run `ls`"));
    }

    #[test]
    fn the_line_always_fits_a_banner_and_says_the_whole_of_what_the_card_shows() {
        // Whatever the card's block holds, a line that is given says every command and every path of it, in one line.
        let cases: Vec<(&str, Vec<Detail>)> = vec![
            ("Run `ls -la`?", vec![out("$ ls -la")]),
            ("Bash?", vec![out("$ git status --short")]),
            ("Edit a.rs?", vec![Detail::File("a.rs".into())]),
            ("Fetch?", vec![Detail::File("https://example.com/x".into())]),
        ];
        for (question, details) in cases {
            let said = line(question, &details).unwrap_or_else(|| panic!("{question}"));
            assert!(notify::fits_a_banner(&said), "{said}");
            for detail in &details {
                match detail {
                    Detail::Output(text) => assert!(said.contains(text.trim_start_matches("$ ")), "{said} says {text}"),
                    Detail::File(path) => assert!(said.contains(path.as_str()), "{said} says {path}"),
                    _ => unreachable!(),
                }
            }
        }
    }

    #[test]
    fn the_words_of_a_decline_are_a_line_each_and_the_window_says_why_nothing_was_sent() {
        for declined in [Declined::Gone, Declined::Changed, Declined::Answered, Declined::NotSent("Not sent: reconnecting")] {
            let words = declined.words();
            assert!(!words.is_empty() && !words.contains('\n'), "{declined:?}");
        }
        assert_eq!(Declined::NotSent("Not sent: signing in").words(), "Not sent: signing in");
        assert_ne!(Declined::Gone.words(), Declined::Changed.words());
    }
}
