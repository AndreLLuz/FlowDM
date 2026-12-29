use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use url::Url;

const MAX_RULES: usize = 128;
const MAX_FILE_BYTES: u64 = 64 * 1024;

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

fn clean_extensions(values: Vec<String>) -> Vec<String> {
    values
        .into_iter()
        .map(|value| value.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|value| {
            !value.is_empty()
                && value.len() <= 16
                && value.bytes().all(|b| b.is_ascii_alphanumeric())
        })
        .take(MAX_RULES)
        .collect()
}

fn sanitize(mut rules: BrowserExclusions) -> BrowserExclusions {
    rules.excluded_hosts = rules
        .excluded_hosts
        .into_iter()
        .map(|host| host.trim().trim_end_matches('.').to_ascii_lowercase())
        .filter(|host| !host.is_empty() && host.len() <= 253 && !host.chars().any(char::is_control))
        .take(MAX_RULES)
        .collect();
    rules.excluded_url_patterns = rules
        .excluded_url_patterns
        .into_iter()
        .map(|pattern| pattern.trim().to_owned())
        .filter(|pattern| {
            !pattern.is_empty() && pattern.len() <= 8192 && !pattern.chars().any(char::is_control)
        })
        .take(MAX_RULES)
        .collect();
    rules.excluded_extensions = clean_extensions(rules.excluded_extensions);
    rules.file_extensions = rules
        .file_extensions
        .into_iter()
        .map(|value| value.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|value| valid_file_extension(value))
        .take(MAX_RULES)
        .collect();
    rules.file_extensions.sort();
    rules.file_extensions.dedup();
    rules.media_extensions = clean_extensions(rules.media_extensions);
    rules.minimum_size_mb = rules.minimum_size_mb.min(1_000_000);
    rules
}

pub fn validate_capture_rules(rules: &BrowserExclusions) -> Result<(), &'static str> {
    if rules.minimum_size_mb > 1_000_000 {
        return Err("minimum_size_mb fora do limite");
    }
    if rules.excluded_hosts.len() > MAX_RULES
        || rules.excluded_url_patterns.len() > MAX_RULES
        || rules.excluded_extensions.len() > MAX_RULES
        || rules.file_extensions.len() > MAX_RULES
        || rules.media_extensions.len() > MAX_RULES
    {
        return Err("lista de regras longa demais");
    }
    for host in &rules.excluded_hosts {
        if host.is_empty() || host.len() > 253 || host.chars().any(char::is_control) {
            return Err("dominio invalido");
        }
        let domain = host.strip_prefix("*.").unwrap_or(host);
        if domain.is_empty() || domain.contains('*') {
            return Err("dominio invalido");
        }
        let Ok(parsed) = Url::parse(&format!("https://{domain}/")) else {
            return Err("dominio invalido");
        };
        if parsed.host_str().is_none()
            || parsed.host_str().is_some_and(|host| {
                !host
                    .trim_end_matches('.')
                    .eq_ignore_ascii_case(domain.trim_end_matches('.'))
            })
            || !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.path() != "/"
            || parsed.query().is_some()
            || parsed.fragment().is_some()
        {
            return Err("dominio invalido");
        }
    }
    for pattern in &rules.excluded_url_patterns {
        validate_address_pattern(pattern)?;
    }
    if rules
        .file_extensions
        .iter()
        .any(|ext| !valid_file_extension(ext))
    {
        return Err("extensao invalida");
    }
    for list in [&rules.excluded_extensions, &rules.media_extensions] {
        if list.iter().any(|ext| {
            ext.is_empty() || ext.len() > 16 || !ext.bytes().all(|b| b.is_ascii_alphanumeric())
        }) {
            return Err("extensao invalida");
        }
    }
    Ok(())
}

pub fn validate_address_pattern(pattern: &str) -> Result<(), &'static str> {
    let invalid = "padrao de URL invalido";
    if pattern.len() > 8192
        || pattern
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return Err(invalid);
    }
    let rest = pattern
        .strip_prefix("https://")
        .or_else(|| pattern.strip_prefix("http://"))
        .ok_or(invalid)?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') || !authority.chars().any(|c| c.is_ascii_alphanumeric()) {
        return Err(invalid);
    }
    let parsed = Url::parse(&pattern.replace('*', "x")).map_err(|_| invalid)?;
    if parsed.host_str().is_none() || !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(invalid);
    }
    Ok(())
}

fn address_pattern_matches(pattern: &str, value: &str) -> bool {
    if pattern.len() > 8192 || value.len() > 8192 {
        return false;
    }
    let Some((first, rest)) = pattern.split_once('*') else {
        return pattern == value;
    };
    let Some(value) = value.strip_prefix(first) else {
        return false;
    };
    let (middle, last) = rest.rsplit_once('*').unwrap_or(("", rest));
    let Some(mut remaining) = value.strip_suffix(last) else {
        return false;
    };
    for part in middle.split('*').filter(|p| !p.is_empty()) {
        let Some(index) = remaining.find(part) else {
            return false;
        };
        remaining = &remaining[index + part.len()..];
    }
    true
}

pub fn read() -> BrowserExclusions {
    read_from(&rules_path())
}

pub fn read_for_host() -> std::io::Result<(BrowserExclusions, bool)> {
    read_or_seed_at(&rules_path())
}

fn factory_address_patterns() -> Vec<String> {
    [
        "http://*.akamaihd.net/*.mp3",
        "http://*.akamaihd.net/*.zip",
        "http://*.appspot.com/*/audio/*.mp3",
        "http://*.appspot.com/*/Sounds/*",
        "http://*.ask.com/*toolbar/*config*.zip",
        "http://*.cloudfront.net/game/*/res/*.bin",
        "http://*.cloudfront.net/game/*/res/*.zip",
        "http://*.cox.com/*.gz",
        "http://*.download.windowsupdate.com/*",
        "http://*.farmville.com/*.gz",
        "http://*.farmville.com/*/sounds/*.mp3",
        "http://*.gstatic.com/*/sounds/*.mp3",
        "http://*.meebo.com/*skin/*/sound/*.mp3",
        "http://*.skyrock.com/*.img",
        "http://*.skyrock.net/*.img",
        "http://*.teletalk.com.bd/admitcard/card.php",
        "http://*.vk.com/*.zip",
        "http://*.vkontakte.ru/*.zip",
        "http://*.wikifortio.com/node-fs/upload/*",
        "http://*.zgncdn.com/*.gz",
        "http://*.zgncdn.com/*.mp3",
        "http://*.zgncdn.com/*.z",
        "http://*.zynga.com/*.mp3",
        "http://6rbmasr.egyptany.net/*.ram",
        "http://aa.voice2page.com/*",
        "http://ad.*.com/st?ad_type=*",
        "http://ad.*.net/st?ad_type=*",
        "http://ad.yieldmanager.com/st?*",
        "http://ak.imgfarm.com/images/download/spokesperson/html5/audio/*.mp3",
        "http://api.browser.ya.ru/configs/all_zip?*",
        "http://assets.*.zynga.com/*.zip",
        "http://ccbar.ask.com/images/*.bin",
        "http://cdmdownload.adobe.com/firefox/*primetime*.zip",
        "http://cdn.engine.*/pu.pdf",
        "http://ciscobinary.openh264.org/*.zip",
        "http://counters.gigya.com/wildfire/counters/*=.tif",
        "http://dar.youknowbest.com/Resources/*.img",
        "http://get*.opera.com/pub/opera/*/autoupdate/*.exe",
        "http://get*.opera.com/pub/opera/*/autoupdate/*.msi",
        "http://get.geo.opera.com/res/servicefiles/*.zip",
        "http://images.apple.com/*/*.mov",
        "http://img.imgsmail.ru/*/message.bin",
        "http://img.tfd.com/hm/mp3/*.mp3",
        "http://imgfarm.com/images/*.bin",
        "http://mail.yimg.com/*/i/us/pim/*.mp3",
        "http://movies.apple.com/*/*.mov",
        "http://msedge.b.tlu.dl.delivery.mp.microsoft.com/filestreamingservice/files/*",
        "http://o.aolcdn.com/cdn.webmail.aol.com/*/aol/*/sounds/*.mp3",
        "http://quickaccess-dl.maxthon.com/quickaccess_*.dat*",
        "http://static.ak.fbcdn.net/*.mp3",
        "http://static.ak.fbcdn.net/*.ogg",
        "http://static.playfish.com/game/*.bin",
        "http://statics.verycd.com/javascripts/*.js.r*",
        "http://toolbar.live.com/static/sm/*.bin",
        "http://village*.amazonaws.com/static/sound/*.mp3",
        "http://widget*.meebo.com/*.mp3",
        "http://www.6rb.com/*.ram",
        "http://www.6rbtop.com/library/resources/*.ram",
        "http://www.cbox.ws/box/click*.wav",
        "http://www.nseries.com/nseries/*.mp3",
        "http://www.slimjetbrowser.com/release/*_console.exe",
        "http://www.sonyericsson.com/origin/images/content/*.exe",
        "http://x.myspacecdn.com/modules/webim/static/audio/*.mp3",
        "https://*.akamaihd.net/*.gz",
        "https://*.akamaihd.net/*.mp3",
        "https://*.gstatic.com/*/sounds/*.mp3",
        "https://*.gvt1.com/edgedl/widevine-cdm/*win*.zip?*",
        "https://*.nic.in/*/*/*.aspx",
        "https://*.nic.in/*/*/*.php",
        "https://ak.imgfarm.com/images/download/spokesperson/html5/audio/*.mp3",
        "https://cdmdownload.adobe.com/firefox/*primetime*.zip",
        "https://cdn.thegameawards.com/frontend/video/tga*.mp4",
        "https://compiles.overleaf.com/project/*/output/output.pdf?*",
        "https://fpdownload.macromedia.com/get/*.z",
        "https://i3j3u3u9.ssl.hwcdn.net/common/sounds/interval.mp3",
        "https://img6.wsimg.com/serpimg/img/solutionsimg/*.mp4",
        "https://lookaside.fbsbx.com/file/*.pdf?token=*",
        "https://pc.xuexi.cn/points/study-login/asset/*.mp3",
        "https://redirector.gvt1.com/edgedl/widevine-cdm/*.zip",
        "https://sso-f.orange.fr/omoi_erb/facture/v1.0/pdf?*",
        "https://swx.cdn.skype.com/assets/*/audio/*.m4a",
        "https://swx.cdn.skype.com/assets/*/audio/*.ogg",
        "https://web.whatsapp.com/res/*.mp3",
        "https://www.bing.com/api/shopping/v1/ux/images/autoApply/*.mp4",
        "https://www.syssel.net/hoefs/software_count.php",
        "https://www.youtube.com/s/search/audio/*.mp3",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

fn factory_rules() -> BrowserExclusions {
    BrowserExclusions {
        factory_address_patterns_applied: true,
        factory_capture_types_applied: true,
        factory_jxl_applied: true,
        factory_webp_applied: true,
        excluded_url_patterns: factory_address_patterns(),
        ..BrowserExclusions::default()
    }
}

fn read_or_seed_at(path: &Path) -> std::io::Result<(BrowserExclusions, bool)> {
    let (rules, exists) = read_validated_from(path)?;
    if exists
        && rules.factory_address_patterns_applied
        && rules.factory_capture_types_applied
        && rules.factory_jxl_applied
        && rules.factory_webp_applied
    {
        return Ok((rules, true));
    }

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let _lock = RuleWriteLock::acquire(path)?;
    let (mut rules, exists) = read_validated_from(path)?;
    if exists
        && rules.factory_address_patterns_applied
        && rules.factory_capture_types_applied
        && rules.factory_jxl_applied
        && rules.factory_webp_applied
    {
        return Ok((rules, true));
    }

    let seeded = if exists {
        if !rules.factory_address_patterns_applied {
            let mut seen = std::collections::HashSet::new();
            rules
                .excluded_url_patterns
                .retain(|pattern| seen.insert(pattern.clone()));
            for pattern in factory_address_patterns() {
                if seen.insert(pattern.clone()) {
                    rules.excluded_url_patterns.push(pattern);
                }
            }
            rules.factory_address_patterns_applied = true;
        }
        if !rules.factory_capture_types_applied {
            rules.file_extensions =
                merge_factory_list(default_file_extensions(), rules.file_extensions);
            rules.excluded_hosts =
                merge_factory_list(default_excluded_hosts(), rules.excluded_hosts);
            rules.factory_capture_types_applied = true;
        }
        if !rules.factory_jxl_applied {
            rules.file_extensions =
                merge_factory_list(vec!["jxl".to_owned()], rules.file_extensions);
            rules.factory_jxl_applied = true;
        }
        if !rules.factory_webp_applied {
            rules.file_extensions =
                merge_factory_list(vec!["webp".to_owned()], rules.file_extensions);
            rules.factory_webp_applied = true;
        }
        rules.file_extensions.sort();
        rules.file_extensions.dedup();
        rules
    } else {
        factory_rules()
    };
    write_unlocked(path, &seeded)?;
    Ok((seeded, true))
}

fn read_validated_from(path: &Path) -> std::io::Result<(BrowserExclusions, bool)> {
    let metadata = match std::fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok((BrowserExclusions::default(), false))
        }
        Err(error) => return Err(error),
    };
    if metadata.len() > MAX_FILE_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "arquivo de regras excede o limite",
        ));
    }
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "arquivo de regras excede o limite",
        ));
    }
    let rules = serde_json::from_slice::<BrowserExclusions>(&bytes)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    validate_capture_rules(&rules)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    Ok((sanitize(rules), true))
}

fn merge_factory_list(mut defaults: Vec<String>, existing: Vec<String>) -> Vec<String> {
    for value in existing {
        if !defaults
            .iter()
            .any(|entry| entry.eq_ignore_ascii_case(&value))
        {
            defaults.push(value);
        }
    }
    defaults
}

pub fn write_if_unchanged(
    original: &BrowserExclusions,
    edited: &BrowserExclusions,
) -> std::io::Result<()> {
    write_if_unchanged_at(&rules_path(), original, edited)
}

pub fn write_warning_rules(
    original: &BrowserExclusions,
    edited: &BrowserExclusions,
) -> std::io::Result<()> {
    let path = rules_path();
    let _lock = RuleWriteLock::acquire(&path)?;
    let (current, _) = read_validated_from(&path)?;
    if &current != original {
        return Err(std::io::Error::new(
            std::io::ErrorKind::WouldBlock,
            "as regras mudaram em outra janela",
        ));
    }
    write_unlocked(&path, edited)
}

fn write_if_unchanged_at(
    path: &Path,
    original: &BrowserExclusions,
    edited: &BrowserExclusions,
) -> std::io::Result<()> {
    let _lock = RuleWriteLock::acquire(path)?;
    let (current, _) = read_validated_from(path)?;
    capture_rules_snapshot_check(original, &current)
        .map_err(|message| std::io::Error::new(std::io::ErrorKind::WouldBlock, message))?;
    let mut edited = edited.clone();
    edited.suppress_cancel_warning = current.suppress_cancel_warning;
    edited.factory_address_patterns_applied = current.factory_address_patterns_applied;
    edited.factory_capture_types_applied = current.factory_capture_types_applied;
    edited.factory_jxl_applied = current.factory_jxl_applied;
    edited.factory_webp_applied = current.factory_webp_applied;
    write_unlocked(path, &edited)
}

#[cfg(test)]
fn write_at(path: &Path, rules: &BrowserExclusions) -> std::io::Result<()> {
    let _lock = RuleWriteLock::acquire(path)?;
    write_unlocked(path, rules)
}

fn write_unlocked(path: &Path, rules: &BrowserExclusions) -> std::io::Result<()> {
    validate_capture_rules(rules)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidInput, error))?;
    let rules = sanitize(rules.clone());
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;
    let bytes = serde_json::to_vec_pretty(&rules)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "muitas regras de exclusao",
        ));
    }
    let tmp = path.with_extension("json.new");
    std::fs::write(&tmp, bytes)?;
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        extern "system" {
            fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
        }
        let from: Vec<u16> = tmp.as_os_str().encode_wide().chain(Some(0)).collect();
        let to: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0x1 | 0x8) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    #[cfg(not(windows))]
    std::fs::rename(tmp, path)?;
    Ok(())
}

struct RuleWriteLock {
    path: PathBuf,
}
impl RuleWriteLock {
    fn acquire(rules_path: &Path) -> std::io::Result<Self> {
        use std::{
            fs::OpenOptions,
            time::{Duration, Instant, SystemTime},
        };
        let path = rules_path.with_extension("json.lock");
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(_) => return Ok(Self { path }),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    let stale = std::fs::metadata(&path)
                        .and_then(|meta| meta.modified())
                        .ok()
                        .and_then(|time| SystemTime::now().duration_since(time).ok())
                        .is_some_and(|age| age > Duration::from_secs(30));
                    if stale {
                        let _ = std::fs::remove_file(&path);
                        continue;
                    }
                    if Instant::now() >= deadline {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::WouldBlock,
                            "outra janela está salvando as regras",
                        ));
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(error) => return Err(error),
            }
        }
    }
}
impl Drop for RuleWriteLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn capture_rules_snapshot_check(
    original: &BrowserExclusions,
    current: &BrowserExclusions,
) -> Result<(), &'static str> {
    if capture_settings_equal(original, current) {
        Ok(())
    } else {
        Err("as regras mudaram em outra janela; recarregue antes de salvar")
    }
}

pub fn capture_settings_equal(a: &BrowserExclusions, b: &BrowserExclusions) -> bool {
    a.excluded_hosts == b.excluded_hosts
        && a.excluded_url_patterns == b.excluded_url_patterns
        && a.excluded_extensions == b.excluded_extensions
        && a.file_extensions == b.file_extensions
        && a.media_extensions == b.media_extensions
        && a.minimum_size_mb == b.minimum_size_mb
        && a.auto_capture == b.auto_capture
        && a.capture_files == b.capture_files
        && a.capture_media == b.capture_media
}

pub fn automatic_capture_allowed(url: &str) -> bool {
    let Ok((rules, _)) = read_for_host() else {
        return false;
    };
    rules.auto_capture && !is_excluded_with_rules(url, &rules)
}

#[allow(dead_code)] // browser_rules.rs is also compiled into the native-host binary.
pub fn clipboard_download_candidate(value: &str, rules: &BrowserExclusions) -> Option<String> {
    if !crate::browser_bridge::valid_url(value) || value.chars().any(char::is_whitespace) {
        return None;
    }
    if is_excluded_with_rules(value, rules) {
        return None;
    }
    let parsed = Url::parse(value).ok()?;
    let filename = parsed.path().rsplit('/').next()?;
    let extension = filename.rsplit_once('.')?.1.to_ascii_lowercase();
    let configured = |rule: &str| {
        if rule.eq_ignore_ascii_case("r0*") {
            extension.starts_with("r0")
        } else if rule.eq_ignore_ascii_case("r1*") {
            extension.starts_with("r1")
        } else {
            rule.eq_ignore_ascii_case(&extension)
        }
    };
    let is_file = rules.capture_files && rules.file_extensions.iter().any(|rule| configured(rule));
    let is_media =
        rules.capture_media && rules.media_extensions.iter().any(|rule| configured(rule));
    (is_file || is_media).then(|| value.to_owned())
}

fn is_excluded_with_rules(url: &str, rules: &BrowserExclusions) -> bool {
    let Ok(parsed) = Url::parse(url) else {
        return false;
    };
    let host = parsed
        .host_str()
        .unwrap_or_default()
        .trim_end_matches('.')
        .to_ascii_lowercase();
    rules
        .excluded_hosts
        .iter()
        .any(|rule| match rule.strip_prefix("*.") {
            Some(domain) => host.ends_with(&format!(".{domain}")),
            None => host == *rule || host.ends_with(&format!(".{rule}")),
        })
        || rules
            .excluded_url_patterns
            .iter()
            .any(|rule| address_pattern_matches(rule, url))
        || parsed
            .path()
            .rsplit('/')
            .next()
            .and_then(|name| name.rsplit_once('.'))
            .map(|(_, ext)| {
                rules
                    .excluded_extensions
                    .iter()
                    .any(|rule| rule.eq_ignore_ascii_case(ext))
            })
            .unwrap_or(false)
}

pub fn host_for_url(url: &str) -> Option<String> {
    Url::parse(url)
        .ok()?
        .host_str()
        .map(str::to_ascii_lowercase)
}

pub fn similar_pattern(url: &str) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    let scheme = parsed.scheme().to_owned();
    let host = parsed.host_str()?.to_owned();
    let port = parsed
        .port()
        .map(|port| format!(":{port}"))
        .unwrap_or_default();
    let prefix = parsed
        .path()
        .rsplit_once('/')
        .map(|(parent, _)| parent.to_owned())
        .unwrap_or_default();
    let normalized = if prefix.is_empty() {
        format!("{scheme}://{host}{port}/")
    } else {
        format!("{scheme}://{host}{port}{prefix}/")
    };
    Some(format!("{}*", normalized))
}

#[allow(dead_code)] // UI-only helper; this module is also compiled into the native-host binary.
pub fn pattern_link_target(url: &str) -> Option<String> {
    let pattern = similar_pattern(url)?;
    let target = pattern.strip_suffix('*')?;
    Url::parse(target)
        .ok()
        .filter(|parsed| matches!(parsed.scheme(), "http" | "https"))?;
    Some(target.to_owned())
}

#[allow(dead_code)] // UI-only helper; this module is also compiled into the native-host binary.
pub fn domain_link_target(url: &str) -> Option<String> {
    let host = host_for_url(url)?;
    Url::parse(&format!("https://{host}/"))
        .ok()
        .filter(|parsed| matches!(parsed.scheme(), "http" | "https"))?;
    Some(format!("https://{host}/"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // UI-only value; this module is also compiled into the native-host binary.
pub struct CancelWarningChoices {
    pub exclude_host: bool,
    pub exclude_pattern: bool,
    pub suppress_warning: bool,
}

#[allow(dead_code)]
impl Default for CancelWarningChoices {
    fn default() -> Self {
        Self {
            exclude_host: false,
            exclude_pattern: true,
            suppress_warning: false,
        }
    }
}

#[allow(dead_code)] // UI-only helper; this module is also compiled into the native-host binary.
pub fn apply_cancel_warning_choices(
    mut rules: BrowserExclusions,
    url: &str,
    choices: CancelWarningChoices,
) -> BrowserExclusions {
    if choices.exclude_host {
        add_host(&mut rules, url);
    }
    if choices.exclude_pattern {
        add_pattern(&mut rules, url);
    }
    if choices.suppress_warning {
        suppress_warning(&mut rules);
    }
    rules
}

pub fn add_host(rules: &mut BrowserExclusions, url: &str) -> bool {
    let Some(host) = host_for_url(url) else {
        return false;
    };
    if !rules
        .excluded_hosts
        .iter()
        .any(|item| item.eq_ignore_ascii_case(&host))
    {
        rules.excluded_hosts.push(host);
    }
    true
}

pub fn add_pattern(rules: &mut BrowserExclusions, url: &str) -> bool {
    let Some(pattern) = similar_pattern(url) else {
        return false;
    };
    if !rules
        .excluded_url_patterns
        .iter()
        .any(|item| item == &pattern)
    {
        rules.excluded_url_patterns.push(pattern);
    }
    true
}

pub fn suppress_warning(rules: &mut BrowserExclusions) {
    rules.suppress_cancel_warning = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_ui_preferences_roundtrip_and_reject_unknown_fields() {
        let path =
            std::env::temp_dir().join(format!("flowdm-browser-ui-{}.json", std::process::id()));
        for enabled in [false, true] {
            let prefs = BrowserUiPreferences {
                context_download_link: enabled,
                panels: PanelPreferences {
                    media_compact: true,
                    links_enabled: false,
                    minimum_kb: 50,
                    formats: "mp4 webm".into(),
                    excluded_sites: "example.org".into(),
                    link_sites: "example.net".into(),
                    ..Default::default()
                },
            };
            write_browser_ui_preferences_to(&path, prefs.clone()).unwrap();
            assert_eq!(read_browser_ui_preferences_from(&path), prefs);
        }
        std::fs::write(&path, br#"{"context_download_link":false}"#).unwrap();
        assert_eq!(
            read_browser_ui_preferences_from(&path),
            BrowserUiPreferences {
                context_download_link: false,
                ..Default::default()
            }
        );
        std::fs::write(&path, br#"{"context_download_link":true,"unexpected":1}"#).unwrap();
        assert_eq!(
            read_browser_ui_preferences_from(&path),
            BrowserUiPreferences::default()
        );
        let _ = std::fs::remove_file(path);
    }
    use std::time::SystemTime;

    #[test]
    fn special_key_settings_default_to_delete_and_allow_independent_alternatives() {
        let defaults = SpecialKeySettings::default();
        assert!(defaults.enabled);
        assert_eq!(defaults.selected_keys(), vec!["Del"]);
        let selected = SpecialKeySettings {
            alt: true,
            ctrl: true,
            force_enabled: true,
            force_alt: true,
            ..defaults
        };
        assert_eq!(selected.selected_keys(), vec!["Alt", "Ctrl", "Del"]);
        assert_eq!(selected.selected_force_keys(), vec!["Alt", "Ins"]);
        let serialized = serde_json::to_vec(&selected).unwrap();
        assert_eq!(
            serde_json::from_slice::<SpecialKeySettings>(&serialized).unwrap(),
            selected
        );
    }

    #[test]
    fn default_capture_types_are_alphabetical_and_include_webp() {
        let expected = "3gp 7z aac ace aif apk arj asf avi bin bz2 doc docx epub exe flac gz gzip img iso jpeg jpg jxl lzh m4a m4v mkv mov mp3 mp4 mpa mpe mpeg mpg msi msu ogg ogv pdf plj png pps ppt pptx qt r0* r1* ra rar rm rmvb sea sit sitx tar tif tiff wav webm webp wma wmv xls xlsx xz z zip"
            .split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        assert_eq!(default_file_extensions(), expected);
        let mut sorted = default_file_extensions();
        sorted.sort();
        assert_eq!(default_file_extensions(), sorted);
        assert!(default_file_extensions().contains(&"jxl".to_owned()));
        assert!(default_file_extensions().contains(&"webp".to_owned()));
    }

    #[test]
    fn webp_is_migrated_once_without_dropping_user_extensions() {
        let dir = std::env::temp_dir().join(format!("flowdm-webp-migrate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("browser-exclusions.json");
        let legacy = BrowserExclusions {
            factory_address_patterns_applied: true,
            factory_capture_types_applied: true,
            factory_jxl_applied: true,
            factory_webp_applied: false,
            file_extensions: vec!["zip".into(), "custom".into()],
            ..BrowserExclusions::default()
        };
        write_at(&path, &legacy).unwrap();

        let (migrated, _) = read_or_seed_at(&path).unwrap();
        assert!(migrated.factory_webp_applied);
        assert!(migrated.file_extensions.contains(&"webp".to_owned()));
        assert!(migrated.file_extensions.contains(&"custom".to_owned()));

        let mut edited = migrated.clone();
        edited.file_extensions.retain(|ext| ext != "webp");
        edited.file_extensions.push("manual".into());
        write_if_unchanged_at(&path, &migrated, &edited).unwrap();
        let (reopened, _) = read_or_seed_at(&path).unwrap();
        assert!(!reopened.file_extensions.contains(&"webp".to_owned()));
        assert!(reopened.file_extensions.contains(&"manual".to_owned()));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn jxl_is_migrated_once_into_existing_capture_rules() {
        let dir = std::env::temp_dir().join(format!("flowdm-jxl-migrate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("browser-exclusions.json");
        let legacy = BrowserExclusions {
            factory_address_patterns_applied: true,
            factory_capture_types_applied: true,
            factory_jxl_applied: false,
            factory_webp_applied: true,
            file_extensions: vec!["zip".into(), "docx".into(), "custom".into()],
            ..BrowserExclusions::default()
        };
        write_at(&path, &legacy).unwrap();

        let (migrated, _) = read_or_seed_at(&path).unwrap();
        assert!(migrated.factory_jxl_applied);
        assert!(migrated.file_extensions.contains(&"jxl".to_owned()));
        assert!(migrated.file_extensions.contains(&"custom".to_owned()));
        let mut expected = vec![
            "zip".to_owned(),
            "docx".to_owned(),
            "custom".to_owned(),
            "jxl".to_owned(),
        ];
        expected.sort();
        assert_eq!(migrated.file_extensions, expected);

        let mut user_edited = migrated.clone();
        user_edited.file_extensions.retain(|ext| ext != "jxl");
        write_if_unchanged_at(&path, &migrated, &user_edited).unwrap();
        let (reopened, _) = read_or_seed_at(&path).unwrap();
        assert!(reopened.factory_jxl_applied);
        assert!(!reopened.file_extensions.contains(&"jxl".to_owned()));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn host_and_pattern_exclusions_match_only_http_urls() {
        let url = "https://assets.example.test/releases/7z.exe?token=secret";
        let mut rules = BrowserExclusions::default();
        assert!(add_host(&mut rules, url));
        assert!(rules
            .excluded_hosts
            .iter()
            .any(|host| host == "assets.example.test"));
        let pattern = similar_pattern(url).unwrap();
        assert_eq!(pattern, "https://assets.example.test/releases/*");
        assert_eq!(
            similar_pattern("https://assets.example.test/7z.exe").unwrap(),
            "https://assets.example.test/*"
        );
        rules.excluded_hosts.clear();
        rules.excluded_url_patterns.push(pattern);
        assert!(is_excluded_with(url, &rules));
        assert!(is_excluded_with(
            "https://assets.example.test/releases/other.zip",
            &rules
        ));
        assert!(!is_excluded_with(
            "https://other.example.test/releases/other.zip",
            &rules
        ));
    }

    #[test]
    fn stale_capture_rules_snapshot_is_rejected_without_overwriting_newer_values() {
        let original = BrowserExclusions::default();
        let mut concurrently_changed = original.clone();
        concurrently_changed.auto_capture = false;
        assert!(!capture_settings_equal(&original, &concurrently_changed));
        let mut warning_only_change = original.clone();
        warning_only_change.suppress_cancel_warning = true;
        assert!(capture_settings_equal(&original, &warning_only_change));
        let mut local_edit = original.clone();
        local_edit.minimum_size_mb = 20;
        assert_eq!(local_edit.minimum_size_mb, 20);
        // The write boundary checks the on-disk current value against original
        // before writing local_edit; a changed snapshot must produce WouldBlock.
        assert_eq!(
            capture_rules_snapshot_check(&original, &concurrently_changed),
            Err("as regras mudaram em outra janela; recarregue antes de salvar")
        );

        let path =
            std::env::temp_dir().join(format!("flowdm-rules-conflict-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("json.lock"));
        write_at(&path, &original).unwrap();
        write_at(&path, &concurrently_changed).unwrap();
        let error = write_if_unchanged_at(&path, &original, &local_edit).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::WouldBlock);
        let (persisted, _) = read_validated_from(&path).unwrap();
        assert_eq!(persisted.auto_capture, false);
        assert_eq!(persisted.minimum_size_mb, 0);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn cancellation_warning_defaults_to_pattern_and_saves_only_selected_rules() {
        let choices = CancelWarningChoices::default();
        assert!(choices.exclude_pattern);
        assert!(!choices.exclude_host);
        assert!(!choices.suppress_warning);
        let saved = apply_cancel_warning_choices(
            BrowserExclusions::default(),
            "https://cdn.example.test/files/archive.iso?token=one",
            choices,
        );
        assert_eq!(saved.excluded_hosts, default_excluded_hosts());
        assert_eq!(
            saved.excluded_url_patterns,
            vec!["https://cdn.example.test/files/*".to_owned()]
        );
        assert!(!saved.suppress_cancel_warning);
    }

    #[test]
    fn cancellation_warning_pattern_link_opens_prefix_without_wildcard() {
        assert_eq!(
            pattern_link_target("https://cdn.example.test/files/archive.iso"),
            Some("https://cdn.example.test/files/".to_owned())
        );
        assert_eq!(pattern_link_target("file:///tmp/x"), None);
    }

    #[test]
    fn cancellation_warning_domain_link_opens_https_root_for_domain() {
        assert_eq!(
            domain_link_target("http://cdn.example.test:8080/files/archive.iso"),
            Some("https://cdn.example.test/".to_owned())
        );
        assert_eq!(domain_link_target("file:///tmp/x"), None);
    }

    #[test]
    fn factory_address_patterns_are_seeded_only_when_rules_file_is_first_created() {
        let dir = std::env::temp_dir().join(format!("flowdm-rules-factory-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("browser-exclusions.json");

        let (seeded, exists) = read_or_seed_at(&path).unwrap();
        assert!(exists);
        assert_eq!(seeded.excluded_url_patterns, factory_address_patterns());
        assert_eq!(seeded.excluded_url_patterns.len(), 86);
        assert_eq!(seeded.excluded_hosts, default_excluded_hosts());
        assert!(validate_capture_rules(&seeded).is_ok());

        let edited = BrowserExclusions {
            excluded_url_patterns: vec!["https://custom.example.test/files/*".to_owned()],
            ..seeded
        };
        write_at(&path, &edited).unwrap();
        let (reopened, exists) = read_or_seed_at(&path).unwrap();
        assert!(exists);
        assert_eq!(reopened.excluded_url_patterns, edited.excluded_url_patterns);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn existing_rules_receive_factory_patterns_once_and_keep_user_edits() {
        let dir = std::env::temp_dir().join(format!("flowdm-rules-migrate-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("browser-exclusions.json");
        let factory = factory_address_patterns();
        let custom = "https://custom.example.test/files/*".to_owned();
        let legacy = BrowserExclusions {
            excluded_url_patterns: vec![custom.clone(), factory[0].clone(), custom.clone()],
            minimum_size_mb: 25,
            ..BrowserExclusions::default()
        };
        write_at(&path, &legacy).unwrap();
        let (migrated, _) = read_or_seed_at(&path).unwrap();
        assert!(migrated.factory_address_patterns_applied);
        assert_eq!(migrated.excluded_url_patterns.len(), 87);
        assert_eq!(migrated.excluded_url_patterns[0], custom);
        assert_eq!(migrated.minimum_size_mb, 25);
        let mut edited = migrated.clone();
        edited.excluded_url_patterns.clear();
        // Simulate a popup payload, which does not contain the private marker.
        edited.factory_address_patterns_applied = false;
        write_if_unchanged_at(&path, &migrated, &edited).unwrap();
        let (reopened, _) = read_or_seed_at(&path).unwrap();
        assert!(reopened.factory_address_patterns_applied);
        assert!(reopened.excluded_url_patterns.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn address_globs_match_literal_pieces_and_reject_invalid_patterns() {
        for pattern in factory_address_patterns() {
            assert!(validate_address_pattern(&pattern).is_ok(), "{pattern}");
            assert!(
                address_pattern_matches(&pattern, &pattern.replace('*', "sample")),
                "{pattern}"
            );
        }
        assert!(address_pattern_matches(
            "https://*.gvt1.com/edgedl/*win*.zip?*",
            "https://cdn.gvt1.com/edgedl/a-win64.zip?token=1"
        ));
        assert!(!address_pattern_matches(
            "https://*.gvt1.com/edgedl/*win*.zip?*",
            "https://cdn.gvt1.com/edgedl/linux.zip?token=1"
        ));
        for pattern in [
            "",
            "file://host/*",
            "https://*/*",
            "https://user@host/*",
            "https://host/white space",
            "https://host\\path",
        ] {
            assert!(validate_address_pattern(pattern).is_err(), "{pattern}");
        }
        assert!(
            validate_address_pattern(&format!("https://example.test/{}", "x".repeat(8192)))
                .is_err()
        );
        let mut rules = BrowserExclusions::default();
        rules.excluded_url_patterns = vec!["https://example.test/*".into(); 129];
        assert!(validate_capture_rules(&rules).is_err());
    }

    #[test]
    fn capture_defaults_migrate_once_without_reapplying_address_patterns() {
        let dir = std::env::temp_dir().join(format!("flowdm-types-migrate-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("browser-exclusions.json");
        let legacy = BrowserExclusions {
            factory_address_patterns_applied: true,
            factory_capture_types_applied: false,
            file_extensions: vec!["zip".into(), "custom".into()],
            excluded_hosts: vec!["custom.example.test".into()],
            excluded_url_patterns: vec![],
            ..BrowserExclusions::default()
        };
        write_at(&path, &legacy).unwrap();
        let (migrated, _) = read_or_seed_at(&path).unwrap();
        assert!(migrated.factory_capture_types_applied);
        let mut expected_file_extensions =
            merge_factory_list(default_file_extensions(), vec!["custom".into()]);
        expected_file_extensions.sort();
        assert_eq!(migrated.file_extensions, expected_file_extensions);
        assert_eq!(
            migrated.excluded_hosts,
            merge_factory_list(default_excluded_hosts(), vec!["custom.example.test".into()])
        );
        assert!(migrated.excluded_url_patterns.is_empty());
        assert!(is_excluded_with_rules(
            "https://a.update.microsoft.com/file.zip",
            &migrated
        ));
        assert!(!is_excluded_with_rules(
            "https://evil-update.microsoft.com/file.zip",
            &migrated
        ));
        let mut edited = migrated.clone();
        edited.file_extensions.clear();
        edited.excluded_hosts.clear();
        edited.factory_capture_types_applied = false;
        write_if_unchanged_at(&path, &migrated, &edited).unwrap();
        let (reopened, _) = read_or_seed_at(&path).unwrap();
        assert!(reopened.factory_capture_types_applied);
        assert!(reopened.file_extensions.is_empty());
        assert!(reopened.excluded_hosts.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn is_excluded_with(url: &str, rules: &BrowserExclusions) -> bool {
        let Ok(parsed) = Url::parse(url) else {
            return false;
        };
        let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
        rules
            .excluded_hosts
            .iter()
            .any(|rule| host == *rule || host.ends_with(&format!(".{rule}")))
            || rules.excluded_url_patterns.iter().any(|rule| {
                rule.strip_suffix('*')
                    .map(|prefix| url.starts_with(prefix))
                    .unwrap_or(url == rule)
            })
    }

    #[test]
    fn capture_rules_validate_extensions_and_match_all_exclusion_kinds() {
        let mut rules = BrowserExclusions::default();
        rules.excluded_hosts.push("private.example".into());
        rules
            .excluded_url_patterns
            .push("https://cdn.example.test/private/*".into());
        rules.excluded_extensions.push("tmp".into());
        assert!(validate_capture_rules(&rules).is_ok());
        assert!(is_excluded_with_rules(
            "https://sub.private.example/file.zip",
            &rules
        ));
        assert!(is_excluded_with_rules(
            "https://cdn.example.test/private/file.zip",
            &rules
        ));
        assert!(is_excluded_with_rules(
            "https://cdn.example.test/file.tmp",
            &rules
        ));
        rules.excluded_extensions.push("bad/name".into());
        assert!(validate_capture_rules(&rules).is_err());
    }

    #[test]
    fn automatic_capture_off_keeps_manual_download_path_unrestricted() {
        let mut rules = BrowserExclusions::default();
        rules.auto_capture = false;
        assert!(!rules.auto_capture);
        assert!(!is_excluded_with_rules(
            "https://example.test/file.zip",
            &rules
        ));
    }

    #[test]
    fn clipboard_candidates_require_a_configured_direct_file_type() {
        let mut rules = BrowserExclusions::default();
        rules.auto_capture = false; // Clipboard preference is independent from browser capture.
        assert_eq!(
            clipboard_download_candidate("https://example.test/releases/flow.zip?token=x", &rules)
                .as_deref(),
            Some("https://example.test/releases/flow.zip?token=x")
        );
        for ignored in [
            "plain text",
            "https://example.test/",
            "https://example.test/download",
            "ftp://example.test/file.zip",
            "https://download.windowsupdate.com/file.zip",
            "https://example.test/file.unknown",
        ] {
            assert_eq!(
                clipboard_download_candidate(ignored, &rules),
                None,
                "{ignored}"
            );
        }

        rules.capture_files = false;
        assert_eq!(
            clipboard_download_candidate("https://example.test/file.zip", &rules),
            None
        );
        assert!(clipboard_download_candidate("https://example.test/audio.mp3", &rules).is_some());
        rules.capture_media = false;
        assert_eq!(
            clipboard_download_candidate("https://example.test/audio.mp3", &rules),
            None
        );

        rules.capture_files = true;
        rules.file_extensions = vec!["R0*".into()];
        assert!(clipboard_download_candidate("https://example.test/book.r01", &rules).is_some());
        rules.excluded_url_patterns = vec!["https://example.test/private/*".into()];
        assert_eq!(
            clipboard_download_candidate("https://example.test/private/book.r01", &rules),
            None
        );
    }

    #[test]
    fn malformed_rules_are_not_replaced_during_migration() {
        let dir = std::env::temp_dir().join(format!("flowdm-invalid-rules-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rules.json");
        for invalid in [
            b"{".as_slice(),
            br#"{"excluded_hosts":["bad/name"]}"#.as_slice(),
        ] {
            std::fs::write(&path, invalid).unwrap();
            assert!(read_or_seed_at(&path).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), invalid);
        }
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn exclusion_rules_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "fluxodm-browser-exclusions-{}",
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rules.json");
        let rules = BrowserExclusions {
            excluded_hosts: vec!["example.test".into()],
            excluded_url_patterns: vec!["https://example.test/files/*".into()],
            suppress_cancel_warning: true,
            ..BrowserExclusions::default()
        };
        std::fs::write(&path, serde_json::to_vec(&rules).unwrap()).unwrap();
        let loaded = read_from(&path);
        assert_eq!(loaded.excluded_hosts, rules.excluded_hosts);
        assert_eq!(loaded.excluded_url_patterns, rules.excluded_url_patterns);
        assert!(loaded.suppress_cancel_warning);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
