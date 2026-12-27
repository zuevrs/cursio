use crate::screen::attended_ui as share;

pub(in crate::chat_ui) fn eligible(call: Option<u64>, active: Option<u64>, talking: bool) -> bool {
    call == active && (call.is_some() || !talking)
}

/// A floating control has no Thread context of its own. Resolve the lease
/// against the selecting Thread again when pressed, including after call changes.
pub(in crate::chat_ui) fn offer(ui: &share::Ui, owner: &str, active: Option<u64>, talking: bool) -> Option<share::Command> {
    if !eligible(ui.call_of(owner), active, talking) {
        return None;
    }
    ui.work_and_front(owner)
}

/// A controller may replace a question between drawing and the click.
/// Match the displayed action and target as well as its controller-local ID.
pub(in crate::chat_ui) fn answer(ui: &mut share::Ui, generation: u64, shown: &share::Ask, allow: bool) -> Option<share::Request> {
    if ui.control_stamp().0 != generation || ui.live()?.asking.as_ref() != Some(shown) {
        return None;
    }
    ui.intend(if allow { share::Intent::Allow(shown.id) } else { share::Intent::Refuse(shown.id) })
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
    fn the_strip_cannot_lend_an_independent_window_to_a_call() {
        use share::*;
        let mut ui = Ui::new();
        let select = |call| Command::Select {
            agent: "Inspector".into(),
            scope: Scope::Window { id: 53, app: "Canvas".into(), title: "Draft".into() },
            listed: None,
            call,
        };
        ui.command("north", select(None)).unwrap();
        assert!(offer(&ui, "north", None, false).is_none());
        assert_eq!(ui.intend(Intent::Cancel), None);
        assert!(matches!(ui.step(), Step::Idle));
        ui.command("north", select(None)).unwrap();
        ui.intend(Intent::Share).unwrap();
        ui.apply(Event::Granted { frame: None });
        ui.strip_is(true);
        let original = offer(&ui, "north", None, false).unwrap();
        assert!(offer(&ui, "south", None, false).is_none());
        assert!(!ui.bind_window_call("south", &original, 73));
        assert!(offer(&ui, "north", None, true).is_none());
        assert!(offer(&ui, "north", Some(73), true).is_none());
        assert_eq!(ui.finish_call_share("north", 73), None);
        assert_eq!(offer(&ui, "north", None, false), Some(original.clone()));
        ui.apply(Event::Ended(EndWhy::WindowGone));
        assert!(ui.can_reselect("north", "Inspector"));
        assert!(!ui.can_reselect("north", "Other"));
        ui.command("north", select(Some(74))).unwrap();
        assert!(offer(&ui, "north", Some(74), true).is_none());
        ui.intend(Intent::Share).unwrap();
        ui.apply(Event::Granted { frame: None });
        ui.strip_is(true);
        assert!(offer(&ui, "north", Some(73), true).is_none());
        assert!(!ui.bind_window_call("north", &original, 73));
        assert_ne!(offer(&ui, "north", Some(74), true).unwrap(), original);
        assert_eq!(ui.finish_call_share("north", 73), None);
        assert!(ui.finish_call_share("north", 74).is_some());
        assert!(ui.finish_call_share("north", 74).is_none());
    }

    #[test]
    fn only_the_explicit_handoff_of_the_current_lease_survives_the_transition() {
        use share::*;
        let mut ui = Ui::new();
        let scope = Scope::Window { id: 201, app: "Shapes".into(), title: "Layout".into() };
        ui.choose("studio", Recipient { agent: "Designer".into(), computer: None }, scope.clone(), Asked::Person).unwrap();
        ui.intend(Intent::Share).unwrap();
        ui.apply(Event::Granted { frame: None });
        ui.strip_is(true);
        let lease = offer(&ui, "studio", None, false).unwrap();
        assert!(ui.bind_window_call("studio", &lease, 34));
        assert!(offer(&ui, "studio", None, false).is_none());
        assert!(offer(&ui, "studio", Some(35), true).is_none());
        assert_eq!(ui.live().unwrap().reach, Reach::Look);
        let consent = offer(&ui, "studio", Some(34), true).unwrap();
        assert!(ui.needs(Needs { authority: true, approval: false }));
        let ask = ui.live().unwrap().asking.clone().unwrap();
        let generation = ui.control_stamp().0;
        assert_eq!(answer(&mut ui, generation, &ask, true), Some(Request::Work { scope }));
        assert_eq!(answer(&mut ui, generation, &ask, true), None);
        assert_ne!(offer(&ui, "studio", Some(34), true), Some(consent));
        assert!(ui.release_window("studio", 34, generation).is_some());
        assert_eq!(ui.release_window("studio", 34, generation), None);
    }

    #[test]
    fn a_reused_question_number_does_not_confirm_a_different_target() {
        use share::*;
        let mut ui = Ui::new();
        let scope = Scope::Window { id: 19, app: "Studio".into(), title: "Scene".into() };
        ui.choose("panel", Recipient { agent: "Painter".into(), computer: None }, scope, Asked::Person).unwrap();
        ui.intend(Intent::Share).unwrap();
        ui.apply(Event::Granted { frame: None });
        let generation = ui.control_stamp().0;
        let mut ask = Ask {
            id: 92, kind: AskKind::Target,
            target: Target { selector: "layer".into(), label: "Layer".into(), action: "open".into(), rect: Rect::new(3., 6., 30., 14.) },
        };
        ui.apply(Event::Asks(ask.clone()));
        let old = ask.clone();
        ask.target.selector = "group".into();
        ui.apply(Event::Asks(ask.clone()));
        assert_eq!(answer(&mut ui, generation, &old, true), None);
        assert_eq!(answer(&mut ui, generation, &old, false), None);
        assert_eq!(answer(&mut ui, generation, &ask, false), Some(Request::Answer { ask: ask.id, allow: false }));
        assert_eq!(answer(&mut ui, generation, &ask, true), None);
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
