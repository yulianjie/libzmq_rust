use std::net::{SocketAddr, ToSocketAddrs};
use crate::err::{ZmqError, ZmqResult};

#[derive(Debug, Clone)]
pub struct TcpAddress {
    pub address: SocketAddr,
    pub source_address: Option<SocketAddr>,
}

impl TcpAddress {
    pub fn resolve(endpoint: &str, ipv6: bool) -> ZmqResult<Self> {
        let addr = Self::parse_endpoint(endpoint, ipv6)?;
        Ok(Self {
            address: addr,
            source_address: None,
        })
    }

    pub fn resolve_with_source(endpoint: &str, source: Option<&str>, ipv6: bool) -> ZmqResult<Self> {
        let addr = Self::parse_endpoint(endpoint, ipv6)?;
        let source_addr = if let Some(src) = source {
            Some(Self::parse_endpoint(src, ipv6)?)
        } else {
            None
        };

        Ok(Self {
            address: addr,
            source_address: source_addr,
        })
    }

    fn parse_endpoint(endpoint: &str, ipv6: bool) -> ZmqResult<SocketAddr> {
        let wildcard = endpoint == "*";
        let port_only = endpoint.starts_with(':');

        let normalized = if wildcard {
            if ipv6 {
                "[::]:0"
            } else {
                "0.0.0.0:0"
            }
        } else if port_only {
            if ipv6 {
                &format!("[::]{}", endpoint)
            } else {
                &format!("0.0.0.0{}", endpoint)
            }
        } else {
            endpoint
        };

        let mut addrs = normalized.to_socket_addrs().map_err(|_| ZmqError::Einval)?;

        let addr = if ipv6 {
            addrs.find(|a| a.is_ipv6()).ok_or(ZmqError::Einval)?
        } else {
            addrs.find(|a| a.is_ipv4()).ok_or(ZmqError::Einval)?
        };

        Ok(addr)
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn source_address(&self) -> Option<SocketAddr> {
        self.source_address
    }

    pub fn is_wildcard(&self) -> bool {
        match self.address {
            SocketAddr::V4(addr) => addr.ip().is_unspecified(),
            SocketAddr::V6(addr) => addr.ip().is_unspecified(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_ipv4() {
        let addr = TcpAddress::resolve("127.0.0.1:5555", false).unwrap();
        assert_eq!(addr.address().port(), 5555);
        assert!(addr.address().is_ipv4());
    }

    #[test]
    fn test_resolve_ipv6() {
        let addr = TcpAddress::resolve("[::1]:5555", true).unwrap();
        assert_eq!(addr.address().port(), 5555);
        assert!(addr.address().is_ipv6());
    }

    #[test]
    fn test_resolve_wildcard() {
        let addr = TcpAddress::resolve("*", false).unwrap();
        assert!(addr.is_wildcard());
    }

    #[test]
    fn test_resolve_port_only() {
        let addr = TcpAddress::resolve(":5555", false).unwrap();
        assert_eq!(addr.address().port(), 5555);
    }

    #[test]
    fn test_resolve_invalid() {
        assert!(TcpAddress::resolve("invalid:address:format", false).is_err());
    }

    #[test]
    fn test_resolve_with_source() {
        let addr = TcpAddress::resolve_with_source(
            "127.0.0.1:5555",
            Some("127.0.0.1:0"),
            false,
        ).unwrap();
        assert!(addr.source_address().is_some());
    }
}
