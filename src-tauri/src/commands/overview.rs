use tauri::State;

use crate::error::AppError;
use crate::drives::{list_mounted_filesystems as read_mounted_filesystems, MountedFilesystemList};
use crate::overview::{build_overview, SystemOverview};
use crate::state::AppState;

#[tauri::command(async)]
pub fn get_system_overview(state: State<AppState>) -> Result<SystemOverview, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("INTERNAL", "The database lock is poisoned.", None))?;
    let _ = &state.database_path;
    build_overview(&db, state.open_outcome.recovered_empty)
}

#[tauri::command(async)]
pub fn list_mounted_filesystems() -> Result<MountedFilesystemList, AppError> {
    Ok(read_mounted_filesystems())
}
