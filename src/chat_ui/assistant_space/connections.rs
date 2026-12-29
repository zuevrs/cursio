use super::*;
use crate::vendors::customize::{Kind, Standing};
use crate::vendors::VendorId;

mod state;
use state::Account;
fn inventory(agent: Option<VendorId>, kind: Kind, local: bool) -> (Standing, Option<VendorId>) {
    let standing = agent.map_or(Standing::DoesNotRead, |id| id.spec().customize.cell(kind).standing());
    (standing, state::scoped(agent, agent, local, standing == Standing::Reads))
}

pub(super) fn sign_in_pending(log: &chat::ChatLog) -> bool {
    account_of(log).reconnect()
}

fn account_of(log: &chat::ChatLog) -> Account {
    let ended = log.over || log.agentless || log.asleep || log.waking;
    let signing = log.login || log.agent_signing.is_some();
    // Carried rows belong to an earlier session. Never bring a filed transcript back for this page.
    let start = log.voices.last().map_or(0, |voice| voice.0).max(log.brief_rows).max(log.history);
    let (replies, required) = if ended || log.items.is_filed() || start >= log.items.len() {
        (0, false)
    } else {
        *log.items.memo_for("assistant-account", start, move |rows| chat::sign_in_signs::of_rows(rows.get(start..).unwrap_or_default()))
    };
    // Answered cards stay in the transcript. The durable recovery hint is
    // scoped by the view, and only a live card can offer authentication.
    let waiting = required && log.asked().is_some_and(|ask| ask.shape.sign_in);
    state::account(ended, signing, waiting, replies)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{AskKind, ChatLog, Event, Shape};

    #[test]
    fn old_replies_and_prompts_cannot_speak_for_the_next_agent() {
        let mut log = ChatLog::default();
        log.apply(Event::Said { text: "One".into(), fresh: true });
        assert_eq!(account_of(&log), Account::Responded);
        log.apply(Event::Ask {
            id: 1,
            what: AskKind::Question,
            title: String::new(),
            details: Vec::new(),
            offers: Vec::new(),
            shape: Shape { sign_in: true, ..Shape::default() },
        });
        assert_eq!(account_of(&log), Account::Required);
        log.apply(Event::Answered { id: 1, label: None, ok: false });
        assert!(!account_of(&log).reconnect());
        log.voices.push((log.items.len(), "Claude".into()));
        log.who = "Codex".into();
        assert_eq!(account_of(&log), Account::Unknown);
        log.apply(Event::Said { text: "Two".into(), fresh: true });
        assert_eq!(account_of(&log), Account::Responded);
        log.over = true;
        assert_eq!(account_of(&log), Account::Unavailable);
    }

    #[test]
    fn management_requires_a_local_readable_card() {
        for kind in [Kind::Skills, Kind::Servers] {
            assert_eq!(inventory(None, kind, true).1, None);
            assert_eq!(inventory(Some(VendorId::Claude), kind, false).1, None);
            assert_eq!(inventory(Some(VendorId::Claude), kind, true).1, Some(VendorId::Claude));
        }
    }
}
