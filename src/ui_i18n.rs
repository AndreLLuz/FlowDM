// Language catalog for FlowDM — download manager.
// Stable menu/persistence indices. Catalogs are embedded and require no network.
const LANGUAGES: [(&str, &str); 39] = [
    ("English", "en"),
    ("Arabic", "ar"),
    ("Bosnian", "bs"),
    ("Belgian Dutch", "nl-BE"),
    ("Bulgarian", "bg"),
    ("简体中文", "zh-CN"),
    ("正體中文", "zh-TW"),
    ("Czech", "cs"),
    ("German", "de"),
    ("Dansk", "da"),
    ("Spanish", "es"),
    ("Estonian", "et"),
    ("Finnish", "fi"),
    ("Français", "fr"),
    ("Georgian", "ka"),
    ("Greek", "el"),
    ("Hindi", "hi"),
    ("Hungarian", "hu"),
    ("Indonesian", "id"),
    ("Italiano", "it"),
    ("Japanese", "ja"),
    ("Korean(한국어)", "ko"),
    ("Mongolian", "mn"),
    ("Malay", "ms"),
    ("Dutch", "nl"),
    ("Norwegian(Bokmål)", "nb"),
    ("Polski", "pl"),
    ("Português (Portugal)", "pt"),
    ("Português (Brasil)", "pt-BR"),
    ("Romanian", "ro"),
    ("Russian", "ru"),
    ("Slovak", "sk"),
    ("Serbian", "sr"),
    ("Swedish", "sv"),
    ("Thai (ไทย)", "th"),
    ("Türkçe", "tr"),
    ("Tiếng Việt", "vi"),
    ("Farsi (فارسی)", "fa"),
    ("Hebrew (עברית)", "he"),
];
// Restored languages are appended to preserve saved v3 indices, but shown in their original positions.
const LANGUAGE_MENU_ORDER: [usize; 39] = [0,1,2,3,4,5,6,7,8,9,10,11,37,12,13,14,15,16,17,18,19,38,20,21,22,23,24,25,26,27,28,29,30,31,32,33,34,35,36];

static UI_LANGUAGE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(28);
fn active_language() -> u8 { UI_LANGUAGE.load(std::sync::atomic::Ordering::Relaxed) }
const LOCALE_SOURCES: [&str; 39] = [
    include_str!("../locales/en.json"),
    include_str!("../locales/ar.json"),
    include_str!("../locales/bs.json"),
    include_str!("../locales/nl-BE.json"),
    include_str!("../locales/bg.json"),
    include_str!("../locales/zh-CN.json"),
    include_str!("../locales/zh-TW.json"),
    include_str!("../locales/cs.json"),
    include_str!("../locales/de.json"),
    include_str!("../locales/da.json"),
    include_str!("../locales/es.json"),
    include_str!("../locales/et.json"),
    include_str!("../locales/fi.json"),
    include_str!("../locales/fr.json"),
    include_str!("../locales/ka.json"),
    include_str!("../locales/el.json"),
    include_str!("../locales/hi.json"),
    include_str!("../locales/hu.json"),
    include_str!("../locales/id.json"),
    include_str!("../locales/it.json"),
    include_str!("../locales/ja.json"),
    include_str!("../locales/ko.json"),
    include_str!("../locales/mn.json"),
    include_str!("../locales/ms.json"),
    include_str!("../locales/nl.json"),
    include_str!("../locales/nb.json"),
    include_str!("../locales/pl.json"),
    include_str!("../locales/pt.json"),
    include_str!("../locales/pt-BR.json"),
    include_str!("../locales/ro.json"),
    include_str!("../locales/ru.json"),
    include_str!("../locales/sk.json"),
    include_str!("../locales/sr.json"),
    include_str!("../locales/sv.json"),
    include_str!("../locales/th.json"),
    include_str!("../locales/tr.json"),
    include_str!("../locales/vi.json"),
    include_str!("../locales/fa.json"),
    include_str!("../locales/he.json"),
 ];
fn locale_catalog(language: u8) -> &'static serde_json::Value {
    static CATALOGS: std::sync::OnceLock<Vec<serde_json::Value>> = std::sync::OnceLock::new();
    let catalogs = CATALOGS.get_or_init(|| LOCALE_SOURCES.iter().map(|source|
        serde_json::from_str(source).expect("validated embedded locale")).collect());
    &catalogs[if (language as usize) < LANGUAGES.len() { language as usize } else { 28 }]
}
fn tr(language: u8, key: &'static str) -> &'static str {
    locale_catalog(language).get(key).and_then(|v| v.as_str())
        .or_else(|| locale_catalog(0).get(key).and_then(|v| v.as_str())).unwrap_or(key)
}
fn ui_text(text: &'static str) -> &'static str { tr(active_language(), text) }
fn render_localized(template: &str, values: &[String]) -> String {
    // One pass: braces in a file name, URL or error message are never reinterpreted.
    let mut result = String::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        result.push_str(&rest[..start]);
        let tail = &rest[start + 1..];
        if let Some(end) = tail.find('}') {
            if let Ok(index) = tail[..end].parse::<usize>() {
                if let Some(value) = values.get(index) {
                    result.push_str(value);
                    rest = &tail[end + 1..];
                    continue;
                }
            }
        }
        result.push('{');
        rest = tail;
    }
    result.push_str(rest);
    result
}
fn ui_format(key: &'static str, values: &[String]) -> String {
    render_localized(ui_text(key), values)
}
fn toolbar_tooltip(language: u8, id: i32) -> &'static str {
    let key = match id {
        100 => "tooltip_100",
        101 => "tooltip_101",
        102 => "tooltip_102",
        103 => "tooltip_103",
        104 => "tooltip_104",
        105 => "tooltip_105",
        106 => "tooltip_106",
        107 => "tooltip_107",
        108 => "tooltip_108",
        109 => "tooltip_109",
        110 => "tooltip_110",
        111 => "tooltip_111",
        112 => "tooltip_112",
        150 => "tooltip_150",
        _ => return "",
    };
    tr(language, key)
}
#[cfg(test)]
mod localization_tests {
    use super::*;
    fn placeholders(s: &str) -> Vec<usize> {
        let mut result = Vec::new();
        for part in s.split('{').skip(1) {
            if let Some((token, _)) = part.split_once('}') {
                if let Ok(n) = token.parse::<usize>() { result.push(n); }
            }
        }
        result.sort_unstable(); result
    }
    #[test]
    fn all_embedded_catalogs_are_complete_and_preserve_parameters() {
        let base = locale_catalog(28).as_object().unwrap();
        assert_eq!(LANGUAGES.len(), LOCALE_SOURCES.len());
        for i in 0..LANGUAGES.len() {
            let catalog = locale_catalog(i as u8).as_object().unwrap();
            assert_eq!(catalog.len(), base.len(), "{} key count", LANGUAGES[i].1);
            for (key, original) in base {
                let value = catalog.get(key).and_then(|v| v.as_str()).expect(key);
                assert!(!value.trim().is_empty(), "{}: {key}", LANGUAGES[i].1);
                assert_eq!(placeholders(original.as_str().unwrap()), placeholders(value), "{}: {key}", LANGUAGES[i].1);
                assert!(!value.contains("ZXQ"), "unresolved translation marker");
                if let Some((_, shortcut)) = original.as_str().unwrap().split_once('\t') {
                    assert!(value.ends_with(shortcut), "shortcut lost: {key}");
                }
            }
            assert!(!catalog.get("general").and_then(|v| v.as_str()).unwrap_or("").trim().is_empty(), "{}: general", LANGUAGES[i].1);
            for id in TOOLTIP_BUTTON_IDS { assert!(!toolbar_tooltip(i as u8, id).is_empty()); }
            let settings = UserSettings { language: i as u8, ..UserSettings::default() };
            assert_eq!(decode_settings(&encode_settings(settings).unwrap()).unwrap(), settings);
        }
    }
    #[test]
    fn tracker_unavailable_label_is_translated_in_all_catalogs() {
        for (i, (_, locale)) in LANGUAGES.iter().enumerate() {
            let label = tr(i as u8, "Indisponível");
            assert!(!label.trim().is_empty(), "{locale}");
            if *locale != "pt-BR" && *locale != "pt" {
                assert_ne!(label, "Indisponível", "{locale} fell back to Portuguese");
            }
        }
    }

    #[test]
    fn substitutions_preserve_user_data_and_support_reordering() {
        assert_eq!(render_localized("{1}: {0}", &["name{1}.zip".into(), "42".into()]), "42: name{1}.zip");
        assert_eq!(tr(255, "language"), "Idioma");
        assert_eq!(tr(0, "filename"), "File name");
        assert_eq!(LANGUAGES[28].1, "pt-BR");
        assert_eq!(toolbar_tooltip(0, 999), "");
    }
}

fn locale_key_for_text(text: &str) -> Option<&'static str> {
    // Identity, not content: never reinterpret user data that happens to match a label.
    locale_catalog(active_language()).as_object()?.iter().find_map(|(key, value)| {
        let translated = value.as_str()?;
        if translated.as_ptr() == text.as_ptr() && translated.len() == text.len() { Some(key.as_str()) } else { None }
    })
}

#[cfg(test)]
#[test]
fn restored_languages_keep_stable_indices_and_text_direction() {
    let mut order = LANGUAGE_MENU_ORDER;
    order.sort_unstable();
    assert!(order.iter().copied().eq(0..LANGUAGES.len()));
    assert_eq!(LANGUAGES[27], ("Português (Portugal)",
        "pt"));
    assert_eq!(LANGUAGES[28], ("Português (Brasil)",
        "pt-BR"));
    assert_eq!(LANGUAGES[37].1, "fa");
    assert_eq!(LANGUAGES[38].1, "he");
    for s in ["العربية", "فارسی", "עברית"] { assert_eq!(text_reading_flags(s), 0x20000); }
    for s in ["Português", "https://example.com/file", "日本語", "中文", "한국어", "हिन्दी", "ไทย", "ქართული", "Русский"] { assert_eq!(text_reading_flags(s), 0); }
}
