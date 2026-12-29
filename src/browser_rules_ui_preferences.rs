#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BrowserUiPreferences {
    pub context_download_link: bool,
    pub panels: PanelPreferences,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PanelPreferences {
    pub media_enabled: bool,
    pub media_compact: bool,
    pub links_enabled: bool,
    pub links_compact: bool,
    pub formats: String,
    pub minimum_kb: u32,
    pub excluded_sites: String,
    pub link_sites: String,
}

impl Default for PanelPreferences {
    fn default() -> Self {
        Self {
            media_enabled: true,
            media_compact: false,
            links_enabled: true,
            links_compact: false,
            formats: "mp4 webm m4v ogv mp3 m4a aac wav ogg flac opus".into(),
            minimum_kb: 0,
            excluded_sites: String::new(),
            link_sites: String::new(),
        }
    }
}

impl Default for BrowserUiPreferences {
    fn default() -> Self {
        Self {
            context_download_link: true,
            panels: PanelPreferences::default(),
        }
    }
}

pub fn browser_ui_preferences_path() -> PathBuf {
    config_dir().join("browser-ui-preferences.json")
}

pub fn read_browser_ui_preferences() -> BrowserUiPreferences {
    read_browser_ui_preferences_from(&browser_ui_preferences_path())
}

fn read_browser_ui_preferences_from(path: &Path) -> BrowserUiPreferences {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<BrowserUiPreferences>(&bytes).ok())
        .unwrap_or_default()
}

pub fn write_browser_ui_preferences(prefs: BrowserUiPreferences) -> std::io::Result<()> {
    write_browser_ui_preferences_to(&browser_ui_preferences_path(), prefs)
}

fn write_browser_ui_preferences_to(
    path: &Path,
    prefs: BrowserUiPreferences,
) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec(&prefs).map_err(std::io::Error::other)?;
    std::fs::write(path, bytes)
}
