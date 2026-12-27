use crate::errors::{AppError, AppResult};

const SERVICE_NAME: &str = "com.ledgerdesk.app";
const TOKEN_ACCOUNT: &str = "sync_api_token";
const AI_KEY_ACCOUNT: &str = "snap_ai_api_key";

#[cfg(not(target_os = "android"))]
mod platform {
    use keyring::Entry;

    use crate::errors::{AppError, AppResult};

    use super::SERVICE_NAME;

    fn entry(account: &str) -> AppResult<Entry> {
        Entry::new(SERVICE_NAME, account).map_err(|e| AppError::Keyring(e.to_string()))
    }

    pub fn set_secret(account: &str, value: &str) -> AppResult<()> {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return Err(AppError::Validation("Secret value cannot be empty".into()));
        }
        entry(account)?
            .set_password(trimmed)
            .map_err(|e| AppError::Keyring(e.to_string()))
    }

    pub fn get_secret(account: &str) -> AppResult<Option<String>> {
        match entry(account)?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(AppError::Keyring(e.to_string())),
        }
    }

    pub fn delete_secret(account: &str) -> AppResult<()> {
        match entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(AppError::Keyring(e.to_string())),
        }
    }
}

/// On Android, secrets MUST live in Android Keystore / EncryptedSharedPreferences
/// (wired via a Kotlin Tauri plugin bridge in `gen/android`). Never fall back to
/// plaintext SQLite or web storage.
#[cfg(target_os = "android")]
mod platform {
    use crate::errors::{AppError, AppResult};

    pub fn set_secret(_account: &str, _value: &str) -> AppResult<()> {
        Err(AppError::Keyring(
            "Android Keystore bridge not initialized on this build. Connect the EncryptedSharedPreferences plugin to store secrets securely.".into(),
        ))
    }

    pub fn get_secret(_account: &str) -> AppResult<Option<String>> {
        Ok(None)
    }

    pub fn delete_secret(_account: &str) -> AppResult<()> {
        Ok(())
    }
}

pub fn store_sync_token(token: &str) -> AppResult<()> {
    platform::set_secret(TOKEN_ACCOUNT, token)
}

pub fn get_sync_token() -> AppResult<Option<String>> {
    platform::get_secret(TOKEN_ACCOUNT)
}

pub fn delete_sync_token() -> AppResult<()> {
    platform::delete_secret(TOKEN_ACCOUNT)
}

pub fn store_ai_api_key(key: &str) -> AppResult<()> {
    let trimmed = key.trim();
    if trimmed.len() < 12 {
        return Err(AppError::Validation(
            "AI API key looks too short to be valid".into(),
        ));
    }
    platform::set_secret(AI_KEY_ACCOUNT, trimmed)
}

pub fn get_ai_api_key() -> AppResult<Option<String>> {
    platform::get_secret(AI_KEY_ACCOUNT)
}

pub fn delete_ai_api_key() -> AppResult<()> {
    platform::delete_secret(AI_KEY_ACCOUNT)
}
