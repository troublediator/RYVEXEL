use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use ryvexel_db::{Database, OpenOutcome};

pub struct ActiveTask {
    pub session_id: String,
    pub cancel: Arc<AtomicBool>,
    pub pause: Arc<AtomicBool>,
    /// Set once the walk ended and no checkpoint can be taken any more.
    pub finalizing: Arc<AtomicBool>,
}

pub struct AppState {
    pub db: Mutex<Database>,
    pub open_outcome: OpenOutcome,
    pub database_path: String,
    pub active_task: Mutex<Option<ActiveTask>>,
}
