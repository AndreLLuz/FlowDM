//! Native Messaging v0.1.2: host independente e canal local de integracao.
//! Nenhuma URL recebida sera executada por shell ou baixada automaticamente.
use serde_json::{json, Value};
#[cfg(not(windows))]
use std::process::Command;
use std::{
    io::{self, Read, Write},
    path::Path,
};
pub const MAX_MESSAGE: usize = 65536;
pub const MAX_URL: usize = 8192;
const OFFICIAL_ORIGIN: &str = "chrome-extension://hoijmklneijgogldgnhekipgponlhpph/";
const CHROME_STORE_ORIGIN: &str = "chrome-extension://cjiphijefhdnifffnohppmlphmahecff/";
const EDGE_STORE_ORIGIN: &str = "chrome-extension://ekcndpjplneiebpfchciobpfkhiegfpn/";
const FIREFOX_EXTENSION_ID: &str = "flowdm@andrelluz.github.io";
const OFFICIAL_ORIGINS: [&str; 4] = [
    OFFICIAL_ORIGIN,
    CHROME_STORE_ORIGIN,
    EDGE_STORE_ORIGIN,
    FIREFOX_EXTENSION_ID,
];

fn is_official_origin(origin: &str) -> bool {
    OFFICIAL_ORIGINS.iter().any(|approved| *approved == origin)
}
include!("browser_bridge_delivery.rs");
include!("browser_bridge_validation.rs");

include!("browser_bridge_protocol.rs");
include!("browser_bridge_framing.rs");
include!("browser_bridge_host.rs");
include!("browser_bridge_tests.rs");
