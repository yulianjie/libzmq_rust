use zmq_msg::Msg;
use crate::err::{ZmqError, ZmqResult};
use crate::socket_base::{SocketBase, SocketType};
use crate::ctx::Context;
use std::sync::Arc;

pub struct PairSocket {
    base: SocketBase,
}

impl PairSocket {
    pub fn new(ctx: Arc<Context>) -> ZmqResult<Self> {
        Ok(Self {
            base: SocketBase::new(ctx, SocketType::Pair)?,
        })
    }

    pub fn send(&mut self, msg: Msg, flags: i32) -> ZmqResult<()> {
        self.base.send(msg, flags)
    }

    pub fn recv(&mut self, flags: i32) -> ZmqResult<Msg> {
        self.base.recv(flags)
    }

    pub fn bind(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.bind(addr)
    }

    pub fn connect(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.connect(addr)
    }

    pub fn close(&mut self) -> ZmqResult<()> {
        self.base.close()
    }

    pub fn base(&self) -> &SocketBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut SocketBase {
        &mut self.base
    }
}

pub struct PubSocket {
    base: SocketBase,
}

impl PubSocket {
    pub fn new(ctx: Arc<Context>) -> ZmqResult<Self> {
        Ok(Self {
            base: SocketBase::new(ctx, SocketType::Pub)?,
        })
    }

    pub fn send(&mut self, msg: Msg, flags: i32) -> ZmqResult<()> {
        self.base.send(msg, flags)
    }

    pub fn bind(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.bind(addr)
    }

    pub fn connect(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.connect(addr)
    }

    pub fn close(&mut self) -> ZmqResult<()> {
        self.base.close()
    }

    pub fn base(&self) -> &SocketBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut SocketBase {
        &mut self.base
    }
}

pub struct SubSocket {
    base: SocketBase,
    subscriptions: Vec<Vec<u8>>,
}

impl SubSocket {
    pub fn new(ctx: Arc<Context>) -> ZmqResult<Self> {
        Ok(Self {
            base: SocketBase::new(ctx, SocketType::Sub)?,
            subscriptions: Vec::new(),
        })
    }

    pub fn subscribe(&mut self, topic: &[u8]) -> ZmqResult<()> {
        self.subscriptions.push(topic.to_vec());
        Ok(())
    }

    pub fn unsubscribe(&mut self, topic: &[u8]) -> ZmqResult<()> {
        self.subscriptions.retain(|s| s != topic);
        Ok(())
    }

    pub fn recv(&mut self, flags: i32) -> ZmqResult<Msg> {
        self.base.recv(flags)
    }

    pub fn bind(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.bind(addr)
    }

    pub fn connect(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.connect(addr)
    }

    pub fn close(&mut self) -> ZmqResult<()> {
        self.base.close()
    }

    pub fn base(&self) -> &SocketBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut SocketBase {
        &mut self.base
    }
}

pub struct ReqSocket {
    base: SocketBase,
    request_pending: bool,
}

impl ReqSocket {
    pub fn new(ctx: Arc<Context>) -> ZmqResult<Self> {
        Ok(Self {
            base: SocketBase::new(ctx, SocketType::Req)?,
            request_pending: false,
        })
    }

    pub fn send(&mut self, msg: Msg, flags: i32) -> ZmqResult<()> {
        if self.request_pending {
            return Err(ZmqError::EfsM);
        }
        self.base.send(msg, flags)?;
        self.request_pending = true;
        Ok(())
    }

    pub fn recv(&mut self, flags: i32) -> ZmqResult<Msg> {
        if !self.request_pending {
            return Err(ZmqError::EfsM);
        }
        let msg = self.base.recv(flags)?;
        self.request_pending = false;
        Ok(msg)
    }

    pub fn bind(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.bind(addr)
    }

    pub fn connect(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.connect(addr)
    }

    pub fn close(&mut self) -> ZmqResult<()> {
        self.base.close()
    }

    pub fn base(&self) -> &SocketBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut SocketBase {
        &mut self.base
    }
}

pub struct RepSocket {
    base: SocketBase,
    sending_reply: bool,
}

impl RepSocket {
    pub fn new(ctx: Arc<Context>) -> ZmqResult<Self> {
        Ok(Self {
            base: SocketBase::new(ctx, SocketType::Rep)?,
            sending_reply: false,
        })
    }

    pub fn send(&mut self, msg: Msg, flags: i32) -> ZmqResult<()> {
        if !self.sending_reply {
            return Err(ZmqError::EfsM);
        }
        self.base.send(msg, flags)?;
        self.sending_reply = false;
        Ok(())
    }

    pub fn recv(&mut self, flags: i32) -> ZmqResult<Msg> {
        let msg = self.base.recv(flags)?;
        self.sending_reply = true;
        Ok(msg)
    }

    pub fn bind(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.bind(addr)
    }

    pub fn connect(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.connect(addr)
    }

    pub fn close(&mut self) -> ZmqResult<()> {
        self.base.close()
    }

    pub fn base(&self) -> &SocketBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut SocketBase {
        &mut self.base
    }
}

pub struct DealerSocket {
    base: SocketBase,
}

impl DealerSocket {
    pub fn new(ctx: Arc<Context>) -> ZmqResult<Self> {
        Ok(Self {
            base: SocketBase::new(ctx, SocketType::Dealer)?,
        })
    }

    pub fn send(&mut self, msg: Msg, flags: i32) -> ZmqResult<()> {
        self.base.send(msg, flags)
    }

    pub fn recv(&mut self, flags: i32) -> ZmqResult<Msg> {
        self.base.recv(flags)
    }

    pub fn bind(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.bind(addr)
    }

    pub fn connect(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.connect(addr)
    }

    pub fn close(&mut self) -> ZmqResult<()> {
        self.base.close()
    }

    pub fn base(&self) -> &SocketBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut SocketBase {
        &mut self.base
    }
}

pub struct RouterSocket {
    base: SocketBase,
}

impl RouterSocket {
    pub fn new(ctx: Arc<Context>) -> ZmqResult<Self> {
        Ok(Self {
            base: SocketBase::new(ctx, SocketType::Router)?,
        })
    }

    pub fn send(&mut self, msg: Msg, flags: i32) -> ZmqResult<()> {
        self.base.send(msg, flags)
    }

    pub fn recv(&mut self, flags: i32) -> ZmqResult<Msg> {
        self.base.recv(flags)
    }

    pub fn bind(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.bind(addr)
    }

    pub fn connect(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.connect(addr)
    }

    pub fn close(&mut self) -> ZmqResult<()> {
        self.base.close()
    }

    pub fn base(&self) -> &SocketBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut SocketBase {
        &mut self.base
    }
}

pub struct PullSocket {
    base: SocketBase,
}

impl PullSocket {
    pub fn new(ctx: Arc<Context>) -> ZmqResult<Self> {
        Ok(Self {
            base: SocketBase::new(ctx, SocketType::Pull)?,
        })
    }

    pub fn recv(&mut self, flags: i32) -> ZmqResult<Msg> {
        self.base.recv(flags)
    }

    pub fn bind(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.bind(addr)
    }

    pub fn connect(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.connect(addr)
    }

    pub fn close(&mut self) -> ZmqResult<()> {
        self.base.close()
    }

    pub fn base(&self) -> &SocketBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut SocketBase {
        &mut self.base
    }
}

pub struct PushSocket {
    base: SocketBase,
}

impl PushSocket {
    pub fn new(ctx: Arc<Context>) -> ZmqResult<Self> {
        Ok(Self {
            base: SocketBase::new(ctx, SocketType::Push)?,
        })
    }

    pub fn send(&mut self, msg: Msg, flags: i32) -> ZmqResult<()> {
        self.base.send(msg, flags)
    }

    pub fn bind(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.bind(addr)
    }

    pub fn connect(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.connect(addr)
    }

    pub fn close(&mut self) -> ZmqResult<()> {
        self.base.close()
    }

    pub fn base(&self) -> &SocketBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut SocketBase {
        &mut self.base
    }
}

pub struct XpubSocket {
    base: SocketBase,
}

impl XpubSocket {
    pub fn new(ctx: Arc<Context>) -> ZmqResult<Self> {
        Ok(Self {
            base: SocketBase::new(ctx, SocketType::Xpub)?,
        })
    }

    pub fn send(&mut self, msg: Msg, flags: i32) -> ZmqResult<()> {
        self.base.send(msg, flags)
    }

    pub fn recv(&mut self, flags: i32) -> ZmqResult<Msg> {
        self.base.recv(flags)
    }

    pub fn bind(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.bind(addr)
    }

    pub fn connect(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.connect(addr)
    }

    pub fn close(&mut self) -> ZmqResult<()> {
        self.base.close()
    }

    pub fn base(&self) -> &SocketBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut SocketBase {
        &mut self.base
    }
}

pub struct XsubSocket {
    base: SocketBase,
}

impl XsubSocket {
    pub fn new(ctx: Arc<Context>) -> ZmqResult<Self> {
        Ok(Self {
            base: SocketBase::new(ctx, SocketType::Xsub)?,
        })
    }

    pub fn send(&mut self, msg: Msg, flags: i32) -> ZmqResult<()> {
        self.base.send(msg, flags)
    }

    pub fn recv(&mut self, flags: i32) -> ZmqResult<Msg> {
        self.base.recv(flags)
    }

    pub fn bind(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.bind(addr)
    }

    pub fn connect(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.connect(addr)
    }

    pub fn close(&mut self) -> ZmqResult<()> {
        self.base.close()
    }

    pub fn base(&self) -> &SocketBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut SocketBase {
        &mut self.base
    }
}

pub struct StreamSocket {
    base: SocketBase,
}

impl StreamSocket {
    pub fn new(ctx: Arc<Context>) -> ZmqResult<Self> {
        Ok(Self {
            base: SocketBase::new(ctx, SocketType::Stream)?,
        })
    }

    pub fn send(&mut self, msg: Msg, flags: i32) -> ZmqResult<()> {
        self.base.send(msg, flags)
    }

    pub fn recv(&mut self, flags: i32) -> ZmqResult<Msg> {
        self.base.recv(flags)
    }

    pub fn bind(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.bind(addr)
    }

    pub fn connect(&mut self, addr: &str) -> ZmqResult<()> {
        self.base.connect(addr)
    }

    pub fn close(&mut self) -> ZmqResult<()> {
        self.base.close()
    }

    pub fn base(&self) -> &SocketBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut SocketBase {
        &mut self.base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pair_socket() {
        let ctx = Context::new(1).unwrap();
        let mut socket = PairSocket::new(ctx).unwrap();
        assert_eq!(socket.base().socket_type(), SocketType::Pair);
        socket.close().unwrap();
    }

    #[test]
    fn test_pub_socket() {
        let ctx = Context::new(1).unwrap();
        let mut socket = PubSocket::new(ctx).unwrap();
        assert_eq!(socket.base().socket_type(), SocketType::Pub);
        socket.close().unwrap();
    }

    #[test]
    fn test_sub_socket() {
        let ctx = Context::new(1).unwrap();
        let mut socket = SubSocket::new(ctx).unwrap();
        assert_eq!(socket.base().socket_type(), SocketType::Sub);
        socket.subscribe(b"topic").unwrap();
        socket.unsubscribe(b"topic").unwrap();
        socket.close().unwrap();
    }

    #[test]
    fn test_req_socket_state_machine() {
        let ctx = Context::new(1).unwrap();
        let mut socket = ReqSocket::new(ctx).unwrap();
        
        let result = socket.recv(0);
        assert!(result.is_err());
        
        socket.close().unwrap();
    }

    #[test]
    fn test_rep_socket_state_machine() {
        let ctx = Context::new(1).unwrap();
        let mut socket = RepSocket::new(ctx).unwrap();
        
        let msg = Msg::from_bytes(b"test");
        let result = socket.send(msg, 0);
        assert!(result.is_err());
        
        socket.close().unwrap();
    }

    #[test]
    fn test_dealer_socket() {
        let ctx = Context::new(1).unwrap();
        let mut socket = DealerSocket::new(ctx).unwrap();
        assert_eq!(socket.base().socket_type(), SocketType::Dealer);
        socket.close().unwrap();
    }

    #[test]
    fn test_router_socket() {
        let ctx = Context::new(1).unwrap();
        let mut socket = RouterSocket::new(ctx).unwrap();
        assert_eq!(socket.base().socket_type(), SocketType::Router);
        socket.close().unwrap();
    }

    #[test]
    fn test_pull_socket() {
        let ctx = Context::new(1).unwrap();
        let mut socket = PullSocket::new(ctx).unwrap();
        assert_eq!(socket.base().socket_type(), SocketType::Pull);
        socket.close().unwrap();
    }

    #[test]
    fn test_push_socket() {
        let ctx = Context::new(1).unwrap();
        let mut socket = PushSocket::new(ctx).unwrap();
        assert_eq!(socket.base().socket_type(), SocketType::Push);
        socket.close().unwrap();
    }

    #[test]
    fn test_xpub_socket() {
        let ctx = Context::new(1).unwrap();
        let mut socket = XpubSocket::new(ctx).unwrap();
        assert_eq!(socket.base().socket_type(), SocketType::Xpub);
        socket.close().unwrap();
    }

    #[test]
    fn test_xsub_socket() {
        let ctx = Context::new(1).unwrap();
        let mut socket = XsubSocket::new(ctx).unwrap();
        assert_eq!(socket.base().socket_type(), SocketType::Xsub);
        socket.close().unwrap();
    }

    #[test]
    fn test_stream_socket() {
        let ctx = Context::new(1).unwrap();
        let mut socket = StreamSocket::new(ctx).unwrap();
        assert_eq!(socket.base().socket_type(), SocketType::Stream);
        socket.close().unwrap();
    }
}
