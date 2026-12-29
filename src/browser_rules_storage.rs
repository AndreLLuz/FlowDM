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
