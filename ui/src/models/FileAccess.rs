use std::path::PathBuf;

pub enum FileAccess {
    #[cfg(feature = "desktop")]
    Native,
    Folder(PathBuf),
}
