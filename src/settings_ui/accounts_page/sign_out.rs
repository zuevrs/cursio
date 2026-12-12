//! `Sign out` on the Accounts page: what a press does for each agent's account, and the words of each step.
//!
//! Where an agent has a documented way for a program to ask it to sign out (ACP `logout`, which only its own answer to `initialize` says it has) Cursio asks it, once the person has said they are
//! sure with a second press (`Cancel` takes the question back), and says what came of it in one line. Where the agent signs out on its own screen or with a line of its own program, Cursio types that
//! in a new tab, behind the variable that names the account's folder, and the person runs it: one press, as `Sign in again` is, and never a sign-out that the person did not see. Nothing here reads,
//! copies or sends the content of a token or a credentials file (`vendors::own_screen` says how each agent does it; the card has no word for an agent that is not known to).

use super::*;
use crate::vendors::own_screen::SignOut as Way;

/// What a press of `Sign out` does for an account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) enum Plan {
    /// Cursio asks the agent to sign out (ACP `logout`). `typed` is what is typed in a new tab instead where the agent does not say it can.
    Ask { typed: Tab },
    /// What is typed in a new tab: the agent signs out on its own screen or with a line of its own program.
    Type(Tab),
}

/// What is typed in a new tab, and what the person does there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) struct Tab {
    /// The agent's own program or line, behind the variable that names the account's folder, in the words of the shell of the new tab (`os_shell::Typed::with_variable`).
    pub(in crate::settings_ui) line: String,
    /// What the person does in the tab.
    pub(in crate::settings_ui) then: String,
}

/// How `Sign out` is done for the account of `product` whose folder is `dir`, or none where the card knows no way (no button is offered then) or the agent has no variable for its folder,
/// which is where it has no accounts. `form` is the shell that the new tab starts (`os_shell::typed_form`), which a test names.
pub(in crate::settings_ui) fn plan_for(form: &dyn crate::os_shell::Typed, product: Product, dir: &std::path::Path) -> Option<Plan> {
    let var = accounts::env_var(product)?;
    let (spec, folder) = (product.spec(), dir.display().to_string());
    let tab = |program: &str, then: String| Some(Tab { line: form.with_variable(var, &folder, program)?, then });
    match spec.own_screen.sign_out {
        Way::Unknown => None,
        Way::Acp { line } => Some(Plan::Ask { typed: tab(line, tr!("Press Return in the new tab to sign out.").to_string())? }),
        Way::Line(line) => Some(Plan::Type(tab(line, tr!("Press Return in the new tab to sign out.").to_string())?)),
        Way::Screen(word) => Some(Plan::Type(tab(spec.tui_binary, tr_f!("In the new tab press Return, then type {word}.", word = word))?)),
        // The agent runs the word as words in a Thread: the person types it there, and there is no screen to open.
        Way::Thread(_) => None,
    }
}

/// Where an account's `Sign out` stands.
pub(in crate::settings_ui) enum Step {
    /// Pressed once where Cursio signs out itself: the line under the account says what the next press does, and `Cancel` takes the question back.
    Sure,
    /// The agent is being asked. The task is held so that leaving the page lets go of the question, and is never read.
    Asking { _task: Task<()> },
    /// What came of it: the line, and whether it is a failure.
    Said { words: String, failed: bool },
}

impl Step {
    /// What a script reads of it (`describe`).
    pub(in crate::settings_ui) fn word(&self) -> &'static str {
        match self {
            Step::Sure => "sure",
            Step::Asking { .. } => "asking",
            Step::Said { failed: false, .. } => "done",
            Step::Said { failed: true, .. } => "failed",
        }
    }
}

/// The label of the button: `Signing out…` while the agent is asked, `Sign out` otherwise (a question that was asked is told by the line under the account and by `Cancel`).
pub(in crate::settings_ui) fn button_words(step: Option<&Step>) -> &'static str {
    match step {
        Some(Step::Asking { .. }) => tr!("Signing out\u{2026}"),
        _ => tr!("Sign out"),
    }
}

/// The line under the account for what its `Sign out` has come to, and whether it says a failure.
pub(in crate::settings_ui) fn words(step: &Step, agent: &str, account: &str) -> (String, bool) {
    match step {
        Step::Sure => (tr_f!("This signs {account} out of {agent}. Sign in again brings it back.", account = account, agent = agent), false),
        Step::Asking { .. } => (tr_f!("Signing {account} out of {agent}\u{2026}", account = account, agent = agent), false),
        Step::Said { words, failed } => (words.clone(), *failed),
    }
}

/// What the line says once the agent answered `logout`.
pub(in crate::settings_ui) fn signed_out(account: &str) -> String {
    tr_f!("Signed out of {account}.", account = account)
}

/// What the line says when the agent did not say it can sign out: the line is typed in a new tab in its place.
pub(in crate::settings_ui) fn not_offered(agent: &str, tab: &Tab) -> String {
    tr_f!("{agent} does not offer to sign out from here. The line is typed in a new tab. {then}", agent = agent, then = tab.then.as_str())
}

/// What the line says when the agent was asked and did not sign out: its own words, and the line typed in a new tab in its place, so that a refusal is not where the press ends.
pub(in crate::settings_ui) fn failed(agent: &str, account: &str, why: &str, tab: &Tab) -> String {
    let why = why.trim_end_matches(['.', ' ']);
    tr_f!("{agent} did not sign {account} out: {why}. The line is typed in a new tab. {then}", agent = agent, account = account, why = why, then = tab.then.as_str())
}

/// What the line says when the agent could not be started to be asked (`why` is the reason, in lower case): the line is typed in a new tab in its place.
pub(in crate::settings_ui) fn not_asked(why: &str, tab: &Tab) -> String {
    tr_f!("It could not be asked from here: {why}. The line is typed in a new tab. {then}", why = why, then = tab.then.as_str())
}

#[cfg(test)]
mod tests;
