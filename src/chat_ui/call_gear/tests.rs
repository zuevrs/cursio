//! What the menu of the gear is made of (`plan`) for each moment of a conversation: what is marked as chosen, what can be pressed and what each row asks of the window. The menu opened over a
//! Thread with a draft in its field, and pressed, with the draft and the keyboard where they were, is `window_tests/call_gear.rs`; what the window does with a choice is in `shell/call/tests/gear.rs`.

use super::*;
use crate::voice::turns::{Agent, Binding, Call, CutIn, End, Pause};

pub(super) fn snapshot(phase: Phase, mode: Mode) -> Snapshot {
    Snapshot {
        call: Call(1),
        binding: Binding { thread: 1, host: String::new(), agent: Agent::Codex, account: String::new(), generation: 0 },
        phase,
        mode,
        armed: false,
        muted: false,
        listening: false,
        words: String::new(),
        saying: None,
        grace_left: None,
        levels: Vec::new(),
        notice: None,
        kept: None,
        ask_waits: false,
        reply_held: false,
        cut_in: CutIn::Off,
        kept_ways: Default::default(),
        message: None,
        message_caret: 0,
        message_blocked: None,
        last: None,
    }
}

pub(super) fn gear() -> Gear {
    Gear {
        language: "ru-RU".into(),
        languages: vec![("English".into(), "en-US".into()), ("Russian".into(), "ru-RU".into()), ("German".into(), "de-DE".into())],
        voice: "Samantha".into(),
        voices: vec![("System".into(), String::new()), ("Samantha".into(), "Samantha".into()), ("Daniel".into(), "Daniel".into())],
        speed: SpeechRate::Fast,
        can_hear: true,
    }
}

/// The choices of the list called `name`.
fn list<'a>(rows: &'a [Row], name: &str) -> &'a [Choice] {
    rows.iter()
        .find_map(|row| match row {
            Row::List { name: found, choices, .. } if *found == name => Some(choices.as_slice()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the menu has a list called {name}"))
}

/// The row that acts, called `name`.
fn action<'a>(rows: &'a [Row], name: &str) -> &'a Choice {
    rows.iter()
        .find_map(|row| match row {
            Row::Choice(choice) if choice.name == name => Some(choice),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the menu has a row called {name}"))
}

/// The names of what is marked as chosen in the list `name`.
fn marked(rows: &[Row], name: &str) -> Vec<String> {
    list(rows, name).iter().filter(|choice| choice.ticked == Some(true)).map(|choice| choice.name.clone()).collect()
}

/// The lines of the menu in the order they stand, each by what it is.
fn shape(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .map(|row| match row {
            Row::When(_) => "when".to_string(),
            Row::Rule => "rule".to_string(),
            Row::Choice(choice) => format!("row:{}", choice.name),
            Row::List { name, .. } => format!("list:{name}"),
        })
        .collect()
}

#[test]
fn the_menu_says_how_the_call_listens_then_how_it_reads_and_ends_with_what_acts_and_the_ways_to_the_system() {
    let rows = plan(&snapshot(Phase::Idle, Mode::PushToTalk), &gear());
    assert_eq!(
        shape(&rows),
        ["list:mode", "when", "list:language", "when", "list:voice", "list:speed", "rule", "row:hear", "row:sound", "row:access"],
        "how it listens, from which words each choice takes hold, how it reads, and then the three rows that act"
    );
}

#[test]
fn only_what_is_chosen_now_is_marked_in_each_list() {
    let rows = plan(&snapshot(Phase::Idle, Mode::PushToTalk), &gear());
    assert_eq!(marked(&rows, "mode"), ["mode-hold"]);
    assert_eq!(marked(&rows, "language"), ["language-ru-ru"]);
    assert_eq!(marked(&rows, "voice"), ["voice-samantha"]);
    assert_eq!(marked(&rows, "speed"), ["speed-fast"]);
    let rows = plan(&snapshot(Phase::Idle, Mode::HandsFree), &Gear { voice: String::new(), speed: SpeechRate::Slow, ..gear() });
    assert_eq!(marked(&rows, "mode"), ["mode-hands-free"]);
    assert_eq!(marked(&rows, "voice"), ["voice-system"], "the voice of the system is a choice like any other, and is the one that nothing is chosen for");
    assert_eq!(marked(&rows, "speed"), ["speed-slow"]);
}

#[test]
fn a_value_that_none_of_the_lists_knows_is_shown_as_it_is_written_and_marks_nothing() {
    let gear = Gear { language: "xx-YY".into(), ..gear() };
    let rows = plan(&snapshot(Phase::Idle, Mode::PushToTalk), &gear);
    assert!(marked(&rows, "language").is_empty(), "no row of the list is the one that the file names");
    let Some(Row::List { label, .. }) = rows.iter().find(|row| matches!(row, Row::List { name: "language", .. })) else { panic!("a list of languages") };
    assert!(label.contains("xx-YY"), "the line that opens the list still says what is chosen: {label}");
    assert_eq!(shown(&gear.languages, "de-DE", "?"), "German");
    assert_eq!(shown(&gear.languages, "xx-YY", "xx-YY"), "xx-YY");
}

#[test]
fn the_way_of_listening_is_changed_only_while_nothing_is_being_said_and_the_rest_at_any_time() {
    let busy = [
        Phase::Listening,
        Phase::Finalizing,
        Phase::Pending,
        Phase::Sending,
        Phase::Waiting,
        Phase::Speaking,
        Phase::Editing,
        Phase::Paused(Pause::Person),
        Phase::Paused(Pause::Uncertain),
    ];
    let idle = plan(&snapshot(Phase::Idle, Mode::PushToTalk), &gear());
    assert!(list(&idle, "mode").iter().all(|choice| choice.enabled && choice.note.is_none()), "the way of listening can be changed when nothing is going on, and nothing is said of it");
    for phase in busy {
        let rows = plan(&snapshot(phase, Mode::PushToTalk), &gear());
        assert!(
            list(&rows, "mode").iter().all(|choice| !choice.enabled && choice.note.is_some_and(|words| !words.is_empty())),
            "{phase:?}: the way of listening is not changed in the middle of a turn, and its rows say so"
        );
        for name in ["language", "voice", "speed"] {
            assert!(list(&rows, name).iter().all(|choice| choice.enabled && choice.note.is_none()), "{phase:?}: {name} is the next words' or the next reply's, and is chosen at any time");
        }
    }
}

#[test]
fn the_captions_say_where_a_choice_takes_hold_and_do_not_change_with_the_moment() {
    let captions = |phase| plan(&snapshot(phase, Mode::PushToTalk), &gear()).iter().filter_map(|row| if let Row::When(words) = row { Some(*words) } else { None }).collect::<Vec<_>>();
    let (idle, speaking) = (captions(Phase::Idle), captions(Phase::Speaking));
    assert_eq!(idle.len(), 2, "one for the next words and one for the next reply");
    assert_eq!(idle, speaking, "the next words' and the next reply's are as true in the middle of a reply as outside it");
    assert!(idle.iter().all(|words| !words.is_empty()));
}

#[test]
fn the_voice_is_heard_only_when_it_can_be_and_the_row_says_why_not() {
    let rows = plan(&snapshot(Phase::Idle, Mode::PushToTalk), &gear());
    let hear = action(&rows, "hear");
    assert!(hear.enabled && hear.note.is_none());
    assert_eq!(hear.event, CallPanelEvent::Choose(CallChoice::Hear));
    let rows = plan(&snapshot(Phase::Listening, Mode::HandsFree), &Gear { can_hear: false, ..gear() });
    let hear = action(&rows, "hear");
    assert!(!hear.enabled, "words in the making are not talked over");
    assert!(hear.note.is_some_and(|words| !words.is_empty()), "and the row says so");
    assert!(action(&rows, "sound").enabled && action(&rows, "access").enabled, "the ways to the system are open whatever is going on");
}

#[test]
fn the_pause_is_a_row_of_the_menu_where_the_call_can_be_paused_and_nowhere_else() {
    // The strip holds four pictures and none of them is the pause; the menu is where it is asked, and it asks the window as the strip's own press did.
    for (phase, mode, offered) in [
        (Phase::Speaking, Mode::PushToTalk, true),
        (Phase::Waiting, Mode::PushToTalk, true),
        (Phase::Pending, Mode::HandsFree, true),
        (Phase::Idle, Mode::HandsFree, true),
        (Phase::Idle, Mode::PushToTalk, false),
        (Phase::Listening, Mode::PushToTalk, false),
        (Phase::Editing, Mode::HandsFree, false),
        (Phase::Paused(Pause::Person), Mode::HandsFree, false),
        (Phase::Ended(End::Person), Mode::HandsFree, false),
    ] {
        let rows = plan(&snapshot(phase, mode), &gear());
        let pause = rows.iter().find_map(|row| match row {
            Row::Choice(choice) if choice.name == "pause" => Some(choice),
            _ => None,
        });
        assert_eq!(pause.is_some(), offered, "{phase:?} {mode:?}");
        if let Some(pause) = pause {
            assert_eq!((pause.event.clone(), pause.enabled, pause.ticked), (CallPanelEvent::Pause, true, None), "{phase:?} {mode:?}: a row that acts, with no mark");
        }
    }
}

#[test]
fn a_row_asks_the_window_for_what_it_says_and_for_nothing_else() {
    let rows = plan(&snapshot(Phase::Idle, Mode::PushToTalk), &gear());
    let asked = |name: &str, of: &str| list(&rows, of).iter().find(|choice| choice.name == name).unwrap_or_else(|| panic!("{name}")).event.clone();
    assert_eq!(asked("mode-hold", "mode"), CallPanelEvent::HandsFree(false));
    assert_eq!(asked("mode-hands-free", "mode"), CallPanelEvent::HandsFree(true));
    assert_eq!(asked("language-en-us", "language"), CallPanelEvent::Choose(CallChoice::Language("en-US".into())));
    assert_eq!(asked("voice-daniel", "voice"), CallPanelEvent::Choose(CallChoice::Voice("Daniel".into())));
    assert_eq!(asked("voice-system", "voice"), CallPanelEvent::Choose(CallChoice::Voice(String::new())), "the system's own voice is chosen by the value that says no voice");
    assert_eq!(asked("speed-slow", "speed"), CallPanelEvent::Choose(CallChoice::Speed(SpeechRate::Slow)));
    assert_eq!(asked("speed-normal", "speed"), CallPanelEvent::Choose(CallChoice::Speed(SpeechRate::Normal)));
    assert_eq!(asked("speed-fast", "speed"), CallPanelEvent::Choose(CallChoice::Speed(SpeechRate::Fast)));
    assert_eq!(action(&rows, "sound").event, CallPanelEvent::Choose(CallChoice::SoundSettings));
    assert_eq!(action(&rows, "access").event, CallPanelEvent::OpenAccess, "access to the microphone and the recognizer is the strip's own way, the one the notice about it uses");
}

#[test]
fn every_row_has_a_name_of_its_own_that_a_script_can_press_it_by() {
    let rows = plan(&snapshot(Phase::Idle, Mode::PushToTalk), &gear());
    let mut names: Vec<String> = Vec::new();
    for row in &rows {
        match row {
            Row::Choice(choice) => names.push(choice.name.clone()),
            Row::List { choices, .. } => names.extend(choices.iter().map(|choice| choice.name.clone())),
            _ => {}
        }
    }
    let mut once = names.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), names.len(), "no two rows are called the same: {names:?}");
    for known in ["mode-hold", "mode-hands-free", "language-ru-ru", "voice-samantha", "speed-fast", "hear", "sound", "access"] {
        assert!(names.iter().any(|name| name == known), "{known} keeps its name: {names:?}");
    }
}

#[test]
fn a_call_that_is_over_changes_no_way_of_listening() {
    // The strip offers no gear for such a call (`call_gear_way`, held by the window tests); the plan alone is still the same for any phase.
    let rows = plan(&snapshot(Phase::Ended(End::Person), Mode::PushToTalk), &gear());
    assert!(list(&rows, "mode").iter().all(|choice| !choice.enabled), "nothing about the way of listening is changed in a call that is over");
}

#[test]
fn a_voice_is_found_by_every_word_that_is_typed_in_any_case_and_nothing_typed_finds_them_all() {
    let voices = ["System", "Samantha (English (United States))", "Daniel (English (United Kingdom))", "Milena (Russian)"];
    let found = |query: &str| voices.iter().filter(|voice| voice_matches(voice, query)).copied().collect::<Vec<_>>();
    assert_eq!(found("").len(), voices.len(), "nothing typed finds every voice");
    assert_eq!(found("   ").len(), voices.len(), "and so do blanks");
    assert_eq!(found("SAM"), ["Samantha (English (United States))"], "the case is nobody's business");
    assert_eq!(found("english kingdom"), ["Daniel (English (United Kingdom))"], "every word has to be in the name, in whatever order");
    assert_eq!(found("russian"), ["Milena (Russian)"], "the language is in the name of a voice");
    assert!(found("zzz").is_empty(), "a word that is in no name finds none");
}

#[test]
fn the_voices_that_the_list_has_are_the_settings_own_and_a_pick_of_one_asks_for_it_by_its_id() {
    let rows = plan(&snapshot(Phase::Idle, Mode::PushToTalk), &gear());
    let voices = list(&rows, "voice");
    assert!(!voices.is_empty(), "the gear lists the voices that it is given");
    for choice in voices {
        assert!(matches!(&choice.event, CallPanelEvent::Choose(CallChoice::Voice(_))), "{choice:?}: a voice is asked for by its id and nothing else is asked");
    }
}

#[test]
fn a_missing_voice_can_be_replaced_and_an_engine_change_waits_for_idle() {
    let mut options = gear();
    options.voices.push(("Piper".into(), "\0".into()));
    options.voice = "removed".into();
    let idle = plan(&snapshot(Phase::Idle, Mode::PushToTalk), &options);
    assert!(marked(&idle, "voice").is_empty());
    assert!(list(&idle, "voice").iter().all(|row| row.enabled));
    for current in ["", "\0"] {
        options.voice = current.into();
        let busy = plan(&snapshot(Phase::Speaking, Mode::PushToTalk), &options);
        for row in list(&busy, "voice") {
            let CallPanelEvent::Choose(CallChoice::Voice(id)) = &row.event else { panic!() };
            assert_eq!(row.enabled, (id == "\0") == (current == "\0"));
        }
    }
}

#[test]
fn an_open_menu_cannot_preview_another_selection_or_switch_engines_mid_turn() {
    let mut state = snapshot(Phase::Idle, Mode::PushToTalk);
    let mut options = gear();
    options.voices.push(("Piper".into(), "\0".into()));
    let opened = Opened::new(&state, &options);
    let piper = CallPanelEvent::Choose(CallChoice::Voice("\0".into()));
    let hear = CallPanelEvent::Choose(CallChoice::Hear);
    assert!(accepts(&state, &options, &opened, &piper));
    state.phase = Phase::Listening;
    assert!(!accepts(&state, &options, &opened, &piper));
    state.phase = Phase::Idle;
    state.mode = Mode::HandsFree;
    assert!(!accepts(&state, &options, &opened, &hear));
    options.language = "de-DE".into();
    let fresh = Opened::new(&state, &options);
    assert!(accepts(&state, &options, &fresh, &hear));
    options.voices.retain(|(_, id)| id != &options.voice);
    assert!(!accepts(&state, &options, &fresh, &hear));
    let missing = Opened::new(&state, &options);
    assert!(!accepts(&state, &options, &missing, &hear));
    assert!(accepts(&state, &options, &missing, &CallPanelEvent::Choose(CallChoice::Voice(String::new()))));
    options.voices = gear().voices;
    let restored = Opened::new(&state, &options);
    let reselect = CallPanelEvent::Choose(CallChoice::Voice(options.voice.clone()));
    assert!(accepts(&state, &options, &restored, &reselect));
    state.binding.generation += 1;
    assert!(!accepts(&state, &options, &restored, &reselect));
}

#[test]
fn stop_targets_the_current_playback_and_preview_returns_afterwards() {
    let mut state = snapshot(Phase::Speaking, Mode::PushToTalk);
    state.saying = Some("sample".into());
    let options = Gear { can_hear: false, ..gear() };
    let opened = Opened::new(&state, &options);
    let stop = action(&plan(&state, &options), "stop").event.clone();
    assert_eq!(stop, CallPanelEvent::StopSpeaking);
    assert!(accepts(&state, &options, &opened, &stop));
    state.saying = Some("reply".into());
    assert!(!accepts(&state, &options, &opened, &stop));
    state.phase = Phase::Idle;
    state.saying = None;
    assert!(!accepts(&state, &options, &opened, &stop));
    assert!(action(&plan(&state, &gear()), "hear").enabled);
}

#[test]
fn native_tokens_never_alias_engine_shortcuts_or_each_other() {
    let mut options = gear();
    for token in ["system", "Piper", "A.B", "a-b", "\0"] {
        options.voices.push((token.into(), token.into()));
    }
    let rows = plan(&snapshot(Phase::Idle, Mode::PushToTalk), &options);
    let choices = list(&rows, "voice");
    let mut probes = std::collections::HashSet::new();
    for (choice, (_, token)) in choices.iter().zip(&options.voices) {
        assert!(probes.insert(&choice.name));
        assert_eq!(choice.event, CallPanelEvent::Choose(CallChoice::Voice(token.clone())));
    }
}

#[test]
fn service_recovery_never_previews_or_cuts_a_turn_and_rechecks_the_open_menu() {
    let mut options = gear();
    options.voice = crate::call_panel::SERVICE_VOICE.into();
    options.voices.insert(0, (String::new(), options.voice.clone()));
    options.voices.push((String::new(), "\0".into()));
    options.can_hear = false;
    let mut state = snapshot(Phase::Idle, Mode::PushToTalk);
    let opened = Opened::new(&state, &options);
    let rows = plan(&state, &options);
    assert!(!action(&rows, "hear").enabled);
    assert!(accepts(&state, &options, &opened, &CallPanelEvent::OpenOwnSettings));
    for (_, id) in &options.voices {
        let pick = CallPanelEvent::Choose(CallChoice::Voice(id.clone()));
        assert_eq!(accepts(&state, &options, &opened, &pick), id != &options.voice);
        state.phase = Phase::Speaking;
        assert!(!accepts(&state, &options, &opened, &pick));
        state.phase = Phase::Idle;
    }
    state.binding.generation += 1;
    assert!(!accepts(&state, &options, &opened, &CallPanelEvent::OpenOwnSettings));
    let retry = Opened::new(&state, &options);
    assert!(accepts(&state, &options, &retry, &CallPanelEvent::Choose(CallChoice::Voice(String::new()))));
}

#[test]
fn service_opt_in_for_the_next_call_cannot_send_a_sample_or_become_a_device_id() {
    let mut state = snapshot(Phase::Listening, Mode::HandsFree);
    let pending = crate::call_panel::NEXT_CALL_VOICE;
    let options = Gear {
        voice: pending.into(),
        voices: vec![(String::new(), pending.into())],
        can_hear: false,
        ..gear()
    };
    let opened = Opened::new(&state, &options);
    assert!(accepts(&state, &options, &opened, &CallPanelEvent::OpenOwnSettings));
    for id in [pending, crate::call_panel::SERVICE_VOICE, ""] {
        assert!(!accepts(&state, &options, &opened, &CallPanelEvent::Choose(CallChoice::Voice(id.into()))));
    }
    assert!(!accepts(&state, &options, &opened, &CallPanelEvent::Choose(CallChoice::Hear)));
    let refresh = CallPanelEvent::Choose(CallChoice::RefreshVoices);
    assert!(accepts(&state, &options, &opened, &refresh));
    state.binding.thread += 1;
    assert!(!accepts(&state, &options, &opened, &refresh));
}
