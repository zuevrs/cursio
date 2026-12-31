//! The agent may propose an action or mark a frame. Only the host can approve and dispatch.
use super::canvas::AnnotationShape;
use super::plan::{ActionBatch, VisualAction, NormPoint, SurfaceAnchor, SurfaceError, SurfaceRect};
use super::session::VisualSession;
use crate::screen::attended_agent::visual;
use serde::Deserialize;
use serde_json::{Value, json};

pub const TOOL: &str = "screen_visual";

pub fn listed_tool(session: &VisualSession) -> Option<Value> {
    session.is_opted_in().then(visual_tool_schema)
}

/// Marking a picture grants no authority to post input.
pub fn marks_schema() -> Value {
    let mut schema = visual_tool_schema();
    schema["description"] = json!("Inspect status or annotate the current shared window picture. Use normalized window points.");
    let input = &mut schema["inputSchema"];
    input["properties"]["op"]["enum"] = json!(["status", "annotate"]);
    if let Some(props) = input["properties"].as_object_mut() {
        props.remove("action");
        props.remove("actions");
        props.remove("deadline_ms");
        props.remove("summary");
        for name in ["x", "y", "width", "height", "output_width"] { props.remove(name); }
    }
    if let Some(choices) = input["oneOf"].as_array_mut() {
        choices.retain(|v| matches!(v["properties"]["op"]["const"].as_str(), Some("status" | "annotate")));
    }
    schema
}

pub fn visual_tool_schema() -> Value {
    let unit = json!({"type":"number","minimum":0,"maximum":1});
    let point = json!({"type":"object","properties":{"u":unit,"v":unit},"required":["u","v"],"additionalProperties":false});
    let segment = |kind: &str| json!({"type":"object","additionalProperties":false,"required":["kind","from","to"],
        "properties":{"kind":{"const":kind},"from":point,"to":point}});
    let frame = json!({"type":"string","pattern":"^[a-fA-F0-9]{64}$"});
    let mut keys: Vec<String> = super::plan::NAMED_KEYS.iter().map(|s| s.to_string()).collect();
    keys.extend(('a'..='z').chain('0'..='9').map(|c| c.to_string()));
    let action = json!({"oneOf":[
        {"type":"object","additionalProperties":false,"required":["kind","at"],
         "properties":{"kind":{"enum":["click","double_click","hover"]},"at":point}},
        segment("drag"),
        {"type":"object","additionalProperties":false,"required":["kind","ms"],
         "properties":{"kind":{"const":"wait"},"ms":{"type":"integer","minimum":0,"maximum":4294967295u64,
            "description":"Clamped to 50–3000 ms. At most 8000 ms of waits per batch."}}},
        {"type":"object","additionalProperties":false,"required":["kind","at","delta_y"],
         "properties":{"kind":{"const":"scroll"},"at":point,"delta_y":{"type":"integer","not":{"const":0}}}},
        {"type":"object","additionalProperties":false,"required":["kind","text"],
         "properties":{"kind":{"const":"type_text"},"text":{"type":"string","minLength":1,"maxLength":500,
            "description":"Printable text only. Never include secrets."}}},
        {"type":"object","additionalProperties":false,"required":["kind","key"],
         "properties":{"kind":{"const":"key"},"key":{"enum":keys},
            "modifiers":{"type":"array","maxItems":4,"uniqueItems":true,"items":{"enum":super::plan::MODIFIERS}}}}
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
        "description":"Inspect status, zoom a retained frame in original pixels, annotate or propose one action or up to 20 visual steps for human approval. Never mix accessibility references with visual steps. Use normalized window points for pointer actions. Propose hover alone to reveal controls without clicking, then inspect the returned picture. Keyboard actions use the current focus. On view_changed the batch stopped. Inspect the returned observation and resolve the remaining targets afresh. Never replay completed steps.",
        "inputSchema":{"type":"object","additionalProperties":false,
            "properties":{"op":{"enum":["status","propose","annotate","zoom"]},"frame_sha256":frame,
                          "x":{"type":"integer","minimum":0},"y":{"type":"integer","minimum":0},
                          "width":{"type":"integer","minimum":1},"height":{"type":"integer","minimum":1},
                          "output_width":{"type":"integer","minimum":1,"maximum":2048,"default":1024},
                          "action":action,"actions":{"type":"array","minItems":1,"maxItems":ActionBatch::MAX_STEPS,"items":action},
                          "deadline_ms":{"type":"integer","minimum":100,"maximum":120000,"default":ActionBatch::DEFAULT_MS},
                          "summary":{"type":"string","maxLength":120},"shape":shape},
            "required":["op"],"oneOf":[
                {"properties":{"op":{"const":"status"}},"maxProperties":1},
                {"properties":{"op":{"const":"propose"}},"required":["frame_sha256"],
                 "oneOf":[{"required":["action"],"not":{"anyOf":[{"required":["actions"]},{"required":["deadline_ms"]}]}},
                          {"required":["actions"],"not":{"required":["action"]}}],
                 "not":{"anyOf":[{"required":["shape"]},{"required":["x"]},{"required":["y"]},
                    {"required":["width"]},{"required":["height"]},{"required":["output_width"]}]}},
                {"properties":{"op":{"const":"zoom"}},"required":["frame_sha256","x","y","width","height"],
                 "not":{"anyOf":[{"required":["shape"]},{"required":["action"]},{"required":["actions"]},{"required":["deadline_ms"]},{"required":["summary"]}]}},
                {"properties":{"op":{"const":"annotate"}},"required":["frame_sha256","shape"],"maxProperties":3}
            ]}
    })
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Status {},
    Zoom { frame_sha256: String, x: u32, y: u32, width: u32, height: u32, #[serde(default = "default_width")] output_width: u32 },
    Propose { frame_sha256: String, #[serde(default)] action: Value, #[serde(default)] actions: Value,
              #[serde(default = "default_deadline")] deadline_ms: u64, #[serde(default)] summary: String },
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

fn default_deadline() -> u64 { ActionBatch::DEFAULT_MS }

fn default_width() -> u32 { 1024 }

fn zoom(png: &[u8], x: u32, y: u32, width: u32, height: u32, output: u32) -> Result<Value, &'static str> {
    if width == 0 || height == 0 || !(1..=2048).contains(&output) { return Err("invalid_crop"); }
    let (_, crop) = super::CODEC.get().ok_or("zoom_unavailable")?;
    let (w, h, rgba) = super::pixels(png).ok_or("invalid_frame")?;
    if x.checked_add(width).is_none_or(|end| end > w)
        || y.checked_add(height).is_none_or(|end| end > h) { return Err("invalid_crop"); }
    let rows = (f64::from(height) * f64::from(output) / f64::from(width)).round().max(1.0) as u32;
    if rows > 2048 { return Err("crop_too_tall"); }
    let buffer = crop(w, h, rgba, x, y, width, height, output, rows).ok_or("invalid_frame")?;
    if buffer.len() > 1 << 20 { return Err("reduce_output_width"); }
    Ok(json!({"ok":true, "frame_sha256":crate::sha256::hex(png),
        "original_size":{"width":w,"height":h},
        "coordinate_mapping":{"origin_x":x,"origin_y":y,"width":width,"height":height,
            "original_pixels_per_crop_pixel_x":f64::from(width)/f64::from(output),
            "original_pixels_per_crop_pixel_y":f64::from(height)/f64::from(rows)},
        "evidence":{"image":{"mime":"image/png","width":output,"height":rows,"data":crate::mcp::base64(&buffer)}}}))
}

fn route(session: &mut VisualSession, arguments: &Value, now_ms: u64) -> Result<Value, &'static str> {
    if !session.is_window() { return Err("window_lease_required"); }
    if !session.is_opted_in() { return Err("visual_opt_in_required"); }
    let request = Request::deserialize(arguments).map_err(|_| "invalid_visual_request")?;
    match request {
        Request::Zoom { frame_sha256, x, y, width, height, output_width } => {
            let png = session.png().filter(|_| session.anchor().is_some_and(|a| a.frame_sha256 == frame_sha256))
                .ok_or("fresh_frame_required")?;
            zoom(png, x, y, width, height, output_width)
        }
        Request::Status {} => {
            let review = session.review(now_ms);
            Ok(json!({"ok":true,"visual_opt_in":session.is_opted_in(),
                "frame_sha256":session.anchor().map(|anchor| &anchor.frame_sha256),
                "pending":review.is_some_and(|r| r.pending(now_ms)),
                "approved":review.is_some_and(|r| !r.pending(now_ms)),
                "annotations":session.annotations().shapes().len()}))
        }
        Request::Propose { frame_sha256, action, actions, deadline_ms, mut summary } => {
            if summary.chars().count() > 120 || summary.chars().any(char::is_control) { return Err("invalid_summary"); }
            let batch = arguments.get("actions").is_some();
            if batch == arguments.get("action").is_some() { return Err("invalid_visual_request"); }
            let action = if batch {
                if !actions.as_array().is_some_and(|a| (1..=ActionBatch::MAX_STEPS).contains(&a.len())) {
                    return Err("invalid_visual_batch");
                }
                json!({"kind":"batch","actions":actions,"deadline_ms":deadline_ms})
            } else {
                if arguments.get("deadline_ms").is_some() || action["kind"] == "batch" { return Err("invalid_visual_request"); }
                action
            };
            let proposal = visual::parse(&json!({"frame_sha256":frame_sha256,"action":action}).to_string())?;
            if session.review(now_ms).is_some() { return Err("review_in_progress"); }
            if batch || action["kind"] == "wait" {
                let checked = VisualAction::deserialize(&action).map_err(|_| "invalid_visual_request")?
                    .checked().map_err(|_| "invalid_visual_action")?;
                summary = match checked {
                    VisualAction::Batch(plan) => plan.summary(),
                    VisualAction::Wait { ms } => format!("Wait {ms} ms"),
                    _ => return Err("invalid_visual_request"),
                };
            }
            if session.anchor().is_none() { return Err("image_not_delivered"); }
            session.propose(proposal, &summary, now_ms).map_err(|error| match error {
                SurfaceError::NotCalm => "repeated_action",
                SurfaceError::OptInRequired => "visual_opt_in_required",
                SurfaceError::ReviewExpired => "review_expired",
                SurfaceError::ReviewMismatch => "review_in_progress",
                SurfaceError::PasswordFieldActive => "protected_input",
                _ => "fresh_frame_required",
            })?;
            let mut reply = json!({"ok":true,"pending":true,"status":"awaiting_human_approval"});
            if batch { reply["summary"] = json!(summary); }
            Ok(reply)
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

pub fn route_visual_call(session: &mut VisualSession, arguments: &Value, now_ms: u64) -> Value {
    let mut reply = route(session, arguments, now_ms).unwrap_or_else(|error| {
        let code = match error {
            "window_lease_required" => "no_access",
            "visual_opt_in_required" => "visual_opt_in_needed",
            "fresh_frame_required" | "image_not_delivered" | "review_expired" => "stale_frame",
            _ => error,
        };
        let mut step = visual::next_step(code);
        if code == "stale_frame" {
            step["tool"] = "screen_attended".into();
            step["request"] = json!({"op":"preview"});
        }
        json!({"ok":false,"error":error,"next_step":step})
    });
    if arguments["op"] == "propose" {
        // Approval and execution happen later in the host.
        reply["dispatched"] = false.into();
        reply["completed_steps"] = 0.into();
        reply["effect"] = "unverified".into();
        reply["retryable"] = false.into();
    }
    reply
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{review::now_ms, session::tests::{anchor, ready}};
    use crate::screen::attended::Scope;

    fn call(session: &mut VisualSession, args: Value) -> Value { route_visual_call(session, &args, now_ms()) }

    #[test]
    fn zoom_preserves_the_original_and_maps_rounded_height() {
        // Only this uniform test picture needs a codec. Its crop is uniform at every resolution.
        fn blank(w: u32, h: u32) -> Option<Vec<u8>> {
            crate::term_images::encode_uncompressed_png(w, h, 6, &vec![0; (w * h * 4) as usize])
        }
        let mut session = ready();
        super::super::install_codec(|bytes| {
            (bytes == blank(8, 6)?).then(|| (8, 6, vec![0; 8 * 6 * 4]))
        }, |_, _, _, _, _, _, _, out, rows| blank(out, rows));
        let bytes = blank(8, 6).unwrap();
        let digest = crate::sha256::hex(&bytes);
        session.retain_frame(SurfaceAnchor { frame_sha256: digest.clone(), ..anchor() }, bytes.into()).unwrap();
        let mut args = json!({"op":"zoom","frame_sha256":digest,"x":2,"y":1,"width":3,"height":2,"output_width":5});
        let reply = call(&mut session, args.clone());
        assert_eq!(reply["coordinate_mapping"]["original_pixels_per_crop_pixel_y"], 2.0 / 3.0);
        assert_eq!(reply["evidence"]["image"]["height"], 3);
        assert!(session.review(now_ms()).is_none());
        assert_eq!(session.anchor().unwrap().frame_sha256, digest);
        args["x"] = json!(u32::MAX);
        assert_eq!(call(&mut session, args.clone())["error"], "invalid_crop");
        args["frame_sha256"] = json!(anchor().frame_sha256);
        assert_eq!(call(&mut session, args)["error"], "fresh_frame_required");
    }

    #[test]
    fn marks_alone_never_advertise_pointer_input() {
        let schema = marks_schema();
        assert_eq!(schema["inputSchema"]["properties"]["op"]["enum"], json!(["status", "annotate"]));
        for key in ["action", "actions", "deadline_ms"] {
            assert!(schema["inputSchema"]["properties"].get(key).is_none());
        }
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
    fn recovery_distinguishes_permission_from_an_undelivered_or_stale_image() {
        let mut session = VisualSession::new(Scope::Window, 7, "one".into());
        let request = json!({"op":"propose","frame_sha256":"cd".repeat(32),
            "action":{"kind":"click","at":{"u":0.5,"v":0.6}}});
        for (access, code) in [(false, "visual_opt_in_needed"), (true, "stale_frame")] {
            session.set_opt_in(access);
            let result = call(&mut session, request.clone());
            assert_eq!(result["next_step"]["code"], code);
            assert_eq!(result["dispatched"], false);
            assert_eq!(result["completed_steps"], 0);
            assert!(!result.to_string().contains("\"at\""));
        }
        assert_eq!(call(&mut ready(), request)["next_step"]["code"], "stale_frame");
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
    fn hover_requires_a_fresh_point_and_cannot_smuggle_a_press() {
        let mut session = ready();
        let mut request = json!({"op":"propose","frame_sha256":"cd".repeat(32),"summary":"untrusted",
            "action":{"kind":"hover","at":{"u":0.25,"v":0.75}}});
        assert_eq!(call(&mut session, request.clone())["error"], "fresh_frame_required");
        request["frame_sha256"] = json!(anchor().frame_sha256);
        for (path, value) in [("/action/at/u", json!(-0.1)), ("/action/at/v", json!(1.1)),
                              ("/action/at", json!({"x":3,"y":2}))] {
            let mut bad = request.clone();
            *bad.pointer_mut(path).unwrap() = value;
            assert_eq!(call(&mut session, bad)["ok"], false);
        }
        let mut press = request.clone();
        press["action"]["button"] = json!("left");
        assert_eq!(call(&mut session, press)["ok"], false);
        assert_eq!(call(&mut session, request)["pending"], true);
        let review = session.review(now_ms()).unwrap();
        assert_eq!(review.action(), VisualAction::Hover { at: NormPoint { u: 0.25, v: 0.75 } });
        assert_eq!((review.target_point(), review.end_point()), ((-250.0, 95.0), None));
        assert!(!review.summary().contains("untrusted"));
    }

    #[test]
    fn visual_batches_require_exactly_one_lane_and_one_payload() {
        let mut session = ready();
        let click = json!({"kind":"click","at":{"u":0.5,"v":0.5}});
        let request = |actions: Value| json!({"op":"propose","frame_sha256":anchor().frame_sha256,"actions":actions});
        for actions in [
            json!([]), json!(vec![click.clone(); 21]), json!([click, {"kind":"press","ref":"a"}]),
            json!([click, {"kind":"click","at":{"u":0,"v":0},"ref":"a"}]),
            json!([click, {"kind":"batch","actions":[click],"deadline_ms":1000}]),
            json!([click, {"kind":"key","key":"q","modifiers":["cmd"]}]),
            json!(vec![json!({"kind":"wait","ms":3000}); 3]),
        ] {
            assert_eq!(call(&mut session, request(actions))["ok"], false);
        }
        for (key, value) in [("action", click.clone()), ("action", Value::Null),
                             ("deadline_ms", json!(99)), ("deadline_ms", json!(120001))] {
            let mut args = request(json!([click]));
            args[key] = value;
            assert_eq!(call(&mut session, args)["ok"], false);
        }
        assert!(session.review(now_ms()).is_none());
        for n in [1, 20] {
            let mut session = ready();
            let mut args = request(json!(vec![click.clone(); n]));
            args["summary"] = json!("untrusted");
            args["actions"][0] = json!({"kind":"type_text","text":"private"});
            let response = call(&mut session, args);
            assert_eq!(response["pending"], true);
            let review = session.review(now_ms()).unwrap();
            assert_eq!(response["summary"], review.summary());
            assert!(!review.summary().contains("private") && !review.summary().contains("untrusted"));
            let VisualAction::Batch(plan) = review.payload() else { panic!() };
            assert_eq!(plan.actions.len(), n);
        }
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
