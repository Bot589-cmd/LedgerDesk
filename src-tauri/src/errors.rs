use serde::Serialize;
use thiserror::Error;

/// Structured error enum returned across the Tauri IPC boundary.
/// Serializes as `{ "code": "...", "message": "...", "details": ... }`.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("Insufficient stock for {sku}: requested {requested}, available {available}")]
    InsufficientStock {
        sku: String,
        requested: f64,
        available: f64,
    },

    #[error("Credit limit exceeded for {customer}: limit {limit:.2}, projected {projected:.2}")]
    CreditLimitExceeded {
        customer: String,
        limit: f64,
        projected: f64,
    },

    #[error("Not found: {entity} ({id})")]
    NotFound { entity: String, id: String },

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Conflict detected on {entity} ({id}): {reason}")]
    Conflict {
        entity: String,
        id: String,
        reason: String,
    },

    #[error("Keyring error: {0}")]
    Keyring(String),

    #[error("PDF generation error: {0}")]
    Pdf(String),

    #[error("Printer error: {0}")]
    Printer(String),

    #[error("Export error: {0}")]
    Export(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Network/Sync error: {0}")]
    Network(String),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Internal lock poisoned")]
    LockPoisoned,
}

#[derive(Debug, Serialize)]
pub struct SerializedError {
    pub code: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let (code, details) = match self {
            AppError::Database(_) => ("DB_ERROR", None),
            AppError::InsufficientStock {
                sku,
                requested,
                available,
            } => (
                "INSUFFICIENT_STOCK",
                Some(serde_json::json!({
                    "sku": sku,
                    "requested": requested,
                    "available": available
                })),
            ),
            AppError::CreditLimitExceeded {
                customer,
                limit,
                projected,
            } => (
                "CREDIT_LIMIT_EXCEEDED",
                Some(serde_json::json!({
                    "customer": customer,
                    "limit": limit,
                    "projected": projected
                })),
            ),
            AppError::NotFound { entity, id } => (
                "NOT_FOUND",
                Some(serde_json::json!({ "entity": entity, "id": id })),
            ),
            AppError::Validation(_) => ("VALIDATION_ERROR", None),
            AppError::Conflict { entity, id, reason } => (
                "SYNC_CONFLICT",
                Some(serde_json::json!({
                    "entity": entity,
                    "id": id,
                    "reason": reason
                })),
            ),
            AppError::Keyring(_) => ("KEYRING_ERROR", None),
            AppError::Pdf(_) => ("PDF_ERROR", None),
            AppError::Printer(_) => ("PRINTER_ERROR", None),
            AppError::Export(_) => ("EXPORT_ERROR", None),
            AppError::Io(_) => ("IO_ERROR", None),
            AppError::Network(_) => ("SYNC_NETWORK_ERROR", None),
            AppError::Serialization(_) => ("SERIALIZATION_ERROR", None),
            AppError::LockPoisoned => ("LOCK_POISONED", None),
        };

        SerializedError {
            code,
            message: self.to_string(),
            details,
        }
        .serialize(serializer)
    }
}

pub type AppResult<T> = Result<T, AppError>;
