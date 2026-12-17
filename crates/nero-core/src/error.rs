use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("خطای پایگاه داده: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("خطای پردازش JSON: {0}")]
    Json(#[from] serde_json::Error),

    #[error("مورد درخواستی یافت نشد: {0}")]
    NotFound(String),

    #[error("ورودی نامعتبر: {0}")]
    Validation(String),

    #[error("عدم دسترسی: {0}")]
    Forbidden(String),

    #[error("تعارض داده: {0}")]
    Conflict(String),

    #[error("خطای داخلی: {0}")]
    Internal(String),
}

pub type CoreResult<T> = Result<T, CoreError>;
