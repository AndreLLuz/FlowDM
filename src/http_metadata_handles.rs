struct Internet(Handle);
impl Internet {
    fn new(handle: Handle) -> Result<Self, MetadataError> {
        if handle.is_null() {
            Err(map_win_error(io::Error::last_os_error()))
        } else {
            Ok(Self(handle))
        }
    }
}
impl Drop for Internet {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}

fn check(ok: i32) -> Result<(), MetadataError> {
    if ok == 0 {
        Err(map_win_error(io::Error::last_os_error()))
    } else {
        Ok(())
    }
}

fn map_win_error(error: io::Error) -> MetadataError {
    match error.raw_os_error() {
        Some(ERROR_WINHTTP_TIMEOUT) => MetadataError::Timeout,
        Some(ERROR_WINHTTP_OPERATION_CANCELLED) => MetadataError::Cancelled,
        Some(
            ERROR_WINHTTP_SECURE_CERT_DATE_INVALID
            | ERROR_WINHTTP_SECURE_CERT_CN_INVALID
            | ERROR_WINHTTP_SECURE_INVALID_CA
            | ERROR_WINHTTP_SECURE_CERT_REV_FAILED
            | ERROR_WINHTTP_SECURE_CHANNEL_ERROR
            | ERROR_WINHTTP_SECURE_INVALID_CERT
            | ERROR_WINHTTP_SECURE_CERT_REVOKED
            | ERROR_WINHTTP_SECURE_FAILURE
            | ERROR_WINHTTP_SECURE_CERT_WRONG_USAGE,
        ) => MetadataError::TlsFailure,
        Some(
            ERROR_WINHTTP_HEADER_COUNT_EXCEEDED
            | ERROR_WINHTTP_HEADER_SIZE_OVERFLOW
            | ERROR_WINHTTP_CHUNKED_HEADER_OVERFLOW,
        ) => MetadataError::HeaderTooLarge,
        Some(code) => MetadataError::Transport(code),
        None => MetadataError::Internal,
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
