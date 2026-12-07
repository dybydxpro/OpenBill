use crate::models::SystemFileResult;

pub type SystemFileDone = Box<dyn FnOnce(SystemFileResult) + Send>;

pub struct SystemFiles {
    pub open: fn(mime_types: &[&str], done: SystemFileDone),
    pub save: fn(file_name: &str, mime_type: &str, bytes: &[u8], done: SystemFileDone),
}
