use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use url::Url;

const MAX_RULES: usize = 128;
const MAX_FILE_BYTES: u64 = 64 * 1024;

include!("browser_rules_ui_preferences.rs");

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BrowserExclusions {
    pub factory_address_patterns_applied: bool,
    pub factory_capture_types_applied: bool,
    pub factory_jxl_applied: bool,
    pub factory_webp_applied: bool,
    pub excluded_hosts: Vec<String>,
    pub excluded_url_patterns: Vec<String>,
    pub excluded_extensions: Vec<String>,
    pub file_extensions: Vec<String>,
    pub media_extensions: Vec<String>,
    pub minimum_size_mb: u32,
    pub auto_capture: bool,
    pub capture_files: bool,
    pub capture_media: bool,
    pub suppress_cancel_warning: bool,
}

impl Default for BrowserExclusions {
    fn default() -> Self {
        Self {
            factory_address_patterns_applied: false,
            factory_capture_types_applied: false,
            factory_jxl_applied: false,
            factory_webp_applied: false,
            excluded_hosts: default_excluded_hosts(),
            excluded_url_patterns: Vec::new(),
            excluded_extensions: Vec::new(),
            file_extensions: default_file_extensions(),
            media_extensions: default_media_extensions(),
            minimum_size_mb: 0,
            auto_capture: true,
            capture_files: true,
            capture_media: true,
            suppress_cancel_warning: false,
        }
    }
}

include!("browser_rules_special_keys.rs");

pub fn default_file_extensions() -> Vec<String> {
    "3gp 7z aac ace aif apk arj asf avi bin bz2 doc docx epub exe flac gz gzip img iso jpeg jpg jxl lzh m4a m4v mkv mov mp3 mp4 mpa mpe mpeg mpg msi msu ogg ogv pdf plj png pps ppt pptx qt r0* r1* ra rar rm rmvb sea sit sitx tar tif tiff wav webm webp wma wmv xls xlsx xz z zip"
        .split_whitespace().map(str::to_owned).collect()
}

pub fn default_excluded_hosts() -> Vec<String> {
    "*.update.microsoft.com download.windowsupdate.com *.download.windowsupdate.com siteseal.thawte.com ecom.cimetz.com *.voice2page.com"
        .split_whitespace().map(str::to_owned).collect()
}

fn valid_file_extension(value: &str) -> bool {
    matches!(value.to_ascii_lowercase().as_str(), "r0*" | "r1*")
        || (!value.is_empty()
            && value.len() <= 16
            && value.bytes().all(|b| b.is_ascii_alphanumeric()))
}

pub fn default_media_extensions() -> Vec<String> {
    "mp4 m4v webm ogv ogg mp3 m4a aac wav flac opus"
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

fn config_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if exe.with_file_name("portable.flag").is_file() {
            return exe.with_file_name("Data");
        }
    }
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("FluxoDM-Chat")
}

pub fn rules_path() -> PathBuf {
    config_dir().join("browser-exclusions.json")
}

fn read_from(path: &Path) -> BrowserExclusions {
    let Ok(metadata) = std::fs::metadata(path) else {
        return BrowserExclusions::default();
    };
    if metadata.len() > MAX_FILE_BYTES {
        return BrowserExclusions::default();
    }
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<BrowserExclusions>(&bytes).ok())
        .map(sanitize)
        .unwrap_or_default()
}

include!("browser_rules_validation.rs");

include!("browser_rules_migration.rs");

include!("browser_rules_storage.rs");

include!("browser_rules_matching.rs");

include!("browser_rules_tests.rs");
