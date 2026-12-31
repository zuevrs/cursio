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

pub(in crate::screen) fn next_step(code: &str) -> Value {
    let action = match code {
        "no_access" => "request_window_control",
        "visual_opt_in_needed" => "request_visual_access_then_preview",
        "stale_frame" => "preview_again",
        "ambiguous_target" => "ask_which_target",
        "protected_input" => "leave_input_to_person",
        "disabled" => "wait_for_enabled_control",
        "ocr_unavailable" => "inspect_masked_image_or_tree",
        "image_needed" => "request_masked_image",
        "visual_available" => "inspect_target_then_propose",
        _ => "stop",
    };
    json!({"code":code,"action":action})
}

pub(super) fn access(request: &super::Request) -> Option<(bool, Option<String>)> {
    crate::screen::attended_host::station::Station::visual_access(
        &request.thread, request.lease.as_deref()?, request.frame.as_deref())
}

// Keep only untrusted labels for the most recent picture. Never reuse
// coordinates or a proposal hash from a previous MCP delivery.
#[derive(Default)]
pub(super) struct Hints {
    labels: Vec<Value>,
    unavailable: bool,
}

impl Hints {
    pub(super) fn picture(evidence: &mut Value, access: Option<bool>) -> Self {
        let mut hints = Self { unavailable: !matches!(evidence["ocr_status"].as_str(), Some("ready" | "empty")),
            ..Self::default() };
        for hit in evidence["grounding"].as_array_mut().into_iter().flatten() {
            if hit["source"] != "ocr" { continue }
            let ambiguous = hit["ambiguous"] == true;
            if access != Some(true) || ambiguous {
                if let Some(fields) = hit.as_object_mut() { fields.remove("at"); }
            }
            hints.labels.push(json!({"text":hit["text"],"ambiguous":ambiguous}));
        }
        let code = match access {
            None => "no_access",
            Some(false) => "visual_opt_in_needed",
            Some(true) if hints.unavailable => "ocr_unavailable",
            Some(true) => "visual_available",
        };
        evidence["next_step"] = next_step(code);
        if access == Some(true) {
            evidence["next_step"]["tool"] = "screen_visual".into();
            evidence["next_step"]["requires"] = json!(["delivered_frame_sha256","host_review"]);
        }
        hints
    }

    pub(super) fn missing(&self, frame: &str, name: &str, access: Option<(bool, Option<String>)>) -> Value {
        let key = super::context::label_key(name);
        let ambiguous = self.labels.iter().any(|v| v["ambiguous"] == true
            && v["text"].as_str().is_some_and(|s| super::context::label_key(s) == key));
        if ambiguous { return next_step("ambiguous_target") }
        let Some((granted, delivered)) = access else { return next_step("no_access") };
        let mut step = if !granted { next_step("visual_opt_in_needed") }
            else if self.unavailable { next_step("ocr_unavailable") }
            else if delivered.is_some() { next_step("visual_available") }
            else { next_step("image_needed") };
        step["candidates"] = json!(self.labels);
        if granted && let Some(hash) = delivered {
            // Only the station can confirm delivery. Inspect that picture
            // again before choosing a point, even when AX reused the frame.
            step["tool"] = "screen_visual".into();
            step["op"] = "propose".into();
            step["frame_sha256"] = hash.into();
            step["requires_review"] = true.into();
        } else if granted {
            step["tool"] = "screen_attended".into();
            step["request"] = json!({"op":"preview","frame":frame,"image":{"max_bytes":1048576}});
            step["then"] = "screen_visual.propose".into();
        }
        step
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_visual_grant_exposes_unique_points_and_recovery_never_reuses_them() {
        for grant in [None, Some(false), Some(true)] {
            let mut evidence = json!({"ocr_status":"ready","grounding":[
                {"source":"ocr","text":"Export","at":{"u":0.5,"v":0.2}},
                {"source":"ocr","text":"Open","ambiguous":true}]});
            let hints = Hints::picture(&mut evidence, grant);
            assert_eq!(evidence["grounding"][0]["at"].is_object(), grant == Some(true));
            let access = grant.map(|v| (v, None));
            let step = hints.missing("f", "Export", access.clone());
            assert!(!step.to_string().contains("\"at\""));
            assert_eq!(step["request"].is_object(), grant == Some(true));
            assert_eq!(step["code"], match grant {
                None => "no_access", Some(false) => "visual_opt_in_needed", Some(true) => "image_needed",
            });
            assert_eq!(hints.missing("f", "open", access)["code"], "ambiguous_target");
            if grant == Some(true) {
                let ready = hints.missing("f", "Export", Some((true, Some("ab".repeat(32)))));
                assert_eq!(ready["tool"], "screen_visual");
                assert_eq!(ready["frame_sha256"], "ab".repeat(32));
                assert!(ready.get("request").is_none());
            }
        }
        let mut evidence = json!({"ocr_status":"missing_language"});
        Hints::picture(&mut evidence, Some(true));
        assert_eq!(evidence["next_step"]["code"], "ocr_unavailable");
    }
}
