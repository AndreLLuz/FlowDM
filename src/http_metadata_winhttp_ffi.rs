type Handle = *mut c_void;

const WINHTTP_ACCESS_TYPE_NAMED_PROXY: u32 = 3;
const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
const WINHTTP_FLAG_ASYNC: u32 = 0x1000_0000;
const WINHTTP_ADDREQ_FLAG_ADD: u32 = 0x2000_0000;
const WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE: u32 = 0x0002_0000;
const WINHTTP_CALLBACK_STATUS_REQUEST_ERROR: u32 = 0x0020_0000;
const WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE: u32 = 0x0040_0000;
const WINHTTP_OPTION_DISABLE_FEATURE: u32 = 63;
const WINHTTP_OPTION_AUTOLOGON_POLICY: u32 = 77;
const WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH: u32 = 2;
const WINHTTP_OPTION_MAX_RESPONSE_HEADER_SIZE: u32 = 91;
const WINHTTP_DISABLE_COOKIES_AND_REDIRECTS: u32 = 3;
const WINHTTP_OPTION_PROXY_USERNAME: u32 = 0x1002;
const WINHTTP_OPTION_PROXY_PASSWORD: u32 = 0x1003;
const WINHTTP_QUERY_RAW_HEADERS_CRLF: u32 = 22;
const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
const ERROR_INSUFFICIENT_BUFFER: i32 = 122;
const ERROR_WINHTTP_TIMEOUT: i32 = 12002;
const ERROR_WINHTTP_OPERATION_CANCELLED: i32 = 12017;
const ERROR_WINHTTP_SECURE_CERT_DATE_INVALID: i32 = 12037;
const ERROR_WINHTTP_SECURE_CERT_CN_INVALID: i32 = 12038;
const ERROR_WINHTTP_SECURE_INVALID_CA: i32 = 12045;
const ERROR_WINHTTP_SECURE_CERT_REV_FAILED: i32 = 12057;
const ERROR_WINHTTP_SECURE_CHANNEL_ERROR: i32 = 12157;
const ERROR_WINHTTP_SECURE_INVALID_CERT: i32 = 12169;
const ERROR_WINHTTP_SECURE_CERT_REVOKED: i32 = 12170;
const ERROR_WINHTTP_SECURE_FAILURE: i32 = 12175;
const ERROR_WINHTTP_SECURE_CERT_WRONG_USAGE: i32 = 12179;
const ERROR_WINHTTP_HEADER_NOT_FOUND: i32 = 12150;
const ERROR_WINHTTP_HEADER_COUNT_EXCEEDED: i32 = 12181;
const ERROR_WINHTTP_HEADER_SIZE_OVERFLOW: i32 = 12182;
const ERROR_WINHTTP_CHUNKED_HEADER_OVERFLOW: i32 = 12183;

#[link(name = "winhttp")]
extern "system" {
    fn WinHttpOpen(
        agent: *const u16,
        access: u32,
        proxy: *const u16,
        bypass: *const u16,
        flags: u32,
    ) -> Handle;
    fn WinHttpConnect(session: Handle, host: *const u16, port: u16, reserved: u32) -> Handle;
    fn WinHttpOpenRequest(
        connection: Handle,
        verb: *const u16,
        path: *const u16,
        version: *const u16,
        referer: *const u16,
        accept: *const *const u16,
        flags: u32,
    ) -> Handle;
    fn WinHttpSendRequest(
        request: Handle,
        headers: *const u16,
        len: u32,
        data: Handle,
        data_len: u32,
        total: u32,
        context: usize,
    ) -> i32;
    fn WinHttpReceiveResponse(request: Handle, reserved: Handle) -> i32;
    fn WinHttpAddRequestHeaders(
        request: Handle,
        headers: *const u16,
        len: u32,
        modifiers: u32,
    ) -> i32;
    fn WinHttpSetStatusCallback(
        handle: Handle,
        callback: unsafe extern "system" fn(Handle, usize, u32, Handle, u32),
        flags: u32,
        reserved: usize,
    ) -> usize;
    fn WinHttpQueryHeaders(
        request: Handle,
        info: u32,
        name: *const u16,
        buffer: Handle,
        len: *mut u32,
        index: *mut u32,
    ) -> i32;
    fn WinHttpSetTimeouts(
        handle: Handle,
        resolve: i32,
        connect: i32,
        send: i32,
        receive: i32,
    ) -> i32;
    fn WinHttpSetOption(handle: Handle, option: u32, buffer: Handle, len: u32) -> i32;
    fn WinHttpCloseHandle(handle: Handle) -> i32;
}
