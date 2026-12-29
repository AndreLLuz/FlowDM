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
