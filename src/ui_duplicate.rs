

unsafe fn duplicate_policy_path() -> PathBuf {
    (*APP).persistence_dir.join("duplicate-download-policy.json")
}
unsafe fn read_duplicate_policy() -> u8 {
    std::fs::read_to_string(duplicate_policy_path())
        .ok()
        .and_then(|s| s.trim().parse::<u8>().ok())
        .filter(|v| (1..=3).contains(v))
        .unwrap_or(0)
}
fn same_download_url(a: &str, b: &str) -> bool {
    let normalize = |s: &str| {
        url::Url::parse(s).ok().map(|mut u| {
            u.set_fragment(None);
            u.to_string()
        })
    };
    normalize(a).is_some() && normalize(a) == normalize(b)
}
unsafe fn duplicate_download_id(url: &str) -> Option<u64> {
    (*APP).downloads.iter()
        .find(|d| d.real && same_download_url(&d.url, url))
        .map(|d| d.id)
}
unsafe fn open_duplicate_dialog(parent: Hwnd, target: u64, start: bool) {
    if !(*APP).duplicate_window.is_null() {
        present_window((*APP).duplicate_window);
        return;
    }
    let h = window(ui_text("Link de download duplicado"), 700, 310, parent, false);
    (*APP).duplicate_window = h;
    (*APP).duplicate_parent = parent;
    (*APP).duplicate_target = Some(target);
    (*APP).duplicate_start = start;
    let url = get_text(item(parent, 301));
    edit(h, &url, 1830, [18, 16, 650, 28]);
    label(h, ui_text("Este arquivo já existe na lista. Escolha uma ação:"), 1831, [18, 55, 650, 28]);
    ctrl(h, "BUTTON", ui_text("Adicionar duplicata e numerar (arquivo_2.ext)"), 1832, TABSTOP | 9, [24, 92, 640, 28]);
    ctrl(h, "BUTTON", ui_text("Baixar novamente e substituir com segurança"), 1833, TABSTOP | 9, [24, 128, 640, 28]);
    ctrl(h, "BUTTON", ui_text("Mostrar o download existente ou reiniciá-lo"), 1834, TABSTOP | 9, [24, 164, 640, 28]);
    checkbox(h, ui_text("Lembrar minha opção e não mostrar esta mensagem novamente"), 1835, [24, 202, 640, 28]);
    button(h, "OK", 1836, [360, 250, 135, 34]);
    button(h, ui_text("Cancelar"), 1837, [510, 250, 135, 34]);
    set_check(h, 1832, true);
    if let Some(d) = (*APP).downloads.iter().find(|d| d.id == target) {
        enable(h, 1833, d.real && d.status == Status::Complete && Path::new(&d.destination).is_file());
    }
    EnableWindow(parent, 0);
    theme();
    ShowWindow(h, 5);
    SetFocus(item(h, 1836));
}
unsafe fn close_duplicate_dialog() {
    let h = (*APP).duplicate_window;
    if !h.is_null() { DestroyWindow(h); }
}
unsafe fn finish_duplicate_dialog(accept: bool) {
    let dialog = (*APP).duplicate_window;
    let parent = (*APP).duplicate_parent;
    let target_id = (*APP).duplicate_target;
    let start = (*APP).duplicate_start;
    if !accept {
        close_duplicate_dialog();
        if !parent.is_null() { close_window(parent); }
        return;
    }
    let choice = if check(dialog, 1833) { 2 } else if check(dialog, 1834) { 3 } else { 1 };
    if choice == 2 && !item(dialog, 1833).is_null() && IsWindowEnabled(item(dialog, 1833)) == 0 {
        MessageBoxW(dialog, wide(ui_text("O arquivo existente está indisponível ou incompleto e não pode ser substituído com segurança.")).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
        return;
    }
    if check(dialog, 1835) {
        let _ = std::fs::create_dir_all(&(*APP).persistence_dir);
        if let Err(e) = std::fs::write(duplicate_policy_path(), choice.to_string()) {
            MessageBoxW(dialog, wide(&ui_format("Não foi possível salvar esta preferência: {0}", &[e.to_string()])).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
            return;
        }
    } else {
        let _ = std::fs::remove_file(duplicate_policy_path());
    }
    if choice == 3 {
        close_duplicate_dialog();
        if !(*APP).complete.is_null() { close_window((*APP).complete); }
        if !(*APP).progress.is_null() { close_window((*APP).progress); }
        if !parent.is_null() { close_window(parent); }
        if let Some(id) = target_id {
            if let Some(idx) = (*APP).downloads.iter().position(|d| d.id == id) {
                (*APP).selection = idx;
                (*APP).active = idx;
                (*APP).category = -1;
                rebuild_list();
                update_controls();
                let existing_status = (&(*APP).downloads)[idx].status;
                if existing_status == Status::Complete {
                    open_complete();
                } else {
                    if !matches!(existing_status, Status::Running | Status::Stopping) {
                        (&mut (*APP).downloads)[idx].status = Status::Queued;
                        (*APP).persistence_dirty = true;
                        start_real(idx);
                    }
                    open_progress_if_started();
                }
            }
        }
        return;
    }
    if choice == 1 && !parent.is_null() {
        let destination = get_text(item(parent, 306));
        let destination_path = PathBuf::from(&destination);
        if let (Some(folder), Some(name)) = (
            destination_path.parent(),
            destination_path.file_name().and_then(|n| n.to_str()),
        ) {
            let reserved: Vec<PathBuf> = (*APP)
                .downloads
                .iter()
                .map(|d| PathBuf::from(&d.destination))
                .collect();
            if let Some(candidate) = numbered_destination(folder, name, &reserved) {
                let suggestion = candidate.to_string_lossy().into_owned();
                set_text(item(parent, 306), &suggestion);
                (*APP).suggested_destinations.remove(&parent);
            }
        }
    }
    if choice == 2 {
        let Some(id) = target_id else { return };
        let Some(existing) = (*APP).downloads.iter().find(|d| d.id == id).cloned() else { return };
        let target = PathBuf::from(&existing.destination);
        let Some(name) = target.file_name().and_then(|n| n.to_str()) else { return };
        let stage = (0..1000u32).map(|attempt| {
            target.with_file_name(format!(".{name}.fluxodm-replacement-{}-{attempt}.tmp", (*APP).next_id))
        }).find(|path| !path.exists() && !PathBuf::from(format!("{}.part", path.to_string_lossy())).exists());
        let Some(stage) = stage else {
            MessageBoxW(dialog, wide(ui_text("Não foi possível reservar um arquivo temporário seguro para a substituição.")).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
            return;
        };
        (*APP).pending_replacement = Some((stage.to_string_lossy().into_owned(), target.to_string_lossy().into_owned()));
        set_text(item(parent, 306), &stage.to_string_lossy());
        (*APP).suggested_destinations.remove(&parent);
    }
    let url = get_text(item(parent, 301));
    (*APP).duplicate_bypass = Some(url);
    close_duplicate_dialog();
    if !parent.is_null() { EnableWindow(parent, 1); }
    if !parent.is_null() { accept_download(parent, start); }
}
unsafe fn publish_replacement(source: &Path, target: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" { fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32; }
    let from: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let to: Vec<u16> = target.as_os_str().encode_wide().chain(Some(0)).collect();
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0x1 | 0x8) } == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}
unsafe fn replacement_map_path() -> PathBuf {
    (*APP).persistence_dir.join("download-replacements.json")
}
unsafe fn persist_replacement_targets() -> std::io::Result<()> {
    let path = replacement_map_path();
    let tmp = path.with_extension("json.new");
    std::fs::create_dir_all((*APP).persistence_dir.as_path())?;
    let bytes = serde_json::to_vec(&(*APP).replacement_targets)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(&tmp, bytes)?;
    publish_replacement(&tmp, &path)
}
unsafe fn load_replacement_targets() {
    let path = replacement_map_path();
    let Ok(bytes) = std::fs::read(path) else { return };
    if bytes.len() > 128 * 1024 { return; }
    let Ok(saved) = serde_json::from_slice::<HashMap<u64, String>>(&bytes) else { return };
    for (id, target) in saved {
        let Some(d) = (*APP).downloads.iter().find(|d| d.id == id) else { continue };
        let source = PathBuf::from(&d.destination);
        let target_path = PathBuf::from(&target);
        let expected_prefix = format!(".{}.fluxodm-replacement-{id}-", d.name);
        let source_name = source.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let valid = source.is_absolute()
            && target_path.is_absolute()
            && target_path.file_name().and_then(|n| n.to_str()) == Some(d.name.as_str())
            && source.parent() == target_path.parent()
            && source_name.starts_with(&expected_prefix)
            && source_name.ends_with(".tmp");
        if valid {
            (*APP).replacement_targets.insert(id, target);
        }
    }
}
unsafe fn recover_completed_replacements() {
    let ids: Vec<u64> = (*APP).replacement_targets.keys().copied().collect();
    for id in ids {
        let Some(idx) = (*APP).downloads.iter().position(|d| d.id == id) else { continue };
        let source = PathBuf::from((&(*APP).downloads)[idx].destination.clone());
        let Some(target) = (*APP).replacement_targets.get(&id).cloned() else { continue };
        let target_path = PathBuf::from(target);
        if (&(*APP).downloads)[idx].status == Status::Complete && source.is_file() {
            if publish_replacement(&source, &target_path).is_ok() {
                (&mut (*APP).downloads)[idx].destination = target_path.to_string_lossy().into_owned();
                (*APP).replacement_targets.remove(&id);
                (*APP).persistence_dirty = true;
            }
        } else if (&(*APP).downloads)[idx].status == Status::Complete && !source.exists() && target_path.is_file() {
            (&mut (*APP).downloads)[idx].destination = target_path.to_string_lossy().into_owned();
            (*APP).replacement_targets.remove(&id);
            (*APP).persistence_dirty = true;
        }
    }
    let _ = persist_replacement_targets();
}

#[cfg(test)]
mod duplicate_download_tests {
    use super::*;

    #[test]
    fn duplicate_urls_ignore_fragments_but_compare_queries() {
        assert!(same_download_url(
            "https://example.test/file.zip?token=one#top",
            "https://example.test/file.zip?token=one"
        ));
        assert!(!same_download_url(
            "https://example.test/file.zip?token=one",
            "https://example.test/file.zip?token=two"
        ));
        assert!(!same_download_url("not a URL", "https://example.test/file.zip"));
    }

    #[test]
    fn replacement_publishes_new_file_atomically_over_existing_file() {
        let root = std::env::temp_dir().join(format!(
            "fluxodm-safe-replace-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let source = root.join(".installer.exe.fluxodm-replacement-1-0.tmp");
        let target = root.join("installer.exe");
        std::fs::write(&source, b"new file").unwrap();
        std::fs::write(&target, b"old file").unwrap();

        unsafe { publish_replacement(&source, &target).unwrap(); }

        assert_eq!(std::fs::read(&target).unwrap(), b"new file");
        assert!(!source.exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_replacement_leaves_original_untouched() {
        let root = std::env::temp_dir().join(format!(
            "fluxodm-safe-replace-fail-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let missing_source = root.join("missing.tmp");
        let target = root.join("installer.exe");
        std::fs::write(&target, b"old file").unwrap();
        assert!(unsafe { publish_replacement(&missing_source, &target) }.is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"old file");
        std::fs::remove_dir_all(root).unwrap();
    }
}
