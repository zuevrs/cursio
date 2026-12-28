//! The agent may propose an action or mark a frame. Only the host can approve and dispatch.
use super::canvas::AnnotationShape;
use super::plan::{NormPoint, SurfaceAnchor, SurfaceError, SurfaceRect};
use super::session::VisualSession;
use crate::screen::attended_agent::visual;
use serde::Deserialize;
use serde_json::{Value, json};

pub(crate) const TOOL: &str = "screen_visual";

pub(crate) fn listed_tool(session: &VisualSession) -> Option<Value> {
    session.is_opted_in().then(visual_tool_schema)
}

/// Marking a picture grants no authority to post input.
pub(crate) fn marks_schema() -> Value {
    let mut schema = visual_tool_schema();
    schema["description"] = json!("Inspect status or annotate the current shared window picture. Use normalized window points.");
    let input = &mut schema["inputSchema"];
    input["properties"]["op"]["enum"] = json!(["status", "annotate"]);
    if let Some(props) = input["properties"].as_object_mut() {
        props.remove("action");
        props.remove("summary");
    }
    if let Some(choices) = input["oneOf"].as_array_mut() {
        choices.retain(|v| v["properties"]["op"]["const"] != "propose");
    }
    schema
}

pub(crate) fn visual_tool_schema() -> Value {
    let unit = json!({"type":"number","minimum":0,"maximum":1});
    let point = json!({"type":"object","properties":{"u":unit,"v":unit},"required":["u","v"],"additionalProperties":false});
    let segment = |kind: &str| json!({"type":"object","additionalProperties":false,"required":["kind","from","to"],
        "properties":{"kind":{"const":kind},"from":point,"to":point}});
    let frame = json!({"type":"string","pattern":"^[a-fA-F0-9]{64}$"});
    let action = json!({"oneOf":[
        {"type":"object","additionalProperties":false,"required":["kind","at"],
         "properties":{"kind":{"enum":["click","double_click"]},"at":point}},
        segment("drag"),
        {"type":"object","additionalProperties":false,"required":["kind","at","delta_y"],
         "properties":{"kind":{"const":"scroll"},"at":point,"delta_y":{"type":"integer","not":{"const":0}}}}
    ]});
    let shape = json!({"oneOf":[
        segment("box"),segment("arrow"),
        {"type":"object","additionalProperties":false,"required":["kind","center","radius_px"],
         "properties":{"kind":{"const":"circle"},"center":point,"radius_px":{"type":"number","exclusiveMinimum":0}}},
        {"type":"object","additionalProperties":false,"required":["kind","at","text"],
         "properties":{"kind":{"const":"label"},"at":point,"text":{"type":"string","maxLength":120}}},
        {"type":"object","additionalProperties":false,"required":["kind"],"properties":{"kind":{"const":"clear"}}}
    ]});
    json!({
        "name":TOOL,
        "description":"Inspect status, annotate the current frame or propose one action for human approval. Use normalized window points.",
        "inputSchema":{"type":"object","additionalProperties":false,
            "properties":{"op":{"enum":["status","propose","annotate"]},"frame_sha256":frame,
                          "action":action,"summary":{"type":"string","maxLength":120},"shape":shape},
            "required":["op"],"oneOf":[
                {"properties":{"op":{"const":"status"}},"maxProperties":1},
                {"properties":{"op":{"const":"propose"}},"required":["frame_sha256","action"],"not":{"required":["shape"]}},
                {"properties":{"op":{"const":"annotate"}},"required":["frame_sha256","shape"],"maxProperties":3}
            ]}
    })
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Status {},
    Propose { frame_sha256: String, action: Value, #[serde(default)] summary: String },
    Annotate { frame_sha256: String, shape: Shape },
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Shape {
    Circle { center: NormPoint, radius_px: f32 },
    Box { from: NormPoint, to: NormPoint },
    Arrow { from: NormPoint, to: NormPoint },
    Label { at: NormPoint, text: String },
    Clear {},
}

impl Shape {
    fn resolve(self, anchor: &SurfaceAnchor) -> Result<Option<AnnotationShape>, SurfaceError> {
        let bounds = anchor.bounds;
        Ok(Some(match self {
            Self::Clear {} => return Ok(None),
            Self::Circle { center, radius_px } => {
                let (x, y) = bounds.point(center)?;
                let margin = (x - bounds.x).min(bounds.right() - x).min(y - bounds.y).min(bounds.bottom() - y);
                if f64::from(radius_px) > margin * anchor.scale_factor { return Err(SurfaceError::InvalidAnnotation); }
                AnnotationShape::Circle { center, radius_px }
            }
            Self::Box { from, to } => {
                let (x, y) = bounds.point(from)?;
                let (right, bottom) = bounds.point(to)?;
                AnnotationShape::Box { rect: SurfaceRect { x, y, width: right - x, height: bottom - y } }
            }
            Self::Arrow { from, to } => AnnotationShape::Arrow { from, to },
            Self::Label { at, text } => {
                if text.chars().count() > 120 || text.chars().any(char::is_control) { return Err(SurfaceError::InvalidAnnotation); }
                AnnotationShape::Label { at, text }
            }
        }))
    }
}

fn route(session: &mut VisualSession, arguments: &Value, now_ms: u64) -> Result<Value, &'static str> {
    if !session.is_window() { return Err("window_lease_required"); }
    if !session.is_opted_in() { return Err("visual_opt_in_required"); }
    let request = Request::deserialize(arguments).map_err(|_| "invalid_visual_request")?;
    match request {
        Request::Status {} => {
            let review = session.review(now_ms);
            Ok(json!({"ok":true,"visual_opt_in":session.is_opted_in(),
                "frame_sha256":session.anchor().map(|anchor| &anchor.frame_sha256),
                "pending":review.is_some_and(|r| r.pending(now_ms)),
                "approved":review.is_some_and(|r| !r.pending(now_ms)),
                "annotations":session.annotations().shapes().len()}))
        }
        Request::Propose { frame_sha256, action, summary } => {
            if summary.chars().count() > 120 || summary.chars().any(char::is_control) { return Err("invalid_summary"); }
            let proposal = visual::parse(&json!({"frame_sha256":frame_sha256,"action":action}).to_string())?;
            if session.review(now_ms).is_some() { return Err("review_in_progress"); }
            session.propose(proposal, &summary, now_ms).map_err(|_| "fresh_frame_required")?;
            Ok(json!({"ok":true,"pending":true,"status":"awaiting_human_approval"}))
        }
        Request::Annotate { frame_sha256, shape } => {
            let anchor = session.anchor().filter(|a| a.frame_sha256 == frame_sha256).ok_or("fresh_frame_required")?;
            let shape = shape.resolve(anchor).map_err(|_| "invalid_annotation")?;
            session.annotate(shape).map_err(|error| match error {
                SurfaceError::TooManyShapes => "too_many_shapes",
                _ => "invalid_annotation",
            })?;
            Ok(json!({"ok":true,"annotations":session.annotations().shapes().len()}))
        }
    }
}

pub(crate) fn route_visual_call(session: &mut VisualSession, arguments: &Value, now_ms: u64) -> Value {
    route(session, arguments, now_ms).unwrap_or_else(|error| json!({"ok":false,"error":error}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{review::now_ms, session::tests::{anchor, ready}};
    use crate::screen::attended::Scope;

    fn call(session: &mut VisualSession, args: Value) -> Value { route_visual_call(session, &args, now_ms()) }

    #[test]
    fn marks_alone_never_advertise_pointer_input() {
        let schema = marks_schema();
        assert_eq!(schema["inputSchema"]["properties"]["op"]["enum"], json!(["status", "annotate"]));
        assert!(schema["inputSchema"]["properties"].get("action").is_none());
        assert_eq!(schema["inputSchema"]["oneOf"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn listing_and_direct_calls_both_require_a_window_and_consent() {
        let mut session = VisualSession::new(Scope::Window, 7, "one".into());
        assert!(listed_tool(&session).is_none());
        assert_eq!(call(&mut session, json!({"op":"status"}))["error"], "visual_opt_in_required");
        session.set_opt_in(true);
        assert_eq!(listed_tool(&session).unwrap()["name"], TOOL);
        let mut display = VisualSession::new(Scope::Display, 7, "one".into());
        display.set_opt_in(true);
        assert!(listed_tool(&display).is_none());
        assert!(display.set_verified_anchor(anchor()).is_err());
        assert_eq!(call(&mut display, Value::Null)["error"], "window_lease_required");
    }

    #[test]
    fn only_a_fresh_normalized_proposal_can_reach_the_badge() {
        let mut session = ready();
        let args = json!({"op":"propose","frame_sha256":anchor().frame_sha256,
                          "action":{"kind":"click","at":{"u":0.5,"v":0.5}}});
        for key in ["x","y","coordinates","approved","token"] {
            for path in ["","/action","/action/at"] {
                let mut bad = args.clone();
                bad.pointer_mut(path).unwrap()[key] = json!(1);
                assert_eq!(call(&mut session, bad)["ok"], false);
            }
        }
        let mut stale = args.clone();
        stale["frame_sha256"] = json!("cd".repeat(32));
        assert_eq!(call(&mut session, stale)["error"], "fresh_frame_required");
        assert!(session.review(now_ms()).is_none());
        let reply = call(&mut session, args.clone());
        assert_eq!(reply["pending"], true);
        assert!(reply.get("token").is_none());
        let token = session.review(now_ms()).unwrap().token();
        assert_eq!(call(&mut session, args)["error"], "review_in_progress");
        assert_eq!(call(&mut session, json!({"op":"approve"}))["ok"], false);
        let status = call(&mut session, json!({"op":"status"}));
        assert_eq!(status["frame_sha256"], anchor().frame_sha256);
        assert_eq!(status["pending"], true);
        session.approve_pending(token, now_ms()).unwrap();
        assert_eq!(call(&mut session, json!({"op":"status"}))["approved"], true);
    }

    #[test]
    fn annotations_are_frame_bound_normalized_limited_and_clearable() {
        let mut session = ready();
        let mark = |shape: Value| json!({"op":"annotate","frame_sha256":anchor().frame_sha256,"shape":shape});
        let a = json!({"u":0.25,"v":0.25});
        let b = json!({"u":0.75,"v":0.75});
        let label = mark(json!({"kind":"label","at":a,"text":"A"}));
        for shape in [json!({"kind":"box","from":a,"to":b}), json!({"kind":"arrow","from":b,"to":a}),
                      json!({"kind":"circle","center":a,"radius_px":10})] {
            assert_eq!(call(&mut session, mark(shape))["ok"], true);
        }
        assert_eq!(session.annotations().shapes()[0], AnnotationShape::Box {
            rect: SurfaceRect { x: -250.0, y: 45.0, width: 100.0, height: 50.0 },
        });
        for shape in [json!({"kind":"box","from":a,"to":a}), json!({"kind":"circle","center":a,"radius_px":500}),
                      json!({"kind":"arrow","from":b,"to":{"u":2,"v":0}}), json!({"kind":"clear","x":1})] {
            assert_eq!(call(&mut session, mark(shape))["ok"], false);
        }
        for _ in 3..32 { assert_eq!(call(&mut session, label.clone())["ok"], true); }
        assert_eq!(call(&mut session, label)["error"], "too_many_shapes");
        let clear = mark(json!({"kind":"clear"}));
        let mut stale = clear.clone();
        stale["frame_sha256"] = json!("cd".repeat(32));
        assert_eq!(call(&mut session, stale)["ok"], false);
        assert_eq!(session.annotations().shapes().len(), 32);
        assert_eq!(call(&mut session, clear)["annotations"], 0);
        assert!(session.annotations().bounds().is_none());
    }
}
