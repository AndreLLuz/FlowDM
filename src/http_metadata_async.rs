#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AsyncEvent {
    Sent,
    Headers,
    Error(u32),
}

#[repr(C)]
struct WinHttpAsyncResult {
    result: usize,
    error: u32,
}

// O contexto e um ID monotono, nao um ponteiro para memoria do worker.
// Callbacks tardios apos WinHttpCloseHandle encontram a entrada removida;
// nunca acessam memoria liberada nem usam o HINTERNET recebido.
fn async_callbacks() -> &'static Mutex<HashMap<usize, mpsc::Sender<AsyncEvent>>> {
    static CALLBACKS: OnceLock<Mutex<HashMap<usize, mpsc::Sender<AsyncEvent>>>> = OnceLock::new();
    CALLBACKS.get_or_init(|| Mutex::new(HashMap::new()))
}

unsafe extern "system" fn winhttp_callback(
    _handle: Handle,
    context: usize,
    status: u32,
    info: Handle,
    len: u32,
) {
    let event = match status {
        WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE => AsyncEvent::Sent,
        WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE => AsyncEvent::Headers,
        WINHTTP_CALLBACK_STATUS_REQUEST_ERROR => {
            if info.is_null() || (len as usize) < std::mem::size_of::<WinHttpAsyncResult>() {
                return;
            }
            // SAFETY: WinHTTP fornece WINHTTP_ASYNC_RESULT durante o callback.
            let result = unsafe { info.cast::<WinHttpAsyncResult>().read_unaligned() };
            AsyncEvent::Error(result.error)
        }
        _ => return,
    };
    if let Ok(callbacks) = async_callbacks().lock() {
        if let Some(sender) = callbacks.get(&context) {
            let _ = sender.send(event);
        }
    }
}

struct AsyncSubscription {
    id: usize,
    receiver: mpsc::Receiver<AsyncEvent>,
}

impl AsyncSubscription {
    fn new() -> Result<Self, MetadataError> {
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        let mut id = NEXT.load(Ordering::Relaxed);
        loop {
            let next = id.checked_add(1).ok_or(MetadataError::Internal)?;
            match NEXT.compare_exchange_weak(id, next, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => break,
                Err(current) => id = current,
            }
        }
        let (sender, receiver) = mpsc::channel();
        async_callbacks()
            .lock()
            .map_err(|_| MetadataError::Internal)?
            .insert(id, sender);
        Ok(Self { id, receiver })
    }

    fn wait(
        &self,
        expected: AsyncEvent,
        deadline: Instant,
        cancel: &AtomicBool,
    ) -> Result<(), MetadataError> {
        loop {
            if cancel.load(Ordering::Acquire) {
                return Err(MetadataError::Cancelled);
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(MetadataError::Timeout);
            }
            match self
                .receiver
                .recv_timeout(remaining.min(Duration::from_millis(10)))
            {
                Ok(AsyncEvent::Error(error)) => {
                    return Err(map_win_error(io::Error::from_raw_os_error(error as i32)));
                }
                Ok(event) if event == expected => return Ok(()),
                Ok(_) => return Err(MetadataError::Internal),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(MetadataError::Internal),
            }
        }
    }
}

impl Drop for AsyncSubscription {
    fn drop(&mut self) {
        if let Ok(mut callbacks) = async_callbacks().lock() {
            callbacks.remove(&self.id);
        }
    }
}
