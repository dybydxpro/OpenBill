pub struct DeviceSettings;

impl DeviceSettings {
    pub const SQL: &'static str = "(key LIKE 'device.%' OR key LIKE 'folder.%')";

    pub fn contains(key: &str) -> bool {
        key.starts_with("device.") || key.starts_with("folder.")
    }
}
