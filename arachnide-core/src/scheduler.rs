// scheduler: Coordinates async task execution with bounded concurrency.
// Wraps a Tokio Semaphore so at most `max_concurrency` fetches run at once.
// Prevents unbounded task spawning on large sites.

use std::sync::Arc;
use tokio::sync::Semaphore;

/// Holds the semaphore controlling max concurrent HTTP tasks.
#[derive(Clone)]
pub struct Scheduler {
    semaphore: Arc<Semaphore>,
}

impl Scheduler {
    /// Creates a scheduler allowing up to `max_concurrency` simultaneous tasks.
    pub fn new(max_concurrency: usize) -> Self {
        Scheduler {
            semaphore: Arc::new(Semaphore::new(max_concurrency)),
        }
    }

    /// Acquires one permit from the semaphore.
    /// The caller MUST drop the returned permit when the task completes
    /// to release the slot for the next waiting task.
    pub async fn acquire(&self) -> tokio::sync::SemaphorePermit<'_> {
        self.semaphore
            .acquire()
            .await
            .expect("Semaphore closed unexpectedly")
    }
}