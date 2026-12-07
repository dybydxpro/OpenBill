use crate::libraries::{CoreError, FieldError, Result};

#[derive(Debug, Default)]
pub struct FieldErrors(Vec<FieldError>);

impl FieldErrors {
    pub fn add(&mut self, field: impl Into<String>, message: impl Into<String>) {
        let field = field.into();
        if !self.has(&field) {
            self.0.push(FieldError {
                field,
                message: message.into(),
            });
        }
    }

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

    pub fn finish(self) -> Result<()> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(CoreError::Fields(self.0))
        }
    }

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
