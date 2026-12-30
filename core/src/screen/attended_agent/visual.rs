//! Separate proposal schema. No lease, control flags, approval or desktop coordinates come from the agent.
use crate::screen::attended_visual::plan::{SurfaceAnchor, SurfaceError, VisualAction, valid_hash};
use crate::screen::attended_visual::review::VisualReview;
use serde::Deserialize;
use serde_json::{Value, json};

pub struct Proposal {
    frame_sha256: String,
    action: VisualAction,
}

impl Proposal {
    pub fn prepare(self, anchor: SurfaceAnchor, summary: &str) -> Result<VisualReview, SurfaceError> {
        if self.frame_sha256 != anchor.frame_sha256 { return Err(SurfaceError::FrameStale); }
        VisualReview::prepare(anchor, self.action, summary)
    }
}

pub fn parse(input: &str) -> Result<Proposal, &'static str> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Request {
        frame_sha256: String,
        action: VisualAction,
    }
    let request: Request = serde_json::from_str(input).map_err(|_| "invalid_visual_request")?;
    if !valid_hash(&request.frame_sha256) { return Err("invalid_frame"); }
    let action = request.action.checked().map_err(|_| "invalid_visual_action")?;
    Ok(Proposal { frame_sha256: request.frame_sha256, action })
}

pub fn guidance() -> Value {
    json!({
        "mode": "non_ax",
        "requires": ["visual_opt_in", "frame_sha256", "host_review"],
        "action": {"kind": ["click", "double_click", "drag", "scroll", "type_text", "key", "hover"],
                   "hover": "Move without clicking, then inspect the returned picture.",
                   "type_text": "text", "key": ["key", "modifiers"],
                   "point": ["u", "v"], "range": [0, 1], "drag": ["from", "to"],
                   "target": "at", "scroll": "delta_y"},
        "tool": "screen_visual",
        "request": {"op":"propose","frame_sha256":"from the delivered preview","action":{"kind":"click","at":{"u":"target.u","v":"target.v"}}},
        "after_input":"Inspect dispatch, effect, steps and next_observation. A changed window does not prove the goal.",
        "on_unknown_delivery":"observe_only_do_not_repeat",
        "on_refusal": "request_fresh_frame_and_review",
        "on_takeover": "pause"
    })
}
