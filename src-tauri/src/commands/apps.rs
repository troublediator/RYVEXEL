use serde::Deserialize;
use tauri::State;

use crate::app_manager::{
    inventory_snapshot, list_residual_paths, refresh_inventory, ApplicationInventory, ResidualListing,
};
use crate::error::AppError;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResidualRequest {
    pub app_id: String,
}

#[tauri::command(async)]
pub fn get_application_inventory(state: State<AppState>) -> Result<ApplicationInventory, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("INTERNAL", "The database lock is poisoned.", None))?;
    inventory_snapshot(&db)
}

#[tauri::command(async)]
pub fn refresh_application_inventory(
    state: State<AppState>,
) -> Result<ApplicationInventory, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("INTERNAL", "The database lock is poisoned.", None))?;
    refresh_inventory(&db)
}

#[tauri::command(async)]
pub fn list_application_residuals(
    state: State<AppState>,
    request: ResidualRequest,
) -> Result<ResidualListing, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("INTERNAL", "The database lock is poisoned.", None))?;
    list_residual_paths(&db, &request.app_id)
}
