#![allow(clippy::not_unsafe_ptr_arg_deref)]

thread_local! {
    static THREAD_ERRNO: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
}

pub fn set_errno(errno: i32) {
    THREAD_ERRNO.with(|e| e.set(errno));
}

pub fn get_errno() -> i32 {
    THREAD_ERRNO.with(|e| e.get())
}

const ZMQ_VERSION_MAJOR: i32 = 4;
const ZMQ_VERSION_MINOR: i32 = 3;
const ZMQ_VERSION_PATCH: i32 = 5;

#[unsafe(no_mangle)]
pub extern "C" fn zmq_version(major: *mut i32, minor: *mut i32, patch: *mut i32) {
    if !major.is_null() {
        unsafe { *major = ZMQ_VERSION_MAJOR };
    }
    if !minor.is_null() {
        unsafe { *minor = ZMQ_VERSION_MINOR };
    }
    if !patch.is_null() {
        unsafe { *patch = ZMQ_VERSION_PATCH };
    }
}

pub fn zmq_version_tuple() -> (i32, i32, i32) {
    (ZMQ_VERSION_MAJOR, ZMQ_VERSION_MINOR, ZMQ_VERSION_PATCH)
}

#[unsafe(no_mangle)]
pub extern "C" fn zmq_errno() -> i32 {
    get_errno()
}

static ERROR_STRINGS: &[(i32, &std::ffi::CStr)] = &[
    (1, c"Operation not permitted"),
    (2, c"No such file or directory"),
    (3, c"No such process"),
    (4, c"Interrupted system call"),
    (5, c"I/O error"),
    (9, c"Bad file number"),
    (11, c"Resource temporarily unavailable"),
    (12, c"Out of memory"),
    (13, c"Permission denied"),
    (14, c"Bad address"),
    (16, c"Device or resource busy"),
    (17, c"File exists"),
    (22, c"Invalid argument"),
    (24, c"Too many open files"),
    (32, c"Broken pipe"),
    (88, c"Socket operation on non-socket"),
    (90, c"Message too long"),
    (92, c"Protocol not available"),
    (93, c"Protocol not supported"),
    (97, c"Address family not supported by protocol"),
    (98, c"Address already in use"),
    (99, c"Cannot assign requested address"),
    (100, c"Network is down"),
    (101, c"Network is unreachable"),
    (102, c"Network dropped connection because of reset"),
    (103, c"Software caused connection abort"),
    (104, c"Connection reset by peer"),
    (107, c"Transport endpoint is not connected"),
    (110, c"Connection timed out"),
    (111, c"Connection refused"),
    (113, c"No route to host"),
    (114, c"Operation already in progress"),
    (115, c"Operation now in progress"),
    (156384712, c"FSM state error"),
    (156384713, c"Context terminated"),
    (156384714, c"Too many threads"),
];

#[unsafe(no_mangle)]
pub extern "C" fn zmq_strerror(errnum: i32) -> *const std::ffi::c_char {
    for &(code, msg) in ERROR_STRINGS {
        if code == errnum {
            return msg.as_ptr();
        }
    }
    c"Unknown error".as_ptr()
}

use std::sync::Arc;
use zmq_core::ctx::Context;
use zmq_core::socket_base::{SocketBase, SocketType};

#[unsafe(no_mangle)]
pub extern "C" fn zmq_ctx_new() -> *mut std::ffi::c_void {
    match Context::new(1) {
        Ok(ctx) => Arc::into_raw(ctx) as *mut std::ffi::c_void,
        Err(_) => {
            set_errno(12);
            std::ptr::null_mut()
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn zmq_ctx_term(ctx: *mut std::ffi::c_void) -> i32 {
    if ctx.is_null() {
        set_errno(14);
        return -1;
    }
    let ctx = unsafe { Arc::from_raw(ctx as *const Context) };
    drop(ctx);
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn zmq_socket(ctx: *mut std::ffi::c_void, socket_type: i32) -> *mut std::ffi::c_void {
    if ctx.is_null() {
        set_errno(14);
        return std::ptr::null_mut();
    }
    
    let ctx = unsafe { Arc::from_raw(ctx as *const Context) };
    let ctx_clone = ctx.clone();
    std::mem::forget(ctx);
    
    match SocketType::from_int(socket_type) {
        Ok(st) => match SocketBase::new(ctx_clone, st) {
            Ok(socket) => Box::into_raw(Box::new(socket)) as *mut std::ffi::c_void,
            Err(_) => {
                set_errno(22);
                std::ptr::null_mut()
            }
        },
        Err(_) => {
            set_errno(22);
            std::ptr::null_mut()
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn zmq_close(socket: *mut std::ffi::c_void) -> i32 {
    if socket.is_null() {
        set_errno(88);
        return -1;
    }
    let mut socket = unsafe { Box::from_raw(socket as *mut SocketBase) };
    match socket.close() {
        Ok(_) => 0,
        Err(_) => {
            set_errno(88);
            -1
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn zmq_bind(socket: *mut std::ffi::c_void, endpoint: *const std::ffi::c_char) -> i32 {
    if socket.is_null() || endpoint.is_null() {
        set_errno(14);
        return -1;
    }
    
    let socket = unsafe { &mut *(socket as *mut SocketBase) };
    let endpoint = unsafe { std::ffi::CStr::from_ptr(endpoint) };
    let endpoint_str = match endpoint.to_str() {
        Ok(s) => s,
        Err(_) => {
            set_errno(22);
            return -1;
        }
    };
    
    match socket.bind(endpoint_str) {
        Ok(_) => 0,
        Err(e) => {
            set_errno(e.errno());
            -1
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn zmq_connect(socket: *mut std::ffi::c_void, endpoint: *const std::ffi::c_char) -> i32 {
    if socket.is_null() || endpoint.is_null() {
        set_errno(14);
        return -1;
    }
    
    let socket = unsafe { &mut *(socket as *mut SocketBase) };
    let endpoint = unsafe { std::ffi::CStr::from_ptr(endpoint) };
    let endpoint_str = match endpoint.to_str() {
        Ok(s) => s,
        Err(_) => {
            set_errno(22);
            return -1;
        }
    };
    
    match socket.connect(endpoint_str) {
        Ok(_) => 0,
        Err(e) => {
            set_errno(e.errno());
            -1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_zmq_version() {
        let (major, minor, patch) = zmq_version_tuple();
        assert_eq!(major, 4);
        assert_eq!(minor, 3);
        assert_eq!(patch, 5);
    }

    #[test]
    fn test_zmq_errno() {
        set_errno(22);
        assert_eq!(zmq_errno(), 22);
        set_errno(0);
        assert_eq!(zmq_errno(), 0);
    }

    #[test]
    fn test_zmq_version_c_api() {
        let mut major = 0i32;
        let mut minor = 0i32;
        let mut patch = 0i32;
        zmq_version(&mut major, &mut minor, &mut patch);
        assert_eq!(major, 4);
        assert_eq!(minor, 3);
        assert_eq!(patch, 5);
    }

    #[test]
    fn test_zmq_strerror_known() {
        let s = zmq_strerror(22);
        let cstr = unsafe { std::ffi::CStr::from_ptr(s) };
        assert_eq!(cstr.to_str().unwrap(), "Invalid argument");
    }

    #[test]
    fn test_zmq_strerror_unknown() {
        let s = zmq_strerror(999999);
        let cstr = unsafe { std::ffi::CStr::from_ptr(s) };
        assert_eq!(cstr.to_str().unwrap(), "Unknown error");
    }

    #[test]
    fn test_zmq_ctx_new_term() {
        let ctx = zmq_ctx_new();
        assert!(!ctx.is_null());
        let result = zmq_ctx_term(ctx);
        assert_eq!(result, 0);
    }

    #[test]
    fn test_zmq_socket_close() {
        let ctx = zmq_ctx_new();
        let socket = zmq_socket(ctx, 8);
        assert!(!socket.is_null());
        let result = zmq_close(socket);
        assert_eq!(result, 0);
        zmq_ctx_term(ctx);
    }

    #[test]
    fn test_zmq_bind_connect() {
        let ctx = zmq_ctx_new();
        let socket1 = zmq_socket(ctx, 8);
        let socket2 = zmq_socket(ctx, 7);
        
        let endpoint = std::ffi::CString::new("tcp://127.0.0.1:5555").unwrap();
        let result = zmq_bind(socket1, endpoint.as_ptr());
        assert_eq!(result, 0);
        
        let result = zmq_connect(socket2, endpoint.as_ptr());
        assert_eq!(result, 0);
        
        zmq_close(socket1);
        zmq_close(socket2);
        zmq_ctx_term(ctx);
    }
}
