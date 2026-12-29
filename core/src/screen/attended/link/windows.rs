//! Windows-only extension of the host relay. The controller has already resolved
//! the selector and run the guard. Use its exact numbered target in this frame.

use crate::screen::attended::{Action, Authority, Caller, Code, Op, Platform, Request, Response, Scope};
use serde_json::{Value, json};

pub(super) fn action(platform: &dyn Platform, call: &Value) -> Option<Value> {
    if call["op"] != "act" || !matches!(call["action"]["kind"].as_str(), Some("type" | "focus" | "scroll" | "key")) {
        return None;
    }
    Some(perform(platform, call).to_value())
}

fn perform(platform: &dyn Platform, call: &Value) -> Response {
    let (request, host) = match Request::unforwarded(call) {
        Ok(pair) => pair,
        Err(refusal) => return refusal.into(),
    };
    let Some(lease) = host.lease else { return Response::no(Code::NoLease, "look again") };
    if host.caller == Caller::Bot {
        return Response::no(Code::BotPrepares, "a bot cannot work the window");
    }
    if request.op != Op::Act || request.scope != Scope::Window || lease.scope != Scope::Window || lease.authority != Authority::Do {
        return Response::no(Code::ViewOnly, "this lease cannot work the window");
    }
    if host.thread != lease.thread || request.thread.as_ref().is_some_and(|thread| thread != &host.thread)
        || request.lease.as_ref() != Some(&lease.id) || request.window.as_ref() != Some(&lease.window)
        || request.generation.as_ref() != Some(&lease.generation) || request.frame != lease.frame || lease.paused || lease.left_ms == 0 {
        return Response::no(Code::Stale, "look again before acting");
    }
    let Some(target) = host.target else { return Response::no(Code::NotFound, "look up the control first") };
    if target["secure"] != false || target["enabled"] != true {
        return Response::no(Code::Denied, "this control cannot be worked");
    }
    let Some(number) = target["ref"].as_str().and_then(|id| id.parse::<usize>().ok()).filter(|id| *id != 0) else {
        return Response::no(Code::Stale, "look up the control again");
    };
    if request.selector.as_ref().and_then(|selector| selector.reference.as_deref())
        .is_some_and(|id| id.parse::<usize>().ok() != Some(number)) {
        return Response::no(Code::Stale, "the resolved control changed");
    }
    let mut work = json!({
        "v": 1, "op": "act", "scope": "window", "thread": host.thread, "lease": lease.id,
        "window": lease.window, "generation": lease.generation, "frame": lease.frame, "selector": { "ref": number },
        "expected": { "role": target["role"], "label": target["name"] },
    });
    match request.action {
        Some(Action::Scroll(lines @ (-1 | 1))) => {
            if lease.frame.as_deref().is_none_or(str::is_empty) || target["rect"].as_object().is_none()
                || call["host"]["approval"].as_str().is_none_or(str::is_empty) {
                return Response::no(Code::Denied, "this scroll requires a reviewed frame");
            }
            work["expected"]["rect"] = target["rect"].clone();
            work["action"] = json!("scroll");
            work["lines"] = json!(lines);
        }
        Some(Action::Key(keys)) if keys.len() == 1 && crate::screen::attended_guard::canonical_key(&keys[0])
            && target["role"] == "Edit" && call["host"]["approval"].as_str().is_some_and(|id| !id.is_empty()) => {
            work["action"] = json!("key");
            work["key"] = json!(keys[0]);
        }
        Some(Action::Focus) => work["action"] = json!("focus"),
        Some(Action::Type(text)) if target["role"] == "Edit" => {
            work["action"] = json!("set_value");
            work["text"] = json!(text);
        }
        _ => return Response::no(Code::BadRequest, "unsupported window action"),
    }
    let reply = platform.call(&work);
    let evidence = &reply["evidence"];
    if reply["ok"] != true {
        if evidence["code"] == "unconfirmed" {
            let mut answer = Response::no(Code::Failed, "Check the window before continuing");
            answer.evidence = Some(json!({"sent":true,"verified":false}));
            return answer;
        }
        let code = match evidence["code"].as_str() {
            Some("paused" | "interrupted") => Code::Paused,
            Some("revoked" | "stopped" | "not_armed") => Code::Revoked,
            Some("expired") => Code::Expired,
            Some("window_gone") => Code::WindowGone,
            Some("needs_lookup" | "stale_frame" | "tree_mismatch") => Code::Stale,
            Some("secret_field") => Code::Protected,
            Some("view_only") => Code::ViewOnly,
            Some("no_element") => Code::NotFound,
            Some("context_mismatch") => Code::WrongLease,
            Some("ambiguous") => Code::Ambiguous,
            Some("own_window") => Code::OwnWindow,
            Some("bad_request") => Code::BadRequest,
            _ => Code::Failed,
        };
        return Response::no(code, reply["reason"].as_str().unwrap_or("Windows could not confirm the action"));
    }
    if evidence["state"] != "running" || evidence["window"] != lease.window || evidence["generation"] != lease.generation
        || evidence["element"]["role"] != target["role"] || evidence["element"]["label"] != target["name"]
        || evidence["acted"]["replay"] != false
        || (work["action"] == "scroll" && (evidence["acted"]["lines"] != work["lines"] || evidence["frame"] != work["frame"]))
        || evidence["acted"]["action"] != work["action"] || evidence["element"]["ref"] != number {
        return Response::no(Code::Stale, "look again to confirm the outcome");
    }
    let mut done = Response::yes("done");
    done.window = Some(lease.window);
    done.generation = Some(lease.generation);
    done.evidence = Some(json!({ "target": target, "state": "running", "verified":true }));
    done
}
