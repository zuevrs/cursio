//! The streams of events that the door keeps open (`stream_notices`): how many, and what becomes of the place of one whose client hangs up. What a stream says, and to whom, is in `lent` (the window that
//! was lent to the Thread); how a client asks for one is in `real_client`.

use serde_json::json;

use super::kit::{door, open_stream, post, wait_for};
use crate::mcp_http::Wish;
use crate::mcp_http::door::MOST_STREAMS;

fn wish() -> Wish {
    Wish { args: vec!["--panes".to_string()], pane: None, asker: None }
}

#[test]
fn the_door_keeps_no_more_streams_than_it_has_places_for_and_a_client_that_hangs_up_gives_its_place_back() {
    let Some((door, _)) = door(wish()) else { return };
    let mut open: Vec<_> = (0..MOST_STREAMS).map(|_| open_stream(&door)).collect();
    let statuses: Vec<u16> = open.iter().map(|stream| stream.status).collect();
    assert!(statuses.iter().all(|&status| status == 200), "{statuses:?}");
    // One more is turned away, and the calls that the door serves go on.
    let turned_away = open_stream(&door);
    assert_eq!((turned_away.status, turned_away.header("retry-after")), (503, Some("5")), "{:?}", turned_away.headers);
    drop(turned_away);
    let said = post(&door, &json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}));
    assert_eq!(said.status, 200, "{said:?}");
    // A client hangs up: its place is given back, and a stream that is asked for next has it.
    drop(open.pop());
    wait_for("the place of the stream that hung up to be given back", || door.serving().0 == MOST_STREAMS - 1);
    let again = open_stream(&door);
    assert_eq!(again.status, 200, "{:?}", again.headers);
}
