use keyring::Entry;

use crate::errors::{AppError, AppResult};

const SERVICE_NAME: &str = "com.ledgerdesk.app";
const TOKEN_ACCOUNT: &str = "sync_api_token";

fn token_entry() -> AppResult<Entry> {
    Entry::new(SERVICE_NAME, TOKEN_ACCOUNT).map_err(|e| AppError::Keyring(e.to_string()))
}

pub fn store_sync_token(token: &str) -> AppResult<()> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("API token cannot be empty".into()));
    }
    token_entry()?
        .set_password(trimmed)
        .map_err(|e| AppError::Keyring(e.to_string()))
}

pub fn get_sync_token() -> AppResult<Option<String>> {
    match token_entry()?.get_password() {
        Ok(secret) => Ok(Some(secret)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(AppError::Keyring(e.to_string())),
    }
}

pub fn delete_sync_token() -> AppResult<()> {
    match token_entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(AppError::Keyring(e.to_string())),
    }
}
