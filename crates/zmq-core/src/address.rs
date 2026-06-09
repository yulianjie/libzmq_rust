use crate::err::{ZmqError, ZmqResult};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Transport {
    Tcp,
    Ipc,
    Inproc,
    Pgm,
    Epgm,
    Norm,
    Vsock,
    Tipc,
}

#[derive(Debug, Clone)]
pub struct Address {
    pub transport: Transport,
    pub endpoint: String,
}

impl Address {
    pub fn parse(addr: &str) -> ZmqResult<Self> {
        let parts: Vec<&str> = addr.splitn(2, "://").collect();
        if parts.len() != 2 {
            return Err(ZmqError::Einval);
        }

        let transport = match parts[0] {
            "tcp" => Transport::Tcp,
            "ipc" => Transport::Ipc,
            "inproc" => Transport::Inproc,
            "pgm" => Transport::Pgm,
            "epgm" => Transport::Epgm,
            "norm" => Transport::Norm,
            "vsock" => Transport::Vsock,
            "tipc" => Transport::Tipc,
            _ => return Err(ZmqError::Eprotonosupport),
        };

        let endpoint = parts[1].to_string();
        if endpoint.is_empty() {
            return Err(ZmqError::Einval);
        }

        Ok(Self {
            transport,
            endpoint,
        })
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let transport_str = match self.transport {
            Transport::Tcp => "tcp",
            Transport::Ipc => "ipc",
            Transport::Inproc => "inproc",
            Transport::Pgm => "pgm",
            Transport::Epgm => "epgm",
            Transport::Norm => "norm",
            Transport::Vsock => "vsock",
            Transport::Tipc => "tipc",
        };
        write!(f, "{}://{}", transport_str, self.endpoint)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_tcp() {
        let addr = Address::parse("tcp://127.0.0.1:5555").unwrap();
        assert_eq!(addr.transport, Transport::Tcp);
        assert_eq!(addr.endpoint, "127.0.0.1:5555");
    }

    #[test]
    fn test_parse_ipc() {
        let addr = Address::parse("ipc:///tmp/test.sock").unwrap();
        assert_eq!(addr.transport, Transport::Ipc);
        assert_eq!(addr.endpoint, "/tmp/test.sock");
    }

    #[test]
    fn test_parse_inproc() {
        let addr = Address::parse("inproc://test").unwrap();
        assert_eq!(addr.transport, Transport::Inproc);
        assert_eq!(addr.endpoint, "test");
    }

    #[test]
    fn test_parse_invalid_format() {
        assert!(Address::parse("invalid").is_err());
        assert!(Address::parse("tcp://").is_err());
    }

    #[test]
    fn test_parse_unsupported_transport() {
        assert!(Address::parse("unknown://test").is_err());
    }

    #[test]
    fn test_to_string() {
        let addr = Address::parse("tcp://127.0.0.1:5555").unwrap();
        assert_eq!(format!("{}", addr), "tcp://127.0.0.1:5555");
    }
}
