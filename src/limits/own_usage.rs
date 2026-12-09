//! The agents whose plan windows nothing here reads, but whose own screen says what they have used (b4767): Cursor Agent, Devin, Gemini CLI, Grok and OpenCode keep it behind a command of their own
//! screen (`/usage`, `/session-stats`, `/stats`). Their files carry no plan window that Cursio could read, and a call to a service of theirs with the person's login is never made (Cursio reaches an agent only through the agent's own program), so the
//! Subscriptions page does what it can truthfully do: it names the word, for each of them that is on this computer, and the Thread says where that screen is when the word is typed
//! (`chat_offer::Said::Away`). The numbers stay the agent's own output: nothing is read, fetched or kept here.

use crate::vendors::VendorId;

/// The words of each agent's own screen that say what it has used, in the order that the page names the agents. Every word is a name that the agent's card lists as its screen's
/// (`VendorSpec::screen_only`), which a test pins: a word that the Thread answered as the model's would be a prompt that is billed.
const WORDS: &[(VendorId, &[&str])] = &[
    (VendorId::Cursor, &["usage"]),
    (VendorId::Devin, &["usage", "session-stats"]),
    (VendorId::Gemini, &["stats"]),
    (VendorId::Grok, &["usage"]),
    // OpenCode's `/usage` is its limits dialog and its `/stats` the statistics of what was used; its ACP carries neither (a Thread of it has only the cost and the context of the session).
    (VendorId::OpenCode, &["usage", "stats"]),
];

/// An agent that says what it used in its own screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnUsage {
    /// The agent as the window says it (`Gemini CLI`).
    pub name: &'static str,
    /// The commands of its screen that say what it used, as bare names (`usage`).
    pub words: &'static [&'static str],
}

impl OwnUsage {
    /// The commands as a person types them in the agent's own screen: `/usage`, or `/usage or /session-stats` where it has two.
    pub fn typed(&self) -> String {
        let said: Vec<String> = self.words.iter().map(|word| format!("/{word}")).collect();
        said.join(&format!(" {} ", tr!("or")))
    }
}

/// The agents of the table whose program is on this computer, in the table's order: an agent that is not here has no screen to name a word of. An agent that can be asked here has a card of its own with the
/// sign (`limits::can_ask_here`: the unified Cursor Agent, whose program prints its plan's usage limit), and naming its screen's word beside it would be a second card of one agent, so it is left out.
pub fn installed() -> Vec<OwnUsage> {
    let is_here = here();
    WORDS
        .iter()
        .filter(|(id, _)| is_here(*id) && !crate::limits::can_ask_here(id.spec().display_name))
        .map(|(id, words)| OwnUsage { name: id.spec().display_name, words })
        .collect()
}

/// Whether the program of an agent is on this computer: one look at the folders for all of them.
#[cfg(not(test))]
fn here() -> impl Fn(VendorId) -> bool {
    let dirs = crate::agents::search_dirs();
    move |id| crate::profiles::is_installed(id, &dirs)
}

/// A build for a test is told by the test (`present_in_test`), so that a page that is drawn is the same on a computer that has these agents and on one that has not.
#[cfg(test)]
fn here() -> impl Fn(VendorId) -> bool {
    let present = PRESENT.with(|present| present.borrow().clone());
    move |id| present.contains(&id)
}

#[cfg(test)]
thread_local! {
    /// The agents that a test has said are here: the test's own thread only.
    static PRESENT: std::cell::RefCell<Vec<VendorId>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What `present_in_test` hands back: while it is held, `installed` says that these agents are here.
#[cfg(test)]
pub(crate) struct Present;

#[cfg(test)]
impl Drop for Present {
    fn drop(&mut self) {
        PRESENT.with(|present| present.borrow_mut().clear());
    }
}

/// For a test of a page that has these agents on this computer: `installed` names them while what this returns is held.
#[cfg(test)]
pub(crate) fn present_in_test(ids: &[VendorId]) -> Present {
    PRESENT.with(|present| *present.borrow_mut() = ids.to_vec());
    Present
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_is_a_command_that_the_agents_card_lists_as_its_screens_so_the_thread_says_where_it_is() {
        for (id, words) in WORDS {
            let card = id.spec();
            assert!(!words.is_empty(), "{}: an agent in the table names a word", card.display_name);
            for word in *words {
                assert!(card.screen_only.contains(word), "{}: /{word} is not listed by its card as a command of its screen, so a Thread would send it to the model", card.display_name);
                assert!(!word.is_empty() && !word.starts_with('/') && *word == word.to_ascii_lowercase(), "{}: {word:?} is a bare lower-case name", card.display_name);
            }
        }
    }

    #[test]
    fn no_agent_is_named_twice_and_none_is_one_whose_plan_windows_the_page_reads_or_asks_for() {
        for (at, (id, _)) in WORDS.iter().enumerate() {
            assert!(WORDS[..at].iter().all(|(earlier, _)| earlier != id), "{id:?} is in the table twice");
            assert!(!matches!(id, VendorId::Claude | VendorId::Codex | VendorId::Antigravity), "{id:?} has its own card of plan windows");
            // Cursor Agent is both: its older program has only the screen's `/usage` (named here), and the unified one is asked (`installed` leaves it out where `can_ask_here`, the next test).
            // Mended to the new fact: Grok is both too, since its own program prints the plan's limits where its service runs (`limits::usage_ask`): the word of its screen stays where it cannot be asked.
            assert!(!crate::limits::can_ask(id.spec().display_name) || matches!(id, VendorId::Cursor | VendorId::Grok), "{id:?} can be asked for its limits, so it has a sign and a card of its own");
        }
    }

    #[test]
    fn cursor_agent_is_named_by_its_screen_only_where_its_program_cannot_be_asked() {
        let _here = present_in_test(&[VendorId::Cursor, VendorId::Devin]);
        let names = || installed().iter().map(|own| own.name).collect::<Vec<_>>();
        assert_eq!(names(), ["Cursor Agent", "Devin"], "the older program has only its screen's word");
        let _unified = crate::limits::cursor_ask::present_in_test();
        assert_eq!(names(), ["Devin"], "the unified program is asked and has a card of its own with the sign: it is not named a second time");
    }

    #[test]
    fn grok_is_named_by_its_screen_only_where_its_program_cannot_be_asked_for_its_limits() {
        let _here = present_in_test(&[VendorId::Grok, VendorId::Devin]);
        let names = || installed().iter().map(|own| own.name).collect::<Vec<_>>();
        assert_eq!(names(), ["Devin", "Grok Build"], "its service does not run, so nothing is asked and its screen's word is what the page says");
        let _asked = crate::limits::usage_ask::present_in_test(crate::limits::usage_ask::Which::Grok);
        assert_eq!(names(), ["Devin"], "where it can be asked it has a card of its own with the sign, and is not named a second time");
    }

    #[test]
    fn the_commands_are_said_as_a_person_types_them() {
        let _here = present_in_test(&[VendorId::Cursor, VendorId::Devin]);
        let said: Vec<(&str, String)> = installed().iter().map(|own| (own.name, own.typed())).collect();
        assert_eq!(said, [("Cursor Agent", "/usage".to_string()), ("Devin", "/usage or /session-stats".to_string())]);
    }

    #[test]
    fn opencode_names_its_limits_and_its_statistics_as_a_person_types_them_after_the_agents_that_sort_before_it() {
        let _here = present_in_test(&[VendorId::OpenCode, VendorId::Gemini]);
        let said: Vec<(&str, String)> = installed().iter().map(|own| (own.name, own.typed())).collect();
        assert_eq!(said, [("Gemini CLI", "/stats".to_string()), ("OpenCode", "/usage or /stats".to_string())]);
    }

    #[test]
    fn only_the_agents_that_are_on_this_computer_are_named_and_in_the_tables_order() {
        assert!(installed().is_empty(), "a test is told which agents are here, and says none until it does");
        {
            let _here = present_in_test(&[VendorId::Grok, VendorId::Devin, VendorId::Codex]);
            let names: Vec<(&str, &[&str])> = installed().iter().map(|own| (own.name, own.words)).collect();
            // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
            assert_eq!(names, [("Devin", &["usage", "session-stats"][..]), ("Grok Build", &["usage"][..])], "Codex is no agent of the table, whatever else is here");
        }
        assert!(installed().is_empty(), "what a test said does not outlive it");
    }
}
