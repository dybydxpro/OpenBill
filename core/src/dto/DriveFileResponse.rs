use serde::Deserialize;

#[derive(Deserialize)]
pub(crate) struct DriveFileResponse {
    pub(crate) id: String,
    #[serde(default)]
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) size: Option<String>,
    #[serde(default, rename = "createdTime")]
    pub(crate) created_time: String,
}
