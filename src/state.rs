use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};
use sqlx::PgPool;

pub struct AppState {
    pub pool: PgPool,
    pub active: AtomicU64,
}

impl AppState {
    pub fn new(pool: PgPool) -> Arc<Self> {
        Arc::new(Self {
            pool,
            active: AtomicU64::new(0),
        })
    }

    /// Atomically grab whatever has accumulated and reset to zero.
    /// Returns None if there is nothing to flush.
    pub fn swap(&self) -> Option<u64> {
        let count = self.active.swap(0, Ordering::Relaxed);
        if count == 0 { None } else { Some(count) }
    }
}