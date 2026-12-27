//! What a share that goes on asks of the person, and what it says once it is over, in words: the question about the agent's next step (let it work in the window, a step that needs a yes of its
//! own, a step that only the person takes by hand) and the plain statement that the agent can no longer see what it was shown. The Thread's card (`screen_card.rs`) and the strip over the screen
//! (`screen_strip.rs`) say them with these words, with the same action and target. A step requiring the floating panel is answered there.

use super::screen_card::scope_words;
use crate::screen::attended_ui as share;

/// A question about one step, in two parts: what is asked, and what the person has to know before they answer.
pub(super) struct Asked {
    pub title: String,
    pub says: String,
    /// The step needs a yes that nothing before it gives, and is asked for again each time: the card is a warning.
    pub warns: bool,
    /// The person takes the step with their own hands: there is no yes to give, only that it is done or left.
    pub by_hand: bool,
}

/// The step the agent wants to take, as it is told: the action and the element it is for (`click “Send”`).
pub(super) fn step_words(target: &share::Target) -> String {
    step_text(&target.action, &target.label)
}

/// The same for an action and an element that are known apart.
pub(super) fn step_text(action: &str, label: &str) -> String {
    let (action, label) = (action.trim(), label.trim());
    let action = match action {
        "scroll up" => tr!("scroll up"),
        "scroll down" => tr!("scroll down"),
        other => other,
    };
    if action == "type" && !label.is_empty() {
        // The label names the destination. It is never the requested value.
        return tr_f!("enter text in “{label}”", label = label);
    }
    match (action.is_empty(), label.is_empty()) {
        (true, true) => tr!("a step in the window").to_string(),
        (false, true) => action.to_string(),
        (true, false) => format!("\u{201c}{label}\u{201d}"),
        (false, false) => format!("{action} \u{201c}{label}\u{201d}"),
    }
}

/// The question of a step the agent asks the person about, for the agent called `agent`.
pub(super) fn question(ask: &share::Ask, agent: &str) -> Asked {
    let step = step_words(&ask.target);
    match ask.kind {
        share::AskKind::Target => Asked {
            title: tr_f!("Let {agent} work in this window?", agent = agent),
            says: tr_f!("Its next step: {step}. It works only in this window, and you can take control back at any time.", step = step),
            warns: false,
            by_hand: false,
        },
        share::AskKind::Work => Asked {
            title: tr_f!("Let {agent} work in this window?", agent = agent),
            says: tr!("It shows each step before it takes it and works only in this window. You can take control back at any time.").to_string(),
            warns: false,
            by_hand: false,
        },
        share::AskKind::Risky(risk) => Asked {
            title: match risk {
                share::Risk::Send => tr_f!("Let {agent} send this?", agent = agent),
                share::Risk::Delete => tr_f!("Let {agent} delete this?", agent = agent),
                share::Risk::Permission => tr_f!("Let {agent} change a permission?", agent = agent),
                share::Risk::Payment => tr_f!("Let {agent} pay?", agent = agent),
            },
            says: tr_f!("Its step: {step}. Your yes is for this step only, and it asks again for the next.", step = step),
            warns: true,
            by_hand: false,
        },
        share::AskKind::Manual(manual) => Asked {
            title: match manual {
                share::Manual::Password => tr_f!("{agent} cannot type a password", agent = agent),
                share::Manual::Protected => tr_f!("{agent} cannot use a protected field", agent = agent),
            },
            says: match manual {
                share::Manual::Password => tr_f!("Type it yourself in the window. {agent} does not see it, and waits.", agent = agent),
                share::Manual::Protected => tr_f!("Only you can use this field. {agent} waits.", agent = agent),
            },
            warns: false,
            by_hand: true,
        },
    }
}

/// Why a share is over, in one sentence.
fn over_words(why: &share::EndWhy, agent: &str) -> String {
    match why {
        share::EndWhy::Person => tr!("You stopped it.").to_string(),
        share::EndWhy::DoubleEscape => tr!("Escape was pressed twice.").to_string(),
        share::EndWhy::WindowGone => tr!("The window was closed.").to_string(),
        share::EndWhy::ThreadClosed => tr!("This Thread was closed.").to_string(),
        share::EndWhy::Quit => tr!("Cursio was quit.").to_string(),
        share::EndWhy::Refused(said) if said.trim().is_empty() => tr!("It could not begin.").to_string(),
        share::EndWhy::Refused(said) => tr_f!("It could not begin: {why}", why = said),
        share::EndWhy::Lost(said) if said.trim().is_empty() => tr!("The hold on it was lost.").to_string(),
        share::EndWhy::Lost(said) => tr_f!("The hold on it was lost: {why}", why = said),
        share::EndWhy::Agent => tr_f!("{agent} said it is done.", agent = agent),
    }
}

/// What a share that is over says: its head, and why. A share that never began says that it did not; every other says that the agent can no longer see what it was shown, which is the
/// fact that matters to the person, whoever ended it.
pub(super) fn over(ended: &share::Ended) -> (String, String) {
    let agent = if ended.agent.trim().is_empty() { tr!("The agent").to_string() } else { ended.agent.clone() };
    let what = ended.scope.as_ref().map_or_else(|| tr!("the screen").to_string(), scope_words);
    let head = match &ended.why {
        share::EndWhy::Refused(_) => tr_f!("Showing {what} to {agent} did not begin", what = what, agent = agent),
        _ => tr_f!("{agent} can no longer see {what}", agent = agent, what = what),
    };
    (head, over_words(&ended.why, &agent))
}

/// Whether a share ended by anything but the person's own hand: the card is a warning, because something other than they ended it.
pub(super) fn over_warns(why: &share::EndWhy) -> bool {
    !matches!(why, share::EndWhy::Person | share::EndWhy::DoubleEscape | share::EndWhy::Agent)
}
