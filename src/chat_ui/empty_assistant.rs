/// An empty assistant conversation has one way back, even when the row
/// above the field gives way to a menu or the pane gets too short.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Placement {
    Thread,
    ByField,
    AtTop,
}

pub(crate) fn placement(empty_assistant: bool, row_available: bool) -> Placement {
    match (empty_assistant, row_available) {
        (false, _) => Placement::Thread,
        (true, true) => Placement::ByField,
        (true, false) => Placement::AtTop,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn losing_room_keeps_the_return_path_and_restores_it_when_the_overlay_closes() {
        let path = [true, false, true].map(|available| placement(true, available));
        assert_eq!(path, [Placement::ByField, Placement::AtTop, Placement::ByField]);
    }

    #[test]
    fn ordinary_threads_and_history_do_not_move_their_header() {
        for available in [true, false] {
            assert_eq!(placement(false, available), Placement::Thread);
        }
    }
}
