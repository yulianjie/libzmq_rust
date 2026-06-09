use zmq_msg::Msg;
use crate::err::{ZmqError, ZmqResult};
use crate::zmtp::{Greeting, ZmtpVersion, Mechanism};
use crate::encoder::Encoder;
use crate::decoder::Decoder;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineState {
    GreetingSend,
    GreetingRecv,
    Handshake,
    Ready,
    Error,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineError {
    Protocol,
    Connection,
    Timeout,
}

pub struct StreamEngine {
    state: EngineState,
    greeting: Greeting,
    encoder: Encoder,
    decoder: Decoder,
    version: ZmtpVersion,
    mechanism: Mechanism,
    #[allow(dead_code)]
    as_server: bool,
    routing_id: Vec<u8>,
    peer_routing_id: Vec<u8>,
    #[allow(dead_code)]
    in_batch_size: usize,
    #[allow(dead_code)]
    out_batch_size: usize,
    #[allow(dead_code)]
    input_buf: Vec<u8>,
    output_buf: Vec<u8>,
    #[allow(dead_code)]
    input_pos: usize,
    output_pos: usize,
}

impl StreamEngine {
    pub fn new(
        version: ZmtpVersion,
        mechanism: Mechanism,
        as_server: bool,
        in_batch_size: usize,
        out_batch_size: usize,
    ) -> Self {
        let greeting = Greeting::new(version, mechanism, as_server);
        let encoder = Encoder::new(version);
        let decoder = Decoder::new(version);

        Self {
            state: EngineState::GreetingSend,
            greeting,
            encoder,
            decoder,
            version,
            mechanism,
            as_server,
            routing_id: Vec::new(),
            peer_routing_id: Vec::new(),
            in_batch_size,
            out_batch_size,
            input_buf: vec![0u8; in_batch_size],
            output_buf: vec![0u8; out_batch_size],
            input_pos: 0,
            output_pos: 0,
        }
    }

    pub fn set_routing_id(&mut self, id: Vec<u8>) {
        self.routing_id = id;
    }

    pub fn peer_routing_id(&self) -> &[u8] {
        &self.peer_routing_id
    }

    pub fn state(&self) -> EngineState {
        self.state
    }

    pub fn fill_output(&mut self) -> &[u8] {
        match self.state {
            EngineState::GreetingSend => {
                let written = self.greeting.encode(&mut self.output_buf);
                self.output_pos = 0;
                if self.greeting.state() == crate::zmtp::GreetingState::ReceivingSignature {
                    self.state = EngineState::GreetingRecv;
                }
                &self.output_buf[..written]
            }
            EngineState::Ready => {
                self.output_pos = 0;
                let written = self.encoder.encode(&mut self.output_buf);
                &self.output_buf[..written]
            }
            _ => &[],
        }
    }

    pub fn consume_output(&mut self, bytes: usize) {
        self.output_pos += bytes;
    }

    pub fn feed_input(&mut self, data: &[u8]) -> ZmqResult<usize> {
        match self.state {
            EngineState::GreetingRecv => {
                let consumed = self.greeting.decode(data)?;
                if self.greeting.is_complete() {
                    self.transition_to_ready()?;
                }
                Ok(consumed)
            }
            EngineState::Ready => {
                let consumed = self.decoder.decode(data)?;
                Ok(consumed)
            }
            EngineState::GreetingSend => {
                Ok(0)
            }
            _ => Err(ZmqError::Eproto),
        }
    }

    fn transition_to_ready(&mut self) -> ZmqResult<()> {
        self.encoder = Encoder::new(self.version);
        self.decoder = Decoder::new(self.version);
        self.state = EngineState::Ready;
        Ok(())
    }

    pub fn send_msg(&mut self, msg: Msg) -> ZmqResult<()> {
        if self.state != EngineState::Ready {
            return Err(ZmqError::EfsM);
        }
        self.encoder.load_msg(msg);
        Ok(())
    }

    pub fn recv_msg(&mut self) -> Option<Msg> {
        if self.state != EngineState::Ready {
            return None;
        }
        self.decoder.take_msg()
    }

    pub fn has_msg(&self) -> bool {
        self.decoder.has_msg()
    }

    pub fn close(&mut self) {
        self.state = EngineState::Closed;
    }

    pub fn error(&mut self, _err: EngineError) {
        self.state = EngineState::Error;
    }

    pub fn is_ready(&self) -> bool {
        self.state == EngineState::Ready
    }

    pub fn is_closed(&self) -> bool {
        self.state == EngineState::Closed || self.state == EngineState::Error
    }

    pub fn version(&self) -> ZmtpVersion {
        self.version
    }

    pub fn mechanism(&self) -> Mechanism {
        self.mechanism
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_engine_creation() {
        let engine = StreamEngine::new(
            ZmtpVersion::V3_1,
            Mechanism::Null,
            false,
            8192,
            8192,
        );
        assert_eq!(engine.state(), EngineState::GreetingSend);
        assert_eq!(engine.version(), ZmtpVersion::V3_1);
        assert_eq!(engine.mechanism(), Mechanism::Null);
    }

    #[test]
    fn test_engine_greeting_exchange() {
        let mut client = StreamEngine::new(
            ZmtpVersion::V3_1,
            Mechanism::Null,
            false,
            8192,
            8192,
        );
        let mut server = StreamEngine::new(
            ZmtpVersion::V3_1,
            Mechanism::Null,
            true,
            8192,
            8192,
        );

        let client_greeting = client.fill_output().to_vec();
        let server_greeting = server.fill_output().to_vec();

        server.feed_input(&client_greeting).unwrap();
        client.feed_input(&server_greeting).unwrap();

        assert!(client.is_ready());
        assert!(server.is_ready());
    }

    #[test]
    fn test_engine_send_recv() {
        let mut client = StreamEngine::new(
            ZmtpVersion::V3_1,
            Mechanism::Null,
            false,
            8192,
            8192,
        );
        let mut server = StreamEngine::new(
            ZmtpVersion::V3_1,
            Mechanism::Null,
            true,
            8192,
            8192,
        );

        let client_greeting = client.fill_output().to_vec();
        let server_greeting = server.fill_output().to_vec();
        server.feed_input(&client_greeting).unwrap();
        client.feed_input(&server_greeting).unwrap();

        let msg = Msg::from_bytes(b"hello");
        client.send_msg(msg).unwrap();

        let encoded = client.fill_output().to_vec();
        server.feed_input(&encoded).unwrap();

        assert!(server.has_msg());
        let received = server.recv_msg().unwrap();
        assert_eq!(received.data(), b"hello");
    }

    #[test]
    fn test_engine_close() {
        let mut engine = StreamEngine::new(
            ZmtpVersion::V3_1,
            Mechanism::Null,
            false,
            8192,
            8192,
        );
        engine.close();
        assert!(engine.is_closed());
    }

    #[test]
    fn test_engine_routing_id() {
        let mut engine = StreamEngine::new(
            ZmtpVersion::V3_1,
            Mechanism::Null,
            false,
            8192,
            8192,
        );
        engine.set_routing_id(b"test-id".to_vec());
        assert_eq!(engine.routing_id, b"test-id");
    }
}
