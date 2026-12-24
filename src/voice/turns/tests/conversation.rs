use super::fixtures::*;
use super::super::*;

fn started() -> Bench {
    let mut b = Bench::new(hands_free_config());
    b.m.conversation(0, "");
    b.at(0, Input::Listen);
    b
}

fn phrase(b: &mut Bench, ms: u64, text: &str) -> Vec<Effect> {
    let id = b.id();
    b.at(ms, words(id, text));
    b.at(ms + 1200, Input::Tick);
    b.at(ms + 3200, Input::Tick);
    b.at(ms + 3300, said(id, text))
}

fn working() -> (Bench, TurnId) {
    let mut b = started();
    phrase(&mut b, 500, "Find an example.");
    let turn = b.submitted()[0].0;
    b.at(4000, Input::Sent { turn, outcome: Submitted::Accepted });
    b.at(4100, Input::Saw(Seen::Took { turn, queued: false }));
    b.at(4600, Input::Tick);
    (b, turn)
}

#[test]
fn hearing_check_is_answered_without_starting_a_turn() {
    let mut b = started();
    let fx = phrase(&mut b, 500, "Ты меня слышишь?");
    assert!(fx.iter().any(|f| matches!(f, Effect::Speak { .. })), "{fx:?}");
    assert!(b.submitted().is_empty());
}

#[test]
fn answer_takes_the_floor_from_an_empty_listener_once() {
    let (mut b, turn) = working();
    let old = b.id();
    let fx = b.at(4800, Input::Saw(Seen::Replied { turn, text: "One example found.".into() }));
    assert!(fx.iter().any(|f| matches!(f, Effect::Cancel(id) if *id == old)));
    assert!(fx.iter().any(|f| matches!(f, Effect::Speak { .. })));
    b.at(4850, said(old, "Late words."));
    assert_eq!(b.submitted().len(), 1);
    assert_eq!(b.phase(), Phase::Speaking);
}

#[test]
fn asking_for_progress_does_not_send_a_second_command() {
    let (mut b, _) = working();
    let fx = phrase(&mut b, 4900, "Что ты сейчас делаешь?");
    assert!(fx.iter().any(|f| matches!(f, Effect::Speak { .. })), "{fx:?}");
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn approval_does_not_listen_for_a_spoken_yes() {
    let (mut b, turn) = working();
    let old = b.id();
    b.at(5000, Input::Saw(Seen::Asks { turn, open: true }));
    b.at(5100, said(old, "Yes."));
    b.at(5300, Input::Tick);
    assert!(b.m.open_capture().is_none());
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn the_agent_can_be_interrupted_before_half_a_second() {
    let mut b = started();
    phrase(&mut b, 500, "Find an example.");
    let turn = b.submitted()[0].0;
    b.at(4000, Input::Sent { turn, outcome: Submitted::Accepted });
    b.at(4100, Input::Saw(Seen::Took { turn, queued: false }));
    b.at(4200, Input::Tick);
    assert!(b.m.open_capture().is_some());
}

#[test]
fn a_long_click_confirmation_keeps_the_detail_and_never_skips_a_warning() {
    let intro = "Готово. Нажал кнопку Контакты.";
    for (ending, brief) in [("Похоже, открылся экран контактов.", true), ("Но операция не завершилась.", false)] {
        let words = format!("{intro} Она была нажата и окно изменилось, сама кнопка исчезла и вместо неё теперь видна кнопка Done. {ending}");
        let mut reply = clean::speakable(&words, 450);
        clean::brief_click(&mut reply);
        assert_eq!(reply.text == intro, brief);
        assert_eq!(reply.shown.as_deref().unwrap_or(&reply.text), words);
    }
}

#[test]
fn the_finished_confirmation_does_not_need_three_streamed_sentences() {
    for join in [", она", ". Она", " — она"] {
        let words = format!("Нажал кнопку Контакты{join} сработала и исчезла с экрана. Вместо неё появилась кнопка Done.");
        let mut reply = clean::speakable(&words, 450);
        clean::brief_click(&mut reply);
        assert_eq!(reply.text, "Нажал кнопку Контакты.");
        assert_eq!(reply.shown.as_deref(), Some(words.as_str()));
        for extra in [" Но возникла ошибка.", " Продолжить?", " Нужно подтверждение."] {
            let mut warning = clean::speakable(&format!("{words}{extra}"), 450);
            let original = warning.clone();
            clean::brief_click(&mut warning);
            assert_eq!(warning, original);
        }
    }
}

#[test]
fn a_spoken_pause_leaves_the_late_result_in_the_thread_and_listens_for_the_next_request() {
    let (mut b, turn) = working();
    let capture = b.id();
    let interrupt = crate::screen::attended_voice::interrupts_reply("Подожди.");
    assert!(interrupt);
    assert!(!crate::screen::attended_voice::interrupts_reply("Продолжай"));
    b.at(4700, Input::Overheard { capture, interrupt });
    b.at(5200, Input::Tick);
    let next = b.id();
    for seen in [Seen::Early { turn, text: "Late.".into() }, Seen::Replied { turn, text: "Late. Held.".into() }] {
        let fx = b.at(5300, Input::Saw(seen));
        assert!(!fx.iter().any(|f| matches!(f, Effect::Speak { .. } | Effect::Cancel(_))));
    }
    assert_eq!(b.id(), next);
    assert!(phrase(&mut b, 5400, "Ты меня слышишь?").iter().any(|f| matches!(f, Effect::Speak { .. })));
}

#[test]
fn missing_button_titles_are_not_guessed_or_submitted() {
    for text in ["Найди кнопку нажми", "Найди кнопку и нажми её.", "Find the button and click it."] {
        let mut b = Bench::new(hands_free_config());
        b.m.conversation(0, "");
        b.at(0, Input::Look(look_with(Agent::Claude, Facts { lent_under: Some("window".into()), ..Facts::open() })));
        b.at(0, Input::Listen);
        let fx = phrase(&mut b, 500, text);
        assert!(fx.iter().any(|f| matches!(f, Effect::Speak { .. })), "{fx:?}");
        assert!(b.submitted().is_empty());
    }
    let mut b = started();
    phrase(&mut b, 500, "Find the button and click it.");
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_short_hearing_check_while_working_does_not_leave_a_draft_or_disarm_the_call() {
    for words in ["Меня слышишь", "Слышишь меня?", "Ты слышишь меня?", "Меня слышно?"] {
        let (mut b, _) = working();
        let fx = phrase(&mut b, 4900, words);
        assert!(fx.iter().any(|f| matches!(f, Effect::Speak { .. })), "{fx:?}");
        assert_eq!(b.submitted().len(), 1);
        assert_eq!(b.phase(), Phase::Speaking);
    }
}

#[test]
fn the_host_can_acknowledge_a_changed_button_before_the_final_agent_reply() {
    let mut b = Bench::new(hands_free_config());
    let look = |seq, lease: &str| Input::Look(look_with(Agent::Claude, Facts {
        lent_under: Some(lease.into()), changed_button: (seq, Some("Contacts".into())), ..Facts::open()
    }));
    b.m.conversation(0, "");
    b.at(0, look(1, "first"));
    b.at(0, Input::Listen);
    phrase(&mut b, 500, "Please click Contacts.");
    let turn = b.submitted()[0].0;
    b.at(4000, Input::Sent { turn, outcome: Submitted::Accepted });
    b.at(4100, Input::Saw(Seen::Took { turn, queued: false }));
    b.at(4600, Input::Tick);
    let speaks = |fx: Vec<Effect>| fx.iter().any(|e| matches!(e, Effect::Speak { .. }));
    assert!(!speaks(b.at(4700, look(1, "first"))));
    assert!(speaks(b.at(4800, look(2, "first"))));
    assert!(!speaks(b.at(4900, look(2, "first"))));
    assert!(b.m.already_reported(turn, "Clicked Contacts."));
    assert!(!b.m.already_reported(turn, "Clicked Contacts. The form failed."));
    let repeated = "Нажал кнопку «Contacts», она исчезла с экрана, и вместо неё появилась кнопка Done.";
    assert!(b.m.already_reported(turn, repeated));
    let observed = "Нажал кнопку «Contacts» — она сработала: сама кнопка исчезла с экрана, вместо неё появилась кнопка «Done».";
    assert!(b.m.already_reported(turn, observed));
    assert!(!b.m.already_reported(turn, &format!("{observed} Ошибка доступа.")));
    assert!(!b.m.already_reported(turn, &format!("{repeated} Не удалось открыть окно.")));
    assert!(!b.m.already_reported(turn, "Нажал кнопку «Settings»."));
    assert!(!speaks(b.at(5000, Input::Saw(Seen::Replied { turn, text: "Clicked Contacts.".into() }))));
}

#[test]
fn room_tone_after_an_answer_is_not_a_broken_microphone() {
    for live in [true, false] {
        let mut b = started();
        let fx = phrase(&mut b, 500, "Ты меня слышишь?");
        let speech = fx.iter().find_map(|f| match f { Effect::Speak { id, .. } => Some(*id), _ => None }).unwrap();
        b.at(5000, Input::Spoke { speech, how: Spoke::Finished });
        b.at(6500, Input::Tick);
        let id = b.id();
        if live {
            b.at(36_300, level(id, 0.011));
            b.at(36_400, level(id, 0.014));
        }
        b.at(36_500, Input::Tick);
        if live {
            assert_eq!(b.phase(), Phase::Listening);
            assert_eq!(b.id(), id);
            assert!(phrase(&mut b, 37_000, "Что ты сейчас делаешь?").iter().any(|f| matches!(f, Effect::Speak { .. })));
        } else {
            assert!(b.m.open_capture().is_none());
        }
        assert!(b.submitted().is_empty());
    }
}
