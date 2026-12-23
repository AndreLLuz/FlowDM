#![cfg_attr(not(test), windows_subsystem = "windows")]
#[allow(dead_code)]
mod browser_bridge;
#[cfg(windows)]
#[allow(dead_code)]
mod browser_ipc;
mod browser_rules;
mod browser_registration;
mod engine;
#[allow(dead_code)]
mod http_filename;
#[allow(dead_code)]
mod http_metadata;
mod metadata_service;
mod model;
mod queues;
mod server_connections;
#[cfg(windows)]
mod server_location;
mod torrent;
mod torrent_registry;
mod transport;
mod volume_quota;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod win32;
fn main() {
    #[cfg(windows)]
    ui::run();
}
