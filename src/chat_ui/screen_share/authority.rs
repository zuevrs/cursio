use crate::screen::attended_ui as share;

pub(in crate::chat_ui) fn eligible(call: Option<u64>, active: Option<u64>, talking: bool) -> bool {
    call == active && (call.is_some() || !talking)
}

/// Both the floating strip and the Thread can answer this question. Keep it
/// out of their common state when the call cannot take control of this share.
pub(super) fn request(ui: &mut share::Ui, owner: &str, eligible: bool, needs: share::Needs) -> bool {
    ui.is_of(owner) && eligible && ui.needs(needs)
}

/// An independent window stays visible. Its outstanding request for control
/// belongs to the previous conversation, even if the same window stays open.
pub(super) fn withdraw(ui: &mut share::Ui, owner: &str) -> bool {
    if !ui.is_of(owner) || ui.call_of(owner).is_some() {
        return false;
    }
    let Some(ask) = ui.live().and_then(|live| live.asking.as_ref()).filter(|ask| ask.kind == share::AskKind::Work) else {
        return false;
    };
    let id = ask.id;
    ui.intend(share::Intent::Refuse(id));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_requires_the_same_conversation() {
        assert!(eligible(None, None, false));
        assert!(!eligible(None, None, true));
        assert!(!eligible(None, Some(11), true));
        assert!(!eligible(Some(11), Some(12), true));
        assert!(!eligible(Some(11), None, false));
        assert!(eligible(Some(12), Some(12), true));
    }

    #[test]
    fn an_old_yes_cannot_answer_a_new_request() {
        use share::*;
        let mut ui = Ui::new();
        let window = Scope::Window { id: 87, app: "Editor".into(), title: "Changes".into() };
        ui.choose("west", Recipient { agent: "Reviewer".into(), computer: None }, window.clone(), Asked::Person).unwrap();
        ui.intend(Intent::Share).unwrap();
        ui.apply(Event::Granted { frame: None });
        let needs = Needs { authority: true, approval: false };
        assert!(request(&mut ui, "west", true, needs));
        let old = ui.live().unwrap().asking.as_ref().unwrap().id;
        assert!(!withdraw(&mut ui, "east"));
        assert!(withdraw(&mut ui, "west"));
        assert!(!withdraw(&mut ui, "west"));
        assert!(!request(&mut ui, "west", false, needs));
        assert!(!request(&mut ui, "east", true, needs));
        assert!(ui.live().unwrap().asking.is_none());
        assert_eq!(ui.live().unwrap().scope, window);
        assert!(request(&mut ui, "west", true, needs));
        let fresh = ui.live().unwrap().asking.as_ref().unwrap().id;
        assert_eq!(ui.intend(Intent::Allow(old)), None);
        assert_eq!(ui.intend(Intent::Allow(fresh)), Some(Request::Work { scope: window }));
        assert_eq!(ui.live().unwrap().reach, Reach::Look);
    }
}
