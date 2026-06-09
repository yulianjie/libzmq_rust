use std::net::{TcpListener as StdTcpListener, SocketAddr};
use std::io;
use crate::err::{ZmqError, ZmqResult};
use crate::tcp_address::TcpAddress;
use crate::options::Options;

pub struct TcpListener {
    listener: StdTcpListener,
    address: TcpAddress,
    options: Options,
}

impl TcpListener {
    pub fn bind(address: TcpAddress, options: Options) -> ZmqResult<Self> {
        let addr = address.address();
        let listener = StdTcpListener::bind(addr).map_err(Self::io_error_to_zmq)?;
        
        listener.set_nonblocking(true).map_err(|_| ZmqError::Eio)?;

        let socket = socket2::SockRef::from(&listener);
        
        socket.set_reuse_address(true).map_err(|_| ZmqError::Eio)?;
        
        if options.backlog > 0 {
            socket.listen(options.backlog).map_err(|_| ZmqError::Eio)?;
        }

        Ok(Self {
            listener,
            address,
            options,
        })
    }

    pub fn accept(&self) -> ZmqResult<(std::net::TcpStream, SocketAddr)> {
        match self.listener.accept() {
            Ok((stream, addr)) => {
                stream.set_nonblocking(true).map_err(|_| ZmqError::Eio)?;
                self.apply_socket_options(&stream)?;
                Ok((stream, addr))
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                Err(ZmqError::Eagain)
            }
            Err(e) => Err(Self::io_error_to_zmq(e)),
        }
    }

    fn apply_socket_options(&self, stream: &std::net::TcpStream) -> ZmqResult<()> {
        let socket = socket2::SockRef::from(stream);

        if self.options.tcp_keepalive > 0 {
            socket.set_keepalive(true).map_err(|_| ZmqError::Eio)?;
        }

        socket.set_nodelay(true).map_err(|_| ZmqError::Eio)?;

        if self.options.sndbuf > 0 {
            socket.set_send_buffer_size(self.options.sndbuf as usize)
                .map_err(|_| ZmqError::Eio)?;
        }

        if self.options.rcvbuf > 0 {
            socket.set_recv_buffer_size(self.options.rcvbuf as usize)
                .map_err(|_| ZmqError::Eio)?;
        }

        Ok(())
    }

    pub fn local_addr(&self) -> ZmqResult<SocketAddr> {
        self.listener.local_addr().map_err(|_| ZmqError::Eio)
    }

    pub fn address(&self) -> &TcpAddress {
        &self.address
    }

    fn io_error_to_zmq(err: io::Error) -> ZmqError {
        match err.kind() {
            io::ErrorKind::AddrInUse => ZmqError::Eaddrinuse,
            io::ErrorKind::AddrNotAvailable => ZmqError::Eaddrnotavail,
            io::ErrorKind::WouldBlock => ZmqError::Eagain,
            io::ErrorKind::ConnectionAborted => ZmqError::Econnaborted,
            _ => ZmqError::Eio,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_listener_bind() {
        let addr = TcpAddress::resolve("127.0.0.1:0", false).unwrap();
        let listener = TcpListener::bind(addr, Options::default()).unwrap();
        let local_addr = listener.local_addr().unwrap();
        assert!(local_addr.port() > 0);
    }

    #[test]
    fn test_listener_accept_no_connection() {
        let addr = TcpAddress::resolve("127.0.0.1:0", false).unwrap();
        let listener = TcpListener::bind(addr, Options::default()).unwrap();
        let result = listener.accept();
        assert!(result.is_err());
    }

    #[test]
    fn test_listener_accept_connection() {
        let addr = TcpAddress::resolve("127.0.0.1:0", false).unwrap();
        let listener = TcpListener::bind(addr, Options::default()).unwrap();
        let local_addr = listener.local_addr().unwrap();

        let _client = std::net::TcpStream::connect(local_addr).unwrap();
        
        std::thread::sleep(std::time::Duration::from_millis(10));
        
        let result = listener.accept();
        assert!(result.is_ok());
    }

    #[test]
    fn test_listener_bind_addr_in_use() {
        let addr = TcpAddress::resolve("127.0.0.1:0", false).unwrap();
        let listener1 = TcpListener::bind(addr.clone(), Options::default()).unwrap();
        let local_addr = listener1.local_addr().unwrap();
        
        let addr2 = TcpAddress::resolve(&format!("127.0.0.1:{}", local_addr.port()), false).unwrap();
        let result = TcpListener::bind(addr2, Options::default());
        assert!(result.is_err());
    }
}
