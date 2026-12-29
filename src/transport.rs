//! WinHTTP transport using OS certificate validation. No insecure fallback.
use std::{
    ffi::c_void,
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    mem::{size_of, zeroed},
    os::windows::{
        ffi::OsStrExt,
        fs::{FileExt, FileTimesExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
type Handle = *mut c_void;
#[link(name = "kernel32")]
unsafe extern "system" {
    fn MoveFileW(existing: *const u16, new_name: *const u16) -> i32;
}
pub const HTTP_CONNECTION_CHOICES: [u8; 6] = [1, 2, 4, 8, 16, 32];
pub fn normalize_http_connection_choice(value: u8) -> Option<u8> {
    if HTTP_CONNECTION_CHOICES.contains(&value) {
        return Some(value);
    }
    if (1..=20).contains(&value) {
        return HTTP_CONNECTION_CHOICES
            .iter()
            .copied()
            .filter(|&choice| choice <= value)
            .max();
    }
    None
}
include!("transport_winhttp.rs");
include!("transport_validators.rs");
include!("transport_paths.rs");

include!("transport_redirects.rs");

include!("transport_request_options.rs");
include!("transport_request.rs");

include!("transport_state.rs");
include!("transport_publish.rs");
include!("transport_control.rs");
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferOutcome {
    Completed,
    Paused,
    QuotaPaused,
    Cancelled,
}

include!("transport_stream.rs");
/// Split a known-length download into balanced, disjoint inclusive byte ranges.
/// Unknown-length downloads must use the original streaming transport.
pub fn plan_segments(total: u64, requested: usize) -> io::Result<Vec<(u64, u64)>> {
    if total == 0 || !(1..=32).contains(&requested) {
        return Err(invalid("Quantidade de conexoes ou tamanho invalido."));
    }
    let count = requested.min(usize::try_from(total).unwrap_or(usize::MAX));
    let base = total / count as u64;
    let extra = total % count as u64;
    let mut ranges = Vec::with_capacity(count);
    let mut start = 0u64;
    for index in 0..count {
        let size = base + u64::from((index as u64) < extra);
        let end = start + size - 1;
        ranges.push((start, end));
        start = end + 1;
    }
    debug_assert_eq!(start, total);
    Ok(ranges)
}
include!("transport_segmented.rs");
include!("transport_persistence.rs");

fn parse_content_range(s: &str) -> io::Result<(u64, u64, u64)> {
    let v = s
        .strip_prefix("bytes ")
        .ok_or_else(|| invalid("Content-Range inválido."))?;
    let (span, total) = v
        .split_once('/')
        .ok_or_else(|| invalid("Content-Range inválido."))?;
    let (start, end) = span
        .split_once('-')
        .ok_or_else(|| invalid("Content-Range inválido."))?;
    let (start, end, total) = (
        start
            .parse()
            .map_err(|_| invalid("Content-Range inválido."))?,
        end.parse()
            .map_err(|_| invalid("Content-Range inválido."))?,
        total
            .parse()
            .map_err(|_| invalid("Content-Range inválido."))?,
    );
    if end < start || end >= total {
        return Err(invalid("Content-Range inválido."));
    }
    Ok((start, end, total))
}
include!("transport_legacy_download.rs");

include!("transport_tests.rs");
