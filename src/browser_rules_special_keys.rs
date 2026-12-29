#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpecialKeySettings {
    pub enabled: bool,
    pub alt: bool,
    pub shift: bool,
    pub ctrl: bool,
    pub delete: bool,
    pub force_enabled: bool,
    pub force_alt: bool,
    pub force_shift: bool,
    pub force_ctrl: bool,
    pub force_insert: bool,
    pub force_right_click: bool,
    pub force_downloads_only: bool,
}
impl Default for SpecialKeySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            alt: false,
            shift: false,
            ctrl: false,
            delete: true,
            force_enabled: false,
            force_alt: false,
            force_shift: false,
            force_ctrl: false,
            force_insert: true,
            force_right_click: false,
            force_downloads_only: true,
        }
    }
}
impl SpecialKeySettings {
    pub fn selected_keys(&self) -> Vec<&'static str> {
        let mut keys = Vec::new();
        if self.alt {
            keys.push("Alt");
        }
        if self.shift {
            keys.push("Shift");
        }
        if self.ctrl {
            keys.push("Ctrl");
        }
        if self.delete {
            keys.push("Del");
        }
        keys
    }
    pub fn selected_force_keys(&self) -> Vec<&'static str> {
        let mut keys = Vec::new();
        if self.force_alt {
            keys.push("Alt");
        }
        if self.force_shift {
            keys.push("Shift");
        }
        if self.force_ctrl {
            keys.push("Ctrl");
        }
        if self.force_insert {
            keys.push("Ins");
        }
        keys
    }
}
pub fn special_key_settings_path() -> PathBuf {
    config_dir().join("special-key-settings.json")
}
pub fn read_special_key_settings() -> SpecialKeySettings {
    std::fs::read(special_key_settings_path())
        .ok()
        .and_then(|bytes| serde_json::from_slice::<SpecialKeySettings>(&bytes).ok())
        .unwrap_or_default()
}
pub fn write_special_key_settings(settings: &SpecialKeySettings) -> std::io::Result<()> {
    let path = special_key_settings_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec(settings).map_err(std::io::Error::other)?;
    std::fs::write(path, bytes)
}
