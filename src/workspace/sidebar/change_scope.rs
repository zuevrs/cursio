//! Branch status is shared by all panes in a checkout. Even a restored
//! helper with no task binding can see it. Keep its source with the count.
use crate::facts::{CHANGES, Row};

pub(in crate::workspace) fn git_status(mut rows: Vec<Row>) -> Vec<Row> {
    for row in &mut rows {
        if row.label == CHANGES {
            row.value = format!("{} · {}", tr!("Git working tree"), row.value);
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts::{Branch, Facts, card_with};

    #[test]
    fn only_the_repository_count_is_scoped_each_time_the_card_opens() {
        let mut found = Facts::default();
        for dirty in [0, 7, 0, 11] {
            found.branch = Some(Branch { name: "topic".into(), dirty, ..Branch::default() });
            let before = card_with(&found, 0, &[]);
            let after = git_status(card_with(&found, 0, &[]));
            assert_eq!(before.len(), after.len());
            for (original, scoped) in before.iter().zip(&after) {
                if original.label == CHANGES {
                    assert_ne!(original.value, scoped.value);
                    assert!(scoped.value.contains(&original.value));
                } else {
                    assert_eq!(original, scoped);
                }
            }
            assert_eq!(after.iter().any(|row| row.label == CHANGES), dirty != 0);
        }
    }
}
