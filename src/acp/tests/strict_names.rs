//! The names that the protocol owns (`PROTOCOL_NAMES` in `strict/table.rs`): a method that is in no copy of the schema and stands in one of them is a
//! slip, not an agent's own extension. The unstable copy of SDK 2.6.0 has two families that the table did not list, `auth/` (`auth/status`,
//! `auth/status_update`) and `proxy/` (`proxy/initialize`, `proxy/successor`), so a misspelling of one of them passed as an extension.

use super::*;
use crate::acp::strict::table::{self, Kind, Verdict};

#[test]
fn a_slip_in_an_auth_or_proxy_name_is_refused_and_the_names_as_the_schema_spells_them_are_not() {
    // One letter wrong in a method of each family, as a request and as a notice.
    for (kind, slip) in [
        (Kind::Request, "auth/stauts"),
        (Kind::Notification, "auth/status_updte"),
        (Kind::Request, "proxy/initalize"),
        (Kind::Request, "proxy/succesor"),
    ] {
        assert_eq!(
            table::check(kind, slip, &json!({})),
            Verdict::Invalid("no schema has this method, and it is not one of the known extensions".to_string()),
            "{slip} is a slip of a name the protocol owns"
        );
    }
    // The names as the unstable copy spells them are still taken, each as the kind of message that it is.
    let right = [
        (Kind::Request, "auth/status", json!({})),
        (Kind::Response, "auth/status", json!({"state": "authenticated", "accounts": [{"label": "An account", "active": true}]})),
        (Kind::Notification, "auth/status_update", json!({"state": "unauthenticated"})),
        // `proxy/initialize` takes the parameters of `initialize`, which name the protocol's version.
        (Kind::Request, "proxy/initialize", json!({"protocolVersion": 1})),
        (Kind::Request, "proxy/successor", json!({"method": "session/prompt"})),
    ];
    for (kind, method, payload) in right {
        assert_eq!(table::check(kind, method, &payload), Verdict::Unstable, "{method} as the schema spells it");
    }
    // An adapter's own name that begins with an underscore is not the protocol's, and stays the adapter's extension.
    let own = json!({"authStatus": {"kind": "none", "label": "Not logged in"}});
    assert_eq!(table::check(Kind::Notification, "_auth/status_update", &own), Verdict::Extension);
}
