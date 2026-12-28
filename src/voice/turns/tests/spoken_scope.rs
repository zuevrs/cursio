use super::fixtures::*;
use super::super::*;

#[test]
fn hands_free_controls_are_never_agent_prompts() {
    for command in ["Pause.", "Возобнови", "Стоп!", "Cancel"] {
        let mut b = Bench::new(hands_free_config());
        b.at(0, Input::Listen);
        let id = b.id();
        b.at(500, words(id, command));
        b.at(1700, Input::Tick);
        b.at(3700, Input::Tick);
        b.at(3800, said(id, command));
        assert!(b.submitted().is_empty());
        if command == "Pause." { assert_eq!(b.phase(), Phase::Paused(Pause::Person)); }
    }
}

#[test]
fn revoking_the_window_during_a_free_form_command_does_not_redirect_it() {
    for line in ["Покажи недавние документы", "Which of these entries changed?"] {
        let mut b = Bench::new(hands_free_config());
        b.at(0, Input::Look(look_with(Agent::Claude, Facts { lent_under: Some("window".into()), ..Facts::open() })));
        b.at(0, Input::Listen);
        let id = b.id();
        b.at(500, words(id, line));
        b.at(900, Input::Look(open_look(Agent::Claude)));
        b.at(1700, Input::Tick);
        b.at(3700, Input::Tick);
        b.at(3800, said(id, line));
        assert!(b.submitted().is_empty());
        assert!(!b.log.iter().any(|e| matches!(e, Effect::Press { .. })));
    }
}
