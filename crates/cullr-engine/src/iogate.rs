//! Gate simultaneous reads for each folder's drive type.

use parking_lot::{Condvar, Mutex};

pub(crate) struct IoGate {
    available: Mutex<usize>,
    ready: Condvar,
}

impl IoGate {
    pub(crate) fn new(permits: usize) -> Self {
        Self {
            available: Mutex::new(permits.max(1)),
            ready: Condvar::new(),
        }
    }

    pub(crate) fn enter(&self) -> Permit<'_> {
        let mut available = self.available.lock();
        while *available == 0 {
            self.ready.wait(&mut available);
        }
        *available -= 1;
        Permit(self)
    }
}

pub(crate) struct Permit<'a>(&'a IoGate);

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        *self.0.available.lock() += 1;
        self.0.ready.notify_one();
    }
}
