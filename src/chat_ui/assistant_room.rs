#![cfg(feature = "gui")]

use crate::assistant_rooms::delivery::RoomCoordinator;
use crate::assistants::id::AssistantId;
use crate::theme::Theme;
use gpui_kit::Hsla;

pub struct MemberBadge {
    pub id: AssistantId,
    pub speaking: bool,
    pub foreground: Hsla,
}

pub struct RoomViewModel {
    pub members: Vec<MemberBadge>,
    pub can_stop_all: bool,
}

impl RoomViewModel {
    pub fn from_room(room: &RoomCoordinator, theme: &Theme) -> Self {
        let active = room.active().map(|lease| &lease.speaker);
        let members = room.room().members.iter().map(|id| {
            let speaking = active == Some(id);
            MemberBadge {
                id: id.clone(),
                speaking,
                foreground: if speaking { theme.accent } else { theme.text_dim },
            }
        }).collect();
        Self { members, can_stop_all: active.is_some() || room.pending() != 0 }
    }
}
