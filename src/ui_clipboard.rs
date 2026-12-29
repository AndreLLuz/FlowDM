const CLIPBOARD_CAPTURE_PREFERENCE: &str = "clipboard-auto-downloads.txt";
const MAX_CLIPBOARD_BYTES: usize = 64 * 1024;

fn read_clipboard_capture_preference(dir: &std::path::Path) -> bool {
    std::fs::read_to_string(dir.join(CLIPBOARD_CAPTURE_PREFERENCE))
        .map(|value| value.trim() == "1")
        .unwrap_or(false)
}

fn write_clipboard_capture_preference(dir: &std::path::Path, enabled: bool) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(
        dir.join(CLIPBOARD_CAPTURE_PREFERENCE),
        if enabled { "1" } else { "0" },
    )
}

fn next_clipboard_candidate(
    previous: &mut Option<String>,
    candidate: Option<String>,
) -> Option<String> {
    let Some(candidate) = candidate else {
        *previous = None;
        return None;
    };
    if previous.as_deref() == Some(candidate.as_str()) {
        return None;
    }
    *previous = Some(candidate.clone());
    Some(candidate)
}

#[link(name = "user32")]
extern "system" {
    fn AddClipboardFormatListener(window: Hwnd) -> i32;
    fn RemoveClipboardFormatListener(window: Hwnd) -> i32;
    fn GetClipboardData(format: u32) -> Handle;
}

#[link(name = "kernel32")]
extern "system" {
    fn GlobalSize(memory: Handle) -> usize;
}

unsafe fn set_clipboard_capture_listener(enabled: bool) -> std::io::Result<()> {
    if enabled == (*APP).clipboard_listener_active {
        return Ok(());
    }
    let result = if enabled {
        AddClipboardFormatListener((*APP).main)
    } else {
        RemoveClipboardFormatListener((*APP).main)
    };
    if result == 0 {
        return Err(std::io::Error::last_os_error());
    }
    (*APP).clipboard_listener_active = enabled;
    (*APP).last_clipboard_candidate = None;
    Ok(())
}

unsafe fn read_clipboard_unicode_text() -> Option<String> {
    if OpenClipboard((*APP).main) == 0 {
        return None;
    }
    let result = (|| {
        let memory = GetClipboardData(13); // CF_UNICODETEXT
        if memory.is_null() {
            return None;
        }
        let bytes = GlobalSize(memory);
        if bytes < 2 || bytes > MAX_CLIPBOARD_BYTES {
            return None;
        }
        let data = GlobalLock(memory) as *const u16;
        if data.is_null() {
            return None;
        }
        let units = bytes / std::mem::size_of::<u16>();
        let text = std::slice::from_raw_parts(data, units);
        let value = text
            .iter()
            .position(|unit| *unit == 0)
            .and_then(|end| String::from_utf16(&text[..end]).ok());
        GlobalUnlock(memory);
        value
    })();
    CloseClipboard();
    result
}

unsafe fn handle_clipboard_update() {
    if !(*APP).clipboard_auto_capture || !(*APP).clipboard_listener_active || (*APP).closing {
        return;
    }
    let text = read_clipboard_unicode_text();
    let candidate = text.as_deref().and_then(|value| {
        let Ok((rules, _)) = crate::browser_rules::read_for_host() else {
            return None;
        };
        crate::browser_rules::clipboard_download_candidate(value, &rules)
    });
    let Some(url) = next_clipboard_candidate(&mut (*APP).last_clipboard_candidate, candidate)
    else {
        return;
    };
    if capture_refreshed_download_link(&url, None) { return; }
    let Some(filename) = crate::http_filename::filename_from_url(&url) else {
        return;
    };
    let confirm = open_confirm(true);
    if confirm.is_null() {
        return;
    }
    (*APP).auto_capture_windows.insert(confirm);
    set_text(item(confirm, 301), &url);
    refresh_confirmation_metadata(confirm, &url, Some(&filename));
    ShowWindow(confirm, 5);
    present_window(confirm);
}

#[cfg(test)]
mod clipboard_tests {
    use super::*;

    #[test]
    fn clipboard_candidate_is_deduplicated_until_other_content_is_copied() {
        let mut last = None;
        assert_eq!(
            next_clipboard_candidate(&mut last, Some("https://example.test/file.zip".into())),
            Some("https://example.test/file.zip".into())
        );
        assert_eq!(
            next_clipboard_candidate(&mut last, Some("https://example.test/file.zip".into())),
            None
        );
        assert_eq!(next_clipboard_candidate(&mut last, None), None);
        assert_eq!(
            next_clipboard_candidate(&mut last, Some("https://example.test/file.zip".into())),
            Some("https://example.test/file.zip".into())
        );
    }

    #[test]
    fn clipboard_preference_defaults_off_and_persists() {
        let dir = std::env::temp_dir().join(format!(
            "flowdm-clipboard-preference-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!read_clipboard_capture_preference(&dir));
        write_clipboard_capture_preference(&dir, true).unwrap();
        assert!(read_clipboard_capture_preference(&dir));
        write_clipboard_capture_preference(&dir, false).unwrap();
        assert!(!read_clipboard_capture_preference(&dir));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
