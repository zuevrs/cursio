//! A Thread of Droid that goes to the agent's own screen and comes back (`droid --resume ID` there, `session/load` here) is given the same tools each time it is begun: Droid's card says that it takes a
//! program (`ToolsDoor::Stdio`), so `session/new` and `session/load` both carry the one entry of Cursio's, to the byte. What the screen has in between is the agent's own list and no tool server of
//! the Thread's, since Droid has no flag for a server of one run: the window tells the person so when the Thread goes (`workspace::switch_tools`). Nothing runs: the requests are read, so no real
//! agent is started.

use super::tools_door::{dsh, servers_of};
use super::*;

#[test]
fn the_tools_of_a_droid_thread_that_comes_back_to_its_session_are_the_ones_it_began_with() {
    let droid = |resume: Option<&str>| Options { name: Some("droid".into()), resume: resume.map(str::to_string), ..dsh() };
    let mut began = Talk::new(droid(None));
    up_with(&mut began, json!({"loadSession": true}));
    let mut back = Talk::new(droid(Some("sess-9")));
    up_with(&mut back, json!({"loadSession": true}));
    assert_eq!(began.sent_methods(), ["initialize", "session/new"]);
    assert_eq!(back.sent_methods(), ["initialize", "session/load"]);
    let (first, again) = (servers_of(&began), servers_of(&back));
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!(first, again, "the same tools after the round trip");
    assert_eq!(first[0].to_string(), cursio_server(&["mcp"]).to_json().to_string(), "the program of Cursio's, to the byte, as every card that takes one is given it");
}
