#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct CustomSaveCategory {
    name: String,
    extensions: String,
    auto_sites: bool,
    sites: String,
    folder: String,
    remember_last_path: bool,
}

const CATS: [&str; 7] = [
    "Geral",
    "Compactados",
    "Documentos",
    "Música",
    "Programas",
    "Vídeo",
    "Torrents",
];
fn category_text(index: usize) -> &'static str {
    match index {
        0 => tr(unsafe { (*APP).language }, "general"),
        1 => tr(unsafe { (*APP).language }, "compressed"),
        2 => tr(unsafe { (*APP).language }, "documents"),
        3 => tr(unsafe { (*APP).language }, "music"),
        4 => tr(unsafe { (*APP).language }, "programs"),
        5 => tr(unsafe { (*APP).language }, "video"),
        _ => tr(unsafe { (*APP).language }, "torrents"),
    }
}
const FOLDERS: [&str; 7] = [
    "Downloads",
    "Compressed",
    "Documents",
    "Music",
    "Programs",
    "Video",
    "Torrents",
];
const DEFAULT_CATEGORY_EXTENSIONS: [&str; 7] = [
    "",
    "zip rar r0* r1* arj gz sit sitx sea ace bz2 7z",
    "doc pdf ppt pps docx pptx",
    "mp3 wav wma mpa ram ra aac aif m4a tsa",
    "exe msi",
    "avi mpg mpe mpeg asf wmv mov qt rm mp4 flv m4v webm ogv ogg mkv ts tsv",
    "",
];
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct StandardCategoryOverride {
    index: usize,
    extensions: String,
    auto_sites: bool,
    sites: String,
}
fn category_overrides_path() -> PathBuf {
    unsafe { (*APP).persistence_dir.join("save-category-overrides.json") }
}
fn load_category_overrides() -> Vec<StandardCategoryOverride> {
    std::fs::read(category_overrides_path())
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}
fn save_category_overrides(values: &[StandardCategoryOverride]) -> bool {
    serde_json::to_vec_pretty(values)
        .ok()
        .map(|bytes| std::fs::write(category_overrides_path(), bytes).is_ok())
        .unwrap_or(false)
}
fn category_properties(index: usize) -> (String, bool, String) {
    if let Some(value) = load_category_overrides()
        .into_iter()
        .find(|value| value.index == index)
    {
        (value.extensions, value.auto_sites, value.sites)
    } else {
        (
            DEFAULT_CATEGORY_EXTENSIONS
                .get(index)
                .copied()
                .unwrap_or("")
                .to_string(),
            false,
            String::new(),
        )
    }
}
