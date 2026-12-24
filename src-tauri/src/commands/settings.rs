use ryvexel_db::{AppSettings, SettingsPatch};
use tauri::State;

use crate::error::AppError;
use crate::state::AppState;

const MAX_PATCH_JSON: usize = 4_096;

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> Result<AppSettings, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("INTERNAL", "The database lock is poisoned.", None))?;
    Ok(db.get_settings()?)
}

#[tauri::command]
pub fn update_settings(state: State<AppState>, patch: SettingsPatch) -> Result<AppSettings, AppError> {
    let encoded = serde_json::to_string(&serde_json::json!({
        "loadMode": patch.load_mode,
        "historySessionLimit": patch.history_session_limit,
        "historyMaxAgeDays": patch.history_max_age_days,
        "hideStoreBlock": patch.hide_store_block,
        "uiLanguage": patch.ui_language,
    }))
    .map_err(|err| AppError::new("INVALID_ARGUMENT", "Settings payload could not be read.", Some(err.to_string())))?;
    if encoded.len() > MAX_PATCH_JSON {
        return Err(AppError::invalid_argument(
            "Settings payload is larger than the allowed size.",
        ));
    }
    if let Some(mode) = &patch.load_mode {
        if mode.len() > 32 || mode.chars().any(|ch| ch.is_control()) {
            return Err(AppError::invalid_argument("loadMode is not valid."));
        }
    }
    if let Some(lang) = &patch.ui_language {
        if lang != "ru" && lang != "en" {
            return Err(AppError::invalid_argument(
                "uiLanguage must be ru or en.",
            ));
        }
    }

    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("INTERNAL", "The database lock is poisoned.", None))?;
    Ok(db.update_settings(patch)?)
}
