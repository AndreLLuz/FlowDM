//! Consulta de metadados HTTP para descobrir o nome real de um download.
//!
//! A sonda usa `HEAD` primeiro e recorre a um unico `GET` com
//! `Range: bytes=0-0` somente quando o servidor responde `405` ou `501`.
//! Nenhum corpo de resposta e lido, nenhum arquivo e criado e nenhum cookie,
//! credencial ou cabecalho de autenticacao e enviado ao servidor de origem.
//! Redirecionamentos sao seguidos manualmente com limite de saltos, validacao
//! de URL e bloqueio de destinos internos quando a origem e publica. A unica
//! autenticacao usada e um token efemero para o proxy local da propria sonda,
//! removido antes de qualquer encaminhamento.
#![allow(dead_code)]

use crate::http_filename::{
    extension_of, filename_from_url, parse_content_disposition, sanitize_filename,
    DestinationState, FilenameMetadata,
};
use ring::rand::{SecureRandom, SystemRandom};
use std::{
    collections::{HashMap, HashSet},
    ffi::c_void,
    fmt, io,
    io::{Read, Write},
    net::{
        IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs,
    },
    ptr::{null, null_mut},
    sync::{
        atomic::AtomicUsize,
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Condvar, Mutex, OnceLock,
    },
    thread,
    time::{Duration, Instant},
};

/// Mesmo limite de URL usado pelo restante do aplicativo.
pub const MAX_PROBE_URL_LEN: usize = 8192;

include!("http_metadata_winhttp_ffi.rs");

/// Falhas da consulta de metadados. As mensagens nao incluem a URL para nao
/// vazar tokens de URLs assinadas em logs ou dialogos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetadataError {
    InvalidUrl,
    Cancelled,
    Timeout,
    HeaderTooLarge,
    OriginUnverified,
    RedirectMissingLocation,
    RedirectLimit,
    RedirectLoop,
    RedirectInvalid,
    RedirectBlockedTarget,
    RedirectUnverified,
    HttpStatus(u16),
    TlsFailure,
    Transport(i32),
    Internal,
}

impl fmt::Display for MetadataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUrl => write!(f, "URL invalida para consulta de metadados."),
            Self::Cancelled => write!(f, "Consulta de metadados cancelada."),
            Self::Timeout => write!(f, "Tempo esgotado na consulta de metadados."),
            Self::HeaderTooLarge => write!(f, "Cabecalhos HTTP acima do limite permitido."),
            Self::OriginUnverified => {
                write!(f, "Nao foi possivel verificar a origem da consulta.")
            }
            Self::RedirectMissingLocation => write!(f, "Redirecionamento sem Location."),
            Self::RedirectLimit => write!(f, "Limite de redirecionamentos excedido."),
            Self::RedirectLoop => write!(f, "Ciclo de redirecionamentos detectado."),
            Self::RedirectInvalid => write!(f, "Redirecionamento invalido ou inseguro."),
            Self::RedirectBlockedTarget => {
                write!(f, "Redirecionamento para destino nao publico bloqueado.")
            }
            Self::RedirectUnverified => {
                write!(f, "Nao foi possivel validar o destino do redirecionamento.")
            }
            Self::HttpStatus(code) => write!(f, "Resposta HTTP {code}."),
            Self::TlsFailure => write!(f, "Falha na validacao TLS."),
            Self::Transport(code) => write!(f, "Falha de transporte WinHTTP ({code})."),
            Self::Internal => write!(f, "Falha interna na consulta de metadados."),
        }
    }
}

impl std::error::Error for MetadataError {}

/// Limites da sonda HTTP. Todos os valores sao configurÃ¡veis nos testes.
#[derive(Debug, Clone)]
pub struct MetadataOptions {
    pub resolve_timeout: Duration,
    pub connect_timeout: Duration,
    pub send_timeout: Duration,
    pub receive_timeout: Duration,
    pub total_timeout: Duration,
    pub max_redirects: usize,
    pub max_header_bytes: usize,
}

impl Default for MetadataOptions {
    fn default() -> Self {
        Self {
            resolve_timeout: Duration::from_millis(3000),
            connect_timeout: Duration::from_millis(4000),
            send_timeout: Duration::from_millis(5000),
            receive_timeout: Duration::from_millis(6000),
            total_timeout: Duration::from_millis(10000),
            max_redirects: 5,
            max_header_bytes: 32 * 1024,
        }
    }
}

impl MetadataOptions {
    fn for_tests() -> Self {
        Self {
            resolve_timeout: Duration::from_millis(1000),
            connect_timeout: Duration::from_millis(1000),
            send_timeout: Duration::from_millis(1000),
            receive_timeout: Duration::from_millis(1000),
            total_timeout: Duration::from_millis(3000),
            max_redirects: 5,
            max_header_bytes: 16 * 1024,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeMethod {
    Head,
    GetRange,
}

/// Metadados obtidos sem baixar o corpo. `final_url` e a URL efetivamente
/// consultada depois dos redirecionamentos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpMetadata {
    pub requested_url: String,
    pub final_url: String,
    pub status: u16,
    pub method: ProbeMethod,
    pub redirect_count: usize,
    pub content_disposition: Vec<String>,
    pub content_type: Option<String>,
}

include!("http_metadata_handles.rs");

include!("http_metadata_url.rs");

include!("http_metadata_dns.rs");

include!("http_metadata_origin.rs");

include!("http_metadata_headers.rs");

include!("http_metadata_async.rs");

include!("http_metadata_proxy_auth.rs");

include!("http_metadata_proxy_io.rs");

include!("http_metadata_winsock.rs");

include!("http_metadata_proxy.rs");

include!("http_metadata_request.rs");

include!("http_metadata_probe.rs");

include!("http_metadata_names.rs");

#[cfg(test)]
#[path = "http_metadata_rev4_tests.rs"]
mod rev4_tests;

include!("http_metadata_tests.rs");
