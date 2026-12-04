//! What a pane's terminal keeps of a Thread that goes on with another agent (`fix176_thread_across_agents`, `across.rs`): the one title (t1), a naming is
//! not the last line of an answer (t2), the rows that stand above the agent's own session (t4) and the folder (t8). The window's own tests of the
//! same things, through a switch that is made as a person makes it, are in `workspace::across_window_tests`; these are the pane alone.
//!
//! The agents are names: nothing is started, and every test says what the program of the pane would say, as the tests of the chat window do.

use super::*;
use crate::chat::{Event, How, Item};
use crate::handoff::CONTINUED;
use crate::theme::{Appearance, Theme};
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::{AppContext as _, Entity, TestAppContext};

/// What the pointer to a brief says (`handoff::first_prompt`, which is what the window reads as a pointer, `handoff::carried_from`).
fn pointer() -> String {
    crate::handoff::first_prompt("Alpha", "/work/app", crate::handoff::Where::File(std::path::Path::new("/tmp/handoff-brief.md")))
}

/// A terminal that is attached to nothing.
fn pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(id), palette, cx)));
    session.unregister(id);
    (session, terminal)
}

fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, events: &[Event]) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(events, cx)));
    cx.run_until_parked();
}

fn handle(cx: &mut TestAppContext, terminal: &Entity<Terminal>, incoming: Incoming) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.handle_events(vec![incoming], cx)));
    cx.run_until_parked();
}

/// The program of the pane sets its title (an OSC 2, which is what the agent's naming of the session becomes in the engine).
fn titled(cx: &mut TestAppContext, terminal: &Entity<Terminal>, title: &str) {
    handle(cx, terminal, Incoming::Pty(PtyEvent::Title(title.to_string())));
}

fn title_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Option<String> {
    cx.update(|cx| terminal.read(cx).title.clone())
}

fn user(text: &str) -> Event {
    Event::User { text: text.to_string(), queued: false, files: Vec::new() }
}

/// What a program that starts says first (the window takes what begins at the beginning), and then that it is ready with this session.
fn up(who: &str, session: &str) -> [Event; 2] {
    [
        Event::Hello { who: who.to_string(), cwd: "/work/app".to_string(), ready: false, session: None },
        Event::Hello { who: who.to_string(), cwd: "/work/app".to_string(), ready: true, session: Some(session.to_string()) },
    ]
}

fn said(text: &str) -> Event {
    Event::Said { text: text.to_string(), fresh: true }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".to_string(), secs: 2 }
}

/// What the server says of the pane: the agent, its state, and the words that the head shows as the last line.
fn says(state: AgentState, serial: u64, message: Option<&str>) -> PaneStatus {
    PaneStatus {
        state,
        message: message.map(str::to_string),
        serial,
        task: None,
        activity: None,
        agent: Some("Codex".to_string()),
        subagents: Vec::new(),
        session: Some("naming-test".to_string()),
        doing: None,
    }
}

fn info(cx: &mut TestAppContext, terminal: &Entity<Terminal>, process: &str, cwd: Option<&str>, status: Option<PaneStatus>) {
    handle(cx, terminal, Incoming::Info { process: process.to_string(), cwd: cwd.map(str::to_string), status, ports: Vec::new(), password: false });
}

fn message_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Option<String> {
    cx.update(|cx| terminal.read(cx).status.as_ref().and_then(|status| status.message.clone()))
}

/// A pane that was made by a switch from Alpha to Beta as the window makes it: the rows of Alpha above the note, and the title Alpha's session had.
fn switched(cx: &mut TestAppContext, id: u32, title: Option<&str>) -> (Session, Entity<Terminal>) {
    let (session, terminal) = pane(id, cx);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.seed_chat_meta("Beta".to_string(), "/work/app".to_string(), cx);
            terminal.carries_title(title.map(str::to_string));
            terminal.chat_put_by(Item::User { text: "Refactor the parser".to_string(), queued: false, files: Vec::new() }, "Alpha", cx);
            terminal.chat_put_by(Item::Said("Alpha did the refactor.".to_string()), "Alpha", cx);
            terminal.chat_put_by(Item::Footer { how: How::Fine, words: "done".to_string(), secs: 3 }, "Alpha", cx);
            terminal.chat_put(Item::Note { text: format!("{CONTINUED}Beta \u{b7} Everything"), bad: false }, cx);
        });
    });
    (session, terminal)
}

// ---- t1: one title -------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_thread_that_went_on_keeps_the_title_it_had_whatever_the_new_agent_names_the_session(cx: &mut TestAppContext) {
    let (_session, terminal) = switched(cx, 7101, Some("Parser work"));
    assert_eq!(title_of(cx, &terminal).as_deref(), Some("Parser work"), "the new pane has the title at once, before the agent is up");
    hear(cx, &terminal, &up("Beta", "t1-beta-a"));
    // The new agent is given the pointer and names the session after it, as the real Codex did (`c58_04`): and then names it again.
    hear(cx, &terminal, &[user(&pointer()), Event::Started]);
    titled(cx, &terminal, "Continue Alpha handoff");
    assert_eq!(title_of(cx, &terminal).as_deref(), Some("Parser work"), "the naming of the pointer is not the Thread's title");
    hear(cx, &terminal, &[said("Read it."), done(), user("And the lexer?"), Event::Started]);
    titled(cx, &terminal, "Lexer questions");
    assert_eq!(title_of(cx, &terminal).as_deref(), Some("Parser work"), "a second naming changes nothing either: the Thread has ONE title");
    assert_eq!(cx.update(|cx| terminal.read(cx).heading()), "Parser work", "the head, the tab and the rail read the title");
}

#[gpui_kit::test]
fn a_thread_that_never_had_a_title_takes_the_first_one_that_is_one_and_then_keeps_it(cx: &mut TestAppContext) {
    let (_session, terminal) = switched(cx, 7102, None);
    assert_eq!(title_of(cx, &terminal), None);
    hear(cx, &terminal, &up("Beta", "t1-beta-b"));
    hear(cx, &terminal, &[user(&pointer()), Event::Started]);
    // Nobody has said a word of their own to the new agent yet: what it names the session now is made of the pointer.
    titled(cx, &terminal, "Setting up the parser");
    assert_eq!(title_of(cx, &terminal), None, "the first title before the person has said a word is the pointer's");
    hear(cx, &terminal, &[said("Read it."), done()]);
    hear(cx, &terminal, &[user("Now the lexer"), Event::Started]);
    // Even then the words of the pointer are not a title.
    titled(cx, &terminal, "Continue Alpha handoff");
    assert_eq!(title_of(cx, &terminal), None, "the naming of a pointer is never a title");
    titled(cx, &terminal, "Lexer work");
    assert_eq!(title_of(cx, &terminal).as_deref(), Some("Lexer work"), "the first title that comes after the person spoke is taken");
    titled(cx, &terminal, "Something else");
    assert_eq!(title_of(cx, &terminal).as_deref(), Some("Lexer work"), "and it is kept");
}

#[gpui_kit::test]
fn a_thread_that_did_not_go_on_follows_what_its_program_says_as_it_always_did(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7103, cx);
    hear(cx, &terminal, &up("Alpha", "t1-alpha-c"));
    titled(cx, &terminal, "First name");
    titled(cx, &terminal, "Second name");
    assert_eq!(title_of(cx, &terminal).as_deref(), Some("Second name"));
    handle(cx, &terminal, Incoming::Pty(PtyEvent::ResetTitle));
    assert_eq!(title_of(cx, &terminal), None);
}

// ---- t2: a naming is not the last line of an answer ------------------------------------------------------------------------------------

/// The pane has a Thread in which the person asked `asked`, and the agent's turn ended with `last` as the last of its answer, which the hook says.
fn after_a_turn(cx: &mut TestAppContext, id: u32, asked: &str, last: &str) -> (Session, Entity<Terminal>) {
    let (session, terminal) = pane(id, cx);
    hear(cx, &terminal, &up("Codex", &format!("t2-{id}")));
    hear(cx, &terminal, &[user(asked), Event::Started, said(last), done()]);
    info(cx, &terminal, "codex", None, Some(says(AgentState::Done, 1, Some(last))));
    (session, terminal)
}

#[gpui_kit::test]
fn the_naming_of_a_session_is_not_the_grey_line_of_the_head(cx: &mut TestAppContext) {
    for (n, said) in [
        r#"{"title":"Continue Claude Code handoff"}"#,
        "  \n{\"title\": \"Continue Claude Code handoff\"}\n\n",
        "{\n  \"title\": \"Parser work\"\n}",
        "```json\n{\"title\":\"Parser work\"}\n```",
    ]
    .into_iter()
    .enumerate()
    {
        let (_session, terminal) = after_a_turn(cx, 7200 + n as u32, "Work out 17 times 23", said);
        assert_eq!(message_of(cx, &terminal), None, "{said:?}: a name is not what the agent said");
        let state = cx.update(|cx| terminal.read(cx).status.as_ref().map(|status| status.state));
        assert_eq!(state, Some(AgentState::Done), "{said:?}: the state of the agent is as it was");
    }
}

#[gpui_kit::test]
fn an_object_inside_a_sentence_and_anything_that_is_more_than_the_object_is_an_answer(cx: &mut TestAppContext) {
    for (n, said) in [
        r#"Here is the object you asked for: {"title":"X"}"#,
        r#"{"title":"X"} and that is all"#,
        r#"{"title":"X","body":"Y"}"#,
        "391 \u{2014} PELICAN-5",
        "Done.",
    ]
    .into_iter()
    .enumerate()
    {
        let (_session, terminal) = after_a_turn(cx, 7210 + n as u32, "Work out 17 times 23", said);
        assert_eq!(message_of(cx, &terminal).as_deref(), Some(said), "{said:?} is an answer and stays the grey line");
    }
}

#[gpui_kit::test]
fn a_real_answer_that_is_such_an_object_after_a_person_asked_for_it_stays(cx: &mut TestAppContext) {
    let object = r#"{"title":"Release notes"}"#;
    let (_session, terminal) = after_a_turn(cx, 7220, "Reply with a JSON object with a title key and nothing else", object);
    assert_eq!(message_of(cx, &terminal).as_deref(), Some(object), "the person asked for it: it is the answer");
    // The word `title` in the words of a person who did not ask for an object with a title is no request for one.
    let (_session, naming) = after_a_turn(cx, 7221, "Fix the title bar", object);
    assert_eq!(message_of(cx, &naming), None, "nobody asked for the object: it is the naming");
}

#[gpui_kit::test]
fn an_object_that_is_the_title_the_pane_has_is_a_naming_even_where_a_title_was_asked_for(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7230, cx);
    hear(cx, &terminal, &up("Codex", "t2-7230"));
    hear(cx, &terminal, &[user("Write a JSON object with a title key for my post"), Event::Started]);
    titled(cx, &terminal, "Post title");
    info(cx, &terminal, "codex", None, Some(says(AgentState::Done, 1, Some(r#"{"title":"Post title"}"#))));
    assert_eq!(message_of(cx, &terminal), None, "the pane's own title said by the hook of the naming turn is the naming");
    info(cx, &terminal, "codex", None, Some(says(AgentState::Done, 2, Some(r#"{"title":"Another one"}"#))));
    assert_eq!(message_of(cx, &terminal).as_deref(), Some(r#"{"title":"Another one"}"#), "an object with another title is the answer that was asked for");
}

#[gpui_kit::test]
fn no_hostile_text_is_taken_for_a_naming_and_none_makes_the_pane_panic(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7240, cx);
    hear(cx, &terminal, &up("Codex", "t2-7240"));
    hear(cx, &terminal, &[user("Work out 17 times 23"), Event::Started, done()]);
    for (n, (name, text)) in crate::testkit::hostile::texts().into_iter().enumerate() {
        info(cx, &terminal, "codex", None, Some(says(AgentState::Done, n as u64 + 1, Some(&text))));
        assert_eq!(message_of(cx, &terminal).as_deref(), Some(text.as_str()), "{name}: a text that is not the object is the answer");
    }
}

// ---- t8: the folder ------------------------------------------------------------------------------------------------------------------

fn folder_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Option<PathBuf> {
    cx.update(|cx| terminal.read(cx).cwd.clone())
}

#[gpui_kit::test]
fn an_agent_that_moves_itself_to_another_folder_does_not_move_the_pane(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7300, cx);
    info(cx, &terminal, "zsh", Some("/work/app"), None);
    assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/app")));
    // omp starts in the folder (the first word of it says the folder that the shell was in) and relocates itself from `~` to `/tmp`: the process
    // says where it is now.
    info(cx, &terminal, "omp", Some("/work/app"), None);
    assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/app")));
    info(cx, &terminal, "omp", Some("/private/tmp"), None);
    assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/app")), "the folder of the pane is the one it had");
    info(cx, &terminal, "omp", Some("/private/tmp/deeper"), None);
    assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/app")), "and stays while the agent is in front");
    // The shell is back in front: it says where it is, as it always did.
    info(cx, &terminal, "zsh", Some("/work/other"), None);
    assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/other")), "a shell says where it is");
    info(cx, &terminal, "vim", Some("/work/third"), None);
    assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/third")), "a program that is no agent says where it is");
}

/// `cd ~/projects/alpha && opencode` is ONE line: the first word with the agent in front already carries the folder that the shell moved to, and
/// the pane has it (the first form of the rule kept the folder from before the `cd`, so the Board's cards lost their project, r164).
#[gpui_kit::test]
fn an_agent_that_a_shell_started_after_a_cd_has_the_folder_the_cd_made(cx: &mut TestAppContext) {
    for (n, agent) in ["opencode", "claude", "codex", "omp", "gemini"].into_iter().enumerate() {
        let (_session, terminal) = pane(7310 + n as u32, cx);
        info(cx, &terminal, "zsh", Some("/work/beta"), None);
        assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/beta")));
        info(cx, &terminal, agent, Some("/work/alpha"), None);
        assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/alpha")), "{agent}: the line that started it moved the shell first");
        info(cx, &terminal, agent, Some("/private/tmp"), None);
        assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/alpha")), "{agent}: and what it does to its own process after that is not the pane's");
    }
}

/// An agent that is the pane's own program (a Thread's: nothing was in front before it) keeps the folder that the pane was made with, whatever the
/// first word says of its process (omp had already gone to `/tmp`).
#[gpui_kit::test]
fn an_agent_that_is_the_panes_own_program_keeps_the_folder_the_pane_was_made_with(cx: &mut TestAppContext) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let mut made = pane_info_for_test(7320);
    made.process = "omp".into();
    made.cwd = Some("/work/app".into());
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &made, palette, cx)));
    session.unregister(7320);
    assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/app")));
    info(cx, &terminal, "omp", Some("/private/tmp"), None);
    assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/app")), "the agent was the program of the pane from the start");
}

/// A new tab of the window has been told nothing of its program until it CHANGES (the server says what changes), so the first word of it is the agent
/// itself, and `cd ~/projects/alpha && opencode` typed into a shell that nobody heard of yet is the Board's case (r164: `board_gui.sh`).
#[gpui_kit::test]
fn the_first_word_of_a_new_shell_tab_that_names_an_agent_carries_the_folder_the_line_moved_to(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7330, cx);
    cx.update(|cx| {
        terminal.update(cx, |terminal, _| {
            terminal.process = None;
            terminal.initial_command = None;
            terminal.cwd = Some(PathBuf::from("/work/q"));
        })
    });
    info(cx, &terminal, "claude", Some("/work/q-worktrees/board-dirty"), None);
    assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/q-worktrees/board-dirty")), "nothing was said of the tab, and it has no command of its own");
    info(cx, &terminal, "claude", Some("/private/tmp"), None);
    assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/q-worktrees/board-dirty")), "and the agent's own move after that is not the pane's");
}

/// A Thread's pane has no shell: what stood in front before the agent's name came is the client that runs it (`cursio acp`), and that is no shell
/// that a line was typed into, so the folder of the pane stays what it was made with (`thread_first_gui.sh` and `thread_first_next_gui.sh` of r164).
#[gpui_kit::test]
fn a_thread_pane_whose_client_stood_in_front_before_the_agent_keeps_the_folder_it_was_made_with(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7332, cx);
    info(cx, &terminal, "cursio", Some("/work/app"), None);
    assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/app")), "a program that is no agent says where it is");
    info(cx, &terminal, "codex-acp", Some("/private/tmp"), None);
    assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/app")), "the agent that the client runs does not move the pane");
}

/// A pane that was made WITH the agent's command (a Thread's, the agent's own screen after a trip) is the agent's from the first word: it keeps the
/// folder it was made with, whatever the first word says of the process (omp had gone to `/tmp` already).
#[gpui_kit::test]
fn the_first_word_of_a_pane_made_with_an_agents_command_keeps_the_folder_it_was_made_with(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7331, cx);
    cx.update(|cx| {
        terminal.update(cx, |terminal, _| {
            terminal.process = None;
            terminal.initial_command = Some("omp".to_string());
            terminal.cwd = Some(PathBuf::from("/work/app"));
        })
    });
    info(cx, &terminal, "omp", Some("/private/tmp"), None);
    assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/app")), "the pane was made for the agent");
}

#[gpui_kit::test]
fn a_pane_that_does_not_know_its_folder_takes_what_an_agent_says_of_it(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7301, cx);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = None));
    info(cx, &terminal, "omp", Some("/work/app"), None);
    assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/app")));
}

/// A pane as the window makes it with a line of its own (`Terminal::spawn`: the agent's own screen after a trip from a Thread, a Task's agent), in the folder
/// that the window gave it. Its program is not started: the tests say what the server tells of it.
fn made_with(cx: &mut TestAppContext, id: u32, folder: &str, line: &str) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let (folder, line) = (PathBuf::from(folder), line.to_string());
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::spawn(&session, id, Some(folder), Some(line), 100, palette, cx)));
    session.unregister(id);
    (session, terminal)
}

/// `fix229`: the t8 lines of `thread_across_agents_gui.sh` (`tabs7`, `tabs8`) failed on about every second run. The agent's own screen after a trip from a
/// Thread is a pane that the window makes WITH the line `opencode --session ID`. The server tells the window that made a pane the shell as the pane is seated
/// (`Server::tell_the_maker`, b950: the first word of every pane is a shell), and the next word is the poll that first sees the agent in front. When that poll
/// came after the agent had moved itself to `/tmp` (omp does at its start; the script's stand-in does in its first moments) the shell before it made the word
/// "a line of the person's moved the shell", the pane was `/tmp`, and the Thread that the way back made was `| tmp`. A poll that comes before the move said the
/// project's folder, so the same run passed or failed by the speed of the poll: the pane is where it was made in both orders. (The pin above this one, with no
/// word before the agent's, is what a server of the build before b950 says: it kept the folder by the same reasoning.)
#[gpui_kit::test]
fn the_first_agent_word_of_a_pane_made_with_the_agents_line_keeps_the_folder_after_the_shell_that_was_told_as_it_was_seated(cx: &mut TestAppContext) {
    for (n, (first_said, order)) in [("/private/tmp", "the poll that sees the agent comes after its move"), ("/work/app", "the poll comes before its move")]
        .into_iter()
        .enumerate()
    {
        let (_session, terminal) = made_with(cx, 7340 + n as u32, "/work/app", "opencode --session s-1\r");
        info(cx, &terminal, "sh", Some("/work/app"), None);
        assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/app")), "{order}: the shell is where the pane was made");
        info(cx, &terminal, "opencode", Some(first_said), None);
        assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/app")), "{order}: the line that the window typed moved nothing");
        info(cx, &terminal, "opencode", Some("/private/tmp"), None);
        assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/app")), "{order}: and what the agent does to its own process after that is not the pane's");
        info(cx, &terminal, "opencode", Some("/private/tmp/deeper"), None);
        assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/app")), "{order}: nor is any later word");
    }
}

/// The exception stays where the line can have moved the shell: a split that goes back to a session in another folder types `cd FOLDER && agent --resume ID`
/// into a shell that began where the pane in front is (`resume_found_pane`, `cd_then`), so the first word of the agent says the folder that the `cd` made,
/// and that is the pane's (r164). The same after a shell was told as the pane was seated.
#[gpui_kit::test]
fn the_first_agent_word_of_a_pane_made_with_a_line_that_moves_the_shell_carries_the_folder_the_line_moved_to(cx: &mut TestAppContext) {
    let (_session, terminal) = made_with(cx, 7342, "/work/beta", "cd /work/alpha && opencode --session s-2\r");
    info(cx, &terminal, "sh", Some("/work/beta"), None);
    assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/beta")), "the shell began where the pane in front was");
    info(cx, &terminal, "opencode", Some("/work/alpha"), None);
    assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/alpha")), "the line moved the shell first");
    info(cx, &terminal, "opencode", Some("/private/tmp"), None);
    assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/alpha")), "and the agent's own move after that is not the pane's");
}

/// The pane's own line runs once: when its program has been in front and the shell is back, an agent that a person starts from that shell is the person's
/// line, and the first word of it carries the folder the shell was in (`cd ~/work/app && claude`, the Board's case of r164), as in a tab made with no line.
#[gpui_kit::test]
fn a_pane_whose_own_program_has_run_takes_the_folder_that_a_line_of_the_person_moved_to(cx: &mut TestAppContext) {
    let (_session, terminal) = made_with(cx, 7343, "/work/app", "htop\r");
    info(cx, &terminal, "sh", Some("/work/app"), None);
    info(cx, &terminal, "htop", Some("/work/app"), None);
    info(cx, &terminal, "sh", Some("/work/app"), None);
    info(cx, &terminal, "claude", Some("/work/other"), None);
    assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/other")), "the person's own line moved the shell before it started the agent");
    info(cx, &terminal, "claude", Some("/private/tmp"), None);
    assert_eq!(folder_of(cx, &terminal), Some(PathBuf::from("/work/other")), "and the agent's own move after that is not the pane's");
}

// ---- t4: the rows above the session ------------------------------------------------------------------------------------------------------

/// The words of the rows that have words, each with the agent that said it.
fn texts_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<(String, String)> {
    cx.update(|cx| {
        let terminal = terminal.read(cx);
        let log = terminal.chat().expect("a Thread");
        log.items
            .iter()
            .enumerate()
            .filter_map(|(ix, item)| match item {
                Item::User { text, .. } | Item::Said(text) | Item::Note { text, .. } => Some((log.author_of(ix).to_string(), text.clone())),
                _ => None,
            })
            .collect()
    })
}

/// What the agent's own session holds of a switched Thread: the pointer it was given and its answer. A session that is loaded is told from its
/// beginning, which is what `Reset` says.
fn the_session_as_beta_holds_it(session: &str) -> Vec<Event> {
    let mut told = vec![Event::Reset];
    told.extend(up("Beta", session));
    told.extend([user(&pointer()), said("Read it."), done()]);
    told
}

#[gpui_kit::test]
fn the_rows_above_the_session_are_put_again_where_the_agent_tells_its_session_from_the_beginning(cx: &mut TestAppContext) {
    let (_session, terminal) = switched(cx, 7400, Some("Parser work"));
    hear(cx, &terminal, &the_session_as_beta_holds_it("t4-beta-a"));
    let rows = texts_of(cx, &terminal);
    let words: Vec<&str> = rows.iter().map(|(_, text)| text.as_str()).collect();
    assert_eq!(words.len(), 5, "{rows:?}");
    assert_eq!(words[0], "Refactor the parser", "{rows:?}");
    assert_eq!(words[1], "Alpha did the refactor.", "{rows:?}");
    assert!(words[2].starts_with(CONTINUED), "{rows:?}");
    assert!(words[3].starts_with("You are continuing work"), "{rows:?}");
    assert_eq!(words[4], "Read it.", "{rows:?}");
    assert_eq!((rows[0].0.as_str(), rows[1].0.as_str(), rows[4].0.as_str()), ("Alpha", "Alpha", "Beta"), "each row has the agent that said it: {rows:?}");
}

#[gpui_kit::test]
fn the_rows_above_the_session_are_filed_with_its_id_and_a_pane_that_goes_back_to_it_has_them_again(cx: &mut TestAppContext) {
    let (_session, terminal) = switched(cx, 7410, Some("Parser work"));
    hear(cx, &terminal, &the_session_as_beta_holds_it("t4-beta-b"));
    let before = texts_of(cx, &terminal);
    let kept = crate::chat_kept::load("t4-beta-b").expect("the rows are filed with the session");
    assert_eq!(kept.title.as_deref(), Some("Parser work"));
    assert_eq!(kept.rows.len(), 4, "the three rows of Alpha and the note: {:?}", kept.rows);

    // The pane is made again (the head's `>_` and back, a window that is opened again): it is told the session and nothing else, and the
    // agent tells that session as the agent's own store holds it.
    let (_second, again) = pane(7411, cx);
    cx.update(|cx| again.update(cx, |terminal, _| terminal.resumes("t4-beta-b".to_string())));
    hear(cx, &again, &the_session_as_beta_holds_it("t4-beta-b"));
    assert_eq!(texts_of(cx, &again), before, "every row of the Thread is there, in order, with the agent that said it");
    assert_eq!(title_of(cx, &again).as_deref(), Some("Parser work"), "and the title came back with them");
}

#[gpui_kit::test]
fn a_file_that_is_missing_gives_the_session_as_the_agent_holds_it_and_says_nothing(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7420, cx);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.resumes("t4-nothing-filed-here".to_string())));
    hear(cx, &terminal, &[Event::Reset]);
    hear(cx, &terminal, &up("Beta", "t4-nothing-filed-here"));
    hear(cx, &terminal, &[user("Hello"), said("Hi."), done()]);
    let rows = texts_of(cx, &terminal);
    assert_eq!(rows.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>(), ["Hello", "Hi."], "no file: only what the session holds, and nothing is said of it");
}

#[gpui_kit::test]
fn a_thread_that_never_went_on_files_nothing(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7430, cx);
    hear(cx, &terminal, &up("Alpha", "t4-never-went-on"));
    hear(cx, &terminal, &[user("Hello"), said("Hi."), done()]);
    assert!(crate::chat_kept::load("t4-never-went-on").is_none(), "a Thread of one agent keeps no file");
}

// ---- t7: the pointer that waits, for a field that is made again ----------------------------------------------------------------------------

/// The words that a quiet switch keeps back for a pane (`pointer_for_a_new_field`): given to the field that the pane is made with again, once.
fn the_pointer_goes_to_the_field(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Option<String> {
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.pointer_for_a_new_field()))
}

#[gpui_kit::test]
fn the_pointer_that_waits_goes_to_a_field_that_is_made_again_once_and_is_gone_when_it_is_said(cx: &mut TestAppContext) {
    let (_session, terminal) = switched(cx, 7500, Some("Parser work"));
    let prelude = crate::handoff::quiet_prelude(&pointer());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.waits_with_pointer(&prelude, cx)));
    // The agent is up and says nothing: the session is filed with the rows above it, the card of the pointer and the words that wait.
    hear(cx, &terminal, &up("Beta", "t7-beta-a"));
    assert_eq!(the_pointer_goes_to_the_field(cx, &terminal), None, "the field that the switch made has the words already");
    let kept = crate::chat_kept::load("t7-beta-a").expect("the session is filed");
    assert_eq!(kept.pointer.as_deref(), Some(prelude.as_str()), "the file says that the words wait");

    // The pane is made again before the person said a word (the head's `>_` and back, a window that is opened again).
    let (_second, again) = pane(7501, cx);
    cx.update(|cx| again.update(cx, |terminal, _| terminal.resumes("t7-beta-a".to_string())));
    hear(cx, &again, &[Event::Reset]);
    hear(cx, &again, &up("Beta", "t7-beta-a"));
    assert_eq!(the_pointer_goes_to_the_field(cx, &again).as_deref(), Some(prelude.as_str()), "the new field is given the words");
    assert_eq!(the_pointer_goes_to_the_field(cx, &again), None, "once, so that a second message sent before the echo does not carry them again");

    // The person's message carries them, and its echo says so: nothing waits, and the file says it too.
    hear(cx, &again, &[user(&format!("{prelude}\n\nand the lexer?"))]);
    assert_eq!(cx.update(|cx| again.read(cx).pending_pointer().map(str::to_string)), None, "the words were said");
    assert_eq!(the_pointer_goes_to_the_field(cx, &again), None);
    assert!(crate::chat_kept::load("t7-beta-a").is_some_and(|kept| kept.pointer.is_none()), "the file no longer says that the words wait");
}

/// A cut of the pointer that an agent names its session after is no title (`fix181_agents_by_hand`, t3).
#[path = "terminal_across_tests/pointer_title_tests.rs"]
mod pointer_title_tests;

/// A hop has one card and one pointer row, whatever the new agent says once it is up (`fix202_carry_shown_twice`, t2).
#[path = "terminal_across_tests/carry_once_tests.rs"]
mod carry_once_tests;

/// Where the heads stand after two switches with no message to the middle agent (`fix202_carry_shown_twice`, t3 flow c).
#[path = "terminal_across_tests/heads_tests.rs"]
mod heads_tests;

/// The window's own notes of a Thread come back in a pane that is made again (`b987`).
#[path = "terminal_across_tests/kept_notes_tests.rs"]
mod kept_notes_tests;

/// The sessions that a Thread went on from are kept with its rows, and a pane that takes its place has them (`fix_continued_session_offered_1128`).
#[path = "terminal_across_tests/carried_tests.rs"]
mod carried_tests;

/// The session that a Thread says and the one that the hooks of a screen name are noted as said, for the guess of a screen's session to leave out.
#[path = "terminal_across_tests/said_tests.rs"]
mod said_tests;

/// A name that the session had before the person spoke is not a rename when it is told again after (`build257`, F3 of the walks).
#[path = "terminal_across_tests/late_title_tests.rs"]
mod late_title_tests;

/// A title that did not change costs the window nothing (`build257`, the idle guard).
#[path = "terminal_across_tests/idle_title_tests.rs"]
mod idle_title_tests;
