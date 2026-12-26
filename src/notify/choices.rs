#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Approval,
    Completed,
    Failed,
}

/// None is the master mute switch. A missing file inherits the original delivery policy.
pub(crate) fn value(kind: Option<Kind>, bytes: Result<&[u8], std::io::ErrorKind>) -> bool {
    match bytes {
        Ok(b"1") => true,
        Ok(b"0") => false,
        Err(std::io::ErrorKind::NotFound) => kind.is_some(),
        _ => kind.is_none(),
    }
}

pub(crate) fn permits(kind: Option<Kind>, read: impl Fn(Option<Kind>) -> bool) -> bool {
    !read(None) && kind.is_none_or(|k| read(Some(k)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::ErrorKind;

    #[test]
    fn filter_and_recovery() {
        for selected in [Kind::Approval, Kind::Completed, Kind::Failed] {
            for event in [None, Some(Kind::Approval), Some(Kind::Completed), Some(Kind::Failed)] {
                assert!(permits(event, |key| value(key, Err(ErrorKind::NotFound))));
                let deliver = |mute| permits(event, |key| match key {
                    None => mute,
                    Some(k) => k != selected,
                });
                assert!(!deliver(true));
                assert_eq!(deliver(false), event != Some(selected));
                assert!(!permits(event, |key| value(key, Ok(b"?"))));
                assert!(!permits(event, |key| value(key, Err(ErrorKind::PermissionDenied))));
                assert!(permits(event, |key| value(key, Ok(if key.is_some() { b"1" } else { b"0" }))));
            }
        }
    }
}
