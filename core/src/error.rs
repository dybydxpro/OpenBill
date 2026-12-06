use thiserror::Error;

/// Every failure the core can report to a front-end.
///
/// `Validation` and `Auth` messages are written for end users and can be shown
/// as-is; the other variants wrap lower-level failures.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("{0}")]
    Validation(String),

    /// One or more form fields are invalid. Front-ends show each message next
    /// to its field; as text, this is the first message.
    #[error("{}", .0.first().map_or("Check the highlighted fields.", |e| e.message.as_str()))]
    Fields(Vec<FieldError>),

    #[error("{0}")]
    Auth(String),

    #[error("Too many failed attempts. Try again in {0} seconds.")]
    LockedOut(i64),

    #[error("{0} not found")]
    NotFound(&'static str),

    #[error("Database error: {0}")]
    Db(#[from] rusqlite::Error),

    #[error("File error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Invalid template XML: {0}")]
    Xml(String),

    #[error("Data error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Backup archive error: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[error("PDF error: {0}")]
    Pdf(String),

    #[error("Security error: {0}")]
    Crypto(String),

    /// Talking to an online service failed; the text is for end users.
    #[error("{0}")]
    Network(String),
}

pub type Result<T> = std::result::Result<T, CoreError>;

pub(crate) fn invalid<T>(msg: impl Into<String>) -> Result<T> {
    Err(CoreError::Validation(msg.into()))
}

/// A problem with one form field, written for the end user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldError {
    /// Which field, as a short key such as `"email"` or `"item-2-quantity"`.
    pub field: String,
    pub message: String,
}

/// Collects every field problem of a form, so all of them can be shown at
/// once instead of only the first.
#[derive(Debug, Default)]
pub struct FieldErrors(Vec<FieldError>);

impl FieldErrors {
    /// Records a problem. Only the first one per field is kept.
    pub fn add(&mut self, field: impl Into<String>, message: impl Into<String>) {
        let field = field.into();
        if !self.has(&field) {
            self.0.push(FieldError {
                field,
                message: message.into(),
            });
        }
    }

    /// Keeps the value of `result`, or records its message against `field`.
    pub fn check<T>(&mut self, field: &str, result: Result<T>) -> Option<T> {
        match result {
            Ok(v) => Some(v),
            Err(e) => {
                self.add(field, e.to_string());
                None
            }
        }
    }

    pub fn has(&self, field: &str) -> bool {
        self.0.iter().any(|e| e.field == field)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// `Ok` when nothing was recorded, otherwise `CoreError::Fields`.
    pub fn finish(self) -> Result<()> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(CoreError::Fields(self.0))
        }
    }

    /// Adds the problems of another check, with `map` applied to each field
    /// key. Any other error becomes a form-level problem (empty field key).
    pub fn extend_from(&mut self, error: CoreError, map: impl Fn(&str) -> String) {
        match error {
            CoreError::Fields(list) => {
                for e in list {
                    self.add(map(&e.field), e.message);
                }
            }
            other => self.add("", other.to_string()),
        }
    }
}
