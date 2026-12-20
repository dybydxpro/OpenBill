use std::path::{Path, PathBuf};

pub struct PublicDownloads {
    pub dir: PathBuf,
    pub has_access: fn() -> bool,
    pub request_access: fn(),
}

impl PublicDownloads {
    pub(crate) fn usable(&self) -> Option<&Path> {
        (self.has_access)().then_some(self.dir.as_path())
    }
}
