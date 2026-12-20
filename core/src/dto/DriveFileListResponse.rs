use serde::Deserialize;

use crate::dto::DriveFileResponse;

#[derive(Deserialize)]
pub(crate) struct DriveFileListResponse {
    #[serde(default)]
    pub(crate) files: Vec<DriveFileResponse>,
}
