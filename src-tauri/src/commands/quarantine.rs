use serde::Deserialize;
use tauri::State;

use crate::cleanup::{
    empty_categories, execute_cleanup, preview_cleanup, CleanupCategoryPreview, CleanupPreview,
    CleanupResult,
};
use crate::error::AppError;
use crate::quarantine::{
    delete_item, list_items, quarantine_file, restore_item, verify_item_integrity,
    QuarantineItemView, QuarantineList,
};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuarantineFileRequest {
    pub path: String,
    pub reason: String,
    pub confirmed: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuarantineIdRequest {
    pub id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuarantineItemRequest {
    pub id: String,
    pub confirmed: bool,
    #[serde(default)]
    pub overwrite: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewCleanupRequest {
    pub root: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteCleanupRequest {
    pub preview_id: String,
    pub confirmed_paths: Vec<String>,
    pub confirmed: bool,
}

#[tauri::command(async)]
pub fn list_quarantine_items(state: State<AppState>) -> Result<QuarantineList, AppError> {
    let db = lock_db(&state)?;
    list_items(&db, &state.database_path)
}

#[tauri::command(async)]
pub fn quarantine_selected_file(
    state: State<AppState>,
    request: QuarantineFileRequest,
) -> Result<QuarantineItemView, AppError> {
    let db = lock_db(&state)?;
    quarantine_file(
        &db,
        &state.database_path,
        &request.path,
        &request.reason,
        None,
        request.confirmed,
    )
}

#[tauri::command(async)]
pub fn verify_quarantine_item(
    state: State<AppState>,
    request: QuarantineIdRequest,
) -> Result<QuarantineItemView, AppError> {
    let db = lock_db(&state)?;
    verify_item_integrity(&db, &state.database_path, &request.id)
}

#[tauri::command(async)]
pub fn restore_quarantine_item(
    state: State<AppState>,
    request: QuarantineItemRequest,
) -> Result<QuarantineItemView, AppError> {
    let db = lock_db(&state)?;
    restore_item(
        &db,
        &state.database_path,
        &request.id,
        request.confirmed,
        request.overwrite,
    )
}

#[tauri::command(async)]
pub fn delete_quarantine_item(
    state: State<AppState>,
    request: QuarantineItemRequest,
) -> Result<QuarantineItemView, AppError> {
    let db = lock_db(&state)?;
    delete_item(&db, &state.database_path, &request.id, request.confirmed)
}

#[tauri::command(async)]
pub fn get_cleanup_categories() -> Vec<CleanupCategoryPreview> {
    empty_categories()
}

#[tauri::command(async)]
pub fn preview_cleanup_directory(
    state: State<AppState>,
    request: PreviewCleanupRequest,
) -> Result<CleanupPreview, AppError> {
    let db = lock_db(&state)?;
    preview_cleanup(&db, &state.database_path, &request.root)
}

#[tauri::command(async)]
pub fn execute_cleanup_preview(
    state: State<AppState>,
    request: ExecuteCleanupRequest,
) -> Result<CleanupResult, AppError> {
    let db = lock_db(&state)?;
    execute_cleanup(
        &db,
        &state.database_path,
        &request.preview_id,
        &request.confirmed_paths,
        request.confirmed,
    )
}

fn lock_db(state: &AppState) -> Result<std::sync::MutexGuard<'_, ryvexel_db::Database>, AppError> {
    state
        .db
        .lock()
        .map_err(|_| AppError::new("INTERNAL", "The database lock is poisoned.", None))
}
