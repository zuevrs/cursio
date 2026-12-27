use super::*;

// Auth(0) is the picker, including after a cancelled browser attempt.
// An unaddressed failure can be routed here with the local sentinel as its id.
impl Engine {
    pub(in crate::acp::engine) fn authentication_reply(&mut self, id: u64, result: Result<Value, Failure>, out: &mut Vec<Out>) {
        if id == 0 || self.phase != Phase::Auth(id) {
            return;
        }
        match result {
            Ok(_) => {
                // new_session verifies the launch profile before issuing a request.
                self.new_session(out);
                self.signed_in = matches!(self.phase, Phase::Session(_));
            }
            Err(failure) => {
                // A refusal can reopen the picker or offer account recovery.
                // Neither belongs to a profile selected after the request.
                if !self.profile_blocked(out) {
                    self.sign_in_failed(failure, out);
                }
            }
        }
    }
}
