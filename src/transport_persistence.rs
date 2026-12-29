// Crash-safe recovery metadata for HTTP partial files.
// This file is included by transport.rs, alongside the range engine.
#[cfg(test)]
include!("transport_persistence_tests.rs");
const RESUME_MAGIC: &[u8; 8] = b"FLUXRS05";
const RESUME_VERSION: u32 = 2;
const RESUME_MAX: u64 = 128 * 1024;

pub fn resume_path(destination: &Path) -> PathBuf {
    let mut value = destination.as_os_str().to_os_string();
    value.push(".fluxresume");
    PathBuf::from(value)
}
#[derive(Debug, Clone)]
pub struct RecoveryDescriptor {
    pub url: String,
    pub total: Option<u64>,
    pub validator: Option<String>,
    pub segments: Vec<(u64, u64, u64)>,
    pub bytes: u64,
    pub part_size: u64,
    pub part_last_write: u64,
    pub fingerprint: [u8; 32],
    pub part_path: PathBuf,
    pub server_modified: Option<std::time::SystemTime>,
}
include!("transport_recovery_validation.rs");
include!("transport_recovery_codec.rs");
include!("transport_recovery_state.rs");
pub fn save_recovery(destination: &Path, descriptor: &RecoveryDescriptor) -> io::Result<()> {
    let data = encode_descriptor(descriptor, destination)?;
    let path = resume_path(destination);
    let mut tmp_os = path.as_os_str().to_os_string();
    tmp_os.push(".new");
    let tmp = PathBuf::from(tmp_os);
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&tmp)?;
    file.write_all(&data)?;
    file.sync_all()?;
    drop(file);
    // Metadata is replaced only after the temporary file was synchronized.
    // Atomic MoveFileExW(REPLACE_EXISTING) preserves the old descriptor on failure.
    let src = wide(&tmp.to_string_lossy());
    let dst = wide(&path.to_string_lossy());
    unsafe {
        #[link(name = "kernel32")]
        extern "system" {
            fn MoveFileExW(source: *const u16, target: *const u16, flags: u32) -> i32;
        }
        check(MoveFileExW(src.as_ptr(), dst.as_ptr(), 0x1 | 0x8))?;
    }
    Ok(())
}
pub fn load_recovery(destination: &Path) -> io::Result<RecoveryDescriptor> {
    let path = resume_path(destination);
    let mut file = File::open(path)?;
    if file.metadata()?.len() > RESUME_MAX {
        return Err(invalid("Metadados excedem limite."));
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    decode_descriptor(&bytes, destination)
}
pub fn remove_recovery(destination: &Path) -> io::Result<()> {
    match fs::remove_file(resume_path(destination)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}
