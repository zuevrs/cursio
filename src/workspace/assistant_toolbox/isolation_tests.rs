use super::access;
use crate::assistants::id::AssistantId;

#[test]
fn permissions_follow_only_the_owner_and_stale_resets_fail() {
    let owner = AssistantId::fresh(|_| false).unwrap();
    let copy = AssistantId::fresh(|_| false).unwrap();
    let id = owner.as_str();
    let before = access::blocked(id).unwrap();
    let keys = ["/review", "/explain", "docs · search", access::NO_LAUNCH_TOOLS];
    for key in keys {
        let saved = access::blocked(id).unwrap();
        access::apply(id, &saved, Some(key), || true).unwrap();
        assert!(!access::permits(id, key));
        assert!(access::permits(copy.as_str(), key));
    }
    assert!(access::apply(id, &before, None, || true).is_err());
    let saved = access::blocked(id).unwrap();
    assert!(access::apply(id, &saved, None, || false).is_err());
    assert_eq!(access::blocked(id).unwrap(), saved);
    assert!(!access::permits(id, "mcp__docs_search"));
    assert!(access::permits(id, "/other"));
    access::apply(id, &saved, None, || true).unwrap();
    for key in keys {
        assert!(access::permits(id, key));
    }
}
