#[cfg(target_os = "windows")]
pub mod win {
    pub const WSAEWOULDBLOCK: i32 = 10035;
    pub const WSAEINPROGRESS: i32 = 10036;
    pub const WSAECONNRESET: i32 = 10054;
    pub const WSAECONNABORTED: i32 = 10053;
    pub const WSAECONNREFUSED: i32 = 10061;
    pub const WSAETIMEDOUT: i32 = 10060;
    pub const WSAEADDRINUSE: i32 = 10048;
    pub const WSAEADDRNOTAVAIL: i32 = 10049;
    pub const WSAENETDOWN: i32 = 10050;
    pub const WSAENETUNREACH: i32 = 10051;
    pub const WSAENETRESET: i32 = 10052;
    pub const WSAENOTCONN: i32 = 10057;
    pub const WSAEHOSTUNREACH: i32 = 10065;
    pub const WSAENOTSOCK: i32 = 10038;
    pub const WSAEMSGSIZE: i32 = 10040;
    pub const WSAEAFNOSUPPORT: i32 = 10047;
    pub const WSAEPROTONOSUPPORT: i32 = 10043;
    pub const WSAENOPROTOOPT: i32 = 10042;
}

#[cfg(target_os = "windows")]
pub fn errno_to_zmq(errno: i32) -> i32 {
    use win::*;
    match errno {
        WSAEWOULDBLOCK => 11,     // EAGAIN
        WSAEINPROGRESS => 115,    // EINPROGRESS
        WSAECONNRESET => 104,     // ECONNRESET
        WSAECONNABORTED => 103,   // ECONNABORTED
        WSAECONNREFUSED => 111,   // ECONNREFUSED
        WSAETIMEDOUT => 110,      // ETIMEDOUT
        WSAEADDRINUSE => 98,      // EADDRINUSE
        WSAEADDRNOTAVAIL => 99,   // EADDRNOTAVAIL
        WSAENETDOWN => 100,       // ENETDOWN
        WSAENETUNREACH => 101,    // ENETUNREACH
        WSAENETRESET => 102,      // ENETRESET
        WSAENOTCONN => 107,       // ENOTCONN
        WSAEHOSTUNREACH => 113,   // EHOSTUNREACH
        WSAENOTSOCK => 88,        // ENOTSOCK
        WSAEMSGSIZE => 90,        // EMSGSIZE
        WSAEAFNOSUPPORT => 97,    // EAFNOSUPPORT
        WSAEPROTONOSUPPORT => 93, // EPROTONOSUPPORT
        WSAENOPROTOOPT => 92,     // ENOPROTOOPT
        other => other,
    }
}

#[cfg(not(target_os = "windows"))]
pub fn errno_to_zmq(errno: i32) -> i32 {
    errno
}

pub fn set_nonblocking(fd: &socket2::Socket) -> std::io::Result<()> {
    fd.set_nonblocking(true)
}
