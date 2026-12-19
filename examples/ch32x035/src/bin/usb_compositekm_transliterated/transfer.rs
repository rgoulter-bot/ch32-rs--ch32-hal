//! Foreground state for one USB IN endpoint.
#[derive(Default)]
pub struct Transfer {
    pending: bool,
}

impl Transfer {
    pub fn needs_poll(&self, eligible: impl FnOnce() -> bool) -> bool {
        self.pending || eligible()
    }

    /// Returns true once when an accepted upload's busy flag clears.
    pub fn poll(&mut self, upload: impl FnOnce() -> bool, busy: impl FnOnce() -> bool) -> bool {
        if !self.pending {
            self.pending = upload();
            return false;
        }
        if busy() {
            return false;
        }
        self.pending = false;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::Transfer;

    #[test]
    fn rejected_upload_retries_then_waits_for_idle_before_acknowledging() {
        let mut transfer = Transfer::default();
        assert!(!transfer.poll(|| false, || panic!("no transfer")));
        assert!(!transfer.poll(|| true, || panic!("just submitted")));
        for _ in 0..3 {
            assert!(!transfer.poll(|| panic!("duplicate upload"), || true));
        }
        assert!(transfer.poll(|| panic!("duplicate upload"), || false));
        assert!(!transfer.poll(|| false, || panic!("duplicate acknowledgement")));
    }

    #[test]
    fn completion_between_submission_and_next_poll_is_observed() {
        let mut transfer = Transfer::default();
        assert!(!transfer.poll(|| true, || unreachable!()));
        assert!(transfer.poll(|| unreachable!(), || false));
    }
}

#[test]
fn pending_upload_finishes_even_when_current_report_becomes_ineligible() {
    let mut tx = Transfer::default();
    assert!(!tx.needs_poll(|| false));
    assert!(!tx.poll(|| true, || unreachable!()));
    assert!(tx.needs_poll(|| panic!("pending upload takes precedence")));
    assert!(tx.poll(|| unreachable!(), || false));
    assert!(!tx.needs_poll(|| false));
}
