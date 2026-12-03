//! What a window says of the ground it is drawn on and what it makes of the ground that its server tells (`Session::set_palette`, `Request::Palette::dark`, `Reply::ProgramsFor`, `News::ProgramsFor`; b4939): the
//! palette goes with the ground, the ground that the programs chose for comes back as news that says whether it is the other one, and the first key that is typed after that gives the palette again, which takes the
//! ground over. The server is the fake of `session.rs`'s tests, which hears what it is sent and can write what it likes to a window.

use super::*;

/// The `Palette` requests that the fake heard, with the number of the connection that said each and the ground that each said.
fn palettes_heard(heard: &[Heard]) -> Vec<(usize, Option<bool>)> {
    heard
        .iter()
        .filter_map(|item| match item {
            Heard::Request(number, Request::Palette { dark, .. }) => Some((*number, *dark)),
            _ => None,
        })
        .collect()
}

/// The server tells the window which ground its programs chose for.
fn programs_chose(server: &Fake, dark: bool) {
    let mut end = lock(&server.ends)[0].try_clone().expect("the server's end of the connection");
    end.write_all(&wire::control(&Reply::ProgramsFor { dark })).expect("the ground is sent");
}

#[test]
fn a_palette_is_sent_with_the_ground_that_the_window_is_drawn_on_and_again_to_a_server_that_a_mended_link_brings() {
    let server = fake(5);
    let session = server.session(Duration::from_millis(300));
    server.heard_within(Duration::from_millis(100));
    session.set_palette(&Theme::new(Appearance::Dark).term);
    session.set_palette(&Theme::new(Appearance::Light).term);
    assert_eq!(palettes_heard(&server.heard_within(Duration::from_millis(300))), vec![(0, Some(true)), (0, Some(false))]);
    server.hang_up();
    assert_eq!(palettes_heard(&server.heard_within(Duration::from_secs(2))), vec![(1, Some(false))], "the ground that stands is said to the new server with the palette");
}

#[test]
fn the_ground_that_the_programs_chose_for_is_news_that_says_whether_it_is_the_other_one() {
    let server = fake(5);
    let session = server.session(Duration::from_millis(300));
    let mut news = session.news();
    session.set_palette(&Theme::new(Appearance::Light).term);
    server.heard_within(Duration::from_millis(100));
    programs_chose(&server, true);
    programs_chose(&server, false);
    assert_eq!(
        news_within(&mut news, 2),
        vec![News::ProgramsFor { dark: true, other_ground: true }, News::ProgramsFor { dark: false, other_ground: false }],
        "a light window is told that programs chose for the dark, and then that they chose for its own ground"
    );
}

#[test]
fn the_first_key_typed_where_the_programs_chose_for_the_other_ground_gives_the_palette_again_and_the_next_does_not() {
    let server = fake(5);
    let session = server.session(Duration::from_millis(300));
    let mut news = session.news();
    session.set_palette(&Theme::new(Appearance::Light).term);
    server.heard_within(Duration::from_millis(100));

    session.input(3, b"a");
    let heard = server.heard_within(Duration::from_millis(300));
    assert!(palettes_heard(&heard).is_empty(), "while the programs chose for this window's own ground a key takes nothing over");

    programs_chose(&server, true);
    assert_eq!(news_within(&mut news, 1), vec![News::ProgramsFor { dark: true, other_ground: true }]);
    session.input(3, b"b");
    let heard = server.heard_within(Duration::from_millis(300));
    assert_eq!(palettes_heard(&heard), vec![(0, Some(false))], "the key that is typed here gives the palette of this window, with its ground: {heard:?}");
    assert!(heard.contains(&Heard::Input(0, 3, b"b".to_vec())), "and the key arrives all the same");

    session.input(3, b"c");
    assert!(palettes_heard(&server.heard_within(Duration::from_millis(300))).is_empty(), "the ground is taken over once, not on every key");
}
