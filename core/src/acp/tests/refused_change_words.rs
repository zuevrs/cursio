//! A change that the agent refuses is said to the person in the names that the menu shows. The engine writes the red note by the agent's own ids (`model did not change to m2: why`: the card of the
//! effort and `ChatLog::take_back_refused` read it so, and other tests hold those words), and `setting_notes::refusal_drawn` is what the window draws of it: for Cursor Agent the id of a model is the model
//! with its settings in brackets, which no menu ever showed.

use super::*;

/// The red notes that `told` holds.
fn refusals(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad: true } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_refused_model_is_drawn_by_the_name_that_the_menu_gives_it_and_the_note_that_the_engine_wrote_is_as_it_was() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(omps_options());
    talk.heard();
    talk.says(chat::Input::Set { id: "model".into(), value: "m2".into() });
    let call = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32602, "message": "Invalid params"}}));
    let told = talk.heard();
    let said = refusals(&told);
    assert_eq!(said, ["model did not change to m2: Invalid params"], "the engine's note is by the agent's ids: {told:?}");
    let settings = settings_told(&told);
    assert_eq!(settings.iter().find(|setting| setting.id == "model").map(|setting| setting.current.as_str()), Some("m1"), "the chip goes back");
    assert_eq!(
        chat::setting_notes::refusal_drawn(&said[0], &settings).as_deref(),
        Some("Model did not change to Model Two: Invalid params"),
        "the window says the setting and the value as the menu does"
    );
}

#[test]
fn a_change_that_nobody_answered_is_drawn_by_the_names_too() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(omps_options());
    talk.heard();
    talk.says(chat::Input::Set { id: "mode".into(), value: "plan".into() });
    talk.later(Duration::from_secs(3600));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    let said = refusals(&told);
    assert_eq!(said, ["mode did not change to plan: no answer"], "{told:?}");
    assert_eq!(chat::setting_notes::refusal_drawn(&said[0], &settings_told(&told)).as_deref(), Some("Mode did not change to Plan: no answer"));
}
