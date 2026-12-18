#![cfg_attr(not(test), windows_subsystem = "windows")]
#[allow(dead_code)]
mod browser_bridge;
#[cfg(windows)]
#[allow(dead_code)]
mod browser_ipc;
mod browser_rules;
mod engine;
mod model;
mod queues;
mod torrent;
mod torrent_registry;
mod transport;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod win32;
fn main() {
    #[cfg(windows)]
    ui::run();
}
