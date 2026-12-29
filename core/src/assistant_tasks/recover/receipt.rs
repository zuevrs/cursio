//! An acknowledgement identifies a launched Thread, even if its pane is
//! closed. It says nothing about whether a turn succeeded or needs approval.

use crate::assistant_grants::record::Grant;
use crate::assistant_tasks::record::{Child, Operation};

/// Keep the attempt and its exact destination with the launch acknowledgement.
/// The grant retains no copy of the brief, checkout paths or conversation ids.
pub fn launch_stamp(op: &Operation, native: &str) -> Option<String> {
    let mark = op.start.as_ref()?;
    let grant = op.grant.as_deref()?;
    let fields = (
        "launch_v1", &op.id, grant, &mark.key, &mark.run, native, &op.digest,
        &op.caller.binding, &op.origin, &op.place, &op.tree,
    );
    let receipt = match op.image().ok()? {
        Some(image) => serde_json::to_vec(&("image_v1", fields, image)).ok()?,
        None => serde_json::to_vec(&fields).ok()?,
    };
    Some(crate::sha256::hex(&receipt))
}

pub(in crate::assistant_tasks) fn confirmed(op: &Operation, grant: &Grant) -> Option<Child> {
    let (native, at, stamp) = grant.launch_receipt()?;
    if crate::assistant_tasks::line(native, "Thread id", false).ok()?.as_str() != native
        || !op.has_start_claim() || op.caller.host != op.host
        || op.basis().digest() != op.digest || !op.packet_intact()
    {
        return None;
    }
    // Older grants have the native id but no attempt. Neither a timestamp
    // nor the task id alone can distinguish a rejected try from its retry.
    if launch_stamp(op, native)? != stamp {
        return None;
    }
    // Check exactly the binding the ordinary grant path will see after
    // adoption. This copy grants no authority and is never written.
    let mut linked = op.clone();
    linked.child = Some(Child { native: native.into(), started: at });
    grant.covers(&linked, at).ok()?;
    linked.child
}
