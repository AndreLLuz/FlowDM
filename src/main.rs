#![cfg_attr(not(test), windows_subsystem = "windows")]
mod engine;
mod model;
mod queues;
mod torrent;
mod transport;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod win32;
fn main() {
    #[cfg(windows)]
    ui::run();
}
