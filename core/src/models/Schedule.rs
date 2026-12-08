use crate::models::Frequency;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    pub frequency: Frequency,
    pub to_folder: bool,
    pub folder: String,
    pub to_drive: bool,
    pub keep: u32,
}

impl Schedule {
    pub const DEFAULT_KEEP: u32 = 10;
}

impl Default for Schedule {
    fn default() -> Self {
        Self {
            frequency: Frequency::Off,
            to_folder: false,
            folder: String::new(),
            to_drive: false,
            keep: Self::DEFAULT_KEEP,
        }
    }
}
