use crate::dto::DriveFileResponse;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveFile {
    pub id: String,
    pub name: String,
    pub size: u64,
    pub created_time: String,
}

impl DriveFile {
    pub(crate) fn from_response(f: DriveFileResponse) -> Self {
        Self {
            id: f.id,
            name: f.name,
            size: f.size.and_then(|s| s.parse().ok()).unwrap_or(0),
            created_time: f.created_time,
        }
    }
}
