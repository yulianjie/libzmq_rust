use zmq_msg::Msg;
use crate::err::{ZmqError, ZmqResult};
use crate::zmtp::ZmtpVersion;
use crate::encoder::{FLAG_MORE, FLAG_LARGE, FLAG_COMMAND};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecoderState {
    Flags,
    SizeSmall,
    SizeLarge,
    Body,
    Error,
}

pub struct Decoder {
    version: ZmtpVersion,
    state: DecoderState,
    flags: u8,
    msg_size: usize,
    msg: Option<Msg>,
    body_pos: usize,
    max_msg_size: i64,
    size_buf: [u8; 8],
    size_pos: usize,
    completed_msgs: std::collections::VecDeque<Msg>,
}

impl Decoder {
    pub fn new(version: ZmtpVersion) -> Self {
        Self {
            version,
            state: DecoderState::Flags,
            flags: 0,
            msg_size: 0,
            msg: None,
            body_pos: 0,
            max_msg_size: -1,
            size_buf: [0u8; 8],
            size_pos: 0,
            completed_msgs: std::collections::VecDeque::new(),
        }
    }

    pub fn set_max_msg_size(&mut self, size: i64) {
        self.max_msg_size = size;
    }

    pub fn decode(&mut self, buf: &[u8]) -> ZmqResult<usize> {
        let mut consumed = 0;

        while consumed < buf.len() {
            match self.state {
                DecoderState::Flags => {
                    self.flags = buf[consumed];
                    consumed += 1;

                    match self.version {
                        ZmtpVersion::V1_0 => {
                            self.state = DecoderState::Body;
                            self.msg_size = 0;
                            self.msg = Some(Msg::new());
                            self.body_pos = 0;
                        }
                        ZmtpVersion::V2_0 | ZmtpVersion::V3_0 | ZmtpVersion::V3_1 => {
                            if self.flags & FLAG_LARGE != 0 {
                                self.state = DecoderState::SizeLarge;
                                self.size_pos = 0;
                            } else {
                                self.state = DecoderState::SizeSmall;
                            }
                        }
                    }
                }
                DecoderState::SizeSmall => {
                    self.msg_size = buf[consumed] as usize;
                    consumed += 1;
                    self.start_body()?;
                }
                DecoderState::SizeLarge => {
                    let to_copy = (8 - self.size_pos).min(buf.len() - consumed);
                    self.size_buf[self.size_pos..self.size_pos + to_copy]
                        .copy_from_slice(&buf[consumed..consumed + to_copy]);
                    consumed += to_copy;
                    self.size_pos += to_copy;

                    if self.size_pos >= 8 {
                        self.msg_size = u64::from_be_bytes(self.size_buf) as usize;
                        self.start_body()?;
                    }
                }
                DecoderState::Body => {
                    let msg = self.msg.as_mut().unwrap();
                    let data = msg.data_mut().unwrap();
                    let remaining = self.msg_size - self.body_pos;
                    let to_copy = remaining.min(buf.len() - consumed);
                    data[self.body_pos..self.body_pos + to_copy]
                        .copy_from_slice(&buf[consumed..consumed + to_copy]);
                    consumed += to_copy;
                    self.body_pos += to_copy;

                    if self.body_pos >= self.msg_size {
                        if let Some(msg) = self.msg.take() {
                            self.completed_msgs.push_back(msg);
                        }
                        self.state = DecoderState::Flags;
                    }
                }
                DecoderState::Error => {
                    return Err(ZmqError::Eproto);
                }
            }
        }

        Ok(consumed)
    }

    fn start_body(&mut self) -> ZmqResult<()> {
        if self.max_msg_size > 0 && self.msg_size as i64 > self.max_msg_size {
            self.state = DecoderState::Error;
            return Err(ZmqError::Emsgsize);
        }

        let mut msg = Msg::init_size(self.msg_size);
        if self.flags & FLAG_MORE != 0 {
            msg.set_more(true);
        }
        if self.flags & FLAG_COMMAND != 0 {
            msg.set_flags(zmq_msg::MSG_COMMAND);
        }

        self.msg = Some(msg);
        self.body_pos = 0;
        self.state = DecoderState::Body;
        Ok(())
    }

    pub fn take_msg(&mut self) -> Option<Msg> {
        self.completed_msgs.pop_front()
    }

    pub fn has_msg(&self) -> bool {
        !self.completed_msgs.is_empty()
    }

    pub fn state(&self) -> DecoderState {
        self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decoder_v3_small_msg() {
        let mut dec = Decoder::new(ZmtpVersion::V3_1);
        
        let data = [0u8, 5, b'h', b'e', b'l', b'l', b'o'];
        dec.decode(&data).unwrap();
        
        assert!(dec.has_msg());
        let msg = dec.take_msg().unwrap();
        assert_eq!(msg.data(), b"hello");
        assert!(!msg.is_more());
    }

    #[test]
    fn test_decoder_v3_more_flag() {
        let mut dec = Decoder::new(ZmtpVersion::V3_1);
        
        let data = [FLAG_MORE, 5, b'h', b'e', b'l', b'l', b'o'];
        dec.decode(&data).unwrap();
        
        assert!(dec.has_msg());
        let msg = dec.take_msg().unwrap();
        assert!(msg.is_more());
    }

    #[test]
    fn test_decoder_v3_large_msg() {
        let mut dec = Decoder::new(ZmtpVersion::V3_1);
        
        let mut data = vec![FLAG_LARGE];
        data.extend_from_slice(&300u64.to_be_bytes());
        data.extend_from_slice(&vec![0xABu8; 300]);
        
        dec.decode(&data).unwrap();
        
        assert!(dec.has_msg());
        let msg = dec.take_msg().unwrap();
        assert_eq!(msg.size(), 300);
        assert!(msg.data().iter().all(|&b| b == 0xAB));
    }

    #[test]
    fn test_decoder_chunked() {
        let mut dec = Decoder::new(ZmtpVersion::V3_1);
        
        let data = [0u8, 5, b'h', b'e', b'l', b'l', b'o'];
        
        for byte in &data {
            dec.decode(&[*byte]).unwrap();
        }
        
        assert!(dec.has_msg());
        let msg = dec.take_msg().unwrap();
        assert_eq!(msg.data(), b"hello");
    }

    #[test]
    fn test_decoder_max_msg_size() {
        let mut dec = Decoder::new(ZmtpVersion::V3_1);
        dec.set_max_msg_size(100);
        
        let mut data = vec![FLAG_LARGE];
        data.extend_from_slice(&300u64.to_be_bytes());
        
        let result = dec.decode(&data);
        assert!(result.is_err());
    }

    #[test]
    fn test_decoder_multiple_msgs() {
        let mut dec = Decoder::new(ZmtpVersion::V3_1);
        
        let data = [
            0u8, 5, b'h', b'e', b'l', b'l', b'o',
            0u8, 5, b'w', b'o', b'r', b'l', b'd',
        ];
        
        dec.decode(&data).unwrap();
        assert!(dec.has_msg());
        let msg1 = dec.take_msg().unwrap();
        assert_eq!(msg1.data(), b"hello");
        
        assert!(dec.has_msg());
        let msg2 = dec.take_msg().unwrap();
        assert_eq!(msg2.data(), b"world");
    }
}
