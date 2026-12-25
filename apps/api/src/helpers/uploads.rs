//! Per-account and shared admission for buffered upload bodies.

use std::collections::HashMap;
use std::sync::Mutex;

use uuid::Uuid;

const SERVER_UPLOADS: usize = 8;
const ACCOUNT_UPLOADS: usize = 2;

#[derive(Default)]
pub(crate) struct UploadSlots {
    active: Mutex<HashMap<Uuid, usize>>,
}

impl UploadSlots {
    pub(crate) fn reserve(&self, user: Uuid) -> Option<UploadSlot<'_>> {
        let mut active = self.active.lock().expect("upload slot state");
        if active.get(&user).copied().unwrap_or_default() >= ACCOUNT_UPLOADS
            || active.values().sum::<usize>() >= SERVER_UPLOADS
        {
            return None;
        }
        *active.entry(user).or_default() += 1;
        Some(UploadSlot { slots: self, user })
    }
}

/// The reservation lasts until the handler finishes, even if its future is cancelled.
pub(crate) struct UploadSlot<'a> {
    slots: &'a UploadSlots,
    user: Uuid,
}

impl Drop for UploadSlot<'_> {
    fn drop(&mut self) {
        let mut active = self.slots.active.lock().expect("upload slot state");
        let count = active.get_mut(&self.user).expect("reserved upload slot");
        *count -= 1;
        if *count == 0 {
            active.remove(&self.user);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_total_reservations_and_releases_capacity() {
        let slots = UploadSlots::default();
        let held: Vec<_> = (0..SERVER_UPLOADS)
            .map(|_| slots.reserve(Uuid::new_v4()).expect("available"))
            .collect();
        let account = Uuid::new_v4();
        assert!(slots.reserve(account).is_none());
        drop(held);
        assert!(slots.active.lock().expect("upload slot state").is_empty());
        assert!(slots.reserve(account).is_some());
    }
}
