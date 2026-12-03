//! What a window says of the ground it is drawn on and what the server tells of the ground that its programs chose their colours for (`Request::Palette::dark`, `Reply::ProgramsFor`; b4939): read back as they were
//! said, put on the wire as no more than they are, and read by a server of the build before, which has no word for them: it ignores the key and a window of the build before never sends it.

use super::*;

/// A palette of 269 colours with this background (index 257), the rest a middle grey.
fn with_ground(ground: [u8; 3]) -> Vec<[u8; 3]> {
    let mut colors = vec![[128, 128, 128]; 269];
    colors[257] = ground;
    colors
}

fn read_request(bytes: &[u8]) -> Request {
    let Incoming::Request(read) = read_raw(&mut &bytes[..]).unwrap().into_incoming().unwrap() else { panic!("not a request") };
    read
}

#[test]
fn the_ground_of_a_palette_is_dark_where_its_background_is_and_none_where_it_has_none() {
    assert_eq!(ground_is_dark(&with_ground([13, 14, 18])), Some(true));
    assert_eq!(ground_is_dark(&with_ground([250, 250, 250])), Some(false));
    assert_eq!(ground_is_dark(&with_ground([0, 0, 0])), Some(true));
    assert_eq!(ground_is_dark(&with_ground([255, 255, 255])), Some(false));
    assert_eq!(ground_is_dark(&[[0, 0, 0]; 100]), None, "a palette that stops short of the background says nothing of its ground");
    assert_eq!(ground_is_dark(&[]), None);
}

#[test]
fn a_palette_is_read_back_as_it_was_said_with_its_ground_or_with_none() {
    for dark in [Some(true), Some(false), None] {
        let request = Request::Palette { colors: with_ground([1, 2, 3]), dark };
        assert_eq!(read_request(&control(&request)), request);
    }
    for dark in [true, false] {
        let reply = Reply::ProgramsFor { dark };
        let bytes = control(&reply);
        let Outgoing::Reply(read) = read_raw(&mut &bytes[..]).unwrap().into_outgoing().unwrap() else { panic!("not a reply") };
        assert_eq!(read, reply);
    }
}

#[test]
fn a_palette_that_says_no_ground_is_written_as_it_always_was_and_one_that_does_is_read_by_a_server_of_the_build_before() {
    let none = serde_json::to_string(&Request::Palette { colors: vec![[1, 2, 3]], dark: None }).unwrap();
    assert_eq!(none, r#"{"Palette":{"colors":[[1,2,3]]}}"#, "no key is written for a ground that is not said");
    let said = serde_json::to_string(&Request::Palette { colors: vec![[1, 2, 3]], dark: Some(true) }).unwrap();
    assert_eq!(said, r#"{"Palette":{"colors":[[1,2,3]],"dark":true}}"#);

    // What the build before has of it: the colours and no ground. A key that it does not know is ignored, so its conversation with the window goes on.
    #[derive(serde::Deserialize, Debug, PartialEq)]
    enum Before {
        Palette { colors: Vec<[u8; 3]> },
    }
    assert_eq!(serde_json::from_str::<Before>(&said).unwrap(), Before::Palette { colors: vec![[1, 2, 3]] });
    // And a window of the build before sends none, which a server of this build reads as no ground.
    assert_eq!(serde_json::from_str::<Request>(&none).unwrap(), Request::Palette { colors: vec![[1, 2, 3]], dark: None });
}
