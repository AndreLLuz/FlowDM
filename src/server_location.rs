//! Offline country lookup from the DNS addresses of an HTTP download host.
use std::net::{IpAddr, ToSocketAddrs};
use std::sync::Mutex;

const IPV4: &[u8] = include_bytes!("../assets/geo/ipv4.bin");
const IPV6: &[u8] = include_bytes!("../assets/geo/ipv6.bin");
const FLAGS: &[u8] = include_bytes!("../assets/geo/flags.bin");

#[derive(Clone)]
pub enum Location {
    Pending,
    Unknown,
    Country([u8; 2]),
}

static LOOKUP: Mutex<Option<(String, Location)>> = Mutex::new(None);

fn country_for(ip: IpAddr) -> Option<[u8; 2]> {
    let (data, address): (&[u8], Vec<u8>) = match ip {
        IpAddr::V4(ip) => (IPV4, ip.octets().to_vec()),
        IpAddr::V6(ip) => (IPV6, ip.octets().to_vec()),
    };
    let n = address.len();
    let size = n * 2 + 2;
    let mut low = 0;
    let mut high = data.len() / size;
    while low < high {
        let mid = low + (high - low) / 2;
        let row = &data[mid * size..(mid + 1) * size];
        if address.as_slice() < &row[..n] {
            high = mid;
        } else if address.as_slice() > &row[n..2 * n] {
            low = mid + 1;
        } else {
            return Some([row[2 * n], row[2 * n + 1]]);
        }
    }
    None
}

pub fn host(url: &str) -> Option<String> {
    let url = url::Url::parse(url).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    Some(url.host_str()?.trim_matches(['[', ']']).to_owned())
}

fn resolve(host: &str) -> Location {
    let Ok(addresses) = (host, 443).to_socket_addrs() else {
        return Location::Unknown;
    };
    let mut country = None;
    for address in addresses {
        let Some(code) = country_for(address.ip()) else {
            return Location::Unknown;
        };
        if country.is_some_and(|previous| previous != code) {
            return Location::Unknown;
        }
        country = Some(code);
    }
    country.map_or(Location::Unknown, Location::Country)
}

pub fn lookup(host: &str) -> Location {
    let Ok(mut state) = LOOKUP.lock() else {
        return Location::Unknown;
    };
    if let Some((key, result)) = state.as_ref() {
        if key == host {
            return result.clone();
        }
        // Keep at most one DNS worker active, even when the selection changes.
        if matches!(result, Location::Pending) {
            return Location::Pending;
        }
    }
    let key = host.to_owned();
    *state = Some((key.clone(), Location::Pending));
    if std::thread::Builder::new()
        .name("server-location".into())
        .spawn(move || {
            let result = resolve(&key);
            if let Ok(mut state) = LOOKUP.lock() {
                *state = Some((key, result));
            }
        })
        .is_err()
    {
        *state = Some((host.to_owned(), Location::Unknown));
        return Location::Unknown;
    }
    Location::Pending
}

pub fn flag(code: [u8; 2]) -> Option<(usize, usize, &'static [u8])> {
    let mut remaining = FLAGS;
    while remaining.len() >= 4 {
        let width = remaining[2] as usize;
        let height = remaining[3] as usize;
        let end = 4 + width * height * 3;
        if end > remaining.len() {
            return None;
        }
        if remaining[..2] == code {
            return Some((width, height, &remaining[4..end]));
        }
        remaining = &remaining[end..];
    }
    None
}

#[link(name = "kernel32")]
extern "system" {
    fn GetGeoInfoEx(location: *const u16, kind: u32, data: *mut u16, size: i32) -> i32;
}

pub fn country_name(code: [u8; 2]) -> String {
    let name = [code[0] as u16, code[1] as u16, 0];
    let mut buffer = [0u16; 128];
    let count = unsafe { GetGeoInfoEx(name.as_ptr(), 8, buffer.as_mut_ptr(), buffer.len() as i32) };
    if count > 1 {
        String::from_utf16_lossy(&buffer[..count as usize - 1])
    } else {
        String::from_utf8_lossy(&code).into_owned()
    }
}
