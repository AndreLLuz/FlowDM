//! Testes de regressao da rev4 da fase 2A.
//!
//! * C1: `connect_pinned` (conexao nao bloqueante, sem reiniciar o handshake).
//! * M1: limites do proxy local (acrescentados na Etapa C).
//!
//! O atraso de handshake e REAL: o listener de teste usa `SO_CONDITIONAL_ACCEPT`
//! (o SYN so e concluido quando o `WSAAccept` aceita a conexao) e nao apenas
//! atraso na resposta HTTP. Somente loopback; nenhum certificado e tocado.
//!
//! Observacao de plataforma: no Windows, uma porta recusada em loopback leva
//! cerca de 2 s para ser recusada (nao e erro imediato). Erros realmente
//! imediatos sao reproduzidos com `0.0.0.0` (WSAEADDRNOTAVAIL, 10049).
use super::*;
use std::{
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

mod held {
    use std::{
        net::{SocketAddr, TcpListener},
        ptr::null_mut,
        sync::{
            atomic::{AtomicBool, Ordering},
            Arc,
        },
        thread,
        time::Duration,
    };

    type Socket = usize;
    type ConditionFn = extern "system" fn(
        *const u8,
        *const u8,
        *const u8,
        *const u8,
        *mut u8,
        *mut u8,
        *mut u32,
        usize,
    ) -> i32;

    #[link(name = "ws2_32")]
    extern "system" {
        fn socket(af: i32, kind: i32, protocol: i32) -> Socket;
        fn closesocket(s: Socket) -> i32;
        fn setsockopt(s: Socket, level: i32, name: i32, value: *const u8, len: i32) -> i32;
        fn bind(s: Socket, name: *const u8, len: i32) -> i32;
        fn listen(s: Socket, backlog: i32) -> i32;
        fn getsockname(s: Socket, name: *mut u8, len: *mut i32) -> i32;
        fn WSAGetLastError() -> i32;
        fn WSAAccept(
            s: Socket,
            addr: *mut u8,
            addrlen: *mut i32,
            condition: Option<ConditionFn>,
            data: usize,
        ) -> Socket;
    }

    extern "system" fn delay_condition(
        _caller_id: *const u8,
        _caller_data: *const u8,
        _sqos: *const u8,
        _gqos: *const u8,
        _callee_id: *mut u8,
        _callee_data: *mut u8,
        _group: *mut u32,
        delay_ms: usize,
    ) -> i32 {
        // O handshake TCP so conclui quando esta funcao retorna CF_ACCEPT (0).
        thread::sleep(Duration::from_millis(delay_ms as u64));
        0
    }

    /// Listener loopback cujo handshake TCP e controlado pelo teste.
    pub struct HeldHandshakeListener {
        socket: Socket,
        addr: SocketAddr,
        closed: Arc<AtomicBool>,
    }

    impl HeldHandshakeListener {
        /// `Some(ms)`: cada handshake so conclui apos `ms` milissegundos.
        /// `None`: o handshake nunca conclui (o listener jamais aceita).
        pub fn new(delay_ms: Option<u64>) -> Self {
            // Garante que a biblioteca padrao ja inicializou o Winsock.
            let _ = TcpListener::bind("127.0.0.1:0");
            let closed = Arc::new(AtomicBool::new(false));
            // SAFETY: ponteiros para buffers locais validos; o socket e fechado
            // em `Drop`; a thread de aceite termina quando o socket e fechado.
            unsafe {
                let socket = socket(2, 1, 6);
                assert_ne!(socket, usize::MAX, "socket() falhou");
                let on: u32 = 1;
                // SO_CONDITIONAL_ACCEPT = 0x3002
                assert_eq!(
                    setsockopt(socket, 0xFFFF, 0x3002, (&on as *const u32).cast(), 4),
                    0
                );
                let mut sockaddr = [0u8; 16];
                sockaddr[0] = 2; // AF_INET
                sockaddr[4] = 127;
                sockaddr[7] = 1;
                assert_eq!(bind(socket, sockaddr.as_ptr(), 16), 0);
                assert_eq!(listen(socket, 16), 0);
                let mut len = 16i32;
                assert_eq!(getsockname(socket, sockaddr.as_mut_ptr(), &mut len), 0);
                let port = u16::from_be_bytes([sockaddr[2], sockaddr[3]]);
                if let Some(delay) = delay_ms {
                    let closed_flag = Arc::clone(&closed);
                    thread::spawn(move || loop {
                        if closed_flag.load(Ordering::Acquire) {
                            break;
                        }
                        let accepted = WSAAccept(
                            socket,
                            null_mut(),
                            null_mut(),
                            Some(delay_condition),
                            delay as usize,
                        );
                        if accepted != usize::MAX {
                            closesocket(accepted);
                            continue;
                        }
                        // Uma conexao pendente abandonada pelo cliente (RST)
                        // faz o WSAAccept falhar sem que o listener tenha
                        // fechado: deve ser ignorada. So encerra quando o
                        // socket de escuta foi fechado (ou ficou invalido).
                        let error = WSAGetLastError();
                        if closed_flag.load(Ordering::Acquire)
                            || matches!(error, 10004 | 10022 | 10038)
                        {
                            break;
                        }
                        thread::sleep(Duration::from_millis(1));
                    });
                }
                Self {
                    socket,
                    addr: SocketAddr::from(([127, 0, 0, 1], port)),
                    closed,
                }
            }
        }

        pub fn addr(&self) -> SocketAddr {
            self.addr
        }
    }

    impl Drop for HeldHandshakeListener {
        fn drop(&mut self) {
            self.closed.store(true, Ordering::Release);
            // SAFETY: fecha o SOCKET criado em `new`; isto tambem encerra o
            // `WSAAccept` bloqueado na thread auxiliar.
            unsafe {
                closesocket(self.socket);
            }
        }
    }
}

use held::HeldHandshakeListener;

mod handles {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn GetProcessHandleCount(process: isize, count: *mut u32) -> i32;
    }

    pub fn count() -> u32 {
        let mut count = 0u32;
        // SAFETY: pseudo-handle do processo atual e ponteiro local valido.
        unsafe {
            assert_ne!(GetProcessHandleCount(GetCurrentProcess(), &mut count), 0);
        }
        count
    }
}

fn refused_address() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    address
}

fn flags() -> (AtomicBool, AtomicBool) {
    (AtomicBool::new(false), AtomicBool::new(false))
}

fn far_deadline() -> Instant {
    Instant::now() + Duration::from_secs(20)
}

fn unspecified_address() -> SocketAddr {
    // 0.0.0.0 falha de imediato com WSAEADDRNOTAVAIL (10049): erro imediato
    // que nao e "conexao recusada" (equivalente offline a "sem rota").
    "0.0.0.0:9".parse().unwrap()
}

// --- C1 ------------------------------------------------------------------

#[test]
fn held_listener_really_delays_the_tcp_handshake_beyond_the_old_50ms_slice() {
    // Controle do proprio mecanismo: sem isto os testes de latencia poderiam
    // passar sem reproduzir a condicao investigada.
    let held = HeldHandshakeListener::new(Some(250));
    let too_short = TcpStream::connect_timeout(&held.addr(), Duration::from_millis(50));
    assert!(
        too_short.is_err(),
        "um connect de 50 ms nao deveria concluir contra handshake atrasado em 250 ms"
    );
    let started = Instant::now();
    let long_enough = TcpStream::connect_timeout(&held.addr(), Duration::from_secs(5));
    let elapsed = started.elapsed();
    assert!(
        long_enough.is_ok(),
        "o handshake deveria concluir: {long_enough:?}"
    );
    assert!(
        elapsed >= Duration::from_millis(150),
        "o atraso de handshake nao foi reproduzido: {elapsed:?}"
    );
}

#[test]
fn connect_pinned_completes_a_handshake_slower_than_50ms() {
    let held = HeldHandshakeListener::new(Some(250));
    let (cancel, stop) = flags();
    let started = Instant::now();
    let stream = connect_pinned(
        &[held.addr()],
        Duration::from_secs(3),
        far_deadline(),
        &cancel,
        &stop,
    )
    .expect("conexao com latencia de handshake de 250 ms deveria concluir");
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_millis(150),
        "o atraso de handshake nao foi reproduzido: {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_millis(2500),
        "demorou demais: {elapsed:?}"
    );
    assert_eq!(stream.peer_addr().unwrap(), held.addr());
}

#[test]
fn connect_pinned_moves_past_a_refused_address_without_waiting_for_connect_timeout() {
    let good = TcpListener::bind("127.0.0.1:0").unwrap();
    let (cancel, stop) = flags();
    let started = Instant::now();
    // connect_timeout de 10 s: o laco antigo ficava ate esse limite no
    // endereco recusado; o novo segue assim que o Windows reporta a recusa.
    let stream = connect_pinned(
        &[refused_address(), good.local_addr().unwrap()],
        Duration::from_secs(10),
        far_deadline(),
        &cancel,
        &stop,
    )
    .expect("o segundo endereco valido deveria ser usado");
    let elapsed = started.elapsed();
    assert!(elapsed < Duration::from_secs(5), "demorou {elapsed:?}");
    assert_eq!(stream.peer_addr().unwrap(), good.local_addr().unwrap());
}

#[test]
fn connect_pinned_moves_past_an_immediate_non_refusal_error() {
    let good = TcpListener::bind("127.0.0.1:0").unwrap();
    let (cancel, stop) = flags();
    let started = Instant::now();
    let stream = connect_pinned(
        &[unspecified_address(), good.local_addr().unwrap()],
        Duration::from_secs(3),
        far_deadline(),
        &cancel,
        &stop,
    )
    .expect("o segundo endereco valido deveria ser usado");
    assert!(started.elapsed() < Duration::from_millis(1000));
    assert_eq!(stream.peer_addr().unwrap(), good.local_addr().unwrap());
}

#[test]
fn immediate_error_is_attempted_once_and_not_retried_until_the_timeout() {
    let (cancel, stop) = flags();
    let started = Instant::now();
    let outcome = winsock_connect::connect_cancellable(
        &unspecified_address(),
        Instant::now() + Duration::from_secs(3),
        &cancel,
        &stop,
    );
    assert!(
        matches!(outcome, winsock_connect::Outcome::Failed),
        "erro imediato deveria resultar em Failed"
    );
    // O laco antigo giraria ate o limite (3 s) em erro imediato.
    assert!(
        started.elapsed() < Duration::from_millis(500),
        "erro imediato nao pode consumir o timeout: {:?}",
        started.elapsed()
    );
}

#[test]
fn refused_connection_fails_as_soon_as_windows_reports_it_not_at_the_timeout() {
    let (cancel, stop) = flags();
    let started = Instant::now();
    let outcome = winsock_connect::connect_cancellable(
        &refused_address(),
        Instant::now() + Duration::from_secs(15),
        &cancel,
        &stop,
    );
    assert!(matches!(outcome, winsock_connect::Outcome::Failed));
    assert!(
        started.elapsed() < Duration::from_secs(8),
        "a recusa deveria ser reportada pelo Windows, nao pelo timeout: {:?}",
        started.elapsed()
    );
}

#[test]
fn connect_pinned_returns_none_quickly_when_every_address_fails_immediately() {
    let (cancel, stop) = flags();
    let started = Instant::now();
    let result = connect_pinned(
        &[
            unspecified_address(),
            unspecified_address(),
            unspecified_address(),
        ],
        Duration::from_secs(3),
        far_deadline(),
        &cancel,
        &stop,
    );
    assert!(result.is_none());
    assert!(started.elapsed() < Duration::from_millis(500));
}

#[test]
fn connect_pinned_cancel_interrupts_a_pending_handshake_promptly() {
    let held = HeldHandshakeListener::new(None);
    let cancel = Arc::new(AtomicBool::new(false));
    let stop = AtomicBool::new(false);
    let canceller = {
        let cancel = Arc::clone(&cancel);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(150));
            cancel.store(true, Ordering::Release);
        })
    };
    let started = Instant::now();
    let result = connect_pinned(
        &[held.addr()],
        Duration::from_secs(5),
        far_deadline(),
        &cancel,
        &stop,
    );
    let elapsed = started.elapsed();
    canceller.join().unwrap();
    assert!(result.is_none());
    assert!(
        elapsed >= Duration::from_millis(100),
        "terminou antes do cancelamento ({elapsed:?}); o handshake pendente nao foi reproduzido"
    );
    assert!(
        elapsed < Duration::from_millis(800),
        "cancelamento lento: {elapsed:?}"
    );
}

#[test]
fn connect_pinned_stop_interrupts_a_pending_handshake_promptly() {
    let held = HeldHandshakeListener::new(None);
    let cancel = AtomicBool::new(false);
    let stop = Arc::new(AtomicBool::new(false));
    let stopper = {
        let stop = Arc::clone(&stop);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(150));
            stop.store(true, Ordering::Release);
        })
    };
    let started = Instant::now();
    let result = connect_pinned(
        &[held.addr()],
        Duration::from_secs(5),
        far_deadline(),
        &cancel,
        &stop,
    );
    let elapsed = started.elapsed();
    stopper.join().unwrap();
    assert!(result.is_none());
    assert!(elapsed >= Duration::from_millis(100));
    assert!(
        elapsed < Duration::from_millis(800),
        "encerramento lento: {elapsed:?}"
    );
}

#[test]
fn connect_pinned_respects_the_total_deadline_on_a_pending_handshake() {
    let held = HeldHandshakeListener::new(None);
    let (cancel, stop) = flags();
    let started = Instant::now();
    let result = connect_pinned(
        &[held.addr()],
        Duration::from_secs(5),
        Instant::now() + Duration::from_millis(400),
        &cancel,
        &stop,
    );
    let elapsed = started.elapsed();
    assert!(result.is_none());
    assert!(
        elapsed >= Duration::from_millis(350),
        "terminou antes do prazo ({elapsed:?}); o handshake pendente nao foi reproduzido"
    );
    assert!(
        elapsed < Duration::from_millis(1200),
        "excedeu o prazo: {elapsed:?}"
    );
}

#[test]
fn connect_pinned_gives_up_on_a_stalled_address_then_tries_the_next_one() {
    let stalled = HeldHandshakeListener::new(None);
    let good = TcpListener::bind("127.0.0.1:0").unwrap();
    let (cancel, stop) = flags();
    let started = Instant::now();
    let stream = connect_pinned(
        &[stalled.addr(), good.local_addr().unwrap()],
        Duration::from_millis(300),
        far_deadline(),
        &cancel,
        &stop,
    )
    .expect("apos o timeout do primeiro endereco o segundo deveria ser usado");
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_millis(250),
        "timeout por endereco ignorado: {elapsed:?}"
    );
    assert!(elapsed < Duration::from_millis(2000), "demorou {elapsed:?}");
    assert_eq!(stream.peer_addr().unwrap(), good.local_addr().unwrap());
}

#[test]
fn winsock_connect_closes_its_socket_on_every_exit_path() {
    // GetProcessHandleCount mede o processo inteiro. Execute somente este
    // teste em um processo filho para excluir os handles dos testes paralelos.
    const CHILD_FLAG: &str = "FLOWDM_WINSOCK_HANDLE_TEST_CHILD";
    if std::env::var_os(CHILD_FLAG).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "http_metadata::rev4_tests::winsock_connect_closes_its_socket_on_every_exit_path",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(CHILD_FLAG, "1")
            .output()
            .expect("nao foi possivel iniciar o teste isolado de sockets");
        assert!(
            output.status.success(),
            "teste isolado falhou:\n{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("1 passed; 0 failed; 0 ignored"),
            "o processo filho nao executou exatamente o teste de sockets"
        );
        return;
    }

    // Cada SOCKET e um handle do processo: se algum caminho vazasse o socket,
    // a contagem cresceria pelo menos uma unidade por iteracao.
    let good = TcpListener::bind("127.0.0.1:0").unwrap();
    let good_address = good.local_addr().unwrap();
    let held = HeldHandshakeListener::new(None);
    let (cancel, stop) = flags();
    let cancelled = AtomicBool::new(true);
    thread::sleep(Duration::from_millis(100));
    let before = handles::count();
    let iterations = 120u32;
    for _ in 0..iterations {
        // Sucesso: fecha ambos os lados e libera a fila do listener.
        match winsock_connect::connect_cancellable(
            &good_address,
            Instant::now() + Duration::from_secs(2),
            &cancel,
            &stop,
        ) {
            winsock_connect::Outcome::Connected(stream) => {
                drop(good.accept().unwrap());
                drop(stream);
            }
            _ => panic!("o caminho de sucesso nao foi exercitado"),
        }
        // Falha imediata.
        assert!(matches!(
            winsock_connect::connect_cancellable(
                &unspecified_address(),
                Instant::now() + Duration::from_secs(2),
                &cancel,
                &stop,
            ),
            winsock_connect::Outcome::Failed
        ));
        // Limite deste endereco atingido.
        assert!(matches!(
            winsock_connect::connect_cancellable(
                &held.addr(),
                Instant::now() + Duration::from_millis(20),
                &cancel,
                &stop,
            ),
            winsock_connect::Outcome::Failed
        ));
        // Aborto por cancelamento e por encerramento, depois de criar o socket.
        for (cancel_flag, stop_flag) in [(&cancelled, &stop), (&cancel, &cancelled)] {
            assert!(matches!(
                winsock_connect::connect_cancellable(
                    &held.addr(),
                    Instant::now() + Duration::from_secs(2),
                    cancel_flag,
                    stop_flag,
                ),
                winsock_connect::Outcome::Aborted
            ));
        }
    }
    thread::sleep(Duration::from_millis(200));
    let after = handles::count();
    println!("handles isolados: {before} -> {after} em {iterations} iteracoes");
    assert!(
        after < before + iterations,
        "possivel vazamento de sockets: handles {before} -> {after} em {iterations} iteracoes"
    );
}

// --- M1 ------------------------------------------------------------------

use std::io::{Read, Write};

struct LimitedProxy {
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl LimitedProxy {
    fn start(
        max_pre_auth: usize,
        pre_auth_timeout: Duration,
        password: &str,
        target_addresses: Vec<SocketAddr>,
    ) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let addr = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = Arc::clone(&stop);
        let credential = expected_proxy_credential(password);
        let handle = thread::spawn(move || {
            let cancel = AtomicBool::new(false);
            pinned_proxy_loop_with_limits(
                &listener,
                "example.test",
                80,
                &credential,
                false,
                &target_addresses,
                Duration::from_millis(500),
                Instant::now() + Duration::from_secs(30),
                &cancel,
                &stop_thread,
                max_pre_auth,
                pre_auth_timeout,
            );
        });
        Self {
            addr,
            stop,
            handle: Some(handle),
        }
    }

    /// Encerra o proxy e devolve quanto o encerramento demorou.
    fn shutdown(&mut self) -> Duration {
        let started = Instant::now();
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.handle.take() {
            handle
                .join()
                .expect("o laco do proxy nao pode entrar em panic");
        }
        started.elapsed()
    }
}

impl Drop for LimitedProxy {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

const UNAUTHENTICATED_REQUEST: &[u8] =
    b"GET http://example.test/ HTTP/1.1\r\nHost: example.test\r\nConnection: close\r\n\r\n";

fn authenticated_request(password: &str) -> Vec<u8> {
    format!(
        "GET http://example.test/ HTTP/1.1\r\nHost: example.test\r\nProxy-Authorization: Basic {}\r\nConnection: close\r\n\r\n",
        String::from_utf8(expected_proxy_credential(password)).unwrap()
    )
    .into_bytes()
}

/// `true` se o proxy fechou a conexao dentro de `within`; `false` se ela
/// continuou aberta (o proxy a esta segurando).
fn closed_by_proxy_within(stream: &mut TcpStream, within: Duration) -> bool {
    stream.set_read_timeout(Some(within)).unwrap();
    let mut buffer = [0u8; 64];
    match stream.read(&mut buffer) {
        Ok(0) => true,
        Ok(_) => false,
        Err(error) => matches!(
            error.kind(),
            std::io::ErrorKind::ConnectionReset
                | std::io::ErrorKind::ConnectionAborted
                | std::io::ErrorKind::BrokenPipe
        ),
    }
}

fn exchange(addr: SocketAddr, request: &[u8]) -> String {
    let mut stream = TcpStream::connect(addr).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    stream
        .set_write_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let _ = stream.write_all(request);
    let mut response = Vec::new();
    let mut buffer = [0u8; 2048];
    loop {
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(count) => response.extend_from_slice(&buffer[..count]),
        }
    }
    String::from_utf8_lossy(&response).into_owned()
}

#[test]
fn proxy_closes_connections_beyond_the_cap_and_recovers_slots_after_the_timeout() {
    let proxy = LimitedProxy::start(2, Duration::from_millis(700), "segredo", Vec::new());
    // Duas conexoes ociosas ocupam as duas vagas pre-autenticacao.
    let mut idle_a = TcpStream::connect(proxy.addr).unwrap();
    let mut idle_b = TcpStream::connect(proxy.addr).unwrap();
    thread::sleep(Duration::from_millis(150));
    // Nao foram fechadas ainda: o proxy as esta segurando (prova que ocupam vagas).
    assert!(!closed_by_proxy_within(
        &mut idle_a,
        Duration::from_millis(100)
    ));
    assert!(!closed_by_proxy_within(
        &mut idle_b,
        Duration::from_millis(100)
    ));
    // A terceira excede o limite e e fechada de imediato.
    let mut excess = TcpStream::connect(proxy.addr).unwrap();
    assert!(
        closed_by_proxy_within(&mut excess, Duration::from_millis(400)),
        "a conexao excedente deveria ser fechada na hora"
    );
    // Apos o prazo pre-autenticacao as ociosas sao liberadas pelo proxy...
    assert!(
        closed_by_proxy_within(&mut idle_a, Duration::from_millis(1500)),
        "a conexao ociosa deveria ser encerrada pelo prazo pre-autenticacao"
    );
    assert!(closed_by_proxy_within(
        &mut idle_b,
        Duration::from_millis(1500)
    ));
    // ... e as vagas voltam: uma nova conexao e atendida (407 sem credencial).
    let response = exchange(proxy.addr, UNAUTHENTICATED_REQUEST);
    assert!(
        response.starts_with("HTTP/1.1 407"),
        "as vagas deveriam ter sido recuperadas, resposta: {response:?}"
    );
}

#[test]
fn authenticated_exchange_releases_its_pre_auth_slot() {
    // Destino que aceita a conexao (handshake no kernel) e nunca responde:
    // o handler autenticado permanece vivo durante todo o teste.
    let stalled_target = TcpListener::bind("127.0.0.1:0").unwrap();
    let proxy = LimitedProxy::start(
        1,
        Duration::from_secs(5),
        "segredo",
        vec![stalled_target.local_addr().unwrap()],
    );
    let mut authenticated = TcpStream::connect(proxy.addr).unwrap();
    authenticated
        .write_all(&authenticated_request("segredo"))
        .unwrap();
    thread::sleep(Duration::from_millis(300));
    // Com limite 1, se a vaga nao fosse liberada ao autenticar, esta conexao
    // seria fechada sem resposta.
    let response = exchange(proxy.addr, UNAUTHENTICATED_REQUEST);
    assert!(
        response.starts_with("HTTP/1.1 407"),
        "a vaga deveria ser liberada ao autenticar, resposta: {response:?}"
    );
    drop(authenticated);
}

#[test]
fn wrong_token_is_rejected_and_does_not_keep_its_slot() {
    let mut proxy = LimitedProxy::start(1, Duration::from_secs(5), "segredo", Vec::new());
    for _ in 0..5 {
        let response = exchange(proxy.addr, &authenticated_request("senha-errada"));
        assert!(
            response.starts_with("HTTP/1.1 407"),
            "resposta: {response:?}"
        );
    }
    assert!(proxy.shutdown() < Duration::from_millis(500));
}

#[test]
fn proxy_shutdown_is_prompt_even_when_saturated_with_idle_connections() {
    let mut proxy = LimitedProxy::start(3, Duration::from_secs(10), "segredo", Vec::new());
    let _held: Vec<TcpStream> = (0..6)
        .map(|_| TcpStream::connect(proxy.addr).unwrap())
        .collect();
    thread::sleep(Duration::from_millis(200));
    let elapsed = proxy.shutdown();
    assert!(
        elapsed < Duration::from_millis(500),
        "o encerramento do proxy saturado demorou {elapsed:?}"
    );
}

#[test]
fn pre_auth_slot_counter_never_exceeds_the_cap_and_is_balanced() {
    use std::sync::atomic::AtomicUsize;
    let counter = AtomicUsize::new(0);
    let mut first = PreAuthSlot::try_acquire(&counter, 3).unwrap();
    let second = PreAuthSlot::try_acquire(&counter, 3).unwrap();
    let third = PreAuthSlot::try_acquire(&counter, 3).unwrap();
    assert!(PreAuthSlot::try_acquire(&counter, 3).is_none());
    first.release();
    first.release(); // idempotente: nao pode decrementar duas vezes
    assert_eq!(counter.load(Ordering::Acquire), 2);
    let fourth = PreAuthSlot::try_acquire(&counter, 3).expect("a vaga liberada deve voltar");
    drop(second);
    drop(third);
    drop(fourth);
    drop(first); // release ja feito: continua sem decrementar
    assert_eq!(counter.load(Ordering::Acquire), 0);

    // Concorrencia: nunca mais de 4 vagas simultaneas, contador volta a zero.
    let observed_max = AtomicUsize::new(0);
    thread::scope(|scope| {
        for _ in 0..16 {
            scope.spawn(|| {
                for _ in 0..2000 {
                    if let Some(slot) = PreAuthSlot::try_acquire(&counter, 4) {
                        let now = counter.load(Ordering::Acquire);
                        observed_max.fetch_max(now, Ordering::AcqRel);
                        drop(slot);
                    }
                }
            });
        }
    });
    assert!(observed_max.load(Ordering::Acquire) <= 4);
    assert_eq!(counter.load(Ordering::Acquire), 0);
}

#[test]
fn connect_pinned_stream_supports_io_timeouts_and_clone() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = server.local_addr().unwrap();
    let echo = thread::spawn(move || {
        let (mut peer, _) = server.accept().unwrap();
        let mut buffer = [0u8; 5];
        peer.read_exact(&mut buffer).unwrap();
        peer.write_all(&buffer).unwrap();
    });
    let (cancel, stop) = flags();
    let mut stream = connect_pinned(
        &[addr],
        Duration::from_secs(3),
        far_deadline(),
        &cancel,
        &stop,
    )
    .unwrap();
    stream
        .set_write_timeout(Some(Duration::from_millis(20)))
        .unwrap();
    stream.write_all(b"hello").unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut buffer = [0u8; 5];
    stream.read_exact(&mut buffer).unwrap();
    assert_eq!(&buffer, b"hello");
    echo.join().unwrap();
    let clone = stream.try_clone().unwrap();
    assert_eq!(clone.peer_addr().unwrap(), addr);
}
