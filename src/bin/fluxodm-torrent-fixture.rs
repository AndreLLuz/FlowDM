//! Loopback-only fixture for manual and integration tests. No public tracker/DHT.
use anyhow::Result;
use librqbit::*;
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, TcpListener},
    path::PathBuf,
};
#[tokio::main]
async fn main() -> Result<()> {
    let root = PathBuf::from(std::env::args_os().nth(1).expect("fixture root required"));
    std::fs::create_dir(&root)?;
    let seed = root.join("seed");
    std::fs::create_dir(&seed)?;
    for (name, offset) in [("primeiro.bin", 0), ("segundo.bin", 7)] {
        let bytes: Vec<u8> = (0..1048576).map(|i| ((i + offset) % 251) as u8).collect();
        std::fs::write(seed.join(name), bytes)?;
    }
    let tracker = TcpListener::bind("127.0.0.1:0")?;
    let tracker_url = format!("http://{}/announce", tracker.local_addr()?);
    let torrent = create_torrent(
        &seed,
        CreateTorrentOptions {
            name: Some("FluxoDM-local"),
            trackers: vec![tracker_url.clone()],
            piece_length: Some(32768),
        },
        &spawn_utils::BlockingSpawner::new(2),
    )
    .await?;
    let metadata = torrent.as_bytes()?;
    std::fs::write(root.join("fixture.torrent"), &metadata)?;
    let session = Session::new_with_opts(
        seed.clone(),
        SessionOptions {
            dht: None,
            disable_trackers: true,
            disable_local_service_discovery: true,
            listen: Some(ListenerOptions {
                listen_addr: (Ipv4Addr::LOCALHOST, 0).into(),
                enable_upnp_port_forwarding: false,
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .await?;
    let port = session.listen_addr().unwrap().port();
    let h = session
        .add_torrent(
            AddTorrent::from_bytes(metadata),
            Some(AddTorrentOptions {
                overwrite: true,
                output_folder: Some(seed.to_string_lossy().into_owned()),
                disable_trackers: true,
                ..Default::default()
            }),
        )
        .await?
        .into_handle()
        .unwrap();
    h.wait_until_initialized().await?;
    std::thread::spawn(move || {
        for stream in tracker.incoming() {
            let Ok(mut stream) = stream else { break };
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(3)));
            let mut request = [0; 8192];
            if stream.read(&mut request).is_err() {
                continue;
            }
            let mut body = b"d8:intervali5e5:peers6:".to_vec();
            body.extend_from_slice(&[127, 0, 0, 1, (port >> 8) as u8, port as u8]);
            body.push(b'e');
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(header.as_bytes());
            let _ = stream.write_all(&body);
        }
    });
    let magnet = format!(
        "magnet:?xt=urn:btih:{}&tr={}",
        torrent.info_hash().as_string(),
        tracker_url
    );
    std::fs::write(root.join("magnet.txt"), &magnet)?;
    println!("READY {}\n{}\nseed={port}", root.display(), magnet);
    tokio::time::sleep(std::time::Duration::from_secs(1800)).await;
    session.stop().await;
    Ok(())
}
