use zmq_msg::Msg;
use crate::zmtp::ZmtpVersion;

pub const FLAG_MORE: u8 = 0x01;
pub const FLAG_LARGE: u8 = 0x02;
pub const FLAG_COMMAND: u8 = 0x04;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncoderState {
    Header,
    Body,
    Done,
}

pub struct Encoder {
    version: ZmtpVersion,
    state: EncoderState,
    msg: Option<Msg>,
    header_buf: [u8; 9],
    header_len: usize,
    body_pos: usize,
}

impl Encoder {
    pub fn new(version: ZmtpVersion) -> Self {
        Self {
            version,
            state: EncoderState::Done,
            msg: None,
            header_buf: [0u8; 9],
            header_len: 0,
            body_pos: 0,
        }
    }

    pub fn load_msg(&mut self, msg: Msg) {
        self.msg = Some(msg);
        self.prepare_header();
        self.state = EncoderState::Header;
        self.body_pos = 0;
    }

    fn prepare_header(&mut self) {
        let msg = self.msg.as_ref().unwrap();
        let size = msg.size();

        match self.version {
            ZmtpVersion::V1_0 => {
                let mut flags = 0u8;
                if msg.is_more() {
                    flags |= FLAG_MORE;
                }
                self.header_buf[0] = flags;
                self.header_len = 1;
            }
            ZmtpVersion::V2_0 | ZmtpVersion::V3_0 | ZmtpVersion::V3_1 => {
                let mut flags = 0u8;
                if msg.is_more() {
                    flags |= FLAG_MORE;
                }
                if msg.is_delimiter() {
                    flags |= FLAG_COMMAND;
                }

                if size > 255 {
                    flags |= FLAG_LARGE;
                    self.header_buf[0] = flags;
                    self.header_buf[1..9].copy_from_slice(&(size as u64).to_be_bytes());
                    self.header_len = 9;
                } else {
                    self.header_buf[0] = flags;
                    self.header_buf[1] = size as u8;
                    self.header_len = 2;
                }
            }
        }
    }

    pub fn encode(&mut self, buf: &mut [u8]) -> usize {
        let mut written = 0;

        while written < buf.len() {
            match self.state {
                EncoderState::Header => {
                    let remaining = self.header_len - self.body_pos;
                    let to_copy = remaining.min(buf.len() - written);
                    buf[written..written + to_copy]
                        .copy_from_slice(&self.header_buf[self.body_pos..self.body_pos + to_copy]);
                    written += to_copy;
                    self.body_pos += to_copy;

                    if self.body_pos >= self.header_len {
                        self.body_pos = 0;
                        self.state = EncoderState::Body;
                    }
                }
                EncoderState::Body => {
                    let msg = self.msg.as_ref().unwrap();
                    let data = msg.data();
                    let remaining = data.len() - self.body_pos;
                    let to_copy = remaining.min(buf.len() - written);
                    buf[written..written + to_copy]
                        .copy_from_slice(&data[self.body_pos..self.body_pos + to_copy]);
                    written += to_copy;
                    self.body_pos += to_copy;

                    if self.body_pos >= data.len() {
                        self.state = EncoderState::Done;
                        self.msg = None;
                        break;
                    }
                }
                EncoderState::Done => {
                    break;
                }
            }
        }

        written
    }

    pub fn is_done(&self) -> bool {
        self.state == EncoderState::Done
    }

    pub fn state(&self) -> EncoderState {
        self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encoder_v3_small_msg() {
        let mut enc = Encoder::new(ZmtpVersion::V3_1);
        let msg = Msg::from_bytes(b"hello");
        enc.load_msg(msg);

        let mut buf = [0u8; 64];
        let written = enc.encode(&mut buf);
        
        assert_eq!(written, 7);
        assert_eq!(buf[0], 0);
        assert_eq!(buf[1], 5);
        assert_eq!(&buf[2..7], b"hello");
        assert!(enc.is_done());
    }

    #[test]
    fn test_encoder_v3_more_flag() {
        let mut enc = Encoder::new(ZmtpVersion::V3_1);
        let mut msg = Msg::from_bytes(b"hello");
        msg.set_more(true);
        enc.load_msg(msg);

        let mut buf = [0u8; 64];
        let written = enc.encode(&mut buf);
        
        assert_eq!(written, 7);
        assert_eq!(buf[0], FLAG_MORE);
        assert_eq!(buf[1], 5);
    }

    #[test]
    fn test_encoder_v3_large_msg() {
        let mut enc = Encoder::new(ZmtpVersion::V3_1);
        let data = vec![0xABu8; 300];
        let msg = Msg::from_bytes(&data);
        enc.load_msg(msg);

        let mut buf = [0u8; 512];
        let written = enc.encode(&mut buf);
        
        assert_eq!(written, 309);
        assert_eq!(buf[0], FLAG_LARGE);
        let size = u64::from_be_bytes([
            buf[1], buf[2], buf[3], buf[4],
            buf[5], buf[6], buf[7], buf[8],
        ]);
        assert_eq!(size, 300);
    }

    #[test]
    fn test_encoder_v1() {
        let mut enc = Encoder::new(ZmtpVersion::V1_0);
        let msg = Msg::from_bytes(b"test");
        enc.load_msg(msg);

        let mut buf = [0u8; 64];
        let written = enc.encode(&mut buf);
        
        assert_eq!(written, 5);
        assert_eq!(buf[0], 0);
        assert_eq!(&buf[1..5], b"test");
    }

    #[test]
    fn test_encoder_chunked() {
        let mut enc = Encoder::new(ZmtpVersion::V3_1);
        let msg = Msg::from_bytes(b"hello world");
        enc.load_msg(msg);

        let mut buf = [0u8; 4];
        let mut total = Vec::new();
        
        loop {
            let written = enc.encode(&mut buf);
            if written == 0 {
                break;
            }
            total.extend_from_slice(&buf[..written]);
        }
        
        assert_eq!(total.len(), 13);
        assert_eq!(total[0], 0);
        assert_eq!(total[1], 11);
        assert_eq!(&total[2..], b"hello world");
    }
}
