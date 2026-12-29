fn io_would_retry(kind: io::ErrorKind) -> bool {
    matches!(
        kind,
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
    )
}

fn write_all_bounded(
    stream: &mut TcpStream,
    mut bytes: &[u8],
    deadline: Instant,
    cancel: &AtomicBool,
    stop: &AtomicBool,
) -> bool {
    let _ = stream.set_write_timeout(Some(PROXY_IO_POLL));
    while !bytes.is_empty() {
        if stop.load(Ordering::Acquire)
            || cancel.load(Ordering::Acquire)
            || Instant::now() >= deadline
        {
            return false;
        }
        match stream.write(bytes) {
            Ok(0) => return false,
            Ok(written) => bytes = &bytes[written..],
            Err(error) if io_would_retry(error.kind()) => continue,
            Err(_) => return false,
        }
    }
    true
}

fn read_proxy_head(
    stream: &mut TcpStream,
    deadline: Instant,
    cancel: &AtomicBool,
    stop: &AtomicBool,
) -> Option<(Vec<u8>, Vec<u8>)> {
    let _ = stream.set_read_timeout(Some(PROXY_IO_POLL));
    let mut data = Vec::new();
    let mut buffer = [0u8; 2048];
    loop {
        if stop.load(Ordering::Acquire)
            || cancel.load(Ordering::Acquire)
            || Instant::now() >= deadline
        {
            return None;
        }
        match stream.read(&mut buffer) {
            Ok(0) => return None,
            Ok(count) => {
                data.extend_from_slice(&buffer[..count]);
                if let Some(position) = data.windows(4).position(|window| window == b"\r\n\r\n") {
                    let end = position + 4;
                    return Some((data[..end].to_vec(), data[end..].to_vec()));
                }
                if data.len() > MAX_PROXY_HEAD_BYTES {
                    return None;
                }
            }
            Err(error) if io_would_retry(error.kind()) => continue,
            Err(_) => return None,
        }
    }
}
