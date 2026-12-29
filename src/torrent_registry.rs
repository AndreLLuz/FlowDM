//! Durable torrent task index independent from HTTP catalog.
use crate::model::PauseReason;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
const MAGIC: &[u8; 8] = b"FLUXTO09";
const MAX: usize = 2 * 1024 * 1024;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: u64,
    pub source: String,
    pub destination: PathBuf,
    pub files: Vec<usize>,
    pub down: u32,
    pub up: u32,
    pub status: String,
    pub progress: u64,
    pub total: u64,
    pub started_at: String,
    pub last_attempt_at: String,
    pub last_rate: u64,
    pub last_remaining: u64,
    pub info_hash: String,
    /// Why the task is paused; Manual for legacy records. Queue stop and
    /// program shutdown record Shutdown so queues can auto-resume it,
    /// exactly like HTTP tasks. Persisted only when not Manual.
    pub pause_reason: PauseReason,
    /// Maximum connected peers for this torrent. Persisted only when it
    /// differs from the default, so default records keep the old format.
    pub peers: u32,
}
include!("torrent_registry_codec.rs");
pub fn path(dir: &Path) -> PathBuf {
    dir.join("torrents-v1.dat")
}
pub fn read(dir: &Path) -> io::Result<Vec<Entry>> {
    let p = path(dir);
    if fs::metadata(&p)?.len() as usize > MAX {
        return Err(invalid("Historico muito grande"));
    }
    let file = fs::File::open(p)?;
    let mut bytes = Vec::new();
    file.take((MAX + 1) as u64).read_to_end(&mut bytes)?;
    decode(&bytes)
}
pub fn save(dir: &Path, entries: &[Entry]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let data = encode(entries)?;
    let tmp = dir.join("torrents-v1.dat.new");
    let target = path(dir);
    {
        let mut f = fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&tmp)?;
        f.write_all(&data)?;
        f.sync_all()?
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        extern "system" {
            fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
        }
        let from: Vec<u16> = tmp.as_os_str().encode_wide().chain(Some(0)).collect();
        let to: Vec<u16> = target.as_os_str().encode_wide().chain(Some(0)).collect();
        if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0x1 | 0x8) } == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    #[cfg(not(windows))]
    {
        fs::rename(tmp, target)?;
    }
    Ok(())
}
include!("torrent_registry_tests.rs");
