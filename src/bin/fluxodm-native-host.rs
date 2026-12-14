#[path = "../browser_bridge.rs"]
mod browser_bridge;
#[path = "../browser_ipc.rs"]
mod browser_ipc;
fn main() {
    if let Err(_error) = browser_bridge::run_host() {
        // stderr nunca e canal do protocolo; sem dados da URL em logs.
        std::process::exit(1);
    }
}
