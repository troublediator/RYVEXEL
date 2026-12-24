use serde::{Deserialize, Serialize};

use crate::error::DbError;

pub const DEFAULT_LOAD_MODE: &str = "balanced";
pub const DEFAULT_HISTORY_SESSION_LIMIT: i64 = 50;
pub const DEFAULT_HISTORY_MAX_AGE_DAYS: i64 = 90;
pub const DEFAULT_HIDE_STORE_BLOCK: bool = true;
/// Default UI language when no prior locale setting exists.
/// Chosen as Russian for the product owner; not taken from the OS.
pub const DEFAULT_UI_LANGUAGE: &str = "ru";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub load_mode: String,
    pub history_session_limit: i64,
    pub history_max_age_days: i64,
    pub hide_store_block: bool,
    pub ui_language: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            load_mode: DEFAULT_LOAD_MODE.to_string(),
            history_session_limit: DEFAULT_HISTORY_SESSION_LIMIT,
            history_max_age_days: DEFAULT_HISTORY_MAX_AGE_DAYS,
            hide_store_block: DEFAULT_HIDE_STORE_BLOCK,
            ui_language: DEFAULT_UI_LANGUAGE.to_string(),
        }
    }
}

impl AppSettings {
    pub fn validate(&self) -> Result<(), DbError> {
        match self.load_mode.as_str() {
            "low" | "balanced" | "performance" => {}
            other => {
                return Err(DbError::InvalidSettings(format!(
                    "loadMode must be low, balanced, or performance, got {other}"
                )));
            }
        }
        match self.ui_language.as_str() {
            "ru" | "en" => {}
            other => {
                return Err(DbError::InvalidSettings(format!(
                    "uiLanguage must be ru or en, got {other}"
                )));
            }
        }
        if !(1..=10_000).contains(&self.history_session_limit) {
            return Err(DbError::InvalidSettings(
                "historySessionLimit must be between 1 and 10000".into(),
            ));
        }
        if !(1..=3650).contains(&self.history_max_age_days) {
            return Err(DbError::InvalidSettings(
                "historyMaxAgeDays must be between 1 and 3650".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    pub load_mode: Option<String>,
    pub history_session_limit: Option<i64>,
    pub history_max_age_days: Option<i64>,
    pub hide_store_block: Option<bool>,
    pub ui_language: Option<String>,
}

impl SettingsPatch {
    pub fn apply(self, current: &AppSettings) -> Result<AppSettings, DbError> {
        let next = AppSettings {
            load_mode: self.load_mode.unwrap_or_else(|| current.load_mode.clone()),
            history_session_limit: self
                .history_session_limit
                .unwrap_or(current.history_session_limit),
            history_max_age_days: self
                .history_max_age_days
                .unwrap_or(current.history_max_age_days),
            hide_store_block: self.hide_store_block.unwrap_or(current.hide_store_block),
            ui_language: self
                .ui_language
                .unwrap_or_else(|| current.ui_language.clone()),
        };
        next.validate()?;
        Ok(next)
    }
}
