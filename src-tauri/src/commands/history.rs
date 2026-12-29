use tauri::State;

use crate::error::AppError;
use crate::state::AppState;
use crate::system_monitor::{snapshot, SystemMonitorSnapshot};
use ryvexel_db::HistorySnapshot;

#[tauri::command(async)]
pub fn get_history(state: State<AppState>) -> Result<HistorySnapshot, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("INTERNAL", "The database lock is poisoned.", None))?;
    Ok(db.history_snapshot()?)
}

#[tauri::command(async)]
pub fn get_system_monitor() -> Result<SystemMonitorSnapshot, AppError> {
    snapshot()
}
