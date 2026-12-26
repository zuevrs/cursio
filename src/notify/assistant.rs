//! Filter only system delivery. A pane's attention mark and the permission queue have their own lifetime.
use crate::assistant_notifications::{self, Kind};
use crate::notify;

pub(crate) fn allowed(id: &str, event: notify::Kind) -> bool {
    let kind = match event {
        notify::Kind::Waiting => Some(Kind::Approval),
        notify::Kind::Finished => Some(Kind::Completed),
        notify::Kind::Failed => Some(Kind::Failed),
        notify::Kind::Bell | notify::Kind::Message | notify::Kind::Reset | notify::Kind::Told | notify::Kind::Working => None,
    };
    assistant_notifications::allows(id, kind)
}
