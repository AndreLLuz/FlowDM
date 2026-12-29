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
