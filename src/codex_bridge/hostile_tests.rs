//! What the Codex server said to the upgrade of the control socket, when it did not take it: the first line of its answer, in the error that a
//! person reads, cut where a whole cluster ends and never inside one.

use super::ws::Decoder;
use crate::testkit::hostile;

#[test]
fn the_status_line_of_a_server_that_refused_the_upgrade_is_cut_where_a_whole_cluster_ends() {
    hostile::each_cluster_at_the_cut(120, " and the rest of the line", |what, line, kept| {
        let refused = Decoder::default().push(format!("{line}\r\n\r\n").as_bytes());
        assert_eq!(
            refused,
            Err(format!("the control socket did not take the upgrade to WebSocket: {kept}")),
            "{what}"
        );
    });
}
