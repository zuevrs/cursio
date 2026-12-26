use super::{fixtures, footer};
use serde_json::json;

#[test]
fn switching_custom_slots_keeps_the_selected_value_through_grouping_and_compaction() {
    let keys = ["opus", "sonnet", "haiku"];
    let options: Vec<_> = keys.iter().map(|key| json!({
        "value": key, "name": format!("glm-5.3-flash ({key})")
    })).collect();
    let mut chips = std::collections::HashSet::new();
    for key in keys {
        let payload = json!({
            "sessionId": "catalog",
            "configOptions": [{
                "id": "model", "category": "model", "name": "Model", "type": "select",
                "currentValue": key, "options": options
            }]
        });
        let model = footer("Claude", &fixtures::learned(&payload)).model.unwrap();
        let active: Vec<_> = model.rows.iter().filter(|row| row.current).collect();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].value, key);
        assert_eq!(model.name_in_use(), active[0].title);
        assert_eq!(model.chip, model.name_in_use());
        assert!(chips.insert(model.chip));
    }
}
