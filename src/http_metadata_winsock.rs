/// Conexao TCP nao bloqueante (Winsock) com espera cancelavel (rev4, C1).
///
/// `TcpStream::connect_timeout` nao pode ser retomado: ao expirar descarta o
/// socket, entao dividir a espera em fatias reiniciava o handshake TCP a cada
/// fatia e impedia conexoes com latencia maior que a fatia; um erro imediato
/// (recusa, rede inalcancavel) fazia o laco girar ate o timeout. Aqui o socket
/// e criado uma unica vez por endereco, o `connect` e iniciado em modo nao
/// bloqueante e a espera usa `select` em fatias curtas, verificando
/// cancelamento, encerramento e prazo sem interromper o handshake em curso.
mod winsock_connect {
    use std::{
        net::{SocketAddr, TcpStream},
        os::windows::io::{FromRawSocket, RawSocket},
        ptr::null_mut,
        sync::{
            atomic::{AtomicBool, Ordering},
            Once,
        },
        time::{Duration, Instant},
    };

    type Socket = usize;

    const INVALID_SOCKET: Socket = usize::MAX;
    const AF_INET: i32 = 2;
    const AF_INET6: i32 = 23;
    const SOCK_STREAM: i32 = 1;
    const IPPROTO_TCP: i32 = 6;
    /// `FIONBIO` (`_IOW('f', 126, u_long)`).
    const FIONBIO: i32 = 0x8004_667Eu32 as i32;
    const SOL_SOCKET: i32 = 0xFFFF;
    const SO_ERROR: i32 = 0x1007;
    const WSAEWOULDBLOCK: i32 = 10035;
    const FD_SETSIZE: usize = 64;
    /// Granularidade da espera: define a latencia maxima de cancelamento.
    const WAIT_SLICE: Duration = Duration::from_millis(20);

    #[repr(C)]
    struct FdSet {
        fd_count: u32,
        fd_array: [Socket; FD_SETSIZE],
    }

    impl FdSet {
        fn single(socket: Socket) -> Self {
            let mut fd_array = [0; FD_SETSIZE];
            fd_array[0] = socket;
            Self {
                fd_count: 1,
                fd_array,
            }
        }
    }

    #[repr(C)]
    struct Timeval {
        tv_sec: i32,
        tv_usec: i32,
    }

    #[link(name = "ws2_32")]
    extern "system" {
        fn WSAStartup(version: u16, data: *mut u8) -> i32;
        fn WSAGetLastError() -> i32;
        fn socket(af: i32, kind: i32, protocol: i32) -> Socket;
        fn closesocket(s: Socket) -> i32;
        fn ioctlsocket(s: Socket, cmd: i32, argp: *mut u32) -> i32;
        fn connect(s: Socket, name: *const u8, namelen: i32) -> i32;
        fn select(
            nfds: i32,
            readfds: *mut FdSet,
            writefds: *mut FdSet,
            exceptfds: *mut FdSet,
            timeout: *const Timeval,
        ) -> i32;
        fn getsockopt(
            s: Socket,
            level: i32,
            optname: i32,
            optval: *mut u8,
            optlen: *mut i32,
        ) -> i32;
    }

    pub(super) enum Outcome {
        /// Handshake concluido; o `TcpStream` assume a propriedade do socket.
        Connected(TcpStream),
        /// Cancelamento ou encerramento solicitado durante a espera.
        Aborted,
        /// Erro imediato ou limite deste endereco atingido; tentar o proximo.
        Failed,
    }

    /// Dono exclusivo de um SOCKET: fecha em qualquer saida (erro, aborto,
    /// panic) e so abre mao do socket em `into_raw`.
    struct OwnedSocket(Socket);

    impl OwnedSocket {
        fn into_raw(self) -> Socket {
            let raw = self.0;
            std::mem::forget(self);
            raw
        }
    }

    impl Drop for OwnedSocket {
        fn drop(&mut self) {
            // SAFETY: `self.0` e um SOCKET valido criado por `socket()` e ainda
            // nao fechado; `into_raw` impede o fechamento duplo via `forget`.
            unsafe {
                closesocket(self.0);
            }
        }
    }

    fn ensure_winsock() {
        static INIT: Once = Once::new();
        INIT.call_once(|| {
            // WSADATA ocupa 408 bytes em x64; 512 bytes alinhados em 8 bastam.
            let mut data = [0u64; 64];
            // SAFETY: buffer valido e maior que WSADATA. A contagem de
            // referencias do WSAStartup e compartilhada com a biblioteca
            // padrao; nao ha WSACleanup (o processo mantem o Winsock ativo).
            unsafe {
                let _ = WSAStartup(0x0202, data.as_mut_ptr().cast());
            }
        });
    }

    /// Codifica `SOCKADDR_IN` (16 bytes) ou `SOCKADDR_IN6` (28 bytes).
    fn encode_sockaddr(address: &SocketAddr) -> ([u8; 28], i32, i32) {
        let mut buffer = [0u8; 28];
        match address {
            SocketAddr::V4(v4) => {
                buffer[0..2].copy_from_slice(&(AF_INET as u16).to_ne_bytes());
                buffer[2..4].copy_from_slice(&v4.port().to_be_bytes());
                buffer[4..8].copy_from_slice(&v4.ip().octets());
                (buffer, 16, AF_INET)
            }
            SocketAddr::V6(v6) => {
                buffer[0..2].copy_from_slice(&(AF_INET6 as u16).to_ne_bytes());
                buffer[2..4].copy_from_slice(&v6.port().to_be_bytes());
                // sin6_flowinfo (4..8) permanece 0.
                buffer[8..24].copy_from_slice(&v6.ip().octets());
                buffer[24..28].copy_from_slice(&v6.scope_id().to_ne_bytes());
                (buffer, 28, AF_INET6)
            }
        }
    }

    /// Conecta a `address` sem reiniciar o handshake. Retorna `Failed` assim
    /// que o erro for imediato ou `limit` for atingido; retorna `Aborted` em
    /// no maximo `WAIT_SLICE` apos `cancel`/`stop`.
    pub(super) fn connect_cancellable(
        address: &SocketAddr,
        limit: Instant,
        cancel: &AtomicBool,
        stop: &AtomicBool,
    ) -> Outcome {
        ensure_winsock();
        let (sockaddr, sockaddr_len, family) = encode_sockaddr(address);
        // SAFETY: todas as chamadas recebem ponteiros para valores locais que
        // vivem ate o fim do bloco; o SOCKET pertence ao `OwnedSocket`, que o
        // fecha em qualquer retorno antecipado; o socket so e entregue ao
        // `TcpStream` apos o handshake concluido e o retorno ao modo bloqueante.
        unsafe {
            let raw = socket(family, SOCK_STREAM, IPPROTO_TCP);
            if raw == INVALID_SOCKET {
                return Outcome::Failed;
            }
            let owned = OwnedSocket(raw);
            let mut mode: u32 = 1;
            if ioctlsocket(raw, FIONBIO, &mut mode) != 0 {
                return Outcome::Failed;
            }
            if connect(raw, sockaddr.as_ptr(), sockaddr_len) != 0 {
                if WSAGetLastError() != WSAEWOULDBLOCK {
                    return Outcome::Failed;
                }
                loop {
                    if stop.load(Ordering::Acquire) || cancel.load(Ordering::Acquire) {
                        return Outcome::Aborted;
                    }
                    let now = Instant::now();
                    if now >= limit {
                        return Outcome::Failed;
                    }
                    let slice = limit.saturating_duration_since(now).min(WAIT_SLICE);
                    let timeout = Timeval {
                        tv_sec: slice.as_secs() as i32,
                        tv_usec: slice.subsec_micros() as i32,
                    };
                    let mut writable = FdSet::single(raw);
                    let mut failed = FdSet::single(raw);
                    let ready = select(0, null_mut(), &mut writable, &mut failed, &timeout);
                    if ready < 0 {
                        return Outcome::Failed;
                    }
                    if ready == 0 {
                        continue;
                    }
                    let mut error: i32 = 0;
                    let mut size: i32 = std::mem::size_of::<i32>() as i32;
                    let queried = getsockopt(
                        raw,
                        SOL_SOCKET,
                        SO_ERROR,
                        (&mut error as *mut i32).cast(),
                        &mut size,
                    );
                    if queried != 0 || error != 0 || writable.fd_count == 0 {
                        return Outcome::Failed;
                    }
                    break;
                }
            }
            mode = 0;
            if ioctlsocket(raw, FIONBIO, &mut mode) != 0 {
                return Outcome::Failed;
            }
            Outcome::Connected(TcpStream::from_raw_socket(owned.into_raw() as RawSocket))
        }
    }
}

fn connect_pinned(
    addresses: &[SocketAddr],
    connect_timeout: Duration,
    deadline: Instant,
    cancel: &AtomicBool,
    stop: &AtomicBool,
) -> Option<TcpStream> {
    // Tenta cada endereco ja validado, na ordem, uma unica vez. O limite por
    // endereco e connect_timeout (ou o prazo total restante, se menor). Erro
    // imediato passa ao proximo endereco sem repeticao; o handshake em curso
    // nunca e reiniciado (rev4, C1). Somente os enderecos validados sao usados.
    for address in addresses {
        if stop.load(Ordering::Acquire) || cancel.load(Ordering::Acquire) {
            return None;
        }
        let now = Instant::now();
        if now >= deadline {
            return None;
        }
        let limit = now
            .checked_add(connect_timeout)
            .map_or(deadline, |limit| limit.min(deadline));
        match winsock_connect::connect_cancellable(address, limit, cancel, stop) {
            winsock_connect::Outcome::Connected(stream) => {
                let _ = stream.set_nodelay(true);
                return Some(stream);
            }
            winsock_connect::Outcome::Aborted => return None,
            winsock_connect::Outcome::Failed => continue,
        }
    }
    None
}
