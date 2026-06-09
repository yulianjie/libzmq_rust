use std::net::TcpStream;
use std::io;
use std::time::Duration;
use crate::err::{ZmqError, ZmqResult};
use crate::tcp_address::TcpAddress;
use crate::options::Options;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnecterState {
    Idle,
    Connecting,
    Connected,
    ReconnectWait,
    Error,
}

pub struct TcpConnecter {
    address: TcpAddress,
    options: Options,
    state: ConnecterState,
    reconnect_ivl: Duration,
    reconnect_ivl_max: Duration,
    current_ivl: Duration,
    connect_timeout: Option<Duration>,
}

impl TcpConnecter {
    pub fn new(address: TcpAddress, options: Options) -> Self {
        let reconnect_ivl = Duration::from_millis(options.reconnect_ivl as u64);
        let reconnect_ivl_max = if options.reconnect_ivl_max > 0 {
            Duration::from_millis(options.reconnect_ivl_max as u64)
        } else {
            Duration::from_millis(0)
        };
        let connect_timeout = if options.connect_timeout > 0 {
            Some(Duration::from_millis(options.connect_timeout as u64))
        } else {
            None
        };

        Self {
            address,
            options,
            state: ConnecterState::Idle,
            reconnect_ivl,
            reconnect_ivl_max,
            current_ivl: reconnect_ivl,
            connect_timeout,
        }
    }

    pub fn connect(&mut self) -> ZmqResult<TcpStream> {
        self.state = ConnecterState::Connecting;

        let addr = self.address.address();
        let stream = if let Some(timeout) = self.connect_timeout {
            TcpStream::connect_timeout(&addr, timeout)
        } else {
            TcpStream::connect(addr)
        };

        match stream {
            Ok(stream) => {
                self.state = ConnecterState::Connected;
                self.current_ivl = self.reconnect_ivl;
                stream.set_nonblocking(true).map_err(|_| ZmqError::Eio)?;
                self.apply_socket_options(&stream)?;
                Ok(stream)
            }
            Err(e) => {
                self.state = ConnecterState::ReconnectWait;
                self.backoff();
                Err(Self::io_error_to_zmq(e))
            }
        }
    }

    fn apply_socket_options(&self, stream: &TcpStream) -> ZmqResult<()> {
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

    fn backoff(&mut self) {
        if self.reconnect_ivl_max.as_millis() > 0 {
            self.current_ivl = std::cmp::min(
                self.current_ivl * 2,
                self.reconnect_ivl_max,
            );
        }
    }

    pub fn reconnect_interval(&self) -> Duration {
        self.current_ivl
    }

    pub fn state(&self) -> ConnecterState {
        self.state
    }

    pub fn address(&self) -> &TcpAddress {
        &self.address
    }

    fn io_error_to_zmq(err: io::Error) -> ZmqError {
        match err.kind() {
            io::ErrorKind::ConnectionRefused => ZmqError::Econnrefused,
            io::ErrorKind::ConnectionReset => ZmqError::Econnreset,
            io::ErrorKind::ConnectionAborted => ZmqError::Econnaborted,
            io::ErrorKind::TimedOut => ZmqError::Etimedout,
            io::ErrorKind::AddrInUse => ZmqError::Eaddrinuse,
            io::ErrorKind::AddrNotAvailable => ZmqError::Eaddrnotavail,
            io::ErrorKind::WouldBlock => ZmqError::Eagain,
            _ => ZmqError::Eio,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_connecter_creation() {
        let addr = TcpAddress::resolve("127.0.0.1:5555", false).unwrap();
        let connecter = TcpConnecter::new(addr, Options::default());
        assert_eq!(connecter.state(), ConnecterState::Idle);
    }

    #[test]
    fn test_connecter_connect_refused() {
        let addr = TcpAddress::resolve("127.0.0.1:1", false).unwrap();
        let mut connecter = TcpConnecter::new(addr, Options::default());
        let result = connecter.connect();
        assert!(result.is_err());
        assert_eq!(connecter.state(), ConnecterState::ReconnectWait);
    }

    #[test]
    fn test_connecter_backoff() {
        let mut opts = Options::default();
        opts.reconnect_ivl = 100;
        opts.reconnect_ivl_max = 1000;
        let addr = TcpAddress::resolve("127.0.0.1:1", false).unwrap();
        let mut connecter = TcpConnecter::new(addr, opts);
        
        assert_eq!(connecter.reconnect_interval().as_millis(), 100);
        connecter.backoff();
        assert_eq!(connecter.reconnect_interval().as_millis(), 200);
        connecter.backoff();
        assert_eq!(connecter.reconnect_interval().as_millis(), 400);
        connecter.backoff();
        assert_eq!(connecter.reconnect_interval().as_millis(), 800);
        connecter.backoff();
        assert_eq!(connecter.reconnect_interval().as_millis(), 1000);
    }
}
