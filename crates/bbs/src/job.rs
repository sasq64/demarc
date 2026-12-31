//! Something slow on a thread of its own.

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use anyhow::{Result, anyhow};

pub struct Job<T>(Receiver<Result<T>>);

impl<T: Send + 'static> Job<T> {
    pub fn new(work: impl FnOnce() -> Result<T> + Send + 'static) -> Self {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(work());
        });
        Self(rx)
    }

    /// What it came to, once.
    pub fn poll(&self) -> Option<Result<T>> {
        match self.0.try_recv() {
            Ok(done) => Some(done),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(anyhow!("Something went wrong"))),
        }
    }
}
