use std::sync::Mutex;

use ryvexel_db::{Database, OpenOutcome};

pub struct AppState {
    pub db: Mutex<Database>,
    pub open_outcome: OpenOutcome,
    pub database_path: String,
}
