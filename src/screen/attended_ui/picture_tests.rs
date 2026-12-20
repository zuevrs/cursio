//! A whole screen is shown to the person before it is lent: the first press of Start showing on the card that warns them asks for a picture of the screen, the card shows it, and the press that
//! follows is the yes, which names that picture. Plain data: no window, no screen and no picture of anyone's screen.

use super::*;

fn agent() -> Recipient {
    Recipient { agent: "Codex".to_string(), computer: None }
}

fn window() -> Scope {
    Scope::Window { id: 102, app: "Notes".to_string(), title: "Shopping list".to_string() }
}

fn display() -> Scope {
    Scope::Display { id: 1, name: "Main display".to_string() }
}

/// A made-up picture: the signature of a PNG and nothing else.
fn picture(id: &str) -> Picture {
    Picture { id: id.to_string(), width: 2, height: 1, png: Arc::new(vec![0x89, b'P', b'N', b'G']) }
}

/// A card of a whole screen, after the first press: the controller has been asked for the picture and has not answered.
fn asked_for_the_picture() -> Ui {
    let mut ui = Ui::new();
    ui.choose("pane-1", agent(), display(), Asked::Person).expect("the card comes");
    ui.intend(Intent::Share).expect("the first press asks");
    ui
}

/// The same, once the picture is on the card.
fn shown_the_picture() -> Ui {
    let mut ui = asked_for_the_picture();
    ui.apply(Event::Pictured(picture("p1.a")));
    ui
}

fn shown_id(ui: &Ui) -> Option<String> {
    match ui.step() {
        Step::Preview(card) => card.picture.as_ref().map(|shown| shown.id.clone()),
        _ => None,
    }
}

#[test]
fn the_first_press_on_a_whole_screen_asks_for_a_picture_and_the_press_after_it_is_the_yes_that_names_it() {
    let mut ui = Ui::new();
    ui.choose("pane-1", agent(), display(), Asked::Person).expect("the card comes");
    let Step::Preview(card) = ui.step() else { panic!("{:?}", ui.step()) };
    assert!(card.notes.contains(&Note::WholeDisplay), "the card warns that everything on the screen is shown, before any press");
    assert_eq!(card.picture, None, "and has no picture yet");

    let first = ui.intend(Intent::Share).expect("the first press asks");
    assert_eq!(first, Request::Grant { owner: "pane-1".to_string(), recipient: agent(), scope: display(), picture: None }, "it asks for the picture and names none");
    assert!(matches!(ui.step(), Step::Starting(_)), "and waits for it");

    ui.apply(Event::Pictured(picture("p1.a")));
    assert_eq!(shown_id(&ui).as_deref(), Some("p1.a"), "the card is back, with the picture on it");
    assert_eq!(ui.live(), None, "nothing goes on with a picture that was only shown");

    let second = ui.intend(Intent::Share).expect("the yes");
    assert_eq!(second, Request::Grant { owner: "pane-1".to_string(), recipient: agent(), scope: display(), picture: Some("p1.a".to_string()) }, "it names the picture that was shown");
    assert!(matches!(ui.step(), Step::Starting(_)));
    ui.apply(Event::Granted { frame: None });
    assert!(ui.live().is_some_and(|live| live.scope.is_display()), "and only then does the share go on");
}

#[test]
fn a_window_is_shown_no_picture_and_its_yes_names_none() {
    let mut ui = Ui::new();
    ui.choose("pane-1", agent(), window(), Asked::Person).expect("the card comes");
    let request = ui.intend(Intent::Share).expect("the yes");
    assert!(matches!(request, Request::Grant { picture: None, .. }), "{request:?}");
    ui.apply(Event::Pictured(picture("p1.a")));
    assert!(matches!(ui.step(), Step::Starting(_)), "a picture of a screen is nothing to the card of a window: {:?}", ui.step());
}

#[test]
fn a_picture_that_the_card_did_not_ask_for_is_not_shown() {
    // Before the press.
    let mut ui = Ui::new();
    ui.choose("pane-1", agent(), display(), Asked::Person).expect("the card comes");
    ui.apply(Event::Pictured(picture("p1.a")));
    assert_eq!(shown_id(&ui), None, "a card that was not pressed has none");

    // After the yes: the picture that was shown is the one that the yes named, and no other takes its place.
    let mut ui = shown_the_picture();
    ui.intend(Intent::Share).expect("the yes");
    ui.apply(Event::Pictured(picture("p1.b")));
    assert!(matches!(ui.step(), Step::Starting(Preview { picture: Some(held), .. }) if held.id == "p1.a"), "{:?}", ui.step());

    // While nothing is asked, going or over.
    let mut idle = Ui::new();
    idle.apply(Event::Pictured(picture("p1.a")));
    assert_eq!(idle.step(), &Step::Idle);
    let mut going = shown_the_picture();
    going.intend(Intent::Share).expect("the yes");
    going.apply(Event::Granted { frame: None });
    going.apply(Event::Pictured(picture("p1.c")));
    assert!(going.live().is_some(), "a share that goes on takes no picture: {:?}", going.step());
}

#[test]
fn a_stop_while_the_picture_is_being_made_ends_the_card_and_the_late_picture_is_nothing() {
    let mut ui = asked_for_the_picture();
    assert_eq!(ui.intend(Intent::Stop), Some(Request::Stop(EndWhy::Person)));
    assert!(matches!(ui.step(), Step::Ended(_)));
    ui.apply(Event::Pictured(picture("p1.a")));
    assert!(matches!(ui.step(), Step::Ended(_)), "what the controller says late, of a card that was stopped, changes nothing: {:?}", ui.step());
}

#[test]
fn cancelling_a_card_that_shows_a_picture_asks_the_controller_to_take_the_picture_back_and_one_that_shows_none_asks_nothing() {
    let mut ui = shown_the_picture();
    assert_eq!(ui.intend(Intent::Cancel), Some(Request::Stop(EndWhy::Person)), "the picture that was shown goes with the card");
    assert_eq!((ui.step(), ui.owner()), (&Step::Idle, None), "and the card is gone, with nothing to dismiss");

    let mut bare = Ui::new();
    bare.choose("pane-1", agent(), display(), Asked::Person).expect("the card comes");
    assert_eq!(bare.intend(Intent::Cancel), None, "a card with no picture has nothing to take back");
}

#[test]
fn choosing_again_clears_the_picture_so_that_the_yes_cannot_name_one_of_another_choice() {
    let mut ui = shown_the_picture();
    ui.choose("pane-1", agent(), Scope::Display { id: 2, name: "Screen 2".to_string() }, Asked::Person).expect("the same Thread may choose again");
    assert_eq!(shown_id(&ui), None);
    let request = ui.intend(Intent::Share).expect("the first press asks again");
    assert!(matches!(request, Request::Grant { picture: None, scope: Scope::Display { id: 2, .. }, .. }), "{request:?}");
}

#[test]
fn a_thread_that_closes_while_its_card_shows_a_picture_leaves_no_card() {
    let mut ui = shown_the_picture();
    assert_eq!(ui.intend(Intent::Close), None);
    assert_eq!((ui.step(), ui.owner()), (&Step::Idle, None));
}
