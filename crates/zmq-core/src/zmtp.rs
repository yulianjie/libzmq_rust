use crate::err::{ZmqError, ZmqResult};

pub const ZMTP_GREETING_SIZE: usize = 64;
pub const ZMTP_SIGNATURE_SIZE: usize = 10;
pub const ZMTP_MECHANISM_SIZE: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZmtpVersion {
    V1_0,
    V2_0,
    V3_0,
    V3_1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mechanism {
    Null,
    Plain,
    Curve,
    Gssapi,
}

impl Mechanism {
    pub fn as_bytes(&self) -> &[u8; ZMTP_MECHANISM_SIZE] {
        match self {
            Mechanism::Null => b"NULL\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0",
            Mechanism::Plain => b"PLAIN\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0",
            Mechanism::Curve => b"CURVE\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0",
            Mechanism::Gssapi => b"GSSAPI\0\0\0\0\0\0\0\0\0\0\0\0\0\0",
        }
    }

    pub fn from_bytes(bytes: &[u8; ZMTP_MECHANISM_SIZE]) -> Option<Self> {
        if bytes.starts_with(b"NULL") {
            Some(Mechanism::Null)
        } else if bytes.starts_with(b"PLAIN") {
            Some(Mechanism::Plain)
        } else if bytes.starts_with(b"CURVE") {
            Some(Mechanism::Curve)
        } else if bytes.starts_with(b"GSSAPI") {
            Some(Mechanism::Gssapi)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GreetingState {
    SendingSignature,
    SendingVersion,
    SendingMechanism,
    SendingPadding,
    ReceivingSignature,
    ReceivingVersion,
    ReceivingMechanism,
    ReceivingPadding,
    Complete,
    Error,
}

pub struct Greeting {
    pub version: ZmtpVersion,
    pub mechanism: Mechanism,
    pub as_server: bool,
    state: GreetingState,
    send_buf: [u8; ZMTP_GREETING_SIZE],
    send_pos: usize,
    recv_buf: [u8; ZMTP_GREETING_SIZE],
    recv_pos: usize,
}

impl Greeting {
    pub fn new(version: ZmtpVersion, mechanism: Mechanism, as_server: bool) -> Self {
        let mut send_buf = [0u8; ZMTP_GREETING_SIZE];
        
        send_buf[0] = 0xFF;
        send_buf[1..11].copy_from_slice(b"\x7F\x00\x00\x00\x00\x00\x00\x00\x01\x7F");
        
        match version {
            ZmtpVersion::V1_0 => {
                send_buf[11] = 1;
                send_buf[12] = 0;
            }
            ZmtpVersion::V2_0 => {
                send_buf[11] = 2;
                send_buf[12] = 0;
            }
            ZmtpVersion::V3_0 => {
                send_buf[11] = 3;
                send_buf[12] = 0;
            }
            ZmtpVersion::V3_1 => {
                send_buf[11] = 3;
                send_buf[12] = 1;
            }
        }
        
        if matches!(version, ZmtpVersion::V3_0 | ZmtpVersion::V3_1) {
            send_buf[13..33].copy_from_slice(mechanism.as_bytes());
            send_buf[33] = if as_server { 1 } else { 0 };
        }

        Self {
            version,
            mechanism,
            as_server,
            state: GreetingState::SendingSignature,
            send_buf,
            send_pos: 0,
            recv_buf: [0u8; ZMTP_GREETING_SIZE],
            recv_pos: 0,
        }
    }

    pub fn encode(&mut self, buf: &mut [u8]) -> usize {
        let remaining = self.send_buf.len() - self.send_pos;
        let to_copy = remaining.min(buf.len());
        buf[..to_copy].copy_from_slice(&self.send_buf[self.send_pos..self.send_pos + to_copy]);
        self.send_pos += to_copy;
        
        if self.send_pos >= self.send_buf.len() {
            self.state = GreetingState::ReceivingSignature;
        }
        
        to_copy
    }

    pub fn decode(&mut self, buf: &[u8]) -> ZmqResult<usize> {
        let remaining = self.recv_buf.len() - self.recv_pos;
        let to_copy = remaining.min(buf.len());
        self.recv_buf[self.recv_pos..self.recv_pos + to_copy]
            .copy_from_slice(&buf[..to_copy]);
        self.recv_pos += to_copy;

        if self.recv_pos >= 1 && self.recv_buf[0] != 0xFF {
            self.state = GreetingState::Error;
            return Err(ZmqError::Eproto);
        }

        if self.recv_pos >= ZMTP_GREETING_SIZE {
            self.validate_greeting()?;
            self.state = GreetingState::Complete;
        }

        Ok(to_copy)
    }

    fn validate_greeting(&self) -> ZmqResult<()> {
        if self.recv_buf[0] != 0xFF {
            return Err(ZmqError::Eproto);
        }

        let expected_sig = b"\x7F\x00\x00\x00\x00\x00\x00\x00\x01\x7F";
        if &self.recv_buf[1..11] != expected_sig {
            return Err(ZmqError::Eproto);
        }

        let major = self.recv_buf[11];
        let minor = self.recv_buf[12];

        let peer_version = match (major, minor) {
            (1, 0) => ZmtpVersion::V1_0,
            (2, 0) => ZmtpVersion::V2_0,
            (3, 0) => ZmtpVersion::V3_0,
            (3, 1) => ZmtpVersion::V3_1,
            _ => return Err(ZmqError::Eproto),
        };

        if matches!(peer_version, ZmtpVersion::V3_0 | ZmtpVersion::V3_1) {
            let mut mechanism_bytes = [0u8; ZMTP_MECHANISM_SIZE];
            mechanism_bytes.copy_from_slice(&self.recv_buf[13..33]);
            
            let peer_mechanism = Mechanism::from_bytes(&mechanism_bytes)
                .ok_or(ZmqError::Eproto)?;
            
            if peer_mechanism != self.mechanism {
                return Err(ZmqError::Eproto);
            }
        }

        Ok(())
    }

    pub fn is_complete(&self) -> bool {
        self.state == GreetingState::Complete
    }

    pub fn state(&self) -> GreetingState {
        self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_greeting_v3_1_null() {
        let mut greeting = Greeting::new(ZmtpVersion::V3_1, Mechanism::Null, false);
        
        let mut buf = [0u8; 64];
        let encoded = greeting.encode(&mut buf);
        assert_eq!(encoded, 64);
        assert_eq!(buf[0], 0xFF);
        assert_eq!(&buf[1..11], b"\x7F\x00\x00\x00\x00\x00\x00\x00\x01\x7F");
        assert_eq!(buf[11], 3);
        assert_eq!(buf[12], 1);
        assert_eq!(&buf[13..17], b"NULL");
        assert_eq!(buf[33], 0);
    }

    #[test]
    fn test_greeting_roundtrip() {
        let mut g1 = Greeting::new(ZmtpVersion::V3_1, Mechanism::Null, false);
        let mut g2 = Greeting::new(ZmtpVersion::V3_1, Mechanism::Null, true);

        let mut buf = [0u8; 64];
        g1.encode(&mut buf);
        g2.decode(&buf).unwrap();
        
        assert!(g2.is_complete());
    }

    #[test]
    fn test_greeting_mechanism_mismatch() {
        let mut g1 = Greeting::new(ZmtpVersion::V3_1, Mechanism::Null, false);
        let mut g2 = Greeting::new(ZmtpVersion::V3_1, Mechanism::Curve, true);

        let mut buf = [0u8; 64];
        g1.encode(&mut buf);
        let result = g2.decode(&buf);
        
        assert!(result.is_err());
    }

    #[test]
    fn test_mechanism_bytes() {
        assert_eq!(&Mechanism::Null.as_bytes()[..4], b"NULL");
        assert_eq!(&Mechanism::Plain.as_bytes()[..5], b"PLAIN");
        assert_eq!(&Mechanism::Curve.as_bytes()[..5], b"CURVE");
        assert_eq!(&Mechanism::Gssapi.as_bytes()[..6], b"GSSAPI");
    }
}
