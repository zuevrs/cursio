//! Droid's two rows in the list of agents (`vendors/droid.rs`): its own screen and a Thread. Both are read from the card now (`Row::Card`, `Row::CardChat`), and say what the two lines that stood in their
//! place said, so a person who has the program finds it in the palette in either form and a Thread of it starts the program that the registry of ACP names, with the variables that keep it from
//! updating itself while it runs (`acp::cli::agent_env`).

use super::*;

fn droid() -> &'static crate::vendors::VendorSpec {
    crate::vendors::by_key("droid").expect("Droid has a card").spec()
}

#[test]
fn droid_is_a_row_for_its_screen_and_a_row_for_a_thread_and_both_say_what_its_card_says() {
    let spec = droid();
    let chat = format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {}", spec.display_name, spec.default_acp_command.expect("a line for a Thread"));
    let rows: Vec<&(&str, &str)> = known().iter().filter(|(name, _)| name.starts_with("Droid")).collect();
    assert_eq!(rows, vec![&("Droid", "droid"), &("Droid (ACP)", chat.as_str())]);
    assert_eq!((spec.display_name, spec.tui_binary), ("Droid", "droid"));
    assert_eq!(chat, acp!("Droid", "droid exec --output-format acp-daemon"));
}

#[test]
fn a_person_who_has_droid_is_offered_one_entry_with_the_thread_as_the_other_form_of_it() {
    let found: HashSet<String> = ["droid".to_string()].into_iter().collect();
    let list = available(&candidates(&Config::default()), &found, true);
    let ours: Vec<&Agent> = list.iter().filter(|agent| agent.name == "Droid").collect();
    assert_eq!(ours.len(), 1, "{list:?}");
    let forms: Vec<&str> = [Some(&ours[0].command), ours[0].twin.as_ref()].into_iter().flatten().map(String::as_str).collect();
    assert!(forms.contains(&"droid"), "{forms:?}");
    let thread = forms.iter().find(|command| form_of(command) == Form::Chat).expect("a Thread is the other form");
    assert_eq!(acp_command_of(thread), Some("droid exec --output-format acp-daemon"));
    assert_eq!(ours[0].programs(), vec!["droid", "droid"], "both forms need the one program");
    assert!(list.iter().all(|agent| agent.name != "Droid (ACP)"), "the Thread is the twin and not a row of its own: {list:?}");
}
