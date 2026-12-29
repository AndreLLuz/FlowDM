pub const BRAVE_CHROME_KEY: &str =
    r"HKCU\Software\Google\Chrome\NativeMessagingHosts\br.com.fluxodm.bridge";
pub const EDGE_KEY: &str =
    r"HKCU\Software\Microsoft\Edge\NativeMessagingHosts\br.com.fluxodm.bridge";
pub const FIREFOX_KEY: &str = r"HKCU\Software\Mozilla\NativeMessagingHosts\br.com.fluxodm.bridge";

pub fn checkbox_target(id: i32) -> Option<&'static str> {
    match id {
        5020 | 5021 | 5024 => Some("--BraveChrome"),
        5022 => Some("--Edge"),
        5023 => Some("--Firefox"),
        _ => None,
    }
}

#[cfg(windows)]
#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(
        key: isize,
        subkey: *const u16,
        value: *const u16,
        flags: u32,
        kind: *mut u32,
        data: *mut std::ffi::c_void,
        size: *mut u32,
    ) -> i32;
    fn RegOpenKeyExW(
        key: isize,
        subkey: *const u16,
        options: u32,
        access: u32,
        result: *mut isize,
    ) -> i32;
    fn RegSetValueExW(
        key: isize,
        name: *const u16,
        reserved: u32,
        kind: u32,
        data: *const u8,
        size: u32,
    ) -> i32;
    fn RegDeleteValueW(key: isize, name: *const u16) -> i32;
    fn RegCloseKey(key: isize) -> i32;
}

#[cfg(windows)]
pub fn write_user_string(key: &str, name: &str, value: Option<&str>) -> std::io::Result<()> {
    let subkey = key.strip_prefix("HKCU\\").ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Expected HKCU registry path",
        )
    })?;
    let subkey: Vec<u16> = subkey.encode_utf16().chain(Some(0)).collect();
    let name: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let mut handle = 0;
    let result = unsafe {
        RegOpenKeyExW(
            0x80000001u32 as i32 as isize,
            subkey.as_ptr(),
            0,
            2,
            &mut handle,
        )
    };
    if result != 0 {
        return Err(std::io::Error::from_raw_os_error(result));
    }
    let result = unsafe {
        let result = if let Some(value) = value {
            let value: Vec<u16> = value.encode_utf16().chain(Some(0)).collect();
            RegSetValueExW(
                handle,
                name.as_ptr(),
                0,
                1,
                value.as_ptr().cast(),
                (value.len() * 2) as u32,
            )
        } else {
            RegDeleteValueW(handle, name.as_ptr())
        };
        RegCloseKey(handle);
        result
    };
    match result {
        0 => Ok(()),
        2 if value.is_none() => Ok(()),
        code => Err(std::io::Error::from_raw_os_error(code)),
    }
}

#[cfg(windows)]
pub fn query_string(key: &str, name: Option<&str>) -> std::io::Result<Option<String>> {
    use std::ptr::{null, null_mut};
    let subkey = key.strip_prefix("HKCU\\").ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Expected HKCU registry path",
        )
    })?;
    let subkey: Vec<u16> = subkey.encode_utf16().chain(Some(0)).collect();
    let name = name.map(|s| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>());
    let mut buffer = vec![0u16; 32768];
    let mut size = (buffer.len() * 2) as u32;
    // HKEY_CURRENT_USER; string types only, without expanding environment variables.
    let result = unsafe {
        RegGetValueW(
            0x80000001u32 as i32 as isize,
            subkey.as_ptr(),
            name.as_ref().map_or(null(), |s| s.as_ptr()),
            0x10000006,
            null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    match result {
        0 => {
            let length = (size as usize / 2).min(buffer.len());
            let end = buffer[..length]
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(length);
            Ok(Some(String::from_utf16_lossy(&buffer[..end])))
        }
        2 | 3 => Ok(None),
        code => Err(std::io::Error::from_raw_os_error(code)),
    }
}

#[cfg(windows)]
pub fn query_default_value(key: &str) -> std::io::Result<Option<String>> {
    Ok(query_string(key, None)?.filter(|value| !value.trim().is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_targets_use_shared_chrome_and_separate_edge_keys() {
        assert!(BRAVE_CHROME_KEY.contains(r"Software\Google\Chrome\NativeMessagingHosts"));
        assert!(EDGE_KEY.contains(r"Software\Microsoft\Edge\NativeMessagingHosts"));
        assert_ne!(BRAVE_CHROME_KEY, EDGE_KEY);
    }

    #[test]
    fn browser_checkboxes_share_target_and_exclude_unsupported_browsers() {
        assert_eq!(checkbox_target(5020), Some("--BraveChrome"));
        assert_eq!(checkbox_target(5021), Some("--BraveChrome"));
        assert_eq!(checkbox_target(5022), Some("--Edge"));
        assert_eq!(checkbox_target(5023), Some("--Firefox"));
        assert_eq!(checkbox_target(5024), Some("--BraveChrome"));
    }

    #[cfg(windows)]
    #[test]
    fn native_registry_read_handles_missing_keys_and_invalid_root() {
        assert!(
            query_string(r"HKCU\Software\FlowDM-test-nonexistent-2d0ef46a", None)
                .unwrap()
                .is_none()
        );
        assert_eq!(
            query_string(r"HKLM\Software", None).unwrap_err().kind(),
            std::io::ErrorKind::InvalidInput
        );
    }

    #[cfg(windows)]
    #[test]
    fn registry_read_timing() {
        use std::time::Instant;
        let start = Instant::now();
        for _ in 0..10 {
            let _ = query_default_value(BRAVE_CHROME_KEY);
            let _ = query_default_value(EDGE_KEY);
        }
        println!("Native 10 browser pairs: {:?} ", start.elapsed());
        let start = Instant::now();
        for _ in 0..10 {
            let _ = query_string(
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                Some("FlowDM"),
            );
        }
        println!("Native 10 startup reads: {:?}", start.elapsed());
    }
}
