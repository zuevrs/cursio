//! What a person can do about a trouble on this computer, said as steps, and what a look at the agent again finds.
//!
//! A step is a sentence, and some carry one button. A button only OPENS something the person then decides about: the install line is typed into a terminal and not run, the agent's own screen
//! is opened for the sign-in, a page of Settings is shown. Nothing here installs a program, signs in, changes a setting, sends a request that is paid for or presses `Try again` for the work
//! that failed: the Thread's own buttons do the last, and a person presses them.

use super::trouble::Trouble;

/// One thing to do about a trouble.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    /// The agent's install line, typed into a terminal tab and not run.
    Install,
    /// The page of Settings that lists the agents and how each stands.
    OpenAgents,
    /// Sign in at the agent's own screen.
    SignIn,
    /// Read what the agent says at its own screen.
    ItsScreen,
    /// Check the account on the provider's page.
    CheckAccount,
    /// Check the network, a VPN, a proxy.
    CheckNetwork,
    /// Check that the other computer is on, and look at it in Settings.
    CheckComputer,
    /// Close the program that has the session open.
    CloseHolder,
    /// Continue in a copy or begin a new Thread: the buttons of the card.
    StartAnew,
    /// Give it a little longer.
    KeepWaiting,
}

/// The one thing that a step's button asks the window to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Do {
    /// The agent's install line is typed into a terminal tab, not run.
    TypeInstall,
    /// The Agents page of Settings is opened.
    OpenAgents,
    /// The agent's own screen is opened in a Terminal tab.
    OpenScreen,
    /// The Computers page of Settings is opened.
    OpenComputers,
}

impl Step {
    /// The sentence of the step.
    pub fn words(self) -> &'static str {
        match self {
            Step::Install => tr!("Install it. The line for it is typed into a terminal and nothing runs until you press Return."),
            Step::OpenAgents => tr!("See how each agent stands in Settings: what is installed and what is not."),
            Step::SignIn => tr!("Sign in at the agent's own screen, then check again."),
            Step::ItsScreen => tr!("Read what the agent says at its own screen."),
            Step::CheckAccount => tr!("Check on the provider's page that your account may use this agent and this model."),
            Step::CheckNetwork => tr!("Check the network. A VPN, a proxy or a company network can close the way to its servers."),
            Step::CheckComputer => tr!("Check that the other computer is on and can be reached, then look at it in Settings."),
            Step::CloseHolder => tr!("Close the other program that has this session open, then press Try again in the Thread."),
            Step::StartAnew => tr!("Or continue in a copy, or begin a new Thread: the buttons are on the card of the Thread."),
            Step::KeepWaiting => tr!("Give it a little longer. A slow answer is not a lost connection."),
        }
    }

    /// The button that goes with the step and what it does; none for a step that is only to be read.
    pub fn button(self) -> Option<(&'static str, Do)> {
        match self {
            Step::Install => Some((tr!("Type the install line"), Do::TypeInstall)),
            Step::OpenAgents => Some((tr!("Open Agents"), Do::OpenAgents)),
            Step::SignIn | Step::ItsScreen => Some((tr!("Open its screen"), Do::OpenScreen)),
            Step::CheckComputer => Some((tr!("Open Computers"), Do::OpenComputers)),
            Step::CheckAccount | Step::CheckNetwork | Step::CloseHolder | Step::StartAnew | Step::KeepWaiting => None,
        }
    }
}

/// What a quick look at the agent found, as far as it could tell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Standing {
    /// Its program is on this computer.
    pub program_here: Option<bool>,
    /// It is signed in, where it can say.
    pub signed_in: Option<bool>,
    /// An agent is ready on this computer: its program is here and it is not signed out.
    pub ready: Option<bool>,
    /// The agent's card has a line that installs it.
    pub install_line: bool,
}

/// The steps for a trouble, in the order to take them. A trouble that is only a wait has no step that changes anything.
pub fn steps_for(trouble: Trouble, standing: &Standing) -> Vec<Step> {
    match trouble {
        Trouble::MissingProgram => {
            let mut steps = Vec::new();
            if standing.install_line {
                steps.push(Step::Install);
            }
            steps.push(Step::OpenAgents);
            steps
        }
        Trouble::SignIn => vec![Step::SignIn],
        Trouble::Permission => vec![Step::CheckAccount, Step::ItsScreen],
        Trouble::ComputerOffline => vec![Step::CheckComputer],
        Trouble::SessionUnavailable => vec![Step::CloseHolder, Step::StartAnew],
        Trouble::Network => vec![Step::CheckNetwork],
        Trouble::Timeout => vec![Step::KeepWaiting, Step::CheckNetwork, Step::ItsScreen],
        Trouble::NoAgent => {
            let mut steps = Vec::new();
            if standing.install_line {
                steps.push(Step::Install);
            }
            steps.push(Step::OpenAgents);
            steps
        }
    }
}

/// Whether a look at the agent again can say that this trouble is over: it can for a program that is not there, a sign-in and an agent that is not ready, which are what a person mends
/// on this computer and then wants to know that Cursio sees.
pub fn can_look_again(trouble: Trouble) -> bool {
    matches!(trouble, Trouble::MissingProgram | Trouble::SignIn | Trouble::NoAgent)
}

/// What the look found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// What was wrong is not wrong now: it is for the person to go back to the Thread and press its own button.
    Mended,
    /// It is as it was.
    Same,
    /// The look could not tell (the agent did not answer in time, or it is one that cannot say).
    Unclear,
}

/// What a look at the agent says about `trouble`. It reads only what was found; it starts nothing and retries nothing.
pub fn after_look(trouble: Trouble, now: &Standing) -> Outcome {
    let answer = match trouble {
        Trouble::MissingProgram => now.program_here,
        Trouble::SignIn => now.signed_in,
        Trouble::NoAgent => now.ready,
        _ => None,
    };
    match answer {
        Some(true) => Outcome::Mended,
        Some(false) => Outcome::Same,
        None => Outcome::Unclear,
    }
}

#[cfg(test)]
mod tests;
