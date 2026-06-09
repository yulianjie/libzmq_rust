use std::sync::Arc;
use zmq_msg::Msg;
use crate::err::{ZmqError, ZmqResult};
use crate::options::Options;
use crate::ctx::Context;
use crate::pipe::{PipeId, PipeStore};
use crate::fq::FairQueue;
use crate::lb::LoadBalancer;
use crate::dist::Distributor;
use crate::address::Address;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SocketType {
    Pair,
    Pub,
    Sub,
    Req,
    Rep,
    Dealer,
    Router,
    Pull,
    Push,
    Xpub,
    Xsub,
    Stream,
    #[cfg(feature = "draft")]
    Server,
    #[cfg(feature = "draft")]
    Client,
    #[cfg(feature = "draft")]
    Radio,
    #[cfg(feature = "draft")]
    Dish,
    #[cfg(feature = "draft")]
    Gather,
    #[cfg(feature = "draft")]
    Scatter,
    #[cfg(feature = "draft")]
    Dgram,
    #[cfg(feature = "draft")]
    Peer,
    #[cfg(feature = "draft")]
    Channel,
}

impl SocketType {
    pub fn from_int(t: i32) -> ZmqResult<Self> {
        match t {
            0 => Ok(SocketType::Pair),
            1 => Ok(SocketType::Pub),
            2 => Ok(SocketType::Sub),
            3 => Ok(SocketType::Req),
            4 => Ok(SocketType::Rep),
            5 => Ok(SocketType::Dealer),
            6 => Ok(SocketType::Router),
            7 => Ok(SocketType::Pull),
            8 => Ok(SocketType::Push),
            9 => Ok(SocketType::Xpub),
            10 => Ok(SocketType::Xsub),
            11 => Ok(SocketType::Stream),
            #[cfg(feature = "draft")]
            12 => Ok(SocketType::Server),
            #[cfg(feature = "draft")]
            13 => Ok(SocketType::Client),
            #[cfg(feature = "draft")]
            14 => Ok(SocketType::Radio),
            #[cfg(feature = "draft")]
            15 => Ok(SocketType::Dish),
            #[cfg(feature = "draft")]
            16 => Ok(SocketType::Gather),
            #[cfg(feature = "draft")]
            17 => Ok(SocketType::Scatter),
            #[cfg(feature = "draft")]
            18 => Ok(SocketType::Dgram),
            #[cfg(feature = "draft")]
            19 => Ok(SocketType::Peer),
            #[cfg(feature = "draft")]
            20 => Ok(SocketType::Channel),
            _ => Err(ZmqError::Einval),
        }
    }

    pub fn to_int(&self) -> i32 {
        match self {
            SocketType::Pair => 0,
            SocketType::Pub => 1,
            SocketType::Sub => 2,
            SocketType::Req => 3,
            SocketType::Rep => 4,
            SocketType::Dealer => 5,
            SocketType::Router => 6,
            SocketType::Pull => 7,
            SocketType::Push => 8,
            SocketType::Xpub => 9,
            SocketType::Xsub => 10,
            SocketType::Stream => 11,
            #[cfg(feature = "draft")]
            SocketType::Server => 12,
            #[cfg(feature = "draft")]
            SocketType::Client => 13,
            #[cfg(feature = "draft")]
            SocketType::Radio => 14,
            #[cfg(feature = "draft")]
            SocketType::Dish => 15,
            #[cfg(feature = "draft")]
            SocketType::Gather => 16,
            #[cfg(feature = "draft")]
            SocketType::Scatter => 17,
            #[cfg(feature = "draft")]
            SocketType::Dgram => 18,
            #[cfg(feature = "draft")]
            SocketType::Peer => 19,
            #[cfg(feature = "draft")]
            SocketType::Channel => 20,
        }
    }
}

pub struct SocketBase {
    socket_type: SocketType,
    options: Options,
    #[allow(dead_code)]
    ctx: Arc<Context>,
    pipes: PipeStore,
    fq: FairQueue,
    lb: LoadBalancer,
    #[allow(dead_code)]
    dist: Distributor,
    endpoints: Vec<Address>,
    last_endpoint: Option<String>,
    rcvmore: bool,
    closed: bool,
}

impl SocketBase {
    pub fn new(ctx: Arc<Context>, socket_type: SocketType) -> ZmqResult<Self> {
        let options = Options {
            type_of_socket: socket_type.to_int(),
            ..Default::default()
        };

        Ok(Self {
            socket_type,
            options,
            ctx,
            pipes: PipeStore::new(),
            fq: FairQueue::new(),
            lb: LoadBalancer::new(),
            dist: Distributor::new(),
            endpoints: Vec::new(),
            last_endpoint: None,
            rcvmore: false,
            closed: false,
        })
    }

    pub fn socket_type(&self) -> SocketType {
        self.socket_type
    }

    pub fn options(&self) -> &Options {
        &self.options
    }

    pub fn options_mut(&mut self) -> &mut Options {
        &mut self.options
    }

    pub fn bind(&mut self, addr: &str) -> ZmqResult<()> {
        if self.closed {
            return Err(ZmqError::Enotsock);
        }

        let address = Address::parse(addr)?;
        self.endpoints.push(address.clone());
        self.last_endpoint = Some(addr.to_string());
        
        Ok(())
    }

    pub fn connect(&mut self, addr: &str) -> ZmqResult<()> {
        if self.closed {
            return Err(ZmqError::Enotsock);
        }

        let address = Address::parse(addr)?;
        self.endpoints.push(address);
        
        Ok(())
    }

    pub fn send(&mut self, _msg: Msg, _flags: i32) -> ZmqResult<()> {
        if self.closed {
            return Err(ZmqError::Enotsock);
        }

        match self.socket_type {
            SocketType::Push | SocketType::Dealer | SocketType::Pub | SocketType::Xpub => {
                if !self.lb.has_out() {
                    return Err(ZmqError::Eagain);
                }
                Ok(())
            }
            SocketType::Req => {
                if !self.lb.has_out() {
                    return Err(ZmqError::Eagain);
                }
                Ok(())
            }
            SocketType::Pair => {
                if !self.lb.has_out() {
                    return Err(ZmqError::Eagain);
                }
                Ok(())
            }
            _ => Err(ZmqError::Enotsup),
        }
    }

    pub fn recv(&mut self, _flags: i32) -> ZmqResult<Msg> {
        if self.closed {
            return Err(ZmqError::Enotsock);
        }

        match self.socket_type {
            SocketType::Pull | SocketType::Dealer | SocketType::Router | SocketType::Sub | SocketType::Xsub => {
                if !self.fq.has_in() {
                    return Err(ZmqError::Eagain);
                }
                let msg = Msg::new();
                Ok(msg)
            }
            SocketType::Rep => {
                if !self.fq.has_in() {
                    return Err(ZmqError::Eagain);
                }
                let msg = Msg::new();
                Ok(msg)
            }
            SocketType::Pair => {
                if !self.fq.has_in() {
                    return Err(ZmqError::Eagain);
                }
                let msg = Msg::new();
                Ok(msg)
            }
            _ => Err(ZmqError::Enotsup),
        }
    }

    pub fn close(&mut self) -> ZmqResult<()> {
        if self.closed {
            return Err(ZmqError::Enotsock);
        }

        self.closed = true;
        self.endpoints.clear();
        
        Ok(())
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn last_endpoint(&self) -> Option<&str> {
        self.last_endpoint.as_deref()
    }

    pub fn has_rcvmore(&self) -> bool {
        self.rcvmore
    }

    pub fn set_rcvmore(&mut self, more: bool) {
        self.rcvmore = more;
    }

    pub fn add_pipe(&mut self) -> PipeId {
        let pipe_id = self.pipes.insert(self.options.sndhwm);
        self.fq.attach(pipe_id);
        self.lb.attach(pipe_id);
        pipe_id
    }

    pub fn remove_pipe(&mut self, pipe_id: PipeId) {
        self.pipes.remove(pipe_id);
        self.fq.terminated(pipe_id);
        self.lb.terminated(pipe_id);
    }

    pub fn pipe_count(&self) -> usize {
        self.pipes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_socket_type_from_int() {
        assert_eq!(SocketType::from_int(0).unwrap(), SocketType::Pair);
        assert_eq!(SocketType::from_int(1).unwrap(), SocketType::Pub);
        assert_eq!(SocketType::from_int(2).unwrap(), SocketType::Sub);
        assert!(SocketType::from_int(999).is_err());
    }

    #[test]
    fn test_socket_type_to_int() {
        assert_eq!(SocketType::Pair.to_int(), 0);
        assert_eq!(SocketType::Pub.to_int(), 1);
        assert_eq!(SocketType::Sub.to_int(), 2);
    }

    #[test]
    fn test_socket_creation() {
        let ctx = Context::new(1).unwrap();
        let socket = SocketBase::new(ctx, SocketType::Push).unwrap();
        assert_eq!(socket.socket_type(), SocketType::Push);
        assert!(!socket.is_closed());
    }

    #[test]
    fn test_socket_bind() {
        let ctx = Context::new(1).unwrap();
        let mut socket = SocketBase::new(ctx, SocketType::Push).unwrap();
        let result = socket.bind("tcp://127.0.0.1:5555");
        assert!(result.is_ok());
        assert_eq!(socket.last_endpoint(), Some("tcp://127.0.0.1:5555"));
    }

    #[test]
    fn test_socket_connect() {
        let ctx = Context::new(1).unwrap();
        let mut socket = SocketBase::new(ctx, SocketType::Pull).unwrap();
        let result = socket.connect("tcp://127.0.0.1:5555");
        assert!(result.is_ok());
    }

    #[test]
    fn test_socket_close() {
        let ctx = Context::new(1).unwrap();
        let mut socket = SocketBase::new(ctx, SocketType::Push).unwrap();
        assert!(!socket.is_closed());
        socket.close().unwrap();
        assert!(socket.is_closed());
    }

    #[test]
    fn test_socket_send_without_pipe() {
        let ctx = Context::new(1).unwrap();
        let mut socket = SocketBase::new(ctx, SocketType::Push).unwrap();
        let msg = Msg::from_bytes(b"test");
        let result = socket.send(msg, 0);
        assert!(result.is_err());
    }

    #[test]
    fn test_socket_recv_without_pipe() {
        let ctx = Context::new(1).unwrap();
        let mut socket = SocketBase::new(ctx, SocketType::Pull).unwrap();
        let result = socket.recv(0);
        assert!(result.is_err());
    }

    #[test]
    fn test_socket_add_remove_pipe() {
        let ctx = Context::new(1).unwrap();
        let mut socket = SocketBase::new(ctx, SocketType::Push).unwrap();
        
        let pipe_id = socket.add_pipe();
        assert_eq!(socket.pipe_count(), 1);
        
        socket.remove_pipe(pipe_id);
        assert_eq!(socket.pipe_count(), 0);
    }
}
